//! Replaces `memory.atomic.wait32/wait64/notify` with calls to host imports so
//! that a waiting guest parks its green thread instead of blocking the worker.
//!
//! The memarg offset is pushed as an extra trailing i32 argument because the
//! address operand sits under the other operands and cannot be adjusted in place.
//!
//! A module that defines its own memory (a plain `wasm32-wasip1` program) gets
//! that memory turned into a shared `env.memory` import, so it runs on the same
//! machinery as a threads module. Plain loads and stores compile the same way
//! for shared and unshared memories.
//!
//! With multi-memory, greent links its shared memory to memory 0 only. The
//! other memories are made shared too, so modules that pass memories to
//! each other still link (one module's memory 0 may be another's memory 1).
//! Their wait and notify stay Wasmtime's own instructions: a memory the module
//! defines belongs to one instance, as in wasi-threads, so no other thread can
//! wake a wait on it. A wait on any memory declared without `shared` traps,
//! through `greent.wait_unshared`, with Wasmtime's trap for it.
//!
//! A 64-bit memory 0 calls the `*_m64` imports, which take i64 addresses and
//! offsets.
//!
//! The guest's `__stack_pointer` global is exported as `STACK_POINTER_EXPORT`
//! so the host can tell how much of a waiting thread's stack is in use.
//!
//! With `shared_structs`, a module that imports `greent.ss_*` (shared structs
//! for C guests, docs/17) gets the functions of `src/shared_struct.wat` with
//! their types and shared table, and its calls to those imports call them
//! instead. The imports stay (the host defines them as traps), so no index
//! moves.

use wasm_encoder::reencode::{Error, Reencode};
use wasm_encoder::{EntityType, Function, Instruction, ValType};
use wasmparser::{Operator, Parser, Payload, TypeRef};

pub const IMPORT_MODULE: &str = "greent";
pub const WAIT32: &str = "wait32";
pub const WAIT64: &str = "wait64";
pub const NOTIFY: &str = "notify";
/// The same for a 64-bit memory 0: addresses and offsets are i64.
pub const WAIT32_M64: &str = "wait32_m64";
pub const WAIT64_M64: &str = "wait64_m64";
pub const NOTIFY_M64: &str = "notify_m64";
/// `() -> ()`: traps as a wait on an unshared memory does
/// (`Trap::AtomicWaitNonSharedMemory`); greent made that memory shared.
pub const WAIT_UNSHARED: &str = "wait_unshared";
/// A cache hint the guest may import, `(i32) -> ()`: LLVM compiles a direct
/// call to it as a prefetch, Cranelift as nothing (`Module::is_greent_prefetch`).
pub const PREFETCH: &str = "prefetch";
pub const STACK_POINTER_EXPORT: &str = "__greent_stack_pointer";
/// `() -> i64`: the next thread for this store to run, as `tid << 32 | arg`,
/// or -1 to return; the host may park the calling fiber until there is one.
pub const NEXT_JOB: &str = "next_job";
/// `() -> ()`, added to a module that exports `wasi_thread_start`: runs it
/// for each job `greent.next_job` gives, so a finished thread's fiber can run
/// the next thread instead of ending.
pub const THREAD_LOOP_EXPORT: &str = "__greent_thread_loop";
/// Prefix of the exports of other mutable globals (`Rewritten::reset_globals`).
pub const RESET_GLOBAL_PREFIX: &str = "__greent_global_";
/// Prefix of the `greent` imports that `src/shared_struct.wat` defines.
pub const SHARED_STRUCT_PREFIX: &str = "ss_";
/// `shared_struct.wat` compiled, checked in so embedders need no WAT parser
/// at build time (`shared_struct_wasm_matches_its_wat` keeps them the same).
const SHARED_STRUCT_LIB: &[u8] = include_bytes!("shared_struct.wasm");

/// Maximum for a memory made shared that declares none (shared memories need
/// one): the most a 32-bit memory may declare, 4 GiB in its page size and at
/// most `u32::MAX` pages (1-byte pages), and likewise 2^64 bytes for a 64-bit
/// memory. Wasmtime reserves address space by its own settings, not by this.
fn max_pages(memory64: bool, page_size_log2: Option<u32>) -> u64 {
    let bits = if memory64 { 64 } else { 32 };
    let cap = if memory64 { u64::MAX } else { u64::from(u32::MAX) };
    u64::try_from((1u128 << bits) >> page_size_log2.unwrap_or(16)).unwrap_or(u64::MAX).min(cap)
}

