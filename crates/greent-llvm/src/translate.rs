//! Wasm operators to LLVM IR, and the object code back to an `ExternalCode`.

use llvm_sys::core::*;
use llvm_sys::debuginfo::*;
use llvm_sys::prelude::*;
use llvm_sys::target::*;
use llvm_sys::target_machine::*;
use llvm_sys::transforms::pass_builder::*;
use llvm_sys::{
    LLVMAtomicOrdering, LLVMAtomicRMWBinOp, LLVMInlineAsmDialect, LLVMIntPredicate,
    LLVMModuleFlagBehavior, LLVMRealPredicate,
};
use std::ffi::{CStr, CString, c_char};
use std::ptr;
use crate::arch;
use wasmtime_environ::wasmparser::{self, BlockType, MemArg, Operator, ValType};
use wasmtime_environ::{
    BuiltinFunctionIndex, DefinedFuncIndex, ExternalCode, FuncIndex, FuncKey, GlobalIndex,
    MemoryIndex, ModuleTranslation, ModuleTypesBuilder, PtrSize, TableIndex, Trap, Tunables,
    TypeIndex, VMOffsets, WasmHeapType, WasmValType,
};

type R<T> = Result<T, String>;

macro_rules! bail {
    ($($t:tt)*) => { return Err(format!($($t)*)) };
}

/// Large br_tables become an indirect branch (`GREENT_LLVM_INDIRECTBR=false`
/// keeps LLVM's switch).
fn indirect_br_tables() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("GREENT_LLVM_INDIRECTBR").map_or(true, |v| v != "false"))
}

pub fn init_llvm() {
    arch::init();
    // LLVM's own options, separated by spaces (GREENT_LLVM_ARGS replaces
    // these). Tail duplication copies a large br_table's dispatch block
    // (an indirect branch, below) into each of its many predecessors, which
    // the default limits of 16 predecessors and successors prevent.
    let args = std::env::var("GREENT_LLVM_ARGS")
        .unwrap_or_else(|_| "-tail-dup-pred-size=1000 -tail-dup-succ-size=1000".into());
    {
        let owned: Vec<CString> = std::iter::once("greent".to_string())
            .chain(args.split_whitespace().map(str::to_string))
            .map(|a| c(&a))
            .collect();
        let ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        unsafe {
            llvm_sys::support::LLVMParseCommandLineOptions(ptrs.len() as i32, ptrs.as_ptr(), NO_NAME);
        }
    }
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

const NO_NAME: *const c_char = c"".as_ptr();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    I32,
    I64,
    F32,
    F64,
}

fn ty_of(v: ValType) -> R<Ty> {
    Ok(match v {
        ValType::I32 => Ty::I32,
        ValType::I64 => Ty::I64,
        ValType::F32 => Ty::F32,
        ValType::F64 => Ty::F64,
        other => bail!("value type {other:?}"),
    })
}

fn ty_of_wasm(v: &WasmValType) -> R<Ty> {
    Ok(match v {
        WasmValType::I32 => Ty::I32,
        WasmValType::I64 => Ty::I64,
        WasmValType::F32 => Ty::F32,
        WasmValType::F64 => Ty::F64,
        other => bail!("value type {other:?}"),
    })
}

/// Parameters and results of a wasm function type.
struct Sig {
    params: Vec<Ty>,
    results: Vec<Ty>,
}

/// Whether LLVM and Cranelift agree on how this signature is passed: both use
/// AAPCS with 8-byte stack slots for arguments past the registers, but
/// several results are returned differently.
fn sig_supported(sig: &Sig) -> bool {
    sig.results.len() <= 1
}

enum Kind {
    Block,
    Loop,
    If {
        else_bb: LLVMBasicBlockRef,
        has_else: bool,
    },
    Function,
}

struct Frame {
    kind: Kind,
    params: Vec<Ty>,
    results: Vec<Ty>,
    /// Where values passed by a branch to this frame are stored: the loop's
    /// parameters, or the results otherwise.
    slots: Vec<LLVMValueRef>,
    /// Where the results are stored at the end (the same as `slots` except
    /// for loops).
    result_slots: Vec<LLVMValueRef>,
    /// For `if`: the parameter values, for the `else` arm.
    if_params: Vec<LLVMValueRef>,
    /// The block a branch goes to: the header for a loop, the continuation
    /// otherwise.
    target: LLVMBasicBlockRef,
    cont: LLVMBasicBlockRef,
    height: usize,
    unreachable: bool,
}

struct T<'a> {
    translation: &'a ModuleTranslation<'a>,
    types: &'a ModuleTypesBuilder,
    tunables: &'a Tunables,
    offsets: VMOffsets<u8>,
    cx: LLVMContextRef,
    m: LLVMModuleRef,
    b: LLVMBuilderRef,
    func: LLVMValueRef,
    vmctx: LLVMValueRef,
    entry: LLVMBasicBlockRef,
    locals: Vec<(LLVMValueRef, Ty)>,
    stack: Vec<LLVMValueRef>,
    frames: Vec<Frame>,
    /// Ops skipped in unreachable code: nesting of blocks opened there.
    dead_depth: u32,
    /// The trap blocks of the current operator.
    trap_blocks: Vec<(Trap, LLVMBasicBlockRef)>,
    /// The function's debug scope. A location's "line" is an offset in the
    /// wasm module: `link` reads them back from the line table.
    scope: LLVMMetadataRef,
    /// The current operator's offset in the module, and its debug location.
    at: u32,
    loc: LLVMMetadataRef,
    /// Memory index -> base address, loaded once in the entry block.
    mem_bases: Vec<Option<LLVMValueRef>>,
    i1: LLVMTypeRef,
    i8: LLVMTypeRef,
    i16: LLVMTypeRef,
    i32: LLVMTypeRef,
    i64: LLVMTypeRef,
    f32: LLVMTypeRef,
    f64: LLVMTypeRef,
    ptr: LLVMTypeRef,
    void: LLVMTypeRef,
}

pub fn compile(
    translation: &ModuleTranslation<'_>,
    types: &ModuleTypesBuilder,
    tunables: &Tunables,
    index: DefinedFuncIndex,
    body: wasmparser::FunctionBody<'_>,
) -> R<ExternalCode> {
    if !tunables.signals_based_traps {
        bail!("needs signal-based traps");
    }
    if tunables.epoch_interruption && !tunables.async_preemption {
        bail!("epoch checks are not generated");
    }
    if tunables.consume_fuel || tunables.debug_guest || tunables.debug_native {
        bail!("fuel and debugging are not supported");
    }
    let module = &translation.module;
    let func_index = module.func_index(index);
    let sig = func_sig(translation, types, func_index)?;
    if !sig_supported(&sig) {
        bail!("returns several values");
    }
    unsafe {
        let cx = LLVMContextCreate();
        let result = (|| {
            let mut t = T::new(translation, types, tunables, cx);
            t.function(&sig, body)?;
            t.emit()
        })();
        LLVMContextDispose(cx);
        result
    }
}

fn func_sig(
    translation: &ModuleTranslation<'_>,
    types: &ModuleTypesBuilder,
    f: FuncIndex,
) -> R<Sig> {
    let ty = translation.module.functions[f]
        .signature
        .unwrap_module_type_index();
    let ty = types[ty].unwrap_func();
    Ok(Sig {
        params: ty.params().iter().map(ty_of_wasm).collect::<R<_>>()?,
        results: ty.results().iter().map(ty_of_wasm).collect::<R<_>>()?,
    })
}

fn type_sig(
    translation: &ModuleTranslation<'_>,
    types: &ModuleTypesBuilder,
    t: TypeIndex,
) -> R<Sig> {
    let ty = translation.module.types[t].unwrap_module_type_index();
    let ty = types[ty].unwrap_func();
    Ok(Sig {
        params: ty.params().iter().map(ty_of_wasm).collect::<R<_>>()?,
        results: ty.results().iter().map(ty_of_wasm).collect::<R<_>>()?,
    })
}

impl<'a> T<'a> {
    unsafe fn new(
        translation: &'a ModuleTranslation<'a>,
        types: &'a ModuleTypesBuilder,
        tunables: &'a Tunables,
        cx: LLVMContextRef,
    ) -> Self {
        unsafe {
            let m = LLVMModuleCreateWithNameInContext(c"wasm".as_ptr(), cx);
            T {
                translation,
                types,
                tunables,
                offsets: VMOffsets::new(8, &translation.module),
                cx,
                m,
                b: LLVMCreateBuilderInContext(cx),
                func: ptr::null_mut(),
                vmctx: ptr::null_mut(),
                entry: ptr::null_mut(),
                locals: Vec::new(),
                stack: Vec::new(),
                frames: Vec::new(),
                dead_depth: 0,
                trap_blocks: Vec::new(),
                scope: ptr::null_mut(),
                at: 0,
                loc: ptr::null_mut(),
                mem_bases: vec![None; translation.module.memories.len()],
                i1: LLVMInt1TypeInContext(cx),
                i8: LLVMInt8TypeInContext(cx),
                i16: LLVMInt16TypeInContext(cx),
                i32: LLVMInt32TypeInContext(cx),
                i64: LLVMInt64TypeInContext(cx),
                f32: LLVMFloatTypeInContext(cx),
                f64: LLVMDoubleTypeInContext(cx),
                ptr: LLVMPointerTypeInContext(cx, 0),
                void: LLVMVoidTypeInContext(cx),
            }
        }
    }

    fn lty(&self, t: Ty) -> LLVMTypeRef {
        match t {
            Ty::I32 => self.i32,
            Ty::I64 => self.i64,
            Ty::F32 => self.f32,
            Ty::F64 => self.f64,
        }
    }

    unsafe fn fn_type(&self, sig: &Sig) -> LLVMTypeRef {
        let mut params = vec![self.ptr, self.ptr];
        params.extend(sig.params.iter().map(|&t| self.lty(t)));
        let ret = sig.results.first().map_or(self.void, |&t| self.lty(t));
        unsafe { LLVMFunctionType(ret, params.as_mut_ptr(), params.len() as u32, 0) }
    }

    unsafe fn attr(&self, f: LLVMValueRef, k: &str, v: &str) {
        unsafe {
            let a = LLVMCreateStringAttribute(
                self.cx,
                k.as_ptr().cast(),
                k.len() as u32,
                v.as_ptr().cast(),
                v.len() as u32,
            );
            LLVMAddAttributeAtIndex(f, u32::MAX, a);
        }
    }

    unsafe fn enum_attr(&self, f: LLVMValueRef, name: &str) {
        unsafe {
            let kind = LLVMGetEnumAttributeKindForName(name.as_ptr().cast(), name.len());
            LLVMAddAttributeAtIndex(f, u32::MAX, LLVMCreateEnumAttribute(self.cx, kind, 0));
        }
    }

    // ---- small builders -------------------------------------------------

    fn i32c(&self, v: i64) -> LLVMValueRef {
        unsafe { LLVMConstInt(self.i32, v as u64, 1) }
    }
    fn i64c(&self, v: i64) -> LLVMValueRef {
        unsafe { LLVMConstInt(self.i64, v as u64, 1) }
    }
    fn f64c(&self, v: f64) -> LLVMValueRef {
        unsafe { LLVMConstReal(self.f64, v) }
    }

    unsafe fn gep(&self, base: LLVMValueRef, off: LLVMValueRef) -> LLVMValueRef {
        let mut idx = [off];
        unsafe { LLVMBuildGEP2(self.b, self.i8, base, idx.as_mut_ptr(), 1, NO_NAME) }
    }

    unsafe fn gep_c(&self, base: LLVMValueRef, off: u32) -> LLVMValueRef {
        unsafe { self.gep(base, self.i64c(i64::from(off))) }
    }

    unsafe fn load(&self, ty: LLVMTypeRef, p: LLVMValueRef) -> LLVMValueRef {
        unsafe { LLVMBuildLoad2(self.b, ty, p, NO_NAME) }
    }

    /// A load from the runtime's own structures, which wasm cannot write.
    unsafe fn load_vm(&self, ty: LLVMTypeRef, base: LLVMValueRef, off: u32) -> LLVMValueRef {
        unsafe {
            let p = self.gep_c(base, off);
            self.load(ty, p)
        }
    }

    unsafe fn pop(&mut self) -> LLVMValueRef {
        self.stack.pop().expect("validated wasm")
    }

    unsafe fn popn(&mut self, n: usize) -> Vec<LLVMValueRef> {
        let at = self.stack.len() - n;
        self.stack.split_off(at)
    }

    unsafe fn intrinsic(&self, name: &str, tys: &[LLVMTypeRef]) -> (LLVMValueRef, LLVMTypeRef) {
        unsafe {
            let id = LLVMLookupIntrinsicID(name.as_ptr().cast(), name.len());
            assert!(id != 0, "unknown intrinsic {name}");
            let mut tys = tys.to_vec();
            let f = LLVMGetIntrinsicDeclaration(self.m, id, tys.as_mut_ptr(), tys.len());
            let fty = LLVMIntrinsicGetType(self.cx, id, tys.as_mut_ptr(), tys.len());
            (f, fty)
        }
    }

    unsafe fn call_intrinsic(
        &self,
        name: &str,
        tys: &[LLVMTypeRef],
        args: &[LLVMValueRef],
    ) -> LLVMValueRef {
        unsafe {
            let (f, fty) = self.intrinsic(name, tys);
            let mut args = args.to_vec();
            LLVMBuildCall2(
                self.b,
                fty,
                f,
                args.as_mut_ptr(),
                args.len() as u32,
                NO_NAME,
            )
        }
    }

