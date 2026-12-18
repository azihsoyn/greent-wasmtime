// A hash of this crate's sources, so that compiled code cached on disk is not
// reused after the translator changes (`LlvmCompiler::cache_key`).
use std::hash::{DefaultHasher, Hash, Hasher};

fn main() {
    let mut files: Vec<_> = std::fs::read_dir("src")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .collect();
    files.sort();
    let mut h = DefaultHasher::new();
    for f in &files {
        f.hash(&mut h);
        std::fs::read(f).unwrap().hash(&mut h);
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rustc-env=GREENT_LLVM_SOURCE_HASH={:016x}", h.finish());
}
