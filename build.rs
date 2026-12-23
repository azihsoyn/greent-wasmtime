//! Gives compiled code (precompiled modules and the disk cache) a version that
//! changes with the Wasmtime patches: Wasmtime's own version stays the same
//! when a patch changes how it serializes a module.

fn main() {
    println!("cargo:rerun-if-changed=patches");
    let mut files: Vec<_> = std::fs::read_dir("patches")
        .expect("patches/")
        .map(|e| e.expect("an entry of patches/").path())
        .filter(|p| p.extension().is_some_and(|e| e == "patch"))
        .collect();
    files.sort();
    // FNV-1a, which (unlike std's hasher) gives the same value on every build.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for file in files {
        let name = file.file_name().expect("a file name").as_encoded_bytes().to_vec();
        let contents = std::fs::read(&file).expect("a readable patch");
        for byte in name.into_iter().chain(contents) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=GREENT_PATCHES_HASH={hash:016x}");

    // What the rewrite and the analysis are made of, for greent's cache of
    // compiled modules: it is keyed by the module before the rewrite.
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rustc-env=GREENT_SOURCE_HASH={:016x}", sources_hash(hash, "src"));

    // The same for the modules that greent-tsc compiles.
    println!("cargo:rerun-if-changed=crates/greent-tsc/src");
    println!("cargo:rustc-env=GREENT_TSC_HASH={:016x}", sources_hash(hash, "crates/greent-tsc/src"));
}

/// `hash` with the names and the contents of the files in `dir` and
/// Cargo.lock.
fn sources_hash(mut hash: u64, dir: &str) -> u64 {
    let mut sources = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(dir)];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a readable source directory") {
            let path = entry.expect("an entry of src/").path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                sources.push(path);
            }
        }
    }
    sources.sort();
    sources.push("Cargo.lock".into());
    for file in sources {
        let name = file.as_os_str().as_encoded_bytes().to_vec();
        // Cargo.lock is missing where greent is not built from its repository.
        let Ok(contents) = std::fs::read(&file) else { continue };
        for byte in name.into_iter().chain(contents) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}
