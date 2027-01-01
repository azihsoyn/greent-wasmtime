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
    ("fd_datasync", "i"),
    ("fd_fdstat_get", "ii"),
    ("fd_filestat_get", "ii"),
    ("fd_filestat_set_size", "iI"),
    ("fd_filestat_set_times", "iIIi"),
    ("fd_pread", "iiiIi"),
    ("fd_prestat_dir_name", "iii"),
    ("fd_prestat_get", "ii"),
    ("fd_pwrite", "iiiIi"),
    ("fd_read", "iiii"),
    ("fd_readdir", "iiiIi"),
    ("fd_sync", "i"),
    ("fd_write", "iiii"),
    ("path_create_directory", "iii"),
    ("path_filestat_get", "iiiii"),
    ("path_filestat_set_times", "iiiiIIi"),
    ("path_link", "iiiiiii"),
    ("path_open", "iiiiiIIii"),
    ("path_readlink", "iiiiii"),
    ("path_remove_directory", "iii"),
    ("path_rename", "iiiiii"),
    ("path_symlink", "iiiii"),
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

/// Between memory at `$p` and an array from `$at` on, 8 bytes at a time. Those
/// of UTF-16 stop at the first that is not ASCII, and tell how many there were.
const COPIES: &[(&str, &str)] = &[
    ("$rt_load_bytes", "
(func $rt_load_bytes (param $a (ref null $A0)) (param $at i32) (param $p i32) (param $n i32) (local $lo i32) (local $hi i32) (local $to i32)
  (local.set $to (i32.add (local.get $p) (local.get $n)))
  (block $end (loop $next
    (br_if $end (i32.gt_u (i32.add (local.get $p) (i32.const 8)) (local.get $to)))
    (local.set $lo (i32.load (local.get $p)))
    (local.set $hi (i32.load offset=4 (local.get $p)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 0)) (local.get $lo))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 1)) (i32.shr_u (local.get $lo) (i32.const 8)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 2)) (i32.shr_u (local.get $lo) (i32.const 16)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 3)) (i32.shr_u (local.get $lo) (i32.const 24)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 4)) (local.get $hi))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 5)) (i32.shr_u (local.get $hi) (i32.const 8)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 6)) (i32.shr_u (local.get $hi) (i32.const 16)))
      (array.set $A0 (local.get $a) (i32.add (local.get $at) (i32.const 7)) (i32.shr_u (local.get $hi) (i32.const 24)))
    (local.set $at (i32.add (local.get $at) (i32.const 8)))
    (local.set $p (i32.add (local.get $p) (i32.const 8)))
    (br $next)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $p) (local.get $to)))
    (array.set $A0 (local.get $a) (local.get $at) (i32.load8_u (local.get $p)))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (local.set $p (i32.add (local.get $p) (i32.const 1)))
    (br $next))))
"),
    ("$rt_store_bytes", "
(func $rt_store_bytes (param $a (ref null $A0)) (param $at i32) (param $p i32) (param $n i32) (local $to i32)
  (local.set $to (i32.add (local.get $p) (local.get $n)))
  (block $end (loop $next
    (br_if $end (i32.gt_u (i32.add (local.get $p) (i32.const 8)) (local.get $to)))
    (i32.store (local.get $p) (i32.or (i32.or (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 0))) (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 1))) (i32.const 8)))
        (i32.or (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 2))) (i32.const 16)) (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 3))) (i32.const 24)))))
    (i32.store offset=4 (local.get $p) (i32.or (i32.or (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 4))) (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 5))) (i32.const 8)))
        (i32.or (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 6))) (i32.const 16)) (i32.shl (array.get_u $A0 (local.get $a) (i32.add (local.get $at) (i32.const 7))) (i32.const 24)))))
    (local.set $at (i32.add (local.get $at) (i32.const 8)))
    (local.set $p (i32.add (local.get $p) (i32.const 8)))
    (br $next)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $p) (local.get $to)))
    (i32.store8 (local.get $p) (array.get_u $A0 (local.get $a) (local.get $at)))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (local.set $p (i32.add (local.get $p) (i32.const 1)))
    (br $next))))
