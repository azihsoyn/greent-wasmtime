//! The CLI keeps the code of components in its cache, as it does for modules.
#![cfg(all(feature = "cli", feature = "components"))]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Exits 0 when its threads have done their work.
const GUEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/guests/wat/component-spawn.wat");

/// A cache directory of its own.
struct Home(PathBuf);

impl Home {
    fn run(&self, env: &[(&str, &str)]) {
        let out = Command::new(env!("CARGO_BIN_EXE_greent"))
            .arg(GUEST)
            .env_remove("GREENT_CACHE")
            .env("HOME", &self.0)
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .envs(env.iter().copied())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    fn code(&self) -> Vec<PathBuf> {
        fn find(dir: &Path, found: &mut Vec<PathBuf>) {
            for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    find(&path, found);
                } else if path.extension().is_some_and(|e| e == "cwasm") {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        find(&self.0, &mut found);
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_component_is_compiled_once_for_each_configuration() {
    let home = Home(std::env::temp_dir().join(format!("greent-component-cache-{}", std::process::id())));
    std::fs::create_dir_all(&home.0).unwrap();
    home.run(&[("GREENT_CACHE", "false")]);
    assert_eq!(home.code().len(), 0);
    home.run(&[]);
    let first = home.code().len();
    assert!(first > 0);
    let written = |home: &Home| home.code().iter().map(|p| p.metadata().unwrap().modified().unwrap()).max();
    let at = written(&home);
    home.run(&[]);
    assert_eq!((home.code().len(), written(&home)), (first, at));
    home.run(&[("GREENT_CRANELIFT_LEAF_FRAME", "0")]);
    assert_eq!(home.code().len(), 2 * first);
    // A damaged file is compiled again.
    for path in home.code() {
        std::fs::write(path, b"damaged").unwrap();
    }
    home.run(&[]);
    assert!(home.code().iter().any(|p| p.metadata().unwrap().len() > 1000));
}
