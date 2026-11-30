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

use wasm_encoder::reencode::{Error, Reencode};
use wasm_encoder::{EntityType, Function, Instruction, ValType};
use wasmparser::{Operator, Parser, Payload, TypeRef};

pub const IMPORT_MODULE: &str = "greent";
pub const WAIT32: &str = "wait32";
pub const WAIT64: &str = "wait64";
pub const NOTIFY: &str = "notify";

/// Maximum for a converted memory that declares none: shared memories need one.
const MAX_PAGES_32: u64 = 1 << 16;

/// (name, params, results) in the order the imports are appended.
const HOST_IMPORTS: [(&str, &[ValType], &[ValType]); 3] = [
    // addr, expected, timeout_ns, offset -> 0 ok | 1 not-equal | 2 timed-out
    (WAIT32, &[ValType::I32, ValType::I32, ValType::I64, ValType::I32], &[ValType::I32]),
    (WAIT64, &[ValType::I32, ValType::I64, ValType::I64, ValType::I32], &[ValType::I32]),
    // addr, count, offset -> woken
    (NOTIFY, &[ValType::I32, ValType::I32, ValType::I32], &[ValType::I32]),
];
const ADDED: u32 = HOST_IMPORTS.len() as u32;

#[derive(Debug)]
pub enum RewriteError {
    MultiMemory,
    NoImports,
}

impl std::fmt::Display for RewriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MultiMemory => write!(f, "atomic wait/notify on anything but memory 0 is not supported"),
            Self::NoImports => write!(f, "a module that defines its memory must import at least one function (any WASI program does)"),
        }
    }
}

struct Rewriter {
    imported_funcs: u32,
    types: u32,
    /// The module's own memory, to be imported as shared `env.memory` instead.
    convert_memory: Option<wasm_encoder::MemoryType>,
}

impl Rewriter {
    fn host_func(&self, i: u32) -> u32 {
        self.imported_funcs + i
    }

    fn host_call(&self, f: &mut Function, i: u32, memarg: &wasmparser::MemArg) -> Result<(), Error<RewriteError>> {
        if memarg.target != wasmparser::MemArgTarget::Memory(0) {
            return Err(Error::UserError(RewriteError::MultiMemory));
        }
        // memory32 offsets fit in u32; the host reinterprets the i32 bits as u32.
        f.instruction(&Instruction::I32Const(memarg.offset as u32 as i32));
        f.instruction(&Instruction::Call(self.host_func(i)));
        Ok(())
    }
}

impl Reencode for Rewriter {
    type Error = RewriteError;

    fn function_index(&mut self, func: u32) -> Result<u32, Error<RewriteError>> {
        Ok(if func < self.imported_funcs { func } else { func + ADDED })
    }

    fn parse_type_section(
        &mut self,
        types: &mut wasm_encoder::TypeSection,
        section: wasmparser::TypeSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_type_section(self, types, section)?;
        for (_, params, results) in HOST_IMPORTS {
            types.ty().function(params.iter().copied(), results.iter().copied());
        }
        Ok(())
    }

    fn parse_import_section(
        &mut self,
        imports: &mut wasm_encoder::ImportSection,
        section: wasmparser::ImportSectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        wasm_encoder::reencode::utils::parse_import_section(self, imports, section)?;
        // Imported memories come before defined ones, so the converted memory keeps index 0.
        if let Some(ty) = self.convert_memory {
            imports.import("env", "memory", EntityType::Memory(ty));
        }
        for (i, (name, _, _)) in HOST_IMPORTS.iter().enumerate() {
            imports.import(IMPORT_MODULE, name, EntityType::Function(self.types + i as u32));
        }
        Ok(())
    }

    fn parse_memory_section(
        &mut self,
        memories: &mut wasm_encoder::MemorySection,
        section: wasmparser::MemorySectionReader<'_>,
    ) -> Result<(), Error<RewriteError>> {
        if self.convert_memory.is_none() {
            wasm_encoder::reencode::utils::parse_memory_section(self, memories, section)?;
        }
        Ok(())
    }

    fn parse_function_body(
        &mut self,
        code: &mut wasm_encoder::CodeSection,
        func: wasmparser::FunctionBody<'_>,
    ) -> Result<(), Error<RewriteError>> {
        let mut f = self.new_function_with_parsed_locals(&func)?;
        let mut reader = func.get_operators_reader()?;
        while !reader.eof() {
            match reader.read()? {
                Operator::MemoryAtomicWait32 { memarg } => self.host_call(&mut f, 0, &memarg)?,
                Operator::MemoryAtomicWait64 { memarg } => self.host_call(&mut f, 1, &memarg)?,
                Operator::MemoryAtomicNotify { memarg } => self.host_call(&mut f, 2, &memarg)?,
                op => {
                    f.instruction(&self.instruction(op)?);
                }
            }
        }
        code.function(&f);
        Ok(())
    }
}

/// Returns the rewritten module and how many instructions were replaced.
pub fn rewrite(wasm: &[u8]) -> wasmtime::Result<(Vec<u8>, usize)> {
    let mut imported_funcs = 0;
    let mut types = 0;
    let mut replaced = 0;
    let mut has_imports = false;
    let mut imported_memories = 0;
    let mut defined_memories = Vec::new();
    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::TypeSection(r) => {
                for group in r {
                    types += group?.types().len() as u32;
                }
            }
            Payload::ImportSection(r) => {
                for imp in r.into_imports() {
                    has_imports = true;
                    match imp?.ty {
                        TypeRef::Func(_) | TypeRef::FuncExact(_) => imported_funcs += 1,
                        TypeRef::Memory(_) => imported_memories += 1,
                        _ => {}
                    }
                }
            }
            Payload::MemorySection(r) => {
                for m in r {
                    defined_memories.push(m?);
                }
            }
            Payload::CodeSectionEntry(body) => {
                let mut ops = body.get_operators_reader()?;
                while !ops.eof() {
                    if matches!(
                        ops.read()?,
                        Operator::MemoryAtomicWait32 { .. }
                            | Operator::MemoryAtomicWait64 { .. }
                            | Operator::MemoryAtomicNotify { .. }
                    ) {
                        replaced += 1;
                    }
                }
            }
            _ => {}
        }
    }

    let convert_memory = match (imported_memories, defined_memories.as_slice()) {
        (0, [m]) => {
            if m.memory64 {
                wasmtime::bail!("64-bit memories are not supported");
            }
            if !has_imports {
                return Err(wasmtime::Error::msg(RewriteError::NoImports.to_string()));
            }
            Some(wasm_encoder::MemoryType {
                minimum: m.initial,
                maximum: Some(m.maximum.unwrap_or(MAX_PAGES_32)),
                memory64: false,
                shared: true,
                page_size_log2: m.page_size_log2,
            })
        }
        (0, []) | (1, []) => None,
        _ => wasmtime::bail!("modules with more than one memory are not supported"),
    };

    let mut module = wasm_encoder::Module::new();
    Rewriter { imported_funcs, types, convert_memory }
        .parse_core_module(&mut module, Parser::new(0), wasm)
        .map_err(|e| wasmtime::Error::msg(format!("rewrite failed: {e:?}")))?;
    Ok((module.finish(), replaced))
}
