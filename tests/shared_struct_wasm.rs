//! `src/shared_struct.wasm` is `src/shared_struct.wat` compiled. It is
//! checked in so embedders build greent without a WAT parser;
//! `GREENT_BLESS=1 cargo test --test shared_struct_wasm` writes it again.

#[test]
fn shared_struct_wasm_matches_its_wat() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let wasm = wat::parse_file(dir.join("shared_struct.wat")).unwrap();
    if std::env::var_os("GREENT_BLESS").is_some() {
        std::fs::write(dir.join("shared_struct.wasm"), &wasm).unwrap();
    }
    let checked_in = std::fs::read(dir.join("shared_struct.wasm")).unwrap_or_default();
    assert!(checked_in == wasm, "src/shared_struct.wasm is out of date: run GREENT_BLESS=1 cargo test --test shared_struct_wasm");
}