    unsafe fn new_block(&self) -> LLVMBasicBlockRef {
        unsafe { LLVMAppendBasicBlockInContext(self.cx, self.func, NO_NAME) }
    }

    /// A block that raises `trap` (an instruction that names it, see `arch`).
    /// Each operator has its own, so that the trap's location is the operator's.
    unsafe fn trap_block(&mut self, trap: Trap) -> LLVMBasicBlockRef {
        if let Some(&(_, bb)) = self.trap_blocks.iter().find(|(t, _)| *t == trap) {
            return bb;
        }
        unsafe {
            let here = LLVMGetInsertBlock(self.b);
            let bb = self.new_block();
            LLVMPositionBuilderAtEnd(self.b, bb);
            // The comment keeps LLVM from merging the traps of two operators.
            let code = arch::TRAP_BASE + trap as u32;
            let asm = c(&format!("{} /* {} */", arch::trap_asm(code), self.at));
            let fty = LLVMFunctionType(self.void, ptr::null_mut(), 0, 0);
            let ia = LLVMGetInlineAsm(
                fty,
                asm.as_ptr().cast_mut(),
                asm.as_bytes().len(),
                c"".as_ptr().cast_mut(),
                0,
                1,
                0,
                LLVMInlineAsmDialect::LLVMInlineAsmDialectATT,
                0,
            );
            LLVMBuildCall2(self.b, fty, ia, ptr::null_mut(), 0, NO_NAME);
            LLVMBuildUnreachable(self.b);
            LLVMPositionBuilderAtEnd(self.b, here);
            self.trap_blocks.push((trap, bb));
            bb
        }
    }

    /// Traps with `trap` if `cond` holds; continues in a new block.
    unsafe fn trap_if(&mut self, cond: LLVMValueRef, trap: Trap) {
        unsafe {
            let tb = self.trap_block(trap);
            let ok = self.new_block();
            let br = LLVMBuildCondBr(self.b, cond, tb, ok);
            // Traps are cold.
            set_weights(self.cx, br, 1, 2000);
            LLVMPositionBuilderAtEnd(self.b, ok);
        }
    }

    unsafe fn icmp(&self, p: LLVMIntPredicate, a: LLVMValueRef, b: LLVMValueRef) -> LLVMValueRef {
        unsafe { LLVMBuildICmp(self.b, p, a, b, NO_NAME) }
    }

    unsafe fn fcmp(&self, p: LLVMRealPredicate, a: LLVMValueRef, b: LLVMValueRef) -> LLVMValueRef {
        unsafe { LLVMBuildFCmp(self.b, p, a, b, NO_NAME) }
    }

    unsafe fn zext32(&self, v: LLVMValueRef) -> LLVMValueRef {
        unsafe { LLVMBuildZExt(self.b, v, self.i32, NO_NAME) }
    }

    unsafe fn read_register(&self, name: &str) -> LLVMValueRef {
        unsafe {
            let s = LLVMMDStringInContext2(self.cx, name.as_ptr().cast(), name.len());
            let mut ops = [s];
            let node = LLVMMDNodeInContext2(self.cx, ops.as_mut_ptr(), 1);
            let arg = LLVMMetadataAsValue(self.cx, node);
            self.call_intrinsic("llvm.read_register", &[self.i64], &[arg])
        }
    }

    /// The `VMStoreContext` of the running store.
    unsafe fn store_context(&self) -> LLVMValueRef {
        unsafe {
            if self.tunables.pinned_store_context {
                let v = self.read_register(arch::PINNED_REG);
                LLVMBuildIntToPtr(self.b, v, self.ptr, NO_NAME)
            } else {
                let off = u32::from(PtrSize::vmctx(&8u8).store_context());
                self.load_vm(self.ptr, self.vmctx, off)
            }
        }
    }

    // ---- function -------------------------------------------------------

    unsafe fn function(&mut self, sig: &Sig, body: wasmparser::FunctionBody<'_>) -> R<()> {
        unsafe {
            let fty = self.fn_type(sig);
            self.func = LLVMAddFunction(self.m, c"wasm_function".as_ptr(), fty);
            // Hidden: its own address (the base of a br_table's offsets) is
            // taken pc-relative, not through a GOT entry.
            LLVMSetVisibility(self.func, llvm_sys::LLVMVisibility::LLVMHiddenVisibility);
            self.attr(self.func, "frame-pointer", "all");
            self.attr(self.func, "no-builtins", "");
            self.attr(self.func, "disable-tail-calls", "true");
            self.enum_attr(self.func, "nounwind");
            if arch::NO_RED_ZONE {
                self.enum_attr(self.func, "noredzone");
            }
            self.vmctx = LLVMGetParam(self.func, 0);

            self.debug_scope();
            let start = body.get_binary_reader().original_position();
            self.entry = self.new_block();
            LLVMPositionBuilderAtEnd(self.b, self.entry);
            self.set_location(start);

            // Parameters and locals live in allocas; mem2reg makes them SSA.
            for (i, &t) in sig.params.iter().enumerate() {
                let slot = LLVMBuildAlloca(self.b, self.lty(t), NO_NAME);
                LLVMBuildStore(self.b, LLVMGetParam(self.func, i as u32 + 2), slot);
                self.locals.push((slot, t));
            }
            let mut reader = body.get_locals_reader().map_err(|e| e.to_string())?;
            for _ in 0..reader.get_count() {
                let (n, vt) = reader.read().map_err(|e| e.to_string())?;
                let t = ty_of(vt)?;
                for _ in 0..n {
                    let slot = LLVMBuildAlloca(self.b, self.lty(t), NO_NAME);
                    LLVMBuildStore(self.b, self.zero(t), slot);
                    self.locals.push((slot, t));
                }
            }
            // Memory bases that never move are loaded once, here.
            for i in 0..self.translation.module.memories.len() {
                let mi = MemoryIndex::from_u32(i as u32);
                self.mem_bases[i] = self.memory_base_if_fixed(mi)?;
            }
            // Stack limit check, as Cranelift's prologue does.
            let sc = self.store_context();
            let limit_off = u32::from(PtrSize::vm_store_context(&8u8).stack_limit());
            let limit = self.load_vm(self.i64, sc, limit_off);
            let sp = self.read_register(arch::SP);
            let below = self.icmp(LLVMIntPredicate::LLVMIntULT, sp, limit);
            self.trap_if(below, Trap::StackOverflow);

            let ret_bb = self.new_block();
            let slots = self.make_slots(&sig.results);
            self.frames.push(Frame {
                kind: Kind::Function,
                params: Vec::new(),
                results: sig.results.clone(),
                result_slots: slots.clone(),
                slots,
                if_params: Vec::new(),
                target: ret_bb,
                cont: ret_bb,
                height: 0,
                unreachable: false,
            });

            let mut ops = body.get_operators_reader().map_err(|e| e.to_string())?;
            while !ops.eof() {
                let (op, at) = ops.read_with_offset().map_err(|e| e.to_string())?;
                self.set_location(at);
                self.op(op)?;
                if self.frames.is_empty() {
                    break;
                }
            }
            Ok(())
        }
    }

    /// Gives the function a debug scope, for a line table and nothing else.
    unsafe fn debug_scope(&mut self) {
        unsafe {
            let i32_md = |v| LLVMValueAsMetadata(LLVMConstInt(self.i32, v, 0));
            for (key, v) in [("Debug Info Version", u64::from(LLVMDebugMetadataVersion())), ("Dwarf Version", 4)] {
                let warn = LLVMModuleFlagBehavior::LLVMModuleFlagBehaviorWarning;
                LLVMAddModuleFlag(self.m, warn, key.as_ptr().cast(), key.len(), i32_md(v));
            }
            let d = LLVMCreateDIBuilder(self.m);
            let none = c"".as_ptr();
            let file = LLVMDIBuilderCreateFile(d, c"wasm".as_ptr(), 4, none, 0);
            LLVMDIBuilderCreateCompileUnit(
                d,
                LLVMDWARFSourceLanguage::LLVMDWARFSourceLanguageC,
                file,
                none,
                0,
                1,
                none,
                0,
                0,
                none,
                0,
                LLVMDWARFEmissionKind::LLVMDWARFEmissionKindLineTablesOnly,
                0,
                0,
                0,
                none,
                0,
                none,
                0,
            );
            let ty = LLVMDIBuilderCreateSubroutineType(d, file, ptr::null_mut(), 0, 0);
            self.scope = LLVMDIBuilderCreateFunction(
                d,
                file,
                c"wasm_function".as_ptr(),
                13,
                none,
                0,
                file,
                0,
                ty,
                0,
                1,
                0,
                0,
                1,
            );
            LLVMSetSubprogram(self.func, self.scope);
            LLVMDIBuilderFinalize(d);
            LLVMDisposeDIBuilder(d);
        }
    }

    /// What is built from now on comes from the operator at `at` in the module.
    unsafe fn set_location(&mut self, at: u64) {
        self.at = at as u32;
        self.trap_blocks.clear();
        unsafe {
            self.loc = LLVMDIBuilderCreateDebugLocation(self.cx, self.at, 0, self.scope, ptr::null_mut());
            LLVMSetCurrentDebugLocation2(self.b, self.loc);
        }
    }

    fn zero(&self, t: Ty) -> LLVMValueRef {
        unsafe { LLVMConstNull(self.lty(t)) }
    }

    /// Allocas (in the entry block) for values of `tys`.
    unsafe fn make_slots(&mut self, tys: &[Ty]) -> Vec<LLVMValueRef> {
        unsafe {
            let here = LLVMGetInsertBlock(self.b);
            let first = LLVMGetFirstInstruction(self.entry);
            if first.is_null() {
                LLVMPositionBuilderAtEnd(self.b, self.entry);
            } else {
                // Takes over that instruction's debug location.
                LLVMPositionBuilderBefore(self.b, first);
                LLVMSetCurrentDebugLocation2(self.b, self.loc);
            }
            let slots = tys
                .iter()
                .map(|&t| LLVMBuildAlloca(self.b, self.lty(t), NO_NAME))
                .collect();
            LLVMPositionBuilderAtEnd(self.b, here);
            slots
        }
    }

    unsafe fn store_slots(&mut self, slots: &[LLVMValueRef], vals: &[LLVMValueRef]) {
        for (&s, &v) in slots.iter().zip(vals) {
            unsafe { LLVMBuildStore(self.b, v, s) };
        }
    }

    unsafe fn load_slots(&mut self, slots: &[LLVMValueRef], tys: &[Ty]) -> Vec<LLVMValueRef> {
        slots
            .iter()
            .zip(tys)
            .map(|(&s, &t)| unsafe { self.load(self.lty(t), s) })
            .collect()
    }

    fn block_type(&self, bt: BlockType) -> R<(Vec<Ty>, Vec<Ty>)> {
        Ok(match bt {
            BlockType::Empty => (vec![], vec![]),
            BlockType::Type(v) => (vec![], vec![ty_of(v)?]),
            BlockType::FuncType(i) => {
                let s = type_sig(self.translation, self.types, TypeIndex::from_u32(i))?;
                (s.params, s.results)
            }
        })
    }

    /// Branch arity values for frame `depth` (0 = innermost) and its slots.
    fn branch_info(&self, depth: u32) -> (Vec<LLVMValueRef>, LLVMBasicBlockRef, usize) {
        let f = &self.frames[self.frames.len() - 1 - depth as usize];
        let n = match f.kind {
            Kind::Loop => f.params.len(),
            _ => f.results.len(),
        };
        (f.slots.clone(), f.target, n)
    }

    unsafe fn mark_unreachable(&mut self) {
        self.frames.last_mut().unwrap().unreachable = true;
        let h = self.frames.last().unwrap().height;
        self.stack.truncate(h);
    }

    unsafe fn op(&mut self, op: Operator<'_>) -> R<()> {
        unsafe {
            // Skip unreachable code, tracking only its nesting.
            if self.frames.last().unwrap().unreachable {
                match op {
                    Operator::Block { .. } | Operator::Loop { .. } | Operator::If { .. } => {
                        self.dead_depth += 1;
                        return Ok(());
                    }
                    Operator::End if self.dead_depth > 0 => {
                        self.dead_depth -= 1;
                        return Ok(());
                    }
                    Operator::Else if self.dead_depth > 0 => return Ok(()),
                    Operator::End | Operator::Else => {}
                    _ => return Ok(()),
                }
            }
            self.op_live(op)
        }
    }

