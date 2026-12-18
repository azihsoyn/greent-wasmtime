//! The `greent` command's exit status, as the Wasmtime CLI's.

use std::process::Command;

fn status(name: &str, wat: &str) -> Option<i32> {
    let path = std::env::temp_dir().join(format!("greent-exit-{name}-{}.wat", std::process::id()));
    std::fs::write(&path, wat).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).env("GREENT_CACHE", "false").arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    out.status.code()
}

#[test]
fn a_trap_exits_as_an_abort() {
    let code = status("trap", r#"(module (memory (export "memory") 1) (func (export "_start") unreachable))"#);
    assert_eq!(code, Some(if cfg!(windows) { 3 } else { 134 }));
}

#[test]
fn proc_exit_gives_its_status() {
    let code = status(
        "exit",
        r#"(module
             (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
             (memory (export "memory") 1)
             (func (export "_start") (call $exit (i32.const 7))))"#,
    );
    assert_eq!(code, Some(7));
}

#[test]
fn returning_exits_with_zero() {
    let code = status("ok", r#"(module (memory (export "memory") 1) (func (export "_start")))"#);
    assert_eq!(code, Some(0));
}

/// Jump threading copies a branch on `i32.eqz`; the branch may also pass the
/// result on, here as local 3 (issue 209: the copy used the original's value).
#[test]
fn a_threaded_branch_passes_on_its_condition() {
    let code = status(
        "thread",
        r#"(module
             (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
             (memory (export "memory") 1)
             (func $f (param i32 i32 i32) (result i32)
               (local i32)
               (if (local.get 0)
                 (then
                   (block
                     (br_if 0 (local.get 2))
                     (loop
                       (br_if 1 (local.get 1))
                       (br_if 0 (local.get 2))))
                   (local.set 3 (i32.eqz (local.get 1)))
                   (block (br_if 1 (local.get 3)))
                   (local.set 3 (i32.const 5))))
               (local.get 3))
             (func (export "_start")
               ;; 1 + 10 * 5 + 100 * 0
               (call $exit (i32.add
                 (call $f (i32.const 1) (i32.const 0) (i32.const 0))
                 (i32.add
                   (i32.mul (i32.const 10) (call $f (i32.const 1) (i32.const 1) (i32.const 0)))
                   (i32.mul (i32.const 100) (call $f (i32.const 0) (i32.const 0) (i32.const 0))))))))"#,
    );
    assert_eq!(code, Some(51));
}
