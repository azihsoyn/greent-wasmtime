//! What the modules in `node/` are made of: calls of WASI, and the memory
//! that it reads and writes, from 65536 on.

use swc_ecma_ast as ast;

use super::{Compiler, Func, Ty, R};

/// Functions of WASI preview 1 and their parameters: `i` an i32, `I` an i64.
const WASI: &[(&str, &str)] = &[
    ("args_get", "ii"),
    ("args_sizes_get", "ii"),
    ("environ_get", "ii"),
    ("environ_sizes_get", "ii"),
    ("fd_close", "i"),
    ("fd_fdstat_get", "ii"),
    ("fd_filestat_get", "ii"),
    ("fd_prestat_dir_name", "iii"),
    ("fd_prestat_get", "ii"),
    ("fd_read", "iiii"),
    ("fd_readdir", "iiiIi"),
    ("fd_write", "iiii"),
    ("path_create_directory", "iii"),
    ("path_filestat_get", "iiiii"),
    ("path_open", "iiiiiIIii"),
    ("path_remove_directory", "iii"),
    ("path_rename", "iiiiii"),
    ("path_unlink_file", "iii"),
    ("proc_exit", "i"),
    ("random_get", "ii"),
];

/// Grows the memory to have `$n` bytes from 65536 on.
const ROOM: &str = "
(func $rt_room (param $n i32) (local $pages i32)
  (local.set $pages (i32.sub (i32.shr_u (i32.add (local.get $n) (i32.const 131071)) (i32.const 16)) (memory.size)))
  (if (i32.gt_s (local.get $pages) (i32.const 0)) (then
    (if (i32.lt_s (memory.grow (local.get $pages)) (i32.const 0)) (then unreachable)))))
";

const EXIT: &str = "(global $rt_exit_code (mut i32) (i32.const 0))\n";

impl<'a> Compiler<'a> {
    /// `__wasi_fd_close(fd)`, `__load8(p)` and the like.
    pub(super) fn system_call(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str) -> R<Option<Ty>> {
        let (params, code, ret) = match name {
            "__room" => ("i", "call $rt_room", Ty::Void),
            "__flush" => ("", "call $rt_flush", Ty::Void),
            "__exitCode" => ("i", "global.set $rt_exit_code", Ty::Void),
            "__load8" => ("i", "i32.load8_u", Ty::Int),
            "__load32" => ("i", "i32.load", Ty::Int),
            "__load64" => ("i", "i64.load\nf64.convert_i64_u", Ty::Num),
            "__store8" => ("ii", "i32.store8", Ty::Void),
            "__store32" => ("ii", "i32.store", Ty::Void),
            _ => {
                let Some((f, params)) = name.strip_prefix("__wasi_").and_then(|n| WASI.iter().find(|w| w.0 == n)) else { return Ok(None) };
                (*params, &*format!("call $wasi_{f}"), if *f == "proc_exit" { Ty::Void } else { Ty::Int })
            }
        };
        self.impure(func);
        for (a, p) in c.args.iter().zip(params.chars()) {
            if p == 'I' {
                let ty = self.expr(func, &a.expr)?;
                self.coerce(func, c.span, Ty::Num, ty)?;
                func.emit("i64.trunc_sat_f64_s");
            } else {
                self.operand32(func, &a.expr)?;
            }
        }
        func.emit(code);
        Ok(Some(ret))
    }
}

/// The code that ends `_start` for a program with the functions `out`.
pub(super) fn end(out: &str) -> &'static str {
    if out.contains("global.set $rt_exit_code") { "global.get $rt_exit_code\nif\nglobal.get $rt_exit_code\ncall $wasi_proc_exit\nend" } else { "" }
}

/// Adds what the functions in `out` use to it: imports at the start, and
/// functions and a global at the end.
pub(super) fn add(out: &mut String) {
    if out.contains("call $rt_room") {
        out.push_str(ROOM);
    }
    if out.contains("global.set $rt_exit_code") {
        out.push_str(EXIT);
    }
    for (name, params) in WASI {
        if !out.contains(&format!("call $wasi_{name}\n")) {
            continue;
        }
        let types: Vec<&str> = params.chars().map(|p| if p == 'I' { "i64" } else { "i32" }).collect();
        let result = if *name == "proc_exit" { "" } else { " (result i32)" };
        out.insert_str(0, &format!("  (import \"wasi_snapshot_preview1\" \"{name}\" (func $wasi_{name} (param {}){result}))\n", types.join(" ")));
    }
}