    unsafe fn op_live(&mut self, op: Operator<'_>) -> R<()> {
        use LLVMIntPredicate::*;
        use LLVMRealPredicate::*;
        use Operator as O;
        unsafe {
            let b = self.b;
            macro_rules! bin {
                ($f:ident) => {{
                    let y = self.pop();
                    let x = self.pop();
                    self.stack.push($f(b, x, y, NO_NAME));
                }};
            }
            macro_rules! cmp {
                ($p:expr) => {{
                    let y = self.pop();
                    let x = self.pop();
                    let r = self.icmp($p, x, y);
                    self.stack.push(self.zext32(r));
                }};
            }
            macro_rules! fcmp {
                ($p:expr) => {{
                    let y = self.pop();
                    let x = self.pop();
                    let r = self.fcmp($p, x, y);
                    self.stack.push(self.zext32(r));
                }};
            }
            macro_rules! un_intr {
                ($name:expr, $t:expr) => {{
                    let x = self.pop();
                    let r = self.call_intrinsic($name, &[$t], &[x]);
                    self.stack.push(r);
                }};
            }
            macro_rules! bin_intr {
                ($name:expr, $t:expr) => {{
                    let y = self.pop();
                    let x = self.pop();
                    let r = self.call_intrinsic($name, &[$t], &[x, y]);
                    self.stack.push(r);
                }};
            }
            macro_rules! cast {
                ($f:ident, $t:expr) => {{
                    let x = self.pop();
                    self.stack.push($f(b, x, $t, NO_NAME));
                }};
            }
            match op {
                O::Nop => {}
                O::Unreachable => {
                    let tb = self.trap_block(Trap::UnreachableCodeReached);
                    LLVMBuildBr(b, tb);
                    self.mark_unreachable();
                }
                O::Block { blockty } => {
                    let (params, results) = self.block_type(blockty)?;
                    let cont = self.new_block();
                    let slots = self.make_slots(&results);
                    let height = self.stack.len() - params.len();
                    self.frames.push(Frame {
                        kind: Kind::Block,
                        params,
                        results,
                        result_slots: slots.clone(),
                        slots,
                        if_params: Vec::new(),
                        target: cont,
                        cont,
                        height,
                        unreachable: false,
                    });
                }
                O::Loop { blockty } => {
                    let (params, results) = self.block_type(blockty)?;
                    let header = self.new_block();
                    let cont = self.new_block();
                    let slots = self.make_slots(&params);
                    let result_slots = self.make_slots(&results);
                    let vals = self.popn(params.len());
                    self.store_slots(&slots, &vals);
                    LLVMBuildBr(b, header);
                    LLVMPositionBuilderAtEnd(b, header);
                    let height = self.stack.len();
                    let vals = self.load_slots(&slots, &params);
                    self.stack.extend(vals);
                    self.frames.push(Frame {
                        kind: Kind::Loop,
                        params,
                        results,
                        result_slots,
                        slots,
                        if_params: Vec::new(),
                        target: header,
                        cont,
                        height,
                        unreachable: false,
                    });
                }
                O::If { blockty } => {
                    let (params, results) = self.block_type(blockty)?;
                    let cond = self.pop();
                    let then_bb = self.new_block();
                    let else_bb = self.new_block();
                    let cont = self.new_block();
                    let nz = self.icmp(LLVMIntNE, cond, self.i32c(0));
                    LLVMBuildCondBr(b, nz, then_bb, else_bb);
                    LLVMPositionBuilderAtEnd(b, then_bb);
                    let slots = self.make_slots(&results);
                    let height = self.stack.len() - params.len();
                    let if_params = self.stack[height..].to_vec();
                    self.frames.push(Frame {
                        kind: Kind::If {
                            else_bb,
                            has_else: false,
                        },
                        params,
                        results,
                        result_slots: slots.clone(),
                        slots,
                        if_params,
                        target: cont,
                        cont,
                        height,
                        unreachable: false,
                    });
                }
                O::Else => {
                    let f = self.frames.last_mut().unwrap();
                    let Kind::If { else_bb, .. } = f.kind else {
                        unreachable!()
                    };
                    f.kind = Kind::If {
                        else_bb,
                        has_else: true,
                    };
                    let (slots, cont, n, height, if_params, was_dead) = (
                        f.slots.clone(),
                        f.cont,
                        f.results.len(),
                        f.height,
                        f.if_params.clone(),
                        f.unreachable,
                    );
                    if !was_dead {
                        let vals = self.popn(n);
                        self.store_slots(&slots, &vals);
                        LLVMBuildBr(b, cont);
                    }
                    self.stack.truncate(height);
                    self.stack.extend(if_params);
                    self.frames.last_mut().unwrap().unreachable = false;
                    LLVMPositionBuilderAtEnd(b, else_bb);
                }
                O::End => {
                    let f = self.frames.pop().unwrap();
                    if !f.unreachable {
                        let vals = self.popn(f.results.len());
                        self.store_slots(&f.result_slots, &vals);
                        LLVMBuildBr(b, f.cont);
                    }
                    if let Kind::If {
                        else_bb,
                        has_else: false,
                    } = f.kind
                    {
                        // No else: the parameters pass through as results.
                        LLVMPositionBuilderAtEnd(b, else_bb);
                        self.store_slots(&f.result_slots, &f.if_params);
                        LLVMBuildBr(b, f.cont);
                    }
                    self.stack.truncate(f.height);
                    LLVMPositionBuilderAtEnd(b, f.cont);
                    let vals = self.load_slots(&f.result_slots, &f.results);
                    if let Kind::Function = f.kind {
                        match vals.first() {
                            Some(&v) => LLVMBuildRet(b, v),
                            None => LLVMBuildRetVoid(b),
                        };
                    } else {
                        self.stack.extend(vals);
                    }
                }
                O::Br { relative_depth } => {
                    let (slots, target, n) = self.branch_info(relative_depth);
                    let vals = self.stack[self.stack.len() - n..].to_vec();
                    self.store_slots(&slots, &vals);
                    LLVMBuildBr(b, target);
                    self.mark_unreachable();
                }
                O::BrIf { relative_depth } => {
                    let cond = self.pop();
                    let (slots, target, n) = self.branch_info(relative_depth);
                    let vals = self.stack[self.stack.len() - n..].to_vec();
                    self.store_slots(&slots, &vals);
                    let next = self.new_block();
                    let nz = self.icmp(LLVMIntNE, cond, self.i32c(0));
                    LLVMBuildCondBr(b, nz, target, next);
                    LLVMPositionBuilderAtEnd(b, next);
                }
                O::BrTable { targets } => {
                    let idx = self.pop();
                    let depths: Vec<u32> = targets
                        .targets()
                        .collect::<Result<_, _>>()
                        .map_err(|e| e.to_string())?;
                    let default = targets.default();
                    let mut seen = Vec::new();
                    for &d in depths.iter().chain([&default]) {
                        if seen.contains(&d) {
                            continue;
                        }
                        seen.push(d);
                        let (slots, _, n) = self.branch_info(d);
                        let vals = self.stack[self.stack.len() - n..].to_vec();
                        self.store_slots(&slots, &vals);
                    }
                    let (_, dbb, _) = self.branch_info(default);
                    if depths.len() >= 32 && indirect_br_tables() {
                        // A table of block offsets from the function's start
                        // and an indirect branch, as clang makes for a
                        // computed goto: LLVM can then copy the dispatch into
                        // each target (one indirect branch per handler), which
                        // it does not do for a switch's jump table. The
                        // offsets are differences within .text, constants
                        // with no relocation.
                        let n = depths.len();
                        let fbase = LLVMConstPtrToInt(self.func, self.i64);
                        let mut entries: Vec<LLVMValueRef> = depths
                            .iter()
                            .chain([&default])
                            .map(|&d| {
                                let (_, bb, _) = self.branch_info(d);
                                LLVMConstSub(LLVMConstPtrToInt(LLVMBlockAddress(self.func, bb), self.i64), fbase)
                            })
                            .collect();
                        let aty = LLVMArrayType2(self.i64, entries.len() as u64);
                        let table = LLVMAddGlobal(self.m, aty, c"br_table".as_ptr());
                        LLVMSetInitializer(table, LLVMConstArray2(self.i64, entries.as_mut_ptr(), entries.len() as u64));
                        LLVMSetGlobalConstant(table, 1);
                        LLVMSetLinkage(table, llvm_sys::LLVMLinkage::LLVMPrivateLinkage);
                        LLVMSetUnnamedAddress(table, llvm_sys::LLVMUnnamedAddr::LLVMGlobalUnnamedAddr);
                        let inb = self.icmp(LLVMIntPredicate::LLVMIntULT, idx, self.i32c(n as i64));
                        let i = LLVMBuildSelect(b, inb, idx, self.i32c(n as i64), NO_NAME);
                        let i = LLVMBuildZExt(b, i, self.i64, NO_NAME);
                        let mut gidx = [self.i64c(0), i];
                        let slot = LLVMBuildInBoundsGEP2(b, aty, table, gidx.as_mut_ptr(), 2, NO_NAME);
                        let off = LLVMBuildLoad2(b, self.i64, slot, NO_NAME);
                        let base = LLVMBuildPtrToInt(b, self.func, self.i64, NO_NAME);
                        let addr = LLVMBuildAdd(b, base, off, NO_NAME);
                        let addr = LLVMBuildIntToPtr(b, addr, self.ptr, NO_NAME);
                        let mut dests: Vec<LLVMBasicBlockRef> = Vec::new();
                        for &d in depths.iter().chain([&default]) {
                            let (_, bb, _) = self.branch_info(d);
                            if !dests.contains(&bb) {
                                dests.push(bb);
                            }
                        }
                        let ib = LLVMBuildIndirectBr(b, addr, dests.len() as u32);
                        for bb in dests {
                            LLVMAddDestination(ib, bb);
                        }
                    } else {
                        let sw = LLVMBuildSwitch(b, idx, dbb, depths.len() as u32);
                        for (i, &d) in depths.iter().enumerate() {
                            let (_, bb, _) = self.branch_info(d);
                            LLVMAddCase(sw, self.i32c(i as i64), bb);
                        }
                    }
                    self.mark_unreachable();
                }
                O::Return => {
                    let (slots, target, n) = self.branch_info(self.frames.len() as u32 - 1);
                    let vals = self.stack[self.stack.len() - n..].to_vec();
                    self.store_slots(&slots, &vals);
                    LLVMBuildBr(b, target);
                    self.mark_unreachable();
                }
                O::Call { function_index } => self.call(FuncIndex::from_u32(function_index))?,
                O::CallIndirect {
                    type_index,
                    table_index,
                } => self.call_indirect(
                    TypeIndex::from_u32(type_index),
                    TableIndex::from_u32(table_index),
                )?,
                O::Drop => {
                    self.pop();
                }
                O::Select | O::TypedSelect { .. } => {
                    let cond = self.pop();
                    let y = self.pop();
                    let x = self.pop();
                    let nz = self.icmp(LLVMIntNE, cond, self.i32c(0));
                    self.stack.push(LLVMBuildSelect(b, nz, x, y, NO_NAME));
                }
                O::LocalGet { local_index } => {
                    let (slot, t) = self.locals[local_index as usize];
                    self.stack.push(self.load(self.lty(t), slot));
                }
                O::LocalSet { local_index } => {
                    let v = self.pop();
                    LLVMBuildStore(b, v, self.locals[local_index as usize].0);
                }
                O::LocalTee { local_index } => {
                    let v = *self.stack.last().unwrap();
                    LLVMBuildStore(b, v, self.locals[local_index as usize].0);
                }
                O::GlobalGet { global_index } => {
                    let (p, t) = self.global_addr(GlobalIndex::from_u32(global_index))?;
                    self.stack.push(self.load(self.lty(t), p));
                }
                O::GlobalSet { global_index } => {
                    let (p, _) = self.global_addr(GlobalIndex::from_u32(global_index))?;
                    let v = self.pop();
                    LLVMBuildStore(b, v, p);
                }

                O::I32Load { memarg } => self.load_op(memarg, self.i32, None)?,
                O::I64Load { memarg } => self.load_op(memarg, self.i64, None)?,
                O::F32Load { memarg } => self.load_op(memarg, self.f32, None)?,
                O::F64Load { memarg } => self.load_op(memarg, self.f64, None)?,
                O::I32Load8S { memarg } => self.load_op(memarg, self.i8, Some((self.i32, true)))?,
                O::I32Load8U { memarg } => {
                    self.load_op(memarg, self.i8, Some((self.i32, false)))?
                }
                O::I32Load16S { memarg } => {
                    self.load_op(memarg, self.i16, Some((self.i32, true)))?
                }
                O::I32Load16U { memarg } => {
                    self.load_op(memarg, self.i16, Some((self.i32, false)))?
                }
                O::I64Load8S { memarg } => self.load_op(memarg, self.i8, Some((self.i64, true)))?,
                O::I64Load8U { memarg } => {
                    self.load_op(memarg, self.i8, Some((self.i64, false)))?
                }
                O::I64Load16S { memarg } => {
                    self.load_op(memarg, self.i16, Some((self.i64, true)))?
                }
                O::I64Load16U { memarg } => {
                    self.load_op(memarg, self.i16, Some((self.i64, false)))?
                }
                O::I64Load32S { memarg } => {
                    self.load_op(memarg, self.i32, Some((self.i64, true)))?
                }
                O::I64Load32U { memarg } => {
                    self.load_op(memarg, self.i32, Some((self.i64, false)))?
                }
                O::I32Store { memarg }
                | O::I64Store { memarg }
                | O::F32Store { memarg }
                | O::F64Store { memarg } => self.store_op(memarg, None)?,
                O::I32Store8 { memarg } | O::I64Store8 { memarg } => {
                    self.store_op(memarg, Some(self.i8))?
                }
                O::I32Store16 { memarg } | O::I64Store16 { memarg } => {
                    self.store_op(memarg, Some(self.i16))?
                }
                O::I64Store32 { memarg } => self.store_op(memarg, Some(self.i32))?,

                O::MemorySize { mem } => {
                    let len = self.memory_length(MemoryIndex::from_u32(mem))?;
                    let shift =
                        self.translation.module.memories[MemoryIndex::from_u32(mem)].page_size_log2;
                    let pages = LLVMBuildLShr(b, len, self.i64c(i64::from(shift)), NO_NAME);
                    self.stack.push(LLVMBuildTrunc(b, pages, self.i32, NO_NAME));
                }
                O::MemoryGrow { mem } => {
                    let delta = self.pop();
                    let delta = LLVMBuildZExt(b, delta, self.i64, NO_NAME);
                    let (owner, index) = self.memory_owner(MemoryIndex::from_u32(mem));
                    let r = self.call_builtin(
                        owner,
                        BuiltinFunctionIndex::memory_grow(),
                        &[self.i64, self.i32],
                        Some(self.i64),
                        &[delta, index],
                    );
                    self.stack.push(LLVMBuildTrunc(b, r, self.i32, NO_NAME));
                }
                O::MemoryCopy { dst_mem, src_mem } => {
                    let len = self.pop();
                    let src = self.pop();
                    let dst = self.pop();
                    let s = self.bulk_addr(MemoryIndex::from_u32(src_mem), src, len)?;
                    let d = self.bulk_addr(MemoryIndex::from_u32(dst_mem), dst, len)?;
                    let len = LLVMBuildZExt(b, len, self.i64, NO_NAME);
                    let si = LLVMBuildPtrToInt(b, s, self.i64, NO_NAME);
                    let di = LLVMBuildPtrToInt(b, d, self.i64, NO_NAME);
                    self.call_builtin(
                        self.vmctx,
                        BuiltinFunctionIndex::memory_copy(),
                        &[self.i64, self.i64, self.i64],
                        None,
                        &[di, si, len],
                    );
                }
                O::MemoryFill { mem } => {
                    let len = self.pop();
                    let val = self.pop();
                    let dst = self.pop();
                    let d = self.bulk_addr(MemoryIndex::from_u32(mem), dst, len)?;
                    let len = LLVMBuildZExt(b, len, self.i64, NO_NAME);
                    let di = LLVMBuildPtrToInt(b, d, self.i64, NO_NAME);
                    self.call_builtin(
                        self.vmctx,
                        BuiltinFunctionIndex::memory_fill(),
                        &[self.i64, self.i32, self.i64],
                        None,
                        &[di, val, len],
                    );
                }

                O::I32Const { value } => self.stack.push(self.i32c(i64::from(value))),
                O::I64Const { value } => self.stack.push(self.i64c(value)),
                O::F32Const { value } => {
                    let bits = LLVMConstInt(self.i32, u64::from(value.bits()), 0);
                    self.stack
                        .push(LLVMBuildBitCast(b, bits, self.f32, NO_NAME));
                }
                O::F64Const { value } => {
                    let bits = LLVMConstInt(self.i64, value.bits(), 0);
                    self.stack
                        .push(LLVMBuildBitCast(b, bits, self.f64, NO_NAME));
                }

                O::I32Eqz | O::I64Eqz => {
                    let x = self.pop();
                    let z = LLVMConstNull(LLVMTypeOf(x));
                    let r = self.icmp(LLVMIntEQ, x, z);
                    self.stack.push(self.zext32(r));
                }
                O::I32Eq | O::I64Eq => cmp!(LLVMIntEQ),
                O::I32Ne | O::I64Ne => cmp!(LLVMIntNE),
                O::I32LtS | O::I64LtS => cmp!(LLVMIntSLT),
                O::I32LtU | O::I64LtU => cmp!(LLVMIntULT),
                O::I32GtS | O::I64GtS => cmp!(LLVMIntSGT),
                O::I32GtU | O::I64GtU => cmp!(LLVMIntUGT),
                O::I32LeS | O::I64LeS => cmp!(LLVMIntSLE),
                O::I32LeU | O::I64LeU => cmp!(LLVMIntULE),
                O::I32GeS | O::I64GeS => cmp!(LLVMIntSGE),
                O::I32GeU | O::I64GeU => cmp!(LLVMIntUGE),
                O::F32Eq | O::F64Eq => fcmp!(LLVMRealOEQ),
                O::F32Ne | O::F64Ne => fcmp!(LLVMRealUNE),
                O::F32Lt | O::F64Lt => fcmp!(LLVMRealOLT),
                O::F32Gt | O::F64Gt => fcmp!(LLVMRealOGT),
                O::F32Le | O::F64Le => fcmp!(LLVMRealOLE),
                O::F32Ge | O::F64Ge => fcmp!(LLVMRealOGE),

                O::I32Clz => self.bit_count("llvm.ctlz", self.i32),
                O::I64Clz => self.bit_count("llvm.ctlz", self.i64),
                O::I32Ctz => self.bit_count("llvm.cttz", self.i32),
                O::I64Ctz => self.bit_count("llvm.cttz", self.i64),
                O::I32Popcnt => un_intr!("llvm.ctpop", self.i32),
                O::I64Popcnt => un_intr!("llvm.ctpop", self.i64),
                O::I32Add | O::I64Add => bin!(LLVMBuildAdd),
                O::I32Sub | O::I64Sub => bin!(LLVMBuildSub),
                O::I32Mul | O::I64Mul => bin!(LLVMBuildMul),
                O::I32DivS | O::I64DivS => self.div(true, false)?,
                O::I32DivU | O::I64DivU => self.div(false, false)?,
                O::I32RemS | O::I64RemS => self.div(true, true)?,
                O::I32RemU | O::I64RemU => self.div(false, true)?,
                O::I32And | O::I64And => bin!(LLVMBuildAnd),
                O::I32Or | O::I64Or => bin!(LLVMBuildOr),
                O::I32Xor | O::I64Xor => bin!(LLVMBuildXor),
                O::I32Shl | O::I64Shl => self.shift(LLVMBuildShl),
                O::I32ShrS | O::I64ShrS => self.shift(LLVMBuildAShr),
                O::I32ShrU | O::I64ShrU => self.shift(LLVMBuildLShr),
                O::I32Rotl => self.rotate("llvm.fshl", self.i32),
                O::I64Rotl => self.rotate("llvm.fshl", self.i64),
                O::I32Rotr => self.rotate("llvm.fshr", self.i32),
                O::I64Rotr => self.rotate("llvm.fshr", self.i64),

                O::F32Abs => un_intr!("llvm.fabs", self.f32),
                O::F64Abs => un_intr!("llvm.fabs", self.f64),
                O::F32Neg | O::F64Neg => {
                    let x = self.pop();
                    self.stack.push(LLVMBuildFNeg(b, x, NO_NAME));
                }
                O::F32Ceil => un_intr!("llvm.ceil", self.f32),
                O::F64Ceil => un_intr!("llvm.ceil", self.f64),
                O::F32Floor => un_intr!("llvm.floor", self.f32),
                O::F64Floor => un_intr!("llvm.floor", self.f64),
                O::F32Trunc => un_intr!("llvm.trunc", self.f32),
                O::F64Trunc => un_intr!("llvm.trunc", self.f64),
                O::F32Nearest => un_intr!("llvm.roundeven", self.f32),
                O::F64Nearest => un_intr!("llvm.roundeven", self.f64),
                O::F32Sqrt => un_intr!("llvm.sqrt", self.f32),
                O::F64Sqrt => un_intr!("llvm.sqrt", self.f64),
                O::F32Add | O::F64Add => bin!(LLVMBuildFAdd),
                O::F32Sub | O::F64Sub => bin!(LLVMBuildFSub),
                O::F32Mul | O::F64Mul => bin!(LLVMBuildFMul),
                O::F32Div | O::F64Div => bin!(LLVMBuildFDiv),
                O::F32Min => self.min_max("llvm.minimum", self.f32),
                O::F64Min => self.min_max("llvm.minimum", self.f64),
                O::F32Max => self.min_max("llvm.maximum", self.f32),
                O::F64Max => self.min_max("llvm.maximum", self.f64),
                O::F32Copysign => bin_intr!("llvm.copysign", self.f32),
                O::F64Copysign => bin_intr!("llvm.copysign", self.f64),

                O::I32WrapI64 => cast!(LLVMBuildTrunc, self.i32),
                O::I64ExtendI32S => cast!(LLVMBuildSExt, self.i64),
                O::I64ExtendI32U => cast!(LLVMBuildZExt, self.i64),
                O::I32Extend8S => self.sext_in(self.i32, self.i8),
                O::I32Extend16S => self.sext_in(self.i32, self.i16),
                O::I64Extend8S => self.sext_in(self.i64, self.i8),
                O::I64Extend16S => self.sext_in(self.i64, self.i16),
                O::I64Extend32S => self.sext_in(self.i64, self.i32),
                O::I32TruncF32S | O::I32TruncF64S => self.trunc(self.i32, true)?,
                O::I32TruncF32U | O::I32TruncF64U => self.trunc(self.i32, false)?,
                O::I64TruncF32S | O::I64TruncF64S => self.trunc(self.i64, true)?,
                O::I64TruncF32U | O::I64TruncF64U => self.trunc(self.i64, false)?,
                O::I32TruncSatF32S | O::I32TruncSatF64S => self.trunc_sat(self.i32, true),
                O::I32TruncSatF32U | O::I32TruncSatF64U => self.trunc_sat(self.i32, false),
                O::I64TruncSatF32S | O::I64TruncSatF64S => self.trunc_sat(self.i64, true),
                O::I64TruncSatF32U | O::I64TruncSatF64U => self.trunc_sat(self.i64, false),
                O::F32ConvertI32S | O::F32ConvertI64S => cast!(LLVMBuildSIToFP, self.f32),
                O::F32ConvertI32U | O::F32ConvertI64U => cast!(LLVMBuildUIToFP, self.f32),
                O::F64ConvertI32S | O::F64ConvertI64S => cast!(LLVMBuildSIToFP, self.f64),
                O::F64ConvertI32U | O::F64ConvertI64U => cast!(LLVMBuildUIToFP, self.f64),
                O::F32DemoteF64 => cast!(LLVMBuildFPTrunc, self.f32),
                O::F64PromoteF32 => cast!(LLVMBuildFPExt, self.f64),
                O::I32ReinterpretF32 => cast!(LLVMBuildBitCast, self.i32),
                O::I64ReinterpretF64 => cast!(LLVMBuildBitCast, self.i64),
                O::F32ReinterpretI32 => cast!(LLVMBuildBitCast, self.f32),
                O::F64ReinterpretI64 => cast!(LLVMBuildBitCast, self.f64),

                // Threads.
                O::AtomicFence { .. } => {
                    LLVMBuildFence(
                        b,
                        LLVMAtomicOrdering::LLVMAtomicOrderingSequentiallyConsistent,
                        0,
                        NO_NAME,
                    );
                }
                O::MemoryAtomicNotify { memarg } => {
                    let count = self.pop();
                    let addr = self.atomic_wasm_addr(memarg, 4)?;
                    let (owner, index) = self.memory_owner(mem_of(&memarg)?);
                    let r = self.call_builtin(
                        owner,
                        BuiltinFunctionIndex::memory_atomic_notify(),
                        &[self.i32, self.i64, self.i32],
                        Some(self.i64),
                        &[index, addr, count],
                    );
                    self.stack.push(LLVMBuildTrunc(b, r, self.i32, NO_NAME));
                }
                O::MemoryAtomicWait32 { memarg } | O::MemoryAtomicWait64 { memarg } => {
                    let is64 = matches!(op, O::MemoryAtomicWait64 { .. });
                    let timeout = self.pop();
                    let expected = self.pop();
                    let addr = self.atomic_wasm_addr(memarg, if is64 { 8 } else { 4 })?;
                    let (bi, et) = if is64 {
                        (BuiltinFunctionIndex::memory_atomic_wait64(), self.i64)
                    } else {
                        (BuiltinFunctionIndex::memory_atomic_wait32(), self.i32)
                    };
                    let (owner, index) = self.memory_owner(mem_of(&memarg)?);
                    let r = self.call_builtin(
                        owner,
                        bi,
                        &[self.i32, self.i64, et, self.i64],
                        Some(self.i64),
                        &[index, addr, expected, timeout],
                    );
                    self.stack.push(LLVMBuildTrunc(b, r, self.i32, NO_NAME));
                }
                O::I32AtomicLoad { memarg } => self.atomic_load(memarg, self.i32, self.i32)?,
                O::I64AtomicLoad { memarg } => self.atomic_load(memarg, self.i64, self.i64)?,
                O::I32AtomicLoad8U { memarg } => self.atomic_load(memarg, self.i8, self.i32)?,
                O::I32AtomicLoad16U { memarg } => self.atomic_load(memarg, self.i16, self.i32)?,
                O::I64AtomicLoad8U { memarg } => self.atomic_load(memarg, self.i8, self.i64)?,
                O::I64AtomicLoad16U { memarg } => self.atomic_load(memarg, self.i16, self.i64)?,
                O::I64AtomicLoad32U { memarg } => self.atomic_load(memarg, self.i32, self.i64)?,
                O::I32AtomicStore { memarg } => self.atomic_store(memarg, self.i32)?,
                O::I64AtomicStore { memarg } => self.atomic_store(memarg, self.i64)?,
                O::I32AtomicStore8 { memarg } | O::I64AtomicStore8 { memarg } => {
                    self.atomic_store(memarg, self.i8)?
                }
                O::I32AtomicStore16 { memarg } | O::I64AtomicStore16 { memarg } => {
                    self.atomic_store(memarg, self.i16)?
                }
                O::I64AtomicStore32 { memarg } => self.atomic_store(memarg, self.i32)?,
                other => {
                    if let Some((rmw, narrow, wide)) = self.rmw_kind(&other) {
                        let memarg = memarg_of(&other).unwrap();
                        self.atomic_rmw(memarg, rmw, narrow, wide)?;
                    } else if let Some((narrow, wide)) = self.cmpxchg_kind(&other) {
                        let memarg = memarg_of(&other).unwrap();
                        self.atomic_cmpxchg(memarg, narrow, wide)?;
                    } else {
                        bail!("operator {other:?}");
                    }
                }
            }
            Ok(())
        }
    }

