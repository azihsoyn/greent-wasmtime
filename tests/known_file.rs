//! The CLI finds the code of a file it has run in its cache without reading
//! the file, and never runs the code of what the file held before.
#![cfg(all(feature = "cli", feature = "components", unix))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// A module that exits with `code` (two digits, so all have one size).
fn module(code: u32) -> String {
    format!(
        r#"(module (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
             (memory (export "memory") 1)
             (func (export "_start") (call $exit (i32.const {code}))))"#
    )
}

/// A component whose `wasi:cli/run` fails (exit code 1) or succeeds (0).
fn component(result: u32) -> String {
    format!(
        r#"(component
             (core module $M (func (export "run") (result i32) (i32.const {result})))
             (core instance $m (instantiate $M))
             (func $run (result (result)) (canon lift (core func $m "run")))
             (instance $i (export "run" (func $run)))
             (export "wasi:cli/run@0.2.0" (instance $i)))"#
    )
}

struct Home(PathBuf);

impl Home {
    fn run(&self, file: &str, env: &[(&str, &str)]) -> Option<i32> {
        let out = Command::new(env!("CARGO_BIN_EXE_greent"))
            .arg(self.0.join(file))
            .env_remove("GREENT_CACHE")
            .env("HOME", &self.0)
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .envs(env.iter().copied())
            .output()
            .unwrap();
        assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
        out.status.code()
    }

    fn cached(&self, extension: &str) -> Vec<PathBuf> {
        fn find(dir: &Path, extension: &str, found: &mut Vec<PathBuf>) {
            for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    find(&path, extension, found);
                } else if path.extension().is_some_and(|e| e == extension) {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        find(&self.0, extension, &mut found);
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Longer than greent takes a file to be still changing.
fn settle() {
    std::thread::sleep(Duration::from_millis(3100));
}

#[test]
fn a_known_file_runs_what_it_holds_now() {
    let home = Home(std::env::temp_dir().join(format!("greent-known-file-{}", std::process::id())));
    std::fs::create_dir_all(&home.0).unwrap();
    let (m, c) = (home.0.join("m.wat"), home.0.join("c.wat"));
    let run = |env: &[(&str, &str)]| (home.run("m.wat", env).unwrap(), home.run("c.wat", env).unwrap());
    std::fs::write(&m, module(11)).unwrap();
    std::fs::write(&c, component(0)).unwrap();
    // Just written: not remembered.
    assert_eq!(run(&[]), (11, 0));
    assert_eq!(home.cached("file").len(), 0);
    settle();
    assert_eq!(run(&[("GREENT_CACHE", "false")]), (11, 0));
    assert_eq!(home.cached("file").len(), 0);
    assert_eq!(run(&[]), (11, 0));
    assert_eq!(home.cached("file").len(), 2);
    assert_eq!(run(&[]), (11, 0));

    // Written again with the size and the modification time it had.
    let times: Vec<_> = [&m, &c].map(|p| p.metadata().unwrap().modified().unwrap()).into();
    std::fs::write(&m, module(22)).unwrap();
    std::fs::write(&c, component(1)).unwrap();
    for (path, time) in [&m, &c].into_iter().zip(times) {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
    }
    assert_eq!(run(&[]), (22, 1));
    settle();
    assert_eq!(run(&[]), (22, 1));
    assert_eq!(run(&[]), (22, 1));

    // A module in the place of a component and the other way round.
    std::fs::rename(&m, home.0.join("x.wat")).unwrap();
    std::fs::rename(&c, &m).unwrap();
    std::fs::rename(home.0.join("x.wat"), &c).unwrap();
    assert_eq!(run(&[]), (1, 22));

    // Remembered, but the code or the record itself is gone or damaged.
    settle();
    assert_eq!(run(&[]), (1, 22));
    for path in home.cached("cwasm") {
        std::fs::remove_file(path).unwrap();
    }
    assert_eq!(run(&[]), (1, 22));
    for path in home.cached("file") {
        std::fs::write(path, b"damaged").unwrap();
    }
    assert_eq!(run(&[]), (1, 22));
}
