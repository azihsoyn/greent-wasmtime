//! Compiles wasm function bodies with LLVM, for Wasmtime's
//! `ExternalFunctionCompiler` (greent patch), to compare its code with
//! Cranelift's.
//!
//! Each function becomes one LLVM module with the platform's C calling
//! convention and Wasmtime's wasm signature: `(callee vmctx, caller vmctx,
//! params...) -> result`. Linear memory relies on guard pages as Cranelift's
//! code does, with explicit checks where the reservation does not cover an
//! access. Functions using anything not handled here (SIMD, references,
//! segments, several results) are left to Cranelift. See docs/12.
//!
//! Code is generated for the host, aarch64 or x86_64 (see `arch`). For
//! experiments, `GREENT_LLVM_PASSES` replaces the pass pipeline
//! (`default<O3>`) and `GREENT_LLVM_DUMP=<dir>` writes each function's
//! optimized IR there.

mod arch;
mod translate;

use std::sync::Once;
use wasmtime_environ::{
    DefinedFuncIndex, ExternalCode, ExternalFunctionCompiler, ModuleTranslation,
    ModuleTypesBuilder, Tunables, wasmparser,
};

/// The address of the imported shared memory when greent places it there
/// (`GREENT_FIXED_MEMORY`), or 0. Set before compiling; code compiled with it
/// may only run with the memory at that address.
pub static FIXED_MEMORY_BASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Debug, Default)]
pub struct LlvmCompiler {
    /// Print why functions were left to Cranelift.
    pub verbose: bool,
}

impl ExternalFunctionCompiler for LlvmCompiler {
    fn compile(
        &self,
        translation: &ModuleTranslation<'_>,
        types: &ModuleTypesBuilder,
        tunables: &Tunables,
        index: DefinedFuncIndex,
        body: wasmparser::FunctionBody<'_>,
    ) -> Option<ExternalCode> {
        static INIT: Once = Once::new();
        INIT.call_once(translate::init_llvm);
        match translate::compile(translation, types, tunables, index, body) {
            Ok(code) => Some(code),
            Err(why) => {
                if self.verbose {
                    let func = translation.module.func_index(index);
                    let name = translation
                        .debuginfo
                        .name_section
                        .func_names
                        .get(&func)
                        .copied()
                        .unwrap_or("?");
                    eprintln!("greent-llvm: {name} ({func:?}) left to Cranelift: {why}");
                }
                None
            }
        }
    }

    fn cache_key(&self) -> String {
        let (mut major, mut minor, mut patch) = (0, 0, 0);
        unsafe { llvm_sys::core::LLVMGetVersion(&mut major, &mut minor, &mut patch) };
        let (cpu, features) = translate::target_cpu();
        format!(
            "greent-llvm {} LLVM {major}.{minor}.{patch} {} {cpu} {features}",
            env!("GREENT_LLVM_SOURCE_HASH"),
            arch::TRIPLE,
        )
    }
}