    unsafe fn bit_count(&mut self, name: &str, t: LLVMTypeRef) {
        unsafe {
            let x = self.pop();
            let poison = LLVMConstInt(self.i1, 0, 0);
            let r = self.call_intrinsic(name, &[t], &[x, poison]);
            self.stack.push(r);
        }
    }

    unsafe fn rotate(&mut self, name: &str, t: LLVMTypeRef) {
        unsafe {
            let y = self.pop();
            let x = self.pop();
            let r = self.call_intrinsic(name, &[t], &[x, x, y]);
            self.stack.push(r);
        }
    }

    unsafe fn shift(
        &mut self,
        f: unsafe extern "C" fn(
            LLVMBuilderRef,
            LLVMValueRef,
            LLVMValueRef,
            *const c_char,
        ) -> LLVMValueRef,
    ) {
        unsafe {
            let y = self.pop();
            let x = self.pop();
            let t = LLVMTypeOf(x);
            let bits = LLVMGetIntTypeWidth(t);
            let mask = LLVMConstInt(t, u64::from(bits - 1), 0);
            let y = LLVMBuildAnd(self.b, y, mask, NO_NAME);
            self.stack.push(f(self.b, x, y, NO_NAME));
        }
    }

    unsafe fn sext_in(&mut self, wide: LLVMTypeRef, narrow: LLVMTypeRef) {
        unsafe {
            let x = self.pop();
            let n = LLVMBuildTrunc(self.b, x, narrow, NO_NAME);
            self.stack.push(LLVMBuildSExt(self.b, n, wide, NO_NAME));
        }
    }

