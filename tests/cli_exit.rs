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
