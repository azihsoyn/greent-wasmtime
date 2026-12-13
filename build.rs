//! Gives compiled code (precompiled modules and the disk cache) a version that
//! changes with the Wasmtime patches: Wasmtime's own version stays the same
//! when a patch changes how it serializes a module.

fn main() {
    println!("cargo:rerun-if-changed=patches");
    let mut files: Vec<_> = std::fs::read_dir("patches")
        .expect("patches/")
        .map(|e| e.expect("an entry of patches/").path())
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

    println!("cargo:rerun-if-changed=src/shared_struct.wat");
    let wasm = wat::parse_file("src/shared_struct.wat").expect("src/shared_struct.wat");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("shared_struct.wasm"), wasm).expect("a writable OUT_DIR");
}