    /// `min` / `max`: a NaN result must be quiet, which x86_64's lowering
    /// (compare and select) does not ensure for a signaling NaN operand.
    unsafe fn min_max(&mut self, name: &str, t: LLVMTypeRef) {
        unsafe {
            let y = self.pop();
            let x = self.pop();
            let mut r = self.call_intrinsic(name, &[t], &[x, y]);
            if arch::QUIET_MIN_MAX {
                r = self.call_intrinsic("llvm.canonicalize", &[t], &[r]);
            }
            self.stack.push(r);
        }
    }

    unsafe fn div(&mut self, signed: bool, rem: bool) -> R<()> {
        use LLVMIntPredicate::*;
        unsafe {
            let y = self.pop();
            let x = self.pop();
            let t = LLVMTypeOf(x);
            let zero = LLVMConstNull(t);
            let is_zero = self.icmp(LLVMIntEQ, y, zero);
            self.trap_if(is_zero, Trap::IntegerDivisionByZero);
            let r = if signed {
                let bits = LLVMGetIntTypeWidth(t);
                let min = LLVMConstInt(t, 1u64 << (bits - 1), 0);
                let neg1 = LLVMConstAllOnes(t);
                let x_min = self.icmp(LLVMIntEQ, x, min);
                let y_neg1 = self.icmp(LLVMIntEQ, y, neg1);
                let overflow = LLVMBuildAnd(self.b, x_min, y_neg1, NO_NAME);
                if rem {
                    // INT_MIN % -1 is 0 in wasm; divide by 1 instead.
                    let one = LLVMConstInt(t, 1, 0);
                    let y2 = LLVMBuildSelect(self.b, y_neg1, one, y, NO_NAME);
                    let r = LLVMBuildSRem(self.b, x, y2, NO_NAME);
                    LLVMBuildSelect(self.b, y_neg1, zero, r, NO_NAME)
                } else {
                    self.trap_if(overflow, Trap::IntegerOverflow);
                    LLVMBuildSDiv(self.b, x, y, NO_NAME)
                }
            } else if rem {
                LLVMBuildURem(self.b, x, y, NO_NAME)
            } else {
                LLVMBuildUDiv(self.b, x, y, NO_NAME)
            };
            self.stack.push(r);
            Ok(())
        }
    }

    unsafe fn trunc(&mut self, to: LLVMTypeRef, signed: bool) -> R<()> {
        use LLVMRealPredicate::*;
        unsafe {
            let x = self.pop();
            let xd = if LLVMTypeOf(x) == self.f32 {
                LLVMBuildFPExt(self.b, x, self.f64, NO_NAME)
            } else {
                x
            };
            let nan = self.fcmp(LLVMRealUNO, xd, xd);
            self.trap_if(nan, Trap::BadConversionToInteger);
            let is64 = to == self.i64;
            // Exclusive bounds of the representable range, exact in f64.
            let (lo, hi) = match (is64, signed) {
                (false, true) => (-2147483649.0, 2147483648.0),
                (false, false) => (-1.0, 4294967296.0),
                (true, true) => (-9223372036854777856.0, 9223372036854775808.0),
                (true, false) => (-1.0, 18446744073709551616.0),
            };
            let too_low = if is64 && signed {
                // -2^63 itself is representable; the next f64 below it is not.
                self.fcmp(LLVMRealOLT, xd, self.f64c(-9223372036854775808.0))
            } else {
                self.fcmp(LLVMRealOLE, xd, self.f64c(lo))
            };
            let too_high = self.fcmp(LLVMRealOGE, xd, self.f64c(hi));
            let out = LLVMBuildOr(self.b, too_low, too_high, NO_NAME);
            self.trap_if(out, Trap::IntegerOverflow);
            let r = if signed {
                LLVMBuildFPToSI(self.b, x, to, NO_NAME)
            } else {
                LLVMBuildFPToUI(self.b, x, to, NO_NAME)
            };
            self.stack.push(r);
            Ok(())
        }
    }

    unsafe fn trunc_sat(&mut self, to: LLVMTypeRef, signed: bool) {
        unsafe {
            let x = self.pop();
            let name = if signed {
                "llvm.fptosi.sat"
            } else {
                "llvm.fptoui.sat"
            };
            let r = self.call_intrinsic(name, &[to, LLVMTypeOf(x)], &[x]);
            self.stack.push(r);
        }
    }

    // ---- globals ----------------------------------------------------------

    unsafe fn global_addr(&mut self, g: GlobalIndex) -> R<(LLVMValueRef, Ty)> {
        unsafe {
            let module = &self.translation.module;
            let t = ty_of_wasm(&module.globals[g].wasm_ty)?;
            if let Some(def) = module.defined_global_index(g) {
                if self.tunables.pinned_store_context
                    && let Some(slot) = module.thread_global_slot(def)
                {
                    let sc = self.store_context();
                    let inline = wasmtime_environ::NUM_THREAD_GLOBALS as u32;
                    if slot < inline {
                        let off = u32::from(PtrSize::vm_store_context(&8u8).thread_globals())
                            + slot * wasmtime_environ::THREAD_GLOBAL_BYTES;
                        return Ok((self.gep_c(sc, off), t));
                    }
                    let off = u32::from(PtrSize::vm_store_context(&8u8).thread_globals_overflow());
                    let overflow = self.load_vm(self.ptr, sc, off);
                    let p = self.gep_c(
                        overflow,
                        (slot - inline) * wasmtime_environ::THREAD_GLOBAL_BYTES,
                    );
                    return Ok((p, t));
                }
                let off = self.offsets.globals().at(def);
                Ok((self.gep_c(self.vmctx, off), t))
            } else {
                let off = self.offsets.imported_globals().at(g)
                    + u32::from(PtrSize::vm_global_import(&8u8).from());
                Ok((self.load_vm(self.ptr, self.vmctx, off), t))
            }
        }
    }

    // ---- memory -----------------------------------------------------------

    /// The vmctx owning memory `mi` and its defined index there, for builtins.
    unsafe fn memory_owner(&self, mi: MemoryIndex) -> (LLVMValueRef, LLVMValueRef) {
        unsafe {
            match self.translation.module.defined_memory_index(mi) {
                Some(d) => (self.vmctx, self.i32c(i64::from(d.as_u32()))),
                None => {
                    let base = self.offsets.imported_memories().at(mi);
                    let mi_off = PtrSize::vm_memory_import(&8u8);
                    let vmctx =
                        self.load_vm(self.ptr, self.vmctx, base + u32::from(mi_off.vmctx()));
                    let index =
                        self.load_vm(self.i32, self.vmctx, base + u32::from(mi_off.index()));
                    (vmctx, index)
                }
            }
        }
    }

    /// The `VMMemoryDefinition` of memory `mi`.
    unsafe fn memory_definition(&self, mi: MemoryIndex) -> LLVMValueRef {
        unsafe {
            let module = &self.translation.module;
            if let Some(def) = module.defined_memory_index(mi) {
                if module.memories[mi].shared {
                    let off = self.offsets.memories().at(def);
                    self.load_vm(self.ptr, self.vmctx, off)
                } else {
                    let owned = module.owned_memory_index(def);
                    self.gep_c(self.vmctx, self.offsets.owned_memories().at(owned))
                }
            } else {
                let off = self.offsets.imported_memories().at(mi)
                    + u32::from(PtrSize::vm_memory_import(&8u8).from());
                self.load_vm(self.ptr, self.vmctx, off)
            }
        }
    }

    /// The base of memory `mi` if it can never move (loaded at the builder's
    /// position), or an error if it might.
    unsafe fn memory_base_if_fixed(&self, mi: MemoryIndex) -> R<Option<LLVMValueRef>> {
        let memory = &self.translation.module.memories[mi];
        if memory.idx_type != wasmtime_environ::IndexType::I32 {
            bail!("memory64");
        }
        let mt = wasmtime_environ::MemoryTunables::new(
            self.tunables,
            wasmtime_environ::MemoryKind::LinearMemory,
        );
        if memory.memory_may_move(&mt) {
            bail!("memory may move");
        }
        // The imported shared memory placed at a fixed address (greent's
        // GREENT_FIXED_MEMORY): its base is a constant, so it takes no
        // register that must live across calls.
        let fixed = crate::FIXED_MEMORY_BASE.load(std::sync::atomic::Ordering::Relaxed);
        if fixed != 0
            && memory.shared
            && (mi.as_u32() as usize) < self.translation.module.num_imported_memories
        {
            return Ok(Some(unsafe { LLVMConstIntToPtr(self.i64c(fixed as i64), self.ptr) }));
        }
        unsafe {
            let def = self.memory_definition(mi);
            let off = u32::from(PtrSize::vm_memory_definition(&8u8).base());
            Ok(Some(self.load_vm(self.ptr, def, off)))
        }
    }

    unsafe fn memory_length(&self, mi: MemoryIndex) -> R<LLVMValueRef> {
        unsafe {
            let def = self.memory_definition(mi);
            let off = u32::from(PtrSize::vm_memory_definition(&8u8).current_length());
            let v = self.load_vm(self.i64, def, off);
            if self.translation.module.memories[mi].shared {
                LLVMSetOrdering(v, LLVMAtomicOrdering::LLVMAtomicOrderingMonotonic);
                LLVMSetAlignment(v, 8);
            }
            Ok(v)
        }
    }

    /// The host address of `addr + offset` (`addr` an i32) for an access of
    /// `size` bytes, with a bounds check unless guard pages cover it.
    unsafe fn heap_addr(
        &mut self,
        mi: MemoryIndex,
        addr: LLVMValueRef,
        offset: u64,
        size: u64,
    ) -> R<LLVMValueRef> {
        unsafe {
            let base = self.mem_bases[mi.as_u32() as usize].ok_or("memory base")?;
            let a = LLVMBuildZExt(self.b, addr, self.i64, NO_NAME);
            // As Cranelift decides (`bounds_checks.rs`): guard pages cover the
            // access only for memories whose pages are at least the host's.
            let mt = wasmtime_environ::MemoryTunables::new(
                self.tunables,
                wasmtime_environ::MemoryKind::LinearMemory,
            );
            let covered = self.translation.module.memories[mi]
                .can_elide_bounds_check(&mt, arch::HOST_PAGE_SIZE_LOG2)
                && (mt.reservation() + mt.guard_size())
                    .checked_sub(offset + size)
                    .is_some_and(|room| u64::from(u32::MAX) <= room);
            if !covered {
                let end = LLVMBuildAdd(self.b, a, self.i64c((offset + size) as i64), NO_NAME);
                let len = self.memory_length(mi)?;
                let out = self.icmp(LLVMIntPredicate::LLVMIntUGT, end, len);
                self.trap_if(out, Trap::MemoryOutOfBounds);
            }
            let a = if offset != 0 {
                LLVMBuildAdd(self.b, a, self.i64c(offset as i64), NO_NAME)
            } else {
                a
            };
            Ok(self.gep(base, a))
        }
    }

    /// Bounds-checked host address of `[addr, addr + len)` for bulk ops.
    unsafe fn bulk_addr(
        &mut self,
        mi: MemoryIndex,
        addr: LLVMValueRef,
        len: LLVMValueRef,
    ) -> R<LLVMValueRef> {
        unsafe {
            let base = self.mem_bases[mi.as_u32() as usize].ok_or("memory base")?;
            let a = LLVMBuildZExt(self.b, addr, self.i64, NO_NAME);
            let l = LLVMBuildZExt(self.b, len, self.i64, NO_NAME);
            let end = LLVMBuildAdd(self.b, a, l, NO_NAME);
            let mlen = self.memory_length(mi)?;
            let out = self.icmp(LLVMIntPredicate::LLVMIntUGT, end, mlen);
            self.trap_if(out, Trap::MemoryOutOfBounds);
            Ok(self.gep(base, a))
        }
    }

