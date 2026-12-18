//! `Options::tier` in the CLI: a first run on Cranelift's code leaves LLVM's
//! in the cache for the next ones, which report traps at the same offsets.
#![cfg(all(feature = "cli", feature = "llvm"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const GUEST: &str = r#"(module
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (memory (export "memory") 1)
  (func $fib (param i32) (result i32)
    (if (result i32) (i32.lt_u (local.get 0) (i32.const 2))
      (then (local.get 0))
      (else (i32.add (call $fib (i32.sub (local.get 0) (i32.const 1)))
                     (call $fib (i32.sub (local.get 0) (i32.const 2)))))))
  (func (export "_start") (call $exit (call $fib (i32.const 10)))))"#;

/// LLVM's code has no tail calls (docs/12).
const TAIL_CALL: &str = r#"(module
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (memory (export "memory") 1)
  (func $f (param i32) (result i32) (local.get 0))
  (func $g (result i32) (return_call $f (i32.const 55)))
  (func (export "_start") (call $exit (call $g))))"#;

/// A cache directory of its own, with the guest in it.
struct Home(PathBuf);

impl Home {
    fn new(name: &str, guest: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("greent-tier-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("guest.wat"), guest).unwrap();
        Home(dir)
    }

    /// Runs the guest; `GREENT_TIER_WAIT` has LLVM's code ready when it ends.
    fn run(&self, env: &[(&str, &str)]) {
        let status = Command::new(env!("CARGO_BIN_EXE_greent"))
            .arg(self.0.join("guest.wat"))
            .env_remove("GREENT_LLVM")
            .env_remove("GREENT_TIER")
            .env("HOME", &self.0)
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env("GREENT_TIER_WAIT", "true")
            .envs(env.iter().copied())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(55));
    }

    /// The cache's files with this extension.
    fn files(&self, extension: &str) -> usize {
        fn count(dir: &Path, extension: &str) -> usize {
            std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .map(|p| if p.is_dir() { count(&p, extension) } else { usize::from(p.extension().is_some_and(|e| e == extension)) })
                .sum()
        }
        count(&self.0, extension)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn llvm_replaces_cranelift_after_the_first_run() {
    let home = Home::new("replaces", GUEST);
    home.run(&[]);
    assert_eq!((home.files("cwasm"), home.files("tier"), home.files("notier")), (2, 0, 0));
    // Found, so nothing more is compiled.
    home.run(&[]);
    assert_eq!(home.files("cwasm"), 2);
}

#[test]
fn explicit_choices_turn_it_off() {
    for env in [("GREENT_TIER", "false"), ("GREENT_LLVM", "false"), ("GREENT_LLVM", "true")] {
        let home = Home::new("off", GUEST);
        home.run(&[env]);
        assert_eq!(home.files("cwasm"), 1, "{env:?}");
    }
}

#[test]
fn a_module_llvm_cannot_take_stays_on_cranelift() {
    let home = Home::new("declined", TAIL_CALL);
    home.run(&[]);
    home.run(&[]);
    assert_eq!((home.files("cwasm"), home.files("tier"), home.files("notier")), (1, 0, 1));
}

/// A trap's report names the wasm offset of each frame. Two divisions in one
/// function trap alike, and only the offset tells them apart.
#[test]
fn llvm_reports_traps_where_cranelift_does() {
    let mut reports = Vec::new();
    for trap in [
        "(drop (i32.div_u (i32.const 1) (local.get 0)))",
        "(drop (i32.div_u (i32.const 1) (i32.const 1))) (drop (i32.div_u (i32.const 2) (local.get 0)))",
        // Not next to an `if`: Cranelift turns that into a conditional trap,
        // which it reports at the `if`.
        "unreachable",
        "(drop (i32.load (i32.sub (local.get 0) (i32.const 8))))",
        "(call_indirect (local.get 0))",
        "(drop (i32.trunc_f32_s (f32.div (f32.const 0) (f32.convert_i32_s (local.get 0)))))",
    ] {
        let guest = format!(
            r#"(module (memory (export "memory") 1) (table 1 funcref)
                 (func $inner (param i32)
                   {trap}
                   (drop (i32.div_u (i32.const 4) (local.get 0))))
                 (func $outer (param i32) (call $inner (local.get 0)) (i32.store (i32.const 0) (i32.const 1)))
                 (func (export "_start") (call $outer (i32.load (i32.const 16)))))"#
        );
        let home = Home::new("trap", &guest);
        let report = |llvm: &str| {
            let out = Command::new(env!("CARGO_BIN_EXE_greent"))
                .arg(home.0.join("guest.wat"))
                .env("GREENT_CACHE", "false")
                .env("GREENT_LLVM", llvm)
                .env("GREENT_LLVM_VERBOSE", "true")
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(134), "{trap}");
            String::from_utf8(out.stderr).unwrap()
        };
        let (cranelift, llvm) = (report("false"), report("true"));
        assert!(cranelift.contains("inner") && cranelift.contains("0x"), "{cranelift}");
        // Also without "left to Cranelift".
        assert_eq!(cranelift, llvm, "{trap}");
        reports.push(llvm);
    }
    reports.dedup();
    assert_eq!(reports.len(), 6);
}