"),
    ("$rt_load_ascii", "
(func $rt_load_ascii (param $a (ref null $U)) (param $at i32) (param $p i32) (param $n i32) (result i32) (local $lo i32) (local $hi i32) (local $to i32) (local $from i32)
  (local.set $from (local.get $p))
  (local.set $to (i32.add (local.get $p) (local.get $n)))
  (block $end (loop $next
    (br_if $end (i32.gt_u (i32.add (local.get $p) (i32.const 8)) (local.get $to)))
    (local.set $lo (i32.load (local.get $p)))
    (local.set $hi (i32.load offset=4 (local.get $p)))
    (br_if $end (i32.and (i32.or (local.get $lo) (local.get $hi)) (i32.const 0x80808080)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 0)) (i32.and (local.get $lo) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 1)) (i32.and (i32.shr_u (local.get $lo) (i32.const 8)) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 2)) (i32.and (i32.shr_u (local.get $lo) (i32.const 16)) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 3)) (i32.shr_u (local.get $lo) (i32.const 24)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 4)) (i32.and (local.get $hi) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 5)) (i32.and (i32.shr_u (local.get $hi) (i32.const 8)) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 6)) (i32.and (i32.shr_u (local.get $hi) (i32.const 16)) (i32.const 255)))
      (array.set $U (local.get $a) (i32.add (local.get $at) (i32.const 7)) (i32.shr_u (local.get $hi) (i32.const 24)))
    (local.set $at (i32.add (local.get $at) (i32.const 8)))
    (local.set $p (i32.add (local.get $p) (i32.const 8)))
    (br $next)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $p) (local.get $to)))
    (br_if $end (i32.ge_u (local.tee $lo (i32.load8_u (local.get $p))) (i32.const 128)))
    (array.set $U (local.get $a) (local.get $at) (local.get $lo))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (local.set $p (i32.add (local.get $p) (i32.const 1)))
    (br $next)))
  (i32.sub (local.get $p) (local.get $from)))
"),
    ("$rt_store_ascii", "
(func $rt_store_ascii (param $a (ref null $U)) (param $at i32) (param $p i32) (param $n i32) (result i32) (local $c i32) (local $to i32) (local $from i32)
  (local $u0 i32) (local $u1 i32) (local $u2 i32) (local $u3 i32) (local $u4 i32) (local $u5 i32) (local $u6 i32) (local $u7 i32)
  (local.set $from (local.get $p))
  (local.set $to (i32.add (local.get $p) (local.get $n)))
  (block $end (loop $next
    (br_if $end (i32.gt_u (i32.add (local.get $p) (i32.const 8)) (local.get $to)))
      (local.set $c (i32.const 0))
      (local.set $c (i32.or (local.get $c) (local.tee $u0 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 0))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u1 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 1))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u2 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 2))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u3 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 3))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u4 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 4))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u5 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 5))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u6 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 6))))))
      (local.set $c (i32.or (local.get $c) (local.tee $u7 (array.get_u $U (local.get $a) (i32.add (local.get $at) (i32.const 7))))))
    (br_if $end (i32.ge_u (local.get $c) (i32.const 128)))
    (i32.store (local.get $p) (i32.or (i32.or (local.get $u0) (i32.shl (local.get $u1) (i32.const 8))) (i32.or (i32.shl (local.get $u2) (i32.const 16)) (i32.shl (local.get $u3) (i32.const 24)))))
    (i32.store offset=4 (local.get $p) (i32.or (i32.or (local.get $u4) (i32.shl (local.get $u5) (i32.const 8))) (i32.or (i32.shl (local.get $u6) (i32.const 16)) (i32.shl (local.get $u7) (i32.const 24)))))
    (local.set $at (i32.add (local.get $at) (i32.const 8)))
    (local.set $p (i32.add (local.get $p) (i32.const 8)))
    (br $next)))
  (block $end (loop $next
    (br_if $end (i32.ge_u (local.get $p) (local.get $to)))
    (br_if $end (i32.ge_u (local.tee $c (array.get_u $U (local.get $a) (local.get $at))) (i32.const 128)))
    (i32.store8 (local.get $p) (local.get $c))
    (local.set $at (i32.add (local.get $at) (i32.const 1)))
    (local.set $p (i32.add (local.get $p) (i32.const 1)))
    (br $next)))
  (i32.sub (local.get $p) (local.get $from)))
"),
];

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
            "__loadBytes" => ("aiii", "call $rt_load_bytes", Ty::Void),
            "__storeBytes" => ("aiii", "call $rt_store_bytes", Ty::Void),
            "__loadAscii" => ("aiii", "call $rt_load_ascii", Ty::Int),
            "__storeAscii" => ("aiii", "call $rt_store_ascii", Ty::Int),
            "__store32" => ("ii", "i32.store", Ty::Void),
            _ if super::big_kernels::CALLS.iter().any(|c| c.0 == name) => {
                let (_, params, code, ret) = *super::big_kernels::CALLS.iter().find(|c| c.0 == name).expect("just found");
                (params, code, ret)
            }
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
            } else if p == 'a' {
                self.expr(func, &a.expr)?;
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
    for (name, code) in COPIES {
        if out.contains(&format!("call {name}\n")) {
            out.push_str(code);
        }
    }
    super::big_kernels::add(out);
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