    unsafe fn load_op(
        &mut self,
        memarg: MemArg,
        ty: LLVMTypeRef,
        ext: Option<(LLVMTypeRef, bool)>,
    ) -> R<()> {
        unsafe {
            let size = self.byte_size(ty);
            let addr = self.pop();
            let p = self.heap_addr(mem_of(&memarg)?, addr, memarg.offset, size)?;
            let v = self.load(ty, p);
            LLVMSetAlignment(v, 1);
            self.keep_load(v);
            let v = match ext {
                None => v,
                Some((wide, true)) => LLVMBuildSExt(self.b, v, wide, NO_NAME),
                Some((wide, false)) => LLVMBuildZExt(self.b, v, wide, NO_NAME),
            };
            self.stack.push(v);
            Ok(())
        }
    }

    /// Keeps a load whose result wasm drops: it still traps when out of
    /// bounds. Unlike an inline asm use, this lets LLVM hoist the load.
    unsafe fn keep_load(&self, v: LLVMValueRef) {
        unsafe {
            let (f, fty) = self.intrinsic("llvm.fake.use", &[]);
            let mut args = [v];
            LLVMBuildCall2(self.b, fty, f, args.as_mut_ptr(), 1, NO_NAME);
        }
    }

    unsafe fn store_op(&mut self, memarg: MemArg, narrow: Option<LLVMTypeRef>) -> R<()> {
        unsafe {
            let v = self.pop();
            let v = match narrow {
                Some(t) => LLVMBuildTrunc(self.b, v, t, NO_NAME),
                None => v,
            };
            let size = self.byte_size(LLVMTypeOf(v));
            let addr = self.pop();
            let p = self.heap_addr(mem_of(&memarg)?, addr, memarg.offset, size)?;
            let s = LLVMBuildStore(self.b, v, p);
            LLVMSetAlignment(s, 1);
            Ok(())
        }
    }

    fn byte_size(&self, t: LLVMTypeRef) -> u64 {
        if t == self.i8 {
            1
        } else if t == self.i16 {
            2
        } else if t == self.i32 || t == self.f32 {
            4
        } else {
            8
        }
    }

    /// Pops the address of an atomic access and checks its alignment; returns
    /// the effective wasm address as an i64 (for the wait / notify builtins).
    unsafe fn atomic_wasm_addr(&mut self, memarg: MemArg, size: u64) -> R<LLVMValueRef> {
        unsafe {
            let addr = self.pop();
            let a = LLVMBuildZExt(self.b, addr, self.i64, NO_NAME);
            let a = LLVMBuildAdd(self.b, a, self.i64c(memarg.offset as i64), NO_NAME);
            if size > 1 {
                let low = LLVMBuildAnd(self.b, a, self.i64c(size as i64 - 1), NO_NAME);
                let mis = self.icmp(LLVMIntPredicate::LLVMIntNE, low, self.i64c(0));
                self.trap_if(mis, Trap::HeapMisaligned);
            }
            Ok(a)
        }
    }

    /// Pops the address of an atomic access of `size` bytes: checks alignment
    /// and returns the host pointer.
    unsafe fn atomic_ptr(&mut self, memarg: MemArg, size: u64) -> R<LLVMValueRef> {
        unsafe {
            let addr = self.pop();
            let a = LLVMBuildZExt(self.b, addr, self.i64, NO_NAME);
            let ea = LLVMBuildAdd(self.b, a, self.i64c(memarg.offset as i64), NO_NAME);
            if size > 1 {
                let low = LLVMBuildAnd(self.b, ea, self.i64c(size as i64 - 1), NO_NAME);
                let mis = self.icmp(LLVMIntPredicate::LLVMIntNE, low, self.i64c(0));
                self.trap_if(mis, Trap::HeapMisaligned);
            }
            self.heap_addr(mem_of(&memarg)?, addr, memarg.offset, size)
        }
    }

    unsafe fn atomic_load(
        &mut self,
        memarg: MemArg,
        narrow: LLVMTypeRef,
        wide: LLVMTypeRef,
    ) -> R<()> {
        unsafe {
            let size = u64::from(LLVMGetIntTypeWidth(narrow) / 8);
            let p = self.atomic_ptr(memarg, size)?;
            let v = self.load(narrow, p);
            LLVMSetOrdering(
                v,
                LLVMAtomicOrdering::LLVMAtomicOrderingSequentiallyConsistent,
            );
            LLVMSetAlignment(v, size as u32);
            let v = if narrow != wide {
                LLVMBuildZExt(self.b, v, wide, NO_NAME)
            } else {
                v
            };
            self.stack.push(v);
            Ok(())
        }
    }

    unsafe fn atomic_store(&mut self, memarg: MemArg, narrow: LLVMTypeRef) -> R<()> {
        unsafe {
            let v = self.pop();
            let v = if LLVMTypeOf(v) != narrow {
                LLVMBuildTrunc(self.b, v, narrow, NO_NAME)
            } else {
                v
            };
            let size = u64::from(LLVMGetIntTypeWidth(narrow) / 8);
            let p = self.atomic_ptr(memarg, size)?;
            let s = LLVMBuildStore(self.b, v, p);
            LLVMSetOrdering(
                s,
                LLVMAtomicOrdering::LLVMAtomicOrderingSequentiallyConsistent,
            );
            LLVMSetAlignment(s, size as u32);
            Ok(())
        }
    }

    unsafe fn atomic_rmw(
        &mut self,
        memarg: MemArg,
        op: LLVMAtomicRMWBinOp,
        narrow: LLVMTypeRef,
        wide: LLVMTypeRef,
    ) -> R<()> {
        unsafe {
            let v = self.pop();
            let v = if narrow != wide {
                LLVMBuildTrunc(self.b, v, narrow, NO_NAME)
            } else {
                v
            };
            let size = u64::from(LLVMGetIntTypeWidth(narrow) / 8);
            let p = self.atomic_ptr(memarg, size)?;
            let r = LLVMBuildAtomicRMW(
                self.b,
                op,
                p,
                v,
                LLVMAtomicOrdering::LLVMAtomicOrderingSequentiallyConsistent,
                0,
            );
            LLVMSetAlignment(r, size as u32);
            let r = if narrow != wide {
                LLVMBuildZExt(self.b, r, wide, NO_NAME)
            } else {
                r
            };
            self.stack.push(r);
            Ok(())
        }
    }

    unsafe fn atomic_cmpxchg(
        &mut self,
        memarg: MemArg,
        narrow: LLVMTypeRef,
        wide: LLVMTypeRef,
    ) -> R<()> {
        unsafe {
            let new = self.pop();
            let exp = self.pop();
            let (new, exp) = if narrow != wide {
                (
                    LLVMBuildTrunc(self.b, new, narrow, NO_NAME),
                    LLVMBuildTrunc(self.b, exp, narrow, NO_NAME),
                )
            } else {
                (new, exp)
            };
            let size = u64::from(LLVMGetIntTypeWidth(narrow) / 8);
            let p = self.atomic_ptr(memarg, size)?;
            let sc = LLVMAtomicOrdering::LLVMAtomicOrderingSequentiallyConsistent;
            let r = LLVMBuildAtomicCmpXchg(self.b, p, exp, new, sc, sc, 0);
            LLVMSetAlignment(r, size as u32);
            let old = LLVMBuildExtractValue(self.b, r, 0, NO_NAME);
            let old = if narrow != wide {
                LLVMBuildZExt(self.b, old, wide, NO_NAME)
            } else {
                old
            };
            self.stack.push(old);
            Ok(())
        }
    }

    fn rmw_kind(
        &self,
        op: &Operator<'_>,
    ) -> Option<(LLVMAtomicRMWBinOp, LLVMTypeRef, LLVMTypeRef)> {
        use LLVMAtomicRMWBinOp::*;
        use Operator as O;
        let (i8, i16, i32, i64) = (self.i8, self.i16, self.i32, self.i64);
        Some(match op {
            O::I32AtomicRmwAdd { .. } => (LLVMAtomicRMWBinOpAdd, i32, i32),
            O::I64AtomicRmwAdd { .. } => (LLVMAtomicRMWBinOpAdd, i64, i64),
            O::I32AtomicRmw8AddU { .. } => (LLVMAtomicRMWBinOpAdd, i8, i32),
            O::I32AtomicRmw16AddU { .. } => (LLVMAtomicRMWBinOpAdd, i16, i32),
            O::I64AtomicRmw8AddU { .. } => (LLVMAtomicRMWBinOpAdd, i8, i64),
            O::I64AtomicRmw16AddU { .. } => (LLVMAtomicRMWBinOpAdd, i16, i64),
            O::I64AtomicRmw32AddU { .. } => (LLVMAtomicRMWBinOpAdd, i32, i64),
            O::I32AtomicRmwSub { .. } => (LLVMAtomicRMWBinOpSub, i32, i32),
            O::I64AtomicRmwSub { .. } => (LLVMAtomicRMWBinOpSub, i64, i64),
            O::I32AtomicRmw8SubU { .. } => (LLVMAtomicRMWBinOpSub, i8, i32),
            O::I32AtomicRmw16SubU { .. } => (LLVMAtomicRMWBinOpSub, i16, i32),
            O::I64AtomicRmw8SubU { .. } => (LLVMAtomicRMWBinOpSub, i8, i64),
            O::I64AtomicRmw16SubU { .. } => (LLVMAtomicRMWBinOpSub, i16, i64),
            O::I64AtomicRmw32SubU { .. } => (LLVMAtomicRMWBinOpSub, i32, i64),
            O::I32AtomicRmwAnd { .. } => (LLVMAtomicRMWBinOpAnd, i32, i32),
            O::I64AtomicRmwAnd { .. } => (LLVMAtomicRMWBinOpAnd, i64, i64),
            O::I32AtomicRmw8AndU { .. } => (LLVMAtomicRMWBinOpAnd, i8, i32),
            O::I32AtomicRmw16AndU { .. } => (LLVMAtomicRMWBinOpAnd, i16, i32),
            O::I64AtomicRmw8AndU { .. } => (LLVMAtomicRMWBinOpAnd, i8, i64),
            O::I64AtomicRmw16AndU { .. } => (LLVMAtomicRMWBinOpAnd, i16, i64),
            O::I64AtomicRmw32AndU { .. } => (LLVMAtomicRMWBinOpAnd, i32, i64),
            O::I32AtomicRmwOr { .. } => (LLVMAtomicRMWBinOpOr, i32, i32),
            O::I64AtomicRmwOr { .. } => (LLVMAtomicRMWBinOpOr, i64, i64),
            O::I32AtomicRmw8OrU { .. } => (LLVMAtomicRMWBinOpOr, i8, i32),
            O::I32AtomicRmw16OrU { .. } => (LLVMAtomicRMWBinOpOr, i16, i32),
            O::I64AtomicRmw8OrU { .. } => (LLVMAtomicRMWBinOpOr, i8, i64),
            O::I64AtomicRmw16OrU { .. } => (LLVMAtomicRMWBinOpOr, i16, i64),
            O::I64AtomicRmw32OrU { .. } => (LLVMAtomicRMWBinOpOr, i32, i64),
            O::I32AtomicRmwXor { .. } => (LLVMAtomicRMWBinOpXor, i32, i32),
            O::I64AtomicRmwXor { .. } => (LLVMAtomicRMWBinOpXor, i64, i64),
            O::I32AtomicRmw8XorU { .. } => (LLVMAtomicRMWBinOpXor, i8, i32),
            O::I32AtomicRmw16XorU { .. } => (LLVMAtomicRMWBinOpXor, i16, i32),
            O::I64AtomicRmw8XorU { .. } => (LLVMAtomicRMWBinOpXor, i8, i64),
            O::I64AtomicRmw16XorU { .. } => (LLVMAtomicRMWBinOpXor, i16, i64),
            O::I64AtomicRmw32XorU { .. } => (LLVMAtomicRMWBinOpXor, i32, i64),
            O::I32AtomicRmwXchg { .. } => (LLVMAtomicRMWBinOpXchg, i32, i32),
            O::I64AtomicRmwXchg { .. } => (LLVMAtomicRMWBinOpXchg, i64, i64),
            O::I32AtomicRmw8XchgU { .. } => (LLVMAtomicRMWBinOpXchg, i8, i32),
            O::I32AtomicRmw16XchgU { .. } => (LLVMAtomicRMWBinOpXchg, i16, i32),
            O::I64AtomicRmw8XchgU { .. } => (LLVMAtomicRMWBinOpXchg, i8, i64),
            O::I64AtomicRmw16XchgU { .. } => (LLVMAtomicRMWBinOpXchg, i16, i64),
            O::I64AtomicRmw32XchgU { .. } => (LLVMAtomicRMWBinOpXchg, i32, i64),
            _ => return None,
        })
    }

    fn cmpxchg_kind(&self, op: &Operator<'_>) -> Option<(LLVMTypeRef, LLVMTypeRef)> {
        use Operator as O;
        Some(match op {
            O::I32AtomicRmwCmpxchg { .. } => (self.i32, self.i32),
            O::I64AtomicRmwCmpxchg { .. } => (self.i64, self.i64),
            O::I32AtomicRmw8CmpxchgU { .. } => (self.i8, self.i32),
            O::I32AtomicRmw16CmpxchgU { .. } => (self.i16, self.i32),
            O::I64AtomicRmw8CmpxchgU { .. } => (self.i8, self.i64),
            O::I64AtomicRmw16CmpxchgU { .. } => (self.i16, self.i64),
            O::I64AtomicRmw32CmpxchgU { .. } => (self.i32, self.i64),
            _ => return None,
        })
    }

