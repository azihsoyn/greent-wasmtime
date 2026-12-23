//! `greent app.ts` and `greent app.js`: compiles the program with greent-tsc,
//! and keeps the module, or why there is none, in greent's cache directory
//! (`Options::cache`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

type Hash = [u8; 32];

/// The files a program was compiled from. One that was looked for and is not
/// there counts too: it would be imported if it were.
type Files = Vec<(PathBuf, Option<Hash>)>;

/// Whether `greent` compiles the file at `path` first.
pub fn is_source(path: &str) -> bool {
    matches!(Path::new(path).extension().and_then(|e| e.to_str()), Some("ts" | "mts" | "js" | "mjs" | "cjs"))
}

fn hash(bytes: &[u8]) -> Hash {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).into()
}

/// The WebAssembly module for the program in the file at `path`.
pub fn compile(path: &str, cache: bool) -> Result<Vec<u8>, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let entry = if cache { Entry::find(path, &source) } else { None };
    if let Some(wasm) = entry.as_ref().and_then(Entry::load) {
        return result(wasm);
    }
    let files = RefCell::new(Files::new());
    let made = greent_tsc::compile_with(path, &source, &|p| {
        let source = std::fs::read_to_string(p).ok();
        files.borrow_mut().push((p.to_path_buf(), source.as_ref().map(|s| hash(s.as_bytes()))));
        source
    });
    let made = made.unwrap_or_else(|e| [ERROR, e.as_bytes()].concat());
    if let Some(entry) = entry {
        entry.store(&files.into_inner(), &made);
    }
    result(made)
}

/// Starts the error message that is kept in place of a module.
const ERROR: &[u8] = b"error\0";

fn result(made: Vec<u8>) -> Result<Vec<u8>, String> {
    match made.strip_prefix(ERROR) {
        Some(e) => Err(String::from_utf8_lossy(e).into_owned()),
        None => Ok(made),
    }
}

/// The file for a program: the number of files it imports, each with its
/// path and hash, and the module.
struct Entry(PathBuf);

impl Entry {
    fn find(path: &str, source: &str) -> Option<Entry> {
        use sha2::Digest;
        // Imports are looked for from here.
        let path = std::path::absolute(path).ok()?;
        let mut key = sha2::Sha256::new();
        key.update(env!("GREENT_TSC_HASH"));
        key.update(path.as_os_str().as_encoded_bytes());
        key.update([0]);
        key.update(std::env::current_dir().ok()?.as_os_str().as_encoded_bytes());
        key.update([0]);
        key.update(source);
        let name: String = key.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Some(Entry(crate::embed::cache_dir()?.join(format!("{name}.tsc"))))
    }

    /// The module, if no file it was compiled from has changed.
    fn load(&self) -> Option<Vec<u8>> {
        let bytes = std::fs::read(&self.0).ok()?;
        let mut rest = bytes.as_slice();
        let count = number(&mut rest)?;
        for _ in 0..count {
            let len = number(&mut rest)?;
            let path = Path::new(std::str::from_utf8(rest.split_off(..len)?).ok()?);
            let there = *rest.split_off_first()? == 1;
            let was = rest.split_off(..32)?;
            let now = std::fs::read_to_string(path).ok();
            if now.is_some() != there || now.is_some_and(|s| hash(s.as_bytes()) != was) {
                return None;
            }
        }
        // The time of the last use, by which the cache removes the oldest.
        let _ = std::fs::File::options().write(true).open(&self.0).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        // The module's hash comes first: a file cut short is no entry.
        let was = rest.split_off(..32)?;
        (hash(rest) == was).then(|| rest.to_vec())
    }

    /// Best effort: a run goes on without the cache.
    fn store(&self, files: &Files, wasm: &[u8]) {
        let mut out = (files.len() as u32).to_le_bytes().to_vec();
        for (path, hash) in files {
            let Some(path) = path.to_str() else { return };
            out.extend((path.len() as u32).to_le_bytes());
            out.extend(path.as_bytes());
            out.push(u8::from(hash.is_some()));
            out.extend(hash.unwrap_or_default());
        }
        out.extend(hash(wasm));
        out.extend(wasm);
        let tmp = self.0.with_extension(format!("tmp{}", std::process::id()));
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&tmp, out))
                .and_then(|()| std::fs::rename(&tmp, &self.0));
        }
    }
}

fn number(rest: &mut &[u8]) -> Option<usize> {
    let bytes = rest.split_off(..4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
}
