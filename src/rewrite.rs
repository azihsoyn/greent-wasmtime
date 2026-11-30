//! Replaces `memory.atomic.wait32/wait64/notify` with calls to host imports so
//! that a waiting guest parks its green thread instead of blocking the worker.
//!
//! The memarg offset is pushed as an extra trailing i32 argument because the
//! address operand sits under the other operands and cannot be adjusted in place.

use wasm_encoder::reencode::{Error, Reencode};
use wasm_encoder::{EntityType, Function, Instruction, ValType};
use wasmparser::{Operator, Parser, Payload, TypeRef};

pub const IMPORT_MODULE: &str = "greent";
pub const WAIT32: &str = "wait32";
pub const WAIT64: &str = "wait64";
pub const NOTIFY: &str = "notify";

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
}

impl std::fmt::Display for RewriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MultiMemory => write!(f, "atomic wait/notify on anything but memory 0 is not supported"),
        }
    }
}

struct Rewriter {
    imported_funcs: u32,
    types: u32,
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
        for (i, (name, _, _)) in HOST_IMPORTS.iter().enumerate() {
            imports.import(IMPORT_MODULE, name, EntityType::Function(self.types + i as u32));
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
    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::TypeSection(r) => {
                for group in r {
                    types += group?.types().len() as u32;
                }
            }
            Payload::ImportSection(r) => {
                for imp in r.into_imports() {
                    if matches!(imp?.ty, TypeRef::Func(_) | TypeRef::FuncExact(_)) {
                        imported_funcs += 1;
                    }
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

    let mut module = wasm_encoder::Module::new();
    Rewriter { imported_funcs, types }
        .parse_core_module(&mut module, Parser::new(0), wasm)
        .map_err(|e| wasmtime::Error::msg(format!("rewrite failed: {e:?}")))?;
    Ok((module.finish(), replaced))
}