    // ---- calls --------------------------------------------------------------

    unsafe fn call_args(&mut self, sig: &Sig, callee_vmctx: LLVMValueRef) -> Vec<LLVMValueRef> {
        unsafe {
            let mut args = vec![callee_vmctx, self.vmctx];
            args.extend(self.popn(sig.params.len()));
            args
        }
    }

    unsafe fn finish_call(
        &mut self,
        sig: &Sig,
        fty: LLVMTypeRef,
        f: LLVMValueRef,
        mut args: Vec<LLVMValueRef>,
    ) {
        unsafe {
            let r = LLVMBuildCall2(
                self.b,
                fty,
                f,
                args.as_mut_ptr(),
                args.len() as u32,
                NO_NAME,
            );
            if !sig.results.is_empty() {
                self.stack.push(r);
            }
        }
    }

    unsafe fn call(&mut self, f: FuncIndex) -> R<()> {
        unsafe {
            let sig = func_sig(self.translation, self.types, f)?;
            if !sig_supported(&sig) {
                bail!("calls a function returning several values");
            }
            let module = &self.translation.module;
            // A prefetch hint (`Module::is_greent_prefetch`). A prefetch never
            // faults, whatever the address, so the address is not checked.
            if module.is_greent_prefetch(f)
                && sig.params == [Ty::I32]
                && sig.results.is_empty()
                && let Some(Some(base)) = self.mem_bases.first().copied()
            {
                let a = LLVMBuildZExt(self.b, self.pop(), self.i64, NO_NAME);
                let p = self.gep(base, a);
                let i32c = |v| LLVMConstInt(self.i32, v, 0);
                // read, highest locality (keep in all levels), data cache
                self.call_intrinsic("llvm.prefetch", &[self.ptr], &[p, i32c(0), i32c(3), i32c(1)]);
                return Ok(());
            }
            let fty = self.fn_type(&sig);
            if let Some(def) = module.defined_func_index(f) {
                let name = c(&format!("{FUNC_PREFIX}{}", def.as_u32()));
                let callee = match LLVMGetNamedFunction(self.m, name.as_ptr()) {
                    p if !p.is_null() => p,
                    _ => LLVMAddFunction(self.m, name.as_ptr(), fty),
                };
                let args = self.call_args(&sig, self.vmctx);
                self.finish_call(&sig, fty, callee, args);
            } else {
                let base = self.offsets.imported_functions().at(f);
                let fi = PtrSize::vm_function_import(&8u8);
                let code = self.load_vm(self.ptr, self.vmctx, base + u32::from(fi.wasm_call()));
                let vmctx = self.load_vm(self.ptr, self.vmctx, base + u32::from(fi.vmctx()));
                let args = self.call_args(&sig, vmctx);
                self.finish_call(&sig, fty, code, args);
            }
            Ok(())
        }
    }

    /// A table that never changes (`FixedTable`): compares the index
    /// with the few entries of this type and calls the function directly. Any
    /// other index takes the checked path, which traps.
    unsafe fn call_indirect(&mut self, ty: TypeIndex, table: TableIndex) -> R<()> {
        unsafe {
            let sig = type_sig(self.translation, self.types, ty)?;
            if !sig_supported(&sig) {
                bail!("indirect call returning several values");
            }
            let fixed = self.translation.fixed_table_call(table, ty);
            let one_type = fixed.map(|f| f.0);
            let targets = fixed.map_or(&[][..], |f| f.1);
            if targets.is_empty() {
                return self.call_through_table(ty, table, &sig, one_type);
            }
            let idx = self.pop();
            let params = self.popn(sig.params.len());
            let done = self.new_block();
            let other = self.new_block();
            let switch = LLVMBuildSwitch(self.b, idx, other, targets.len() as u32);
            let (mut vals, mut bbs) = (Vec::new(), Vec::new());
            for &(i, f) in targets {
                let bb = self.new_block();
                LLVMAddCase(switch, self.i32c(i64::from(i)), bb);
                LLVMPositionBuilderAtEnd(self.b, bb);
                self.stack.extend_from_slice(&params);
                self.call(f)?;
                vals.extend((!sig.results.is_empty()).then(|| self.pop()));
                bbs.push(LLVMGetInsertBlock(self.b));
                LLVMBuildBr(self.b, done);
            }
            LLVMPositionBuilderAtEnd(self.b, other);
            self.stack.extend_from_slice(&params);
            self.stack.push(idx);
            self.call_through_table(ty, table, &sig, one_type)?;
            vals.extend((!sig.results.is_empty()).then(|| self.pop()));
            bbs.push(LLVMGetInsertBlock(self.b));
            LLVMBuildBr(self.b, done);
            LLVMPositionBuilderAtEnd(self.b, done);
            if let Some(&v) = vals.first() {
                let phi = LLVMBuildPhi(self.b, LLVMTypeOf(v), NO_NAME);
                LLVMAddIncoming(phi, vals.as_mut_ptr(), bbs.as_mut_ptr(), vals.len() as u32);
                self.stack.push(phi);
            }
            Ok(())
        }
    }

    /// `fixed`: the table never changes, and whether all its functions have type
    /// `ty`.
    unsafe fn call_through_table(
        &mut self,
        ty: TypeIndex,
        table: TableIndex,
        sig: &Sig,
        fixed: Option<bool>,
    ) -> R<()> {
        use LLVMIntPredicate::*;
        unsafe {
            let module = &self.translation.module;
            let t = &module.tables[table];
            if !matches!(t.ref_type.heap_type, WasmHeapType::Func) {
                bail!("typed function table");
            }
            if t.idx_type != wasmtime_environ::IndexType::I32 {
                bail!("table64");
            }
            if self.tunables.pinned_store_context && module.per_thread_tables {
                bail!("per-thread tables");
            }
            let td = PtrSize::vm_table_definition(&8u8);
            let def = match module.defined_table_index(table) {
                Some(d) => self.gep_c(self.vmctx, self.offsets.tables().at(d)),
                None => {
                    let off = self.offsets.imported_tables().at(table)
                        + u32::from(PtrSize::vm_table_import(&8u8).from());
                    self.load_vm(self.ptr, self.vmctx, off)
                }
            };
            let idx = self.pop();
            let base = self.load_vm(self.ptr, def, u32::from(td.base()));
            let len = self.load_vm(self.i64, def, u32::from(td.current_elements()));
            let idx64 = LLVMBuildZExt(self.b, idx, self.i64, NO_NAME);
            let oob = self.icmp(LLVMIntUGE, idx64, len);
            self.trap_if(oob, Trap::TableOutOfBounds);
            let slot = self.gep(base, LLVMBuildShl(self.b, idx64, self.i64c(3), NO_NAME));
            let raw = self.load(self.i64, slot);
            // Lazily initialized tables hold 0 for an entry not yet made.
            let fref = if self.tunables.table_lazy_init {
                let masked_raw = LLVMBuildAnd(self.b, raw, self.i64c(-2), NO_NAME);
                let here = LLVMGetInsertBlock(self.b);
                let init = self.new_block();
                let done = self.new_block();
                let zero = self.icmp(LLVMIntEQ, raw, self.i64c(0));
                let br = LLVMBuildCondBr(self.b, zero, init, done);
                set_weights(self.cx, br, 1, 2000);
                LLVMPositionBuilderAtEnd(self.b, init);
                let made = self.call_builtin(
                    self.vmctx,
                    BuiltinFunctionIndex::table_get_lazy_init_func_ref(),
                    &[self.i32, self.i64],
                    Some(self.i64),
                    &[self.i32c(i64::from(table.as_u32())), idx64],
                );
                let init_end = LLVMGetInsertBlock(self.b);
                LLVMBuildBr(self.b, done);
                LLVMPositionBuilderAtEnd(self.b, done);
                let phi = LLVMBuildPhi(self.b, self.i64, NO_NAME);
                let mut vals = [masked_raw, made];
                let mut bbs = [here, init_end];
                LLVMAddIncoming(phi, vals.as_mut_ptr(), bbs.as_mut_ptr(), 2);
                phi
            } else {
                raw
            };
            let null = self.icmp(LLVMIntEQ, fref, self.i64c(0));
            self.trap_if(null, Trap::IndirectCallToNull);
            let fref = LLVMBuildIntToPtr(self.b, fref, self.ptr, NO_NAME);
            let fr = PtrSize::vm_func_ref(&8u8);
            if fixed != Some(true) {
                let callee_ty = self.load_vm(self.i32, fref, u32::from(fr.type_index()));
                let interned = module.types[ty].unwrap_module_type_index();
                let ids = self.load_vm(
                    self.ptr,
                    self.vmctx,
                    u32::from(PtrSize::vmctx(&8u8).type_ids()),
                );
                let want = self.load_vm(self.i32, ids, interned.as_u32() * 4);
                let bad = self.icmp(LLVMIntNE, callee_ty, want);
                self.trap_if(bad, Trap::BadSignature);
            }
            let code = self.load_vm(self.ptr, fref, u32::from(fr.wasm_call()));
            // A function defined here runs with this very vmctx.
            let vmctx = match fixed {
                Some(_) => self.vmctx,
                None => self.load_vm(self.ptr, fref, u32::from(fr.vmctx())),
            };
            let fty = self.fn_type(sig);
            let args = self.call_args(sig, vmctx);
            self.finish_call(sig, fty, code, args);
            Ok(())
        }
    }

    /// Calls builtin `bi` through its trampoline: `(vmctx, args...) -> ret`.
    unsafe fn call_builtin(
        &mut self,
        vmctx: LLVMValueRef,
        bi: BuiltinFunctionIndex,
        params: &[LLVMTypeRef],
        ret: Option<LLVMTypeRef>,
        args: &[LLVMValueRef],
    ) -> LLVMValueRef {
        unsafe {
            let mut ps = vec![self.ptr];
            ps.extend_from_slice(params);
            let fty = LLVMFunctionType(
                ret.unwrap_or(self.void),
                ps.as_mut_ptr(),
                ps.len() as u32,
                0,
            );
            let name = c(&format!("{BUILTIN_PREFIX}{}", bi.index()));
            let f = match LLVMGetNamedFunction(self.m, name.as_ptr()) {
                p if !p.is_null() => p,
                _ => LLVMAddFunction(self.m, name.as_ptr(), fty),
            };
            let mut a = vec![vmctx];
            a.extend_from_slice(args);
            LLVMBuildCall2(self.b, fty, f, a.as_mut_ptr(), a.len() as u32, NO_NAME)
        }
    }

    // ---- code generation ----------------------------------------------------

    unsafe fn emit(&mut self) -> R<ExternalCode> {
        unsafe {
            LLVMDisposeBuilder(self.b);
            let triple = c(arch::TRIPLE);
            let tm = target_machine()?;
            let dl = LLVMCreateTargetDataLayout(tm);
            LLVMSetModuleDataLayout(self.m, dl);
            LLVMSetTarget(self.m, triple.as_ptr());

            let mut msg = ptr::null_mut();
            // Invalid IR would crash code generation: leave it to Cranelift.
            if llvm_sys::analysis::LLVMVerifyModule(
                self.m,
                llvm_sys::analysis::LLVMVerifierFailureAction::LLVMReturnStatusAction,
                &mut msg,
            ) != 0
            {
                let m = take_msg(msg);
                bail!("invalid IR: {m}");
            }
            let opts = LLVMCreatePassBuilderOptions();
            let pipeline =
                c(&std::env::var("GREENT_LLVM_PASSES").unwrap_or_else(|_| "default<O3>".into()));
            let e = LLVMRunPasses(self.m, pipeline.as_ptr(), tm, opts);
            LLVMDisposePassBuilderOptions(opts);
            if !e.is_null() {
                let m = llvm_sys::error::LLVMGetErrorMessage(e);
                let s = take_msg(m);
                bail!("passes: {s}");
            }
            if let Ok(dir) = std::env::var("GREENT_LLVM_DUMP") {
                static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = c(&format!("{dir}/f{n}.ll"));
                LLVMPrintModuleToFile(self.m, path.as_ptr(), ptr::null_mut());
            }
            let mut buf = ptr::null_mut();
            let mut err = ptr::null_mut();
            if LLVMTargetMachineEmitToMemoryBuffer(
                tm,
                self.m,
                LLVMCodeGenFileType::LLVMObjectFile,
                &mut err,
                &mut buf,
            ) != 0
            {
                let m = take_msg(err);
                bail!("codegen: {m}");
            }
            let start = LLVMGetBufferStart(buf) as *const u8;
            let len = LLVMGetBufferSize(buf);
            let obj = std::slice::from_raw_parts(start, len).to_vec();
            LLVMDisposeMemoryBuffer(buf);
            LLVMDisposeModule(self.m);
            link(&obj, self.translation.module_index())
        }
    }
}

thread_local! {
    // One per compiling thread, never freed: creating it (and its subtarget)
    // for every function took 8% of the compile time.
    static TARGET_MACHINE: std::cell::Cell<Option<TargetMachine>> =
        const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy)]
struct TargetMachine(LLVMTargetMachineRef);