type HostImports = [(&'static str, &'static [ValType], &'static [ValType]); 5];

/// (name, params, results) in the order the imports are appended.
const HOST_IMPORTS: HostImports = [
    // addr, expected, timeout_ns, offset -> 0 ok | 1 not-equal | 2 timed-out
    (WAIT32, &[ValType::I32, ValType::I32, ValType::I64, ValType::I32], &[ValType::I32]),
    (WAIT64, &[ValType::I32, ValType::I64, ValType::I64, ValType::I32], &[ValType::I32]),
    // addr, count, offset -> woken
    (NOTIFY, &[ValType::I32, ValType::I32, ValType::I32], &[ValType::I32]),
    (WAIT_UNSHARED, &[], &[]),
    (NEXT_JOB, &[], &[ValType::I64]),
];
/// The imports for a 64-bit memory 0, in the same order.
const HOST_IMPORTS_M64: HostImports = [
    (WAIT32_M64, &[ValType::I64, ValType::I32, ValType::I64, ValType::I64], &[ValType::I32]),
    (WAIT64_M64, &[ValType::I64, ValType::I64, ValType::I64, ValType::I64], &[ValType::I32]),
    (NOTIFY_M64, &[ValType::I64, ValType::I32, ValType::I64], &[ValType::I32]),
    (WAIT_UNSHARED, &[], &[]),
    (NEXT_JOB, &[], &[ValType::I64]),
];
/// Where `WAIT_UNSHARED` and `NEXT_JOB` are among the host imports.
const WAIT_UNSHARED_AT: u32 = 3;
const NEXT_JOB_AT: u32 = 4;
const ADDED: u32 = HOST_IMPORTS.len() as u32;

#[derive(Debug)]
pub enum RewriteError {}

impl std::fmt::Display for RewriteError {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

struct Rewriter {
    imported_funcs: u32,
    types: u32,
    /// The module's own memory 0, to be imported as shared `env.memory` instead.
    convert_memory: Option<wasm_encoder::MemoryType>,
    /// For each memory index, whether it was declared without `shared` and
    /// made shared: waits on it trap.
    unshared: Vec<bool>,
    /// For each memory index, whether it is 64-bit.
    memory64: Vec<bool>,
    /// Mutable globals to export as `RESET_GLOBAL_PREFIX` + index.
    reset_globals: Vec<u32>,
    /// Index of `__stack_pointer`, to export as `STACK_POINTER_EXPORT`.
    stack_pointer: Option<u32>,
    /// For each tag that a `throw` raises, the function added to throw it.
    throw_helpers: std::collections::BTreeMap<u32, ThrowHelper>,
    /// Parameter count of each defined function, and the next body's index.
    func_params: Vec<u32>,
    next_body: usize,
    /// `src/shared_struct.wat`, for a module that imports `greent.ss_*`.
    library: Option<Library>,
    /// Each `greent.ss_*` import's function index, and the library function
    /// that replaces it.
    library_calls: std::collections::HashMap<u32, u32>,
    /// `wasi_thread_start`'s index in the rewritten module, for the thread
    /// loop added after every other function.
    thread_start: Option<u32>,
    /// Each per-thread global and its initial value, which the thread loop
    /// sets before each thread.
    thread_globals: Vec<(u32, Instruction<'static>)>,
}

/// A function added to throw one tag, so that functions throwing it only call
/// it. An inline `throw` allocates the exception in the function, and that
/// cold path keeps a value in a callee-saved register, which the prologue then
/// saves on every call: 19% on Ayu's fib with a checked add (since
/// bytecodealliance/wasmtime#15615; before it, every callee-saved register and
/// about 5x).
#[derive(Clone, Copy)]
struct ThrowHelper {
    /// The tag's function type, also the helper's.
    ty: u32,
    params: u32,
    /// The helper's index in the rewritten module.
    func: u32,
}

/// The parts of `src/shared_struct.wat` the rewrite adds to a module.
struct Library {
    types: wasmparser::TypeSectionReader<'static>,
    /// Each function's type, in the library's indices.
    funcs: Vec<u32>,
    table: wasmparser::Table<'static>,
    bodies: Vec<wasmparser::FunctionBody<'static>>,
    /// Where the library's types, table and functions go in the module.
    at: LibraryIndices,
}

/// Moves the library's indices to where it sits in the module. Its memory 0
/// is the module's.
#[derive(Clone, Copy)]
struct LibraryIndices {
    types: u32,
    table: u32,
    funcs: u32,
}

impl Reencode for LibraryIndices {
    type Error = RewriteError;
    fn type_index(&mut self, ty: u32) -> Result<u32, Error<RewriteError>> {
        Ok(self.types + ty)
    }
    fn function_index(&mut self, func: u32) -> Result<u32, Error<RewriteError>> {
        Ok(self.funcs + func)
    }
    fn table_index(&mut self, _table: u32) -> Result<u32, Error<RewriteError>> {
        Ok(self.table)
    }
}

impl Library {
    /// Parses the library, to sit at `at`, and maps each `greent.ss_*` import
    /// (its function index and type) to the library function that replaces it.
    fn new(
        at: LibraryIndices,
        imports: &[(u32, &str, u32)],
        func_types: &[Option<wasmparser::FuncType>],
    ) -> wasmtime::Result<(Self, std::collections::HashMap<u32, u32>)> {
        let mut types = None;
        let mut lib_types = Vec::new();
        let mut funcs = Vec::new();
        let mut table = None;
        let mut bodies = Vec::new();
        let mut exports = std::collections::HashMap::new();
        for payload in Parser::new(0).parse_all(SHARED_STRUCT_LIB) {
            match payload? {
                Payload::TypeSection(r) => {
                    types = Some(r.clone());
                    for group in r {
                        for ty in group?.into_types() {
                            lib_types.push(match ty.composite_type.inner {
                                wasmparser::CompositeInnerType::Func(f) => Some(f),
                                _ => None,
                            });
                        }
                    }
                }
                Payload::FunctionSection(r) => {
                    for ty in r {
                        funcs.push(ty?);
                    }
                }
                Payload::TableSection(r) => {
                    for t in r {
                        table = Some(t?);
                    }
                }
                Payload::ExportSection(r) => {
                    for e in r {
                        let e = e?;
                        exports.insert(e.name, e.index);
                    }
                }
                Payload::CodeSectionEntry(body) => bodies.push(body),
                _ => {}
            }
        }
        let mut calls = std::collections::HashMap::new();
        for &(import, name, ty) in imports {
            let Some(&func) = exports.get(name) else {
                wasmtime::bail!("greent has no shared-struct function `{IMPORT_MODULE}.{name}`");
            };
            let want = lib_types[funcs[func as usize] as usize].as_ref();
            if func_types.get(ty as usize).and_then(Option::as_ref) != want {
                wasmtime::bail!("`{IMPORT_MODULE}.{name}` is imported with the wrong type");
            }
            calls.insert(import, at.funcs + func);
        }
        let lib = Library {
            types: types.expect("the library has types"),
            funcs,
            table: table.expect("the library has a table"),
            bodies,
            at,
        };
        Ok((lib, calls))
    }
}

/// Position of a non-custom section in a module (the tag section sits
/// between memory and global).
fn section_rank(id: wasm_encoder::SectionId) -> u8 {
    use wasm_encoder::SectionId::*;
    match id {
        Type => 1,
        Import => 2,
        Function => 3,
        Table => 4,
        Memory => 5,
        Tag => 6,
        Global => 7,
        Export => 8,
        Start => 9,
        Element => 10,
        DataCount => 11,
        Code => 12,
        Data => 13,
        _ => 0,
    }
}

impl Rewriter {
    /// The `greent.*` imports for memory 0's address type.
    fn host_imports(&self) -> &'static HostImports {
        if self.memory64.first() == Some(&true) { &HOST_IMPORTS_M64 } else { &HOST_IMPORTS }
    }

    fn add_types(&self, types: &mut wasm_encoder::TypeSection) {
        for (_, params, results) in self.host_imports() {
            types.ty().function(params.iter().copied(), results.iter().copied());
        }
        if let Some(lib) = &self.library {
            let mut at = lib.at;
            wasm_encoder::reencode::utils::parse_type_section(&mut at, types, lib.types.clone())
                .expect("the library's types re-encode");
        }
    }

    fn add_table(&self, tables: &mut wasm_encoder::TableSection) -> Result<(), Error<RewriteError>> {
        if let Some(lib) = &self.library {
            let mut at = lib.at;
            at.parse_table(tables, lib.table.clone())?;
        }
        Ok(())
    }

    fn add_imports(&self, imports: &mut wasm_encoder::ImportSection) {
        // Imported memories come before defined ones, so the converted memory keeps index 0.
        if let Some(ty) = self.convert_memory {
            imports.import("env", "memory", EntityType::Memory(ty));
        }
        for (i, (name, _, _)) in self.host_imports().iter().enumerate() {
            imports.import(IMPORT_MODULE, name, EntityType::Function(self.types + i as u32));
        }
    }

    fn add_exports(&self, exports: &mut wasm_encoder::ExportSection) {
        if let Some(g) = self.stack_pointer {
            exports.export(STACK_POINTER_EXPORT, wasm_encoder::ExportKind::Global, g);
        }
        for &g in &self.reset_globals {
            exports.export(&format!("{RESET_GLOBAL_PREFIX}{g}"), wasm_encoder::ExportKind::Global, g);
        }
        if self.thread_start.is_some() {
            exports.export(THREAD_LOOP_EXPORT, wasm_encoder::ExportKind::Func, self.thread_loop_index());
        }
    }

    /// The thread loop's index: after the module's functions, the throw
    /// helpers and the library.
    fn thread_loop_index(&self) -> u32 {
        let lib = self.library.as_ref().map_or(0, |l| l.funcs.len() as u32);
        self.imported_funcs + ADDED + self.func_params.len() as u32 + self.throw_helpers.len() as u32 + lib
    }

    /// Before an unshared wait's atomic load: drops the value and timeout,
    /// keeps the address, and traps out of bounds if it is past the address
    /// space (4 GiB or 2^64) with the offset (a wait checks that before alignment; the load does not).
    fn unshared_wait(&mut self, f: &mut Function, scratch: u32, memarg: &wasmparser::MemArg) -> Result<(), Error<RewriteError>> {
        f.instruction(&Instruction::Drop).instruction(&Instruction::Drop);
        // The largest address of the memory's type.
        let memory64 = self.is_memory64(memarg);
        let (scratch, last) = if memory64 { (scratch + 1, u64::MAX) } else { (scratch, u32::MAX.into()) };
        f.instruction(&Instruction::LocalTee(scratch));
        if !memory64 {
            f.instruction(&Instruction::I64ExtendI32U);
        }
        f.instruction(&Instruction::I64Const((last - memarg.offset) as i64));
        f.instruction(&Instruction::I64GtU);
        f.instruction(&Instruction::If(wasm_encoder::BlockType::Empty));
        // Address and offset both the largest: past the end of any memory.
        f.instruction(&if memory64 { Instruction::I64Const(-1) } else { Instruction::I32Const(-1) });
        let mut end = *memarg;
        end.offset = last;
        end.align = 0;
        f.instruction(&Instruction::I32Load8U(self.mem_arg(end)?));
        f.instruction(&Instruction::Drop);
        f.instruction(&Instruction::End);
        f.instruction(&Instruction::LocalGet(scratch));
        Ok(())
    }

    /// After an unshared wait's atomic load: traps with Wasmtime's trap for it.
    fn trap_unshared_wait(&self, f: &mut Function) {
        f.instruction(&Instruction::Drop);
        f.instruction(&Instruction::Call(self.host_func(3)));
        f.instruction(&Instruction::Unreachable);
    }

    /// Whether `memarg`'s memory was declared without `shared` and greent made
    /// it shared.
    fn made_shared(&self, memarg: &wasmparser::MemArg) -> bool {
        let wasmparser::MemArgTarget::Memory(m) = memarg.target else { return false };
        self.unshared.get(m as usize).copied().unwrap_or(false)
    }

    fn is_memory64(&self, memarg: &wasmparser::MemArg) -> bool {
        let wasmparser::MemArgTarget::Memory(m) = memarg.target else { return false };
        self.memory64.get(m as usize).copied().unwrap_or(false)
    }

    fn host_func(&self, i: u32) -> u32 {
        self.imported_funcs + i
    }

    fn host_call(&self, f: &mut Function, i: u32, memarg: &wasmparser::MemArg) -> Result<(), Error<RewriteError>> {
        if self.is_memory64(memarg) {
            f.instruction(&Instruction::I64Const(memarg.offset as i64));
        } else {
            // memory32 offsets fit in u32; the host reinterprets the i32 bits as u32.
            f.instruction(&Instruction::I32Const(memarg.offset as u32 as i32));
        }
        f.instruction(&Instruction::Call(self.host_func(i)));
        Ok(())
    }
}

impl Reencode for Rewriter {
    type Error = RewriteError;

    // Every memory becomes shared (see the module docs).
    fn memory_type(&mut self, ty: wasmparser::MemoryType) -> Result<wasm_encoder::MemoryType, Error<RewriteError>> {
        Ok(shared_memory_type(ty))
    }

    fn parse_function_section(
        &mut self,
        functions: &mut wasm_encoder::FunctionSection,
        section: wasmparser::FunctionSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_function_section(self, functions, section)?;
        for h in self.throw_helpers.values() {
            functions.function(h.ty);
        }
        if let Some(lib) = &self.library {
            for &ty in &lib.funcs {
                functions.function(lib.at.types + ty);
            }
        }
        if self.thread_start.is_some() {
            // `() -> ()`, the type of `WAIT_UNSHARED`.
            functions.function(self.types + WAIT_UNSHARED_AT);
        }
        Ok(())
    }

    fn parse_code_section(
        &mut self,
        code: &mut wasm_encoder::CodeSection,
        section: wasmparser::CodeSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_code_section(self, code, section)?;
        // The helpers' bodies: pass the arguments on and throw.
        for (&tag, h) in &self.throw_helpers {
            let mut f = Function::new([]);
            for i in 0..h.params {
                f.instruction(&Instruction::LocalGet(i));
            }
            f.instruction(&Instruction::Throw(tag));
            f.instruction(&Instruction::End);
            code.function(&f);
        }
        if let Some(lib) = &self.library {
            let mut at = lib.at;
            for body in &lib.bodies {
                wasm_encoder::reencode::utils::parse_function_body(&mut at, code, body.clone())?;
            }
        }
        if let Some(start) = self.thread_start {
            code.function(&thread_loop(self.imported_funcs + NEXT_JOB_AT, start, &self.thread_globals));
        }
        Ok(())
    }

    fn function_index(&mut self, func: u32) -> Result<u32, Error<RewriteError>> {
        Ok(if func < self.imported_funcs { func } else { func + ADDED })
    }

    fn parse_type_section(
        &mut self,
        types: &mut wasm_encoder::TypeSection,
        section: wasmparser::TypeSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_type_section(self, types, section)?;
        self.add_types(types);
        Ok(())
    }

    fn parse_import_section(
        &mut self,
        imports: &mut wasm_encoder::ImportSection,
        section: wasmparser::ImportSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_import_section(self, imports, section)?;
        self.add_imports(imports);
        Ok(())
    }

    fn parse_export_section(
        &mut self,
        exports: &mut wasm_encoder::ExportSection,
        section: wasmparser::ExportSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_export_section(self, exports, section)?;
        self.add_exports(exports);
        Ok(())
    }

    /// Writes the type, import and export sections a module lacks, where they
    /// belong: the added imports shift every function index, so they must exist.
    fn intersperse_section_hook(
        &mut self,
        module: &mut wasm_encoder::Module,
        after: Option<wasm_encoder::SectionId>,
        before: Option<wasm_encoder::SectionId>,
    ) -> Result<(), Error<RewriteError>> {
        let lo = after.map_or(0, section_rank);
        let hi = before.map_or(u8::MAX, section_rank);
        let missing = |id| (lo + 1..hi).contains(&section_rank(id));
        if missing(wasm_encoder::SectionId::Type) {
            let mut types = wasm_encoder::TypeSection::new();
            self.add_types(&mut types);
            module.section(&types);
        }
        if missing(wasm_encoder::SectionId::Import) {
            let mut imports = wasm_encoder::ImportSection::new();
            self.add_imports(&mut imports);
            module.section(&imports);
        }
        if missing(wasm_encoder::SectionId::Table) && self.library.is_some() {
            let mut tables = wasm_encoder::TableSection::new();
            self.add_table(&mut tables)?;
            module.section(&tables);
        }
        if missing(wasm_encoder::SectionId::Export) {
            let mut exports = wasm_encoder::ExportSection::new();
            self.add_exports(&mut exports);
            if !exports.is_empty() {
                module.section(&exports);
            }
        }
        Ok(())
    }

    fn parse_table_section(
        &mut self,
        tables: &mut wasm_encoder::TableSection,
        section: wasmparser::TableSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_table_section(self, tables, section)?;
        self.add_table(tables)
    }

    fn parse_memory_section(
        &mut self,
        memories: &mut wasm_encoder::MemorySection,
        section: wasmparser::MemorySectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        // A converted memory 0 is an import now; the others stay defined.
        let skip = usize::from(self.convert_memory.is_some());
        for memory in section.into_iter().skip(skip) {
            let ty = self.memory_type(memory?)?;
            memories.memory(ty);
        }
        Ok(())
    }

    fn parse_function_body(
        &mut self,
        code: &mut wasm_encoder::CodeSection,
        func: wasmparser::FunctionBody<'_>,
    ) -> Result<(), Error<RewriteError>> {
        // The parsed locals and, last, an i32 and an i64 scratch local.
        let mut locals = Vec::new();
        let mut scratch = self.func_params[self.next_body];
        self.next_body += 1;
        for pair in func.get_locals_reader()? {
            let (count, ty) = pair?;
            scratch += count;
            locals.push((count, self.val_type(ty)?));
        }
        locals.push((1, wasm_encoder::ValType::I32));
        locals.push((1, wasm_encoder::ValType::I64));
        let mut f = Function::new(locals);
        let mut reader = func.get_operators_reader()?;
        while !reader.eof() {
            match reader.read()? {
                // A wait on a memory that was not shared traps (threads
                // proposal); greent made it shared, so trap here instead of
                // waiting on it, perhaps for ever. A bad address traps first,
                // in Wasmtime's order: past the address space, then misaligned (as an
                // atomic load checks), then past the memory's end.
                Operator::MemoryAtomicWait32 { memarg } if self.made_shared(&memarg) => {
                    self.unshared_wait(&mut f, scratch, &memarg)?;
                    f.instruction(&Instruction::I32AtomicLoad(self.mem_arg(memarg)?));
                    self.trap_unshared_wait(&mut f);
                }
                Operator::MemoryAtomicWait64 { memarg } if self.made_shared(&memarg) => {
                    self.unshared_wait(&mut f, scratch, &memarg)?;
                    f.instruction(&Instruction::I64AtomicLoad(self.mem_arg(memarg)?));
                    self.trap_unshared_wait(&mut f);
                }
                // The same for shared-everything-threads' waits, which trap
                // on an unshared memory whatever the address.
                Operator::MemoryWait32 { mem } | Operator::MemoryWait64 { mem }
                    if self.unshared.get(mem as usize).copied().unwrap_or(false) =>
                {
                    for _ in 0..4 {
                        f.instruction(&Instruction::Drop);
                    }
                    f.instruction(&Instruction::Call(self.host_func(3)));
                    f.instruction(&Instruction::Unreachable);
                }
                // Atomics on the other memories stay Wasmtime's.
                op @ (Operator::MemoryAtomicWait32 { memarg }
                | Operator::MemoryAtomicWait64 { memarg }
                | Operator::MemoryAtomicNotify { memarg })
                    if !is_memory_0(&memarg) =>
                {
                    f.instruction(&self.instruction(op)?);
                }
                Operator::MemoryAtomicWait32 { memarg } => self.host_call(&mut f, 0, &memarg)?,
                Operator::MemoryAtomicWait64 { memarg } => self.host_call(&mut f, 1, &memarg)?,
                Operator::MemoryAtomicNotify { memarg } => self.host_call(&mut f, 2, &memarg)?,
                Operator::Call { function_index } if self.library_calls.contains_key(&function_index) => {
                    f.instruction(&Instruction::Call(self.library_calls[&function_index]));
                }
                Operator::ReturnCall { function_index } if self.library_calls.contains_key(&function_index) => {
                    f.instruction(&Instruction::ReturnCall(self.library_calls[&function_index]));
                }
                Operator::Throw { tag_index } if self.throw_helpers.contains_key(&tag_index) => {
                    f.instruction(&Instruction::Call(self.throw_helpers[&tag_index].func));
                    f.instruction(&Instruction::Unreachable);
                }
                op => {
                    f.instruction(&self.instruction(op)?);
                }
            }
        }
        code.function(&f);
        Ok(())
    }
}

fn shared_memory_type(ty: wasmparser::MemoryType) -> wasm_encoder::MemoryType {
    wasm_encoder::MemoryType {
        minimum: ty.initial,
        maximum: Some(ty.maximum.unwrap_or(max_pages(ty.memory64, ty.page_size_log2))),
        memory64: ty.memory64,
        shared: true,
        page_size_log2: ty.page_size_log2,
    }
}

fn is_memory_0(memarg: &wasmparser::MemArg) -> bool {
    memarg.target == wasmparser::MemArgTarget::Memory(0)
}

/// What `rewrite` found besides the rewritten module.
pub struct Rewritten {
    pub wasm: Vec<u8>,
    /// How many `memory.atomic.*` instructions became host calls.
    pub replaced: usize,
    /// Whether a finished thread's instance may run the next thread: true when
    /// its only per-thread state is `__stack_pointer` / `__tls_base`, which
    /// `wasi_thread_start` sets again. Tables written by the code, other
    /// mutable globals, or memories it defines would carry over.
    pub reusable_instances: bool,
    /// Whether the module has `THREAD_LOOP_EXPORT`, so a finished thread's
    /// fiber may run the next thread.
    pub parks: bool,
    /// Exports (`RESET_GLOBAL_PREFIX` + index) of the mutable globals other
    /// than `__stack_pointer` / `__tls_base`, which a reused instance puts
    /// back to their values in a new instance (Ayu keeps per-task state in them).
    pub reset_globals: Vec<String>,
    /// Whether the module defines or imports exception tags.
    pub uses_exceptions: bool,
    /// Whether the rewritten module still defines a memory (multi-memory):
    /// each thread's instance has its own, so instances are not shared.
    pub defines_memories: bool,
    /// Whether the module defines a `shared` global or table
    /// (shared-everything-threads, docs/17): one value for every thread, so
    /// only a shared instance runs it.
    pub defines_shared_state: bool,
    /// Whether the module defines struct or array types, whose objects live
    /// in a GC heap.
    pub uses_gc_types: bool,
    /// Whether the module itself defines struct or array types (not only the
    /// shared struct library the rewrite adds).
    pub defines_gc_types: bool,
    /// Whether it has GC types and no way to share its objects: it spawns no
    /// threads and has no shared globals or tables.
    pub one_gc_store: bool,
    /// Whether the host can pass it `externref`s.
    pub takes_externrefs: bool,
}

/// Rewrites the module (see the module docs).
/// With `shared_structs`, a module that imports `greent.ss_*` gets
/// `src/shared_struct.wat` (see the module docs); without it, the imports
/// stay plain imports.
pub fn rewrite(wasm: &[u8], shared_structs: bool) -> wasmtime::Result<Rewritten> {
    // The rewrite indexes by what the module declares, and could turn an
    // invalid module into a valid one (a wait with no memory into a call):
    // only valid input goes on. Wasmtime then checks its own feature set.
    wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all()).validate_all(wasm)?;
    let mut imported_funcs = 0;
    let mut types = 0;
    let mut replaced = 0;
    let mut writes_tables = false;
    let mut mutable_globals = Vec::new();
    let mut global_names = std::collections::HashMap::new();
    let mut imported_memories = 0;
    // Each imported memory's type, in index order.
    let mut imported_memory_types = Vec::new();
    let mut defined_memories = Vec::new();
    let mut imported_globals = 0;
    let mut first_defined_global = None;
    let mut named_stack_pointer = None;
    let mut uses_exceptions = false;
    let mut defines_shared_state = false;
    let mut uses_gc_types = false;
    let mut spawns = false;
    let mut takes_externrefs = false;
    let is_extern = |r: wasmparser::RefType| {
        matches!(
            r.heap_type(),
            wasmparser::HeapType::Abstract {
                ty: wasmparser::AbstractHeapType::Extern | wasmparser::AbstractHeapType::NoExtern,
                ..
            }
        )
    };
    let holds_extern = |t: &wasmparser::ValType| matches!(t, wasmparser::ValType::Ref(r) if is_extern(*r));
    // Each tag's function type, in index order (imported tags first).
    let mut tag_types: Vec<u32> = Vec::new();
    let mut thrown_tags = std::collections::BTreeSet::new();
    let mut defined_funcs = 0u32;
    let mut type_params: Vec<Option<u32>> = Vec::new();
    let mut func_params: Vec<u32> = Vec::new();
    // Each defined function's type index.
    let mut defined_func_types: Vec<u32> = Vec::new();
    let mut thread_start_export = None;
    let mut exported_globals = std::collections::HashSet::new();
    // Each defined mutable, unshared global and its constant initial value
    // (`None`: not a single constant).
    let mut thread_globals: Vec<(u32, Option<Instruction<'static>>)> = Vec::new();
    let mut func_types: Vec<Option<wasmparser::FuncType>> = Vec::new();
    // Each `greent.ss_*` import: function index, name, type.
    let mut ss_imports: Vec<(u32, &str, u32)> = Vec::new();
    let mut tables = 0u32;
    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::TagSection(r) => {
                uses_exceptions = true;
                for t in r {
                    tag_types.push(t?.func_type_idx);
                }
            }
            Payload::FunctionSection(r) => {
                defined_funcs += r.count();
                for ty in r {
                    let ty = ty?;
                    defined_func_types.push(ty);
                    func_params.push(type_params.get(ty as usize).copied().flatten().unwrap_or(0));
                }
            }
            Payload::TypeSection(r) => {
                for group in r {
                    for ty in group?.into_types() {
                        types += 1;
                        type_params.push(match &ty.composite_type.inner {
                            wasmparser::CompositeInnerType::Func(f) => {
                                takes_externrefs |= f.params().iter().chain(f.results()).any(holds_extern);
                                Some(f.params().len() as u32)
                            }
                            _ => {
                                uses_gc_types = true;
                                None
                            }
                        });
                        func_types.push(match ty.composite_type.inner {
                            wasmparser::CompositeInnerType::Func(f) => Some(f),
                            _ => None,
                        });
                    }
                }
            }
            Payload::ImportSection(r) => {
                for imp in r.into_imports() {
                    let imp = imp?;
                    spawns |= imp.name == "thread-spawn";
                    match imp.ty {
                        TypeRef::Func(ty) | TypeRef::FuncExact(ty) => {
                            if imp.module == IMPORT_MODULE && imp.name.starts_with(SHARED_STRUCT_PREFIX) {
                                ss_imports.push((imported_funcs, imp.name, ty));
                            }
                            imported_funcs += 1;
                        }
                        TypeRef::Table(t) => {
                            takes_externrefs |= is_extern(t.element_type);
                            tables += 1;
                        }
                        TypeRef::Memory(m) => {
                            imported_memories += 1;
                            imported_memory_types.push(m);
                        }
                        TypeRef::Global(g) => {
                            takes_externrefs |= holds_extern(&g.content_type);
                            imported_globals += 1;
                        }
                        TypeRef::Tag(t) => {
                            uses_exceptions = true;
                            tag_types.push(t.func_type_idx);
                        }
                    }
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e?;
                    if e.name == "wasi_thread_start" && e.kind == wasmparser::ExternalKind::Func {
                        thread_start_export = Some(e.index);
                    }
                    if e.kind == wasmparser::ExternalKind::Global {
                        exported_globals.insert(e.index);
                    }
                }
            }
            Payload::MemorySection(r) => {
                for m in r {
                    defined_memories.push(m?);
                }
            }
            Payload::GlobalSection(r) => {
                for (i, g) in r.into_iter().enumerate() {
                    let g = g?;
                    let ty = g.ty;
                    takes_externrefs |= holds_extern(&ty.content_type);
                    if ty.mutable && !ty.shared {
                        thread_globals.push((imported_globals + i as u32, constant(&g.init_expr)));
                    }
                    if i == 0 {
                        first_defined_global = Some(ty);
                    }
                    // A shared global is not per-thread state.
                    if ty.mutable && !ty.shared {
                        mutable_globals.push(imported_globals + i as u32);
                    }
                    defines_shared_state |= ty.shared;
                }
            }
            Payload::TableSection(r) => {
                for t in r {
                    tables += 1;
                    defines_shared_state |= t?.ty.shared;
                }
            }
            Payload::CustomSection(c) => {
                if let wasmparser::KnownCustom::Name(names) = c.as_known() {
                    for name in names {
                        if let Ok(wasmparser::Name::Global(map)) = name {
                            for n in map.into_iter().flatten() {
                                if n.name == "__stack_pointer" {
                                    named_stack_pointer = Some(n.index);
                                }
                                global_names.insert(n.index, n.name.to_string());
                            }
                        }
                    }
                }
            }
            Payload::CodeSectionEntry(body) => {
                let mut ops = body.get_operators_reader()?;
                while !ops.eof() {
                    match ops.read()? {
                        Operator::MemoryAtomicWait32 { .. }
                        | Operator::MemoryAtomicWait64 { .. }
                        | Operator::MemoryAtomicNotify { .. } => replaced += 1,
                        Operator::TableSet { .. }
                        | Operator::TableGrow { .. }
                        | Operator::TableFill { .. }
                        | Operator::TableCopy { .. }
                        | Operator::TableInit { .. }
                        | Operator::ElemDrop { .. } => writes_tables = true,
                        Operator::Throw { tag_index } => {
                            thrown_tags.insert(tag_index);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // Memory indices: the imports, then the definitions.
    let unshared: Vec<bool> = imported_memory_types.iter().chain(&defined_memories).map(|m| !m.shared).collect();
    let memory64: Vec<bool> = imported_memory_types.iter().chain(&defined_memories).map(|m| m.memory64).collect();
    let convert_memory = match defined_memories.first() {
        Some(&m) if imported_memories == 0 => Some(shared_memory_type(m)),
        _ => None,
    };
    // Memories the rewritten module still defines: each instance has its own.
    let defines_memories = defined_memories.len() > usize::from(convert_memory.is_some());

    // wasm-ld makes `__stack_pointer` the first global; trust that without a
    // name section only when the first global is a defined, mutable i32.
    // The host reads it as a 32-bit address (guest stacks in a 64-bit memory
    // are not released).
    let stack_pointer = named_stack_pointer
        .or_else(|| {
            let g = first_defined_global?;
            (imported_globals == 0 && g.mutable && g.content_type == wasmparser::ValType::I32).then_some(0)
        })
        .filter(|_| memory64.first() != Some(&true));

    // The globals `wasi_thread_start` sets again: wasm-ld's stack pointer and
    // TLS base (without a name section, trust that the usual two are those).
    let set_by_start = |g: &u32| {
        if global_names.is_empty() {
            mutable_globals.len() <= 2
        } else {
            matches!(global_names.get(g).map(String::as_str), Some("__stack_pointer" | "__tls_base"))
        }
    };
    // Only globals the module defines: an imported one is shared, not reset.
    let reset_globals: Vec<u32> =
        mutable_globals.iter().copied().filter(|g| !set_by_start(g) && *g >= imported_globals).collect();
    let resets_all = mutable_globals.iter().all(|g| set_by_start(g) || *g >= imported_globals);
    // Helpers go after every defined function, so no other index moves.
    let mut throw_helpers = std::collections::BTreeMap::new();
    for (k, &tag) in thrown_tags.iter().enumerate() {
        let ty = tag_types[tag as usize];
        let params = type_params.get(ty as usize).copied().flatten().unwrap_or(0);
        let func = imported_funcs + ADDED + defined_funcs + k as u32;
        throw_helpers.insert(tag, ThrowHelper { ty, params, func });
    }
    let defines_gc_types = uses_gc_types;
    let one_gc_store = defines_gc_types && !spawns && !defines_shared_state;
    // The library's functions go after the throw helpers, its types after
    // the host imports' and its table after the module's.
    let (library, library_calls) = if ss_imports.is_empty() || !shared_structs {
        (None, std::collections::HashMap::new())
    } else {
        if memory64.first() == Some(&true) {
            wasmtime::bail!("shared structs (`{IMPORT_MODULE}.ss_*`) need a 32-bit memory 0");
        }
        let at = LibraryIndices {
            types: types + ADDED,
            table: tables,
            funcs: imported_funcs + ADDED + defined_funcs + thrown_tags.len() as u32,
        };
        // Its table is shared, and its objects live in a GC heap.
        defines_shared_state = true;
        uses_gc_types = true;
        let (lib, calls) = Library::new(at, &ss_imports, &func_types)?;
        (Some(lib), calls)
    };
    // A defined `wasi_thread_start` of type (i32, i32) -> () gets the loop,
    // when a thread can start where the last one ended: the loop puts the
    // per-thread globals back, and nothing else carries over.
    // Exported globals keep their values, as in a reused instance of its own:
    // the host and the embedder write them (`greent:worker`,
    // `Embedder::instantiated`).
    let thread_globals: Option<Vec<(u32, Instruction<'static>)>> = thread_globals
        .into_iter()
        .filter(|(g, _)| !exported_globals.contains(g))
        .map(|(g, init)| Some((g, init?)))
        .collect();
    let loop_resets = thread_globals.is_some() && !writes_tables && !defines_memories;
    let thread_globals = thread_globals.unwrap_or_default();
    let thread_start = thread_start_export.filter(|_| loop_resets).filter(|&f| {
        let Some(&ty) = f.checked_sub(imported_funcs).and_then(|i| defined_func_types.get(i as usize)) else { return false };
        matches!(func_types.get(ty as usize), Some(Some(t)) if t.params() == [wasmparser::ValType::I32; 2] && t.results().is_empty())
    }).map(|f| f + ADDED);
    let mut module = wasm_encoder::Module::new();
    Rewriter {
        imported_funcs,
        types,
        convert_memory,
        unshared,
        memory64,
        reset_globals: reset_globals.clone(),
        stack_pointer,
        throw_helpers,
        func_params,
        next_body: 0,
        library,
        library_calls,
        thread_start,
        thread_globals,
    }
        .parse_core_module(&mut module, Parser::new(0), wasm)
        .map_err(|e| wasmtime::Error::msg(format!("rewrite failed: {e:?}")))?;
    // A reused instance would keep what the last thread wrote to its memories.
    let reusable_instances = !writes_tables && resets_all && !defines_memories;
    let reset_globals = reset_globals.iter().map(|g| format!("{RESET_GLOBAL_PREFIX}{g}")).collect();
    let parks = thread_start.is_some();
    Ok(Rewritten { wasm: module.finish(), replaced, reusable_instances, reset_globals, uses_exceptions, defines_memories, defines_shared_state, uses_gc_types, parks, defines_gc_types, one_gc_store, takes_externrefs })
}

/// `loop { j = next_job(); if j < 0 return; reset globals; wasi_thread_start(j >> 32, j) }`
fn thread_loop(next_job: u32, start: u32, globals: &[(u32, Instruction<'static>)]) -> Function {
    let mut f = Function::new([(1, ValType::I64)]);
    f.instruction(&Instruction::Loop(wasm_encoder::BlockType::Empty))
        .instruction(&Instruction::Call(next_job))
        .instruction(&Instruction::LocalTee(0))
        .instruction(&Instruction::I64Const(0))
        .instruction(&Instruction::I64LtS)
        .instruction(&Instruction::BrIf(1));
    for (g, init) in globals {
        f.instruction(init).instruction(&Instruction::GlobalSet(*g));
    }
    f.instruction(&Instruction::LocalGet(0))
        .instruction(&Instruction::I64Const(32))
        .instruction(&Instruction::I64ShrU)
        .instruction(&Instruction::I32WrapI64)
        .instruction(&Instruction::LocalGet(0))
        .instruction(&Instruction::I32WrapI64)
        .instruction(&Instruction::Call(start))
        .instruction(&Instruction::Br(0))
        .instruction(&Instruction::End)
        .instruction(&Instruction::End);
    f
}

/// A global's initial value if it is a single constant.
fn constant(init: &wasmparser::ConstExpr<'_>) -> Option<Instruction<'static>> {
    let mut ops = init.get_operators_reader();
    let op = match ops.read().ok()? {
        Operator::I32Const { value } => Instruction::I32Const(value),
        Operator::I64Const { value } => Instruction::I64Const(value),
        Operator::F32Const { value } => Instruction::F32Const(f32::from_bits(value.bits()).into()),
        Operator::F64Const { value } => Instruction::F64Const(f64::from_bits(value.bits()).into()),
        Operator::V128Const { value } => Instruction::V128Const(i128::from_le_bytes(*value.bytes())),
        _ => return None,
    };
    matches!(ops.read().ok()?, Operator::End).then_some(op)
}