/// This thread's target machine. Each function is its own module and context,
/// and the target machine holds no state from one compilation to the next.
unsafe fn target_machine() -> R<LLVMTargetMachineRef> {
    if let Some(tm) = TARGET_MACHINE.get() {
        return Ok(tm.0);
    }
    unsafe {
        let triple = c(arch::TRIPLE);
        let mut target = ptr::null_mut();
        let mut err = ptr::null_mut();
        if LLVMGetTargetFromTriple(triple.as_ptr(), &mut target, &mut err) != 0 {
            bail!("target: {}", take_msg(err));
        }
        let (cpu, features) = target_cpu();
        let (cpu, features) = (c(&cpu), c(&features));
        let tm = LLVMCreateTargetMachine(
            target,
            triple.as_ptr(),
            cpu.as_ptr(),
            features.as_ptr(),
            LLVMCodeGenOptLevel::LLVMCodeGenLevelAggressive,
            LLVMRelocMode::LLVMRelocPIC,
            arch::CODE_MODEL,
        );
        TARGET_MACHINE.set(Some(TargetMachine(tm)));
        Ok(tm)
    }
}

/// The host CPU's name and LLVM's features for it, with ours added.
pub(crate) fn target_cpu() -> (String, String) {
    unsafe {
        let cpu = take_msg(LLVMGetHostCPUName());
        let host = take_msg(LLVMGetHostCPUFeatures());
        // An empty item crashes LLVM.
        let features: Vec<&str> = host
            .split(',')
            .chain(arch::FEATURES.iter().copied())
            .filter(|f| !f.is_empty())
            .collect();
        (cpu, features.join(","))
    }
}

const FUNC_PREFIX: &str = "wasm_defined_";
const BUILTIN_PREFIX: &str = "wasm_builtin_";

unsafe fn take_msg(m: *mut c_char) -> String {
    if m.is_null() {
        return String::new();
    }
    unsafe {
        let s = CStr::from_ptr(m).to_string_lossy().into_owned();
        LLVMDisposeMessage(m);
        s
    }
}

unsafe fn set_weights(cx: LLVMContextRef, br: LLVMValueRef, taken: u32, not_taken: u32) {
    unsafe {
        let i32t = LLVMInt32TypeInContext(cx);
        let name = "branch_weights";
        let mut ops = [
            LLVMMDStringInContext2(cx, name.as_ptr().cast(), name.len()),
            LLVMValueAsMetadata(LLVMConstInt(i32t, u64::from(taken), 0)),
            LLVMValueAsMetadata(LLVMConstInt(i32t, u64::from(not_taken), 0)),
        ];
        let node = LLVMMDNodeInContext2(cx, ops.as_mut_ptr(), 3);
        let kind = LLVMGetMDKindIDInContext(cx, c"prof".as_ptr(), 4);
        LLVMSetMetadata(br, kind, LLVMMetadataAsValue(cx, node));
    }
}

/// The memory a `MemArg` refers to (GC arrays are not supported).
fn mem_of(m: &MemArg) -> R<MemoryIndex> {
    match m.target {
        wasmparser::MemArgTarget::Memory(i) => Ok(MemoryIndex::from_u32(i)),
        _ => bail!("array access"),
    }
}

fn memarg_of(op: &Operator<'_>) -> Option<MemArg> {
    use Operator as O;
    Some(match *op {
        O::I32AtomicRmwAdd { memarg }
        | O::I64AtomicRmwAdd { memarg }
        | O::I32AtomicRmw8AddU { memarg }
        | O::I32AtomicRmw16AddU { memarg }
        | O::I64AtomicRmw8AddU { memarg }
        | O::I64AtomicRmw16AddU { memarg }
        | O::I64AtomicRmw32AddU { memarg }
        | O::I32AtomicRmwSub { memarg }
        | O::I64AtomicRmwSub { memarg }
        | O::I32AtomicRmw8SubU { memarg }
        | O::I32AtomicRmw16SubU { memarg }
        | O::I64AtomicRmw8SubU { memarg }
        | O::I64AtomicRmw16SubU { memarg }
        | O::I64AtomicRmw32SubU { memarg }
        | O::I32AtomicRmwAnd { memarg }
        | O::I64AtomicRmwAnd { memarg }
        | O::I32AtomicRmw8AndU { memarg }
        | O::I32AtomicRmw16AndU { memarg }
        | O::I64AtomicRmw8AndU { memarg }
        | O::I64AtomicRmw16AndU { memarg }
        | O::I64AtomicRmw32AndU { memarg }
        | O::I32AtomicRmwOr { memarg }
        | O::I64AtomicRmwOr { memarg }
        | O::I32AtomicRmw8OrU { memarg }
        | O::I32AtomicRmw16OrU { memarg }
        | O::I64AtomicRmw8OrU { memarg }
        | O::I64AtomicRmw16OrU { memarg }
        | O::I64AtomicRmw32OrU { memarg }
        | O::I32AtomicRmwXor { memarg }
        | O::I64AtomicRmwXor { memarg }
        | O::I32AtomicRmw8XorU { memarg }
        | O::I32AtomicRmw16XorU { memarg }
        | O::I64AtomicRmw8XorU { memarg }
        | O::I64AtomicRmw16XorU { memarg }
        | O::I64AtomicRmw32XorU { memarg }
        | O::I32AtomicRmwXchg { memarg }
        | O::I64AtomicRmwXchg { memarg }
        | O::I32AtomicRmw8XchgU { memarg }
        | O::I32AtomicRmw16XchgU { memarg }
        | O::I64AtomicRmw8XchgU { memarg }
        | O::I64AtomicRmw16XchgU { memarg }
        | O::I64AtomicRmw32XchgU { memarg }
        | O::I32AtomicRmwCmpxchg { memarg }
        | O::I64AtomicRmwCmpxchg { memarg }
        | O::I32AtomicRmw8CmpxchgU { memarg }
        | O::I32AtomicRmw16CmpxchgU { memarg }
        | O::I64AtomicRmw8CmpxchgU { memarg }
        | O::I64AtomicRmw16CmpxchgU { memarg }
        | O::I64AtomicRmw32CmpxchgU { memarg } => memarg,
        _ => return None,
    })
}

/// The object code of one function to an `ExternalCode`: the function's
/// `.text`, then the read-only data it refers to (pc-relative), with calls
/// left as relocations.
fn link(obj: &[u8], module_index: wasmtime_environ::StaticModuleIndex) -> R<ExternalCode> {
    use object::{
        Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget, SectionIndex,
    };
    let file = object::File::parse(obj).map_err(|e| e.to_string())?;
    let text = file.section_by_name(".text").ok_or("no .text")?;
    let mut code = text.data().map_err(|e| e.to_string())?.to_vec();
    let text_len = code.len();
    let func = file
        .symbols()
        .find(|s| s.name() == Ok("wasm_function"))
        .ok_or("no function symbol")?;
    if func.address() != 0 || func.section_index() != Some(text.index()) {
        bail!("function not at the start of .text");
    }

    // Each data section referred to goes after the code; its own relocations
    // (x86_64 jump tables refer back to the code) are applied in turn.
    let mut placed: Vec<(SectionIndex, usize)> = vec![(text.index(), 0)];
    // Data placed after the code keeps its alignment (32 for AVX constants)
    // only if the whole blob is aligned as strictly.
    let mut alignment = text.align().max(16);
    let mut todo = vec![(text.index(), 0)];
    let mut calls = Vec::new();
    while let Some((sec_index, sec_at)) = todo.pop() {
        let sec = file.section_by_index(sec_index).map_err(|e| e.to_string())?;
        for (offset, rel) in sec.relocations() {
            let RelocationFlags::Elf { r_type } = rel.flags() else {
                bail!("not ELF")
            };
            let RelocationTarget::Symbol(si) = rel.target() else {
                bail!("relocation target")
            };
            let sym = file.symbol_by_index(si).map_err(|e| e.to_string())?;
            let at = sec_at + offset as usize;
            let Some(target_sec) = sym.section_index() else {
                // An undefined symbol: a call to another function.
                if sec_index != text.index() || !arch_reloc::is_call(r_type) {
                    bail!("relocation type {r_type:?} to an undefined symbol");
                }
                let name = sym.name().map_err(|e| e.to_string())?;
                let key = if let Some(n) = name.strip_prefix(FUNC_PREFIX) {
                    FuncKey::DefinedWasmFunction(
                        module_index,
                        DefinedFuncIndex::from_u32(n.parse().unwrap()),
                    )
                } else if let Some(n) = name.strip_prefix(BUILTIN_PREFIX) {
                    FuncKey::WasmToBuiltinTrampoline(BuiltinFunctionIndex::from_u32(
                        n.parse().unwrap(),
                    ))
                } else {
                    bail!("call to `{name}`");
                };
                calls.push((arch_reloc::call_site(at) as u32, key));
                continue;
            };
            let target_at = match placed.iter().find(|(i, _)| *i == target_sec) {
                Some(&(_, a)) => a,
                None => {
                    let s = file.section_by_index(target_sec).map_err(|e| e.to_string())?;
                    let align = s.align().max(4) as usize;
                    alignment = alignment.max(s.align());
                    while !code.len().is_multiple_of(align) {
                        code.push(0);
                    }
                    let a = code.len();
                    code.extend_from_slice(s.data().map_err(|e| e.to_string())?);
                    placed.push((target_sec, a));
                    todo.push((target_sec, a));
                    a
                }
            };
            let target = target_at as i64 + sym.address() as i64 + rel.addend();
            arch_reloc::apply(&mut code, r_type, at, target)?;
        }
    }

    // Every instruction may fault on a guard page; trap instructions name
    // their trap.
    let mut traps = Vec::new();
    for (off, code) in arch::trap_sites(&code[..text_len])? {
        let trap = match code {
            Some(c) if c >= arch::TRAP_BASE => {
                Trap::from_u8((c - arch::TRAP_BASE) as u8).ok_or("trap code")?
            }
            _ => Trap::MemoryOutOfBounds,
        };
        traps.push((off, trap));
    }
    let lines = file.section_by_name(".debug_line").ok_or("no line table")?;
    let srclocs = srclocs(lines.data().map_err(|e| e.to_string())?).map_err(|e| format!("line table: {e}"))?;
    Ok(ExternalCode {
        code,
        alignment: alignment.try_into().map_err(|_| "alignment")?,
        calls,
        traps,
        srclocs,
    })
}

/// The line table of one function, whose "lines" are module offsets, as
/// `ExternalCode::srclocs`. Its one relocation (the function's address) need
/// not be applied: the function starts at 0.
fn srclocs(debug_line: &[u8]) -> gimli::Result<Vec<(u32, u32, u32)>> {
    let table = gimli::DebugLine::new(debug_line, gimli::LittleEndian);
    let mut rows = table.program(gimli::DebugLineOffset(0), 8, None, None)?.rows();
    let mut out: Vec<(u32, u32, u32)> = Vec::new();
    let mut open: Option<(u32, u32)> = None;
    while let Some((_, row)) = rows.next_row()? {
        let here = row.address() as u32;
        if let Some((start, at)) = open.take()
            && start < here
        {
            match out.last_mut() {
                Some(last) if last.1 == start && last.2 == at => last.1 = here,
                _ => out.push((start, here, at)),
            }
        }
        // No line: code LLVM made for several operators, or for none.
        if !row.end_sequence()
            && let Some(line) = row.line()
        {
            open = Some((here, line.get() as u32));
        }
    }
    Ok(out)
}

/// Relocations: which are calls, and how pc-relative data references are
/// written.
#[cfg(target_arch = "aarch64")]
mod arch_reloc {
    use super::R;
    use object::elf;

    pub fn is_call(r_type: elf::RelocationType) -> bool {
        matches!(r_type, elf::R_AARCH64_CALL26 | elf::R_AARCH64_JUMP26)
    }

    /// The offset Wasmtime patches: the `bl` itself.
    pub fn call_site(at: usize) -> usize {
        at
    }

    pub fn apply(code: &mut [u8], r_type: elf::RelocationType, at: usize, target: i64) -> R<()> {
        let delta = target - at as i64;
        let mut insn = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
        match r_type {
            elf::R_AARCH64_LD_PREL_LO19 => {
                if delta % 4 != 0 || !(-(1 << 20)..(1 << 20)).contains(&delta) {
                    return Err("literal out of range".into());
                }
                insn = (insn & !(0x7ffff << 5)) | ((((delta >> 2) as u32) & 0x7ffff) << 5);
            }
            elf::R_AARCH64_ADR_PREL_LO21 => {
                if !(-(1 << 20)..(1 << 20)).contains(&delta) {
                    return Err("adr out of range".into());
                }
                let d = delta as u32;
                insn = (insn & !((3 << 29) | (0x7ffff << 5)))
                    | ((d & 3) << 29)
                    | (((d >> 2) & 0x7ffff) << 5);
            }
            other => return Err(format!("relocation type {other:?}")),
        }
        code[at..at + 4].copy_from_slice(&insn.to_le_bytes());
        Ok(())
    }
}

#[cfg(target_arch = "x86_64")]
mod arch_reloc {
    use super::R;
    use object::elf;

    pub fn is_call(r_type: elf::RelocationType) -> bool {
        matches!(r_type, elf::R_X86_64_PLT32 | elf::R_X86_64_PC32)
    }

    /// The offset Wasmtime patches: the `call`'s 32-bit displacement.
    pub fn call_site(at: usize) -> usize {
        at
    }

    pub fn apply(code: &mut [u8], r_type: elf::RelocationType, at: usize, target: i64) -> R<()> {
        match r_type {
            elf::R_X86_64_PC32 | elf::R_X86_64_PLT32 => {
                let v = i32::try_from(target - at as i64).map_err(|_| "pc32 out of range")?;
                code[at..at + 4].copy_from_slice(&v.to_le_bytes());
                Ok(())
            }
            other => Err(format!("relocation type {other:?}")),
        }
    }
}
