//! TypeScript for guests: the import `greent.strip_types` turns TypeScript into
//! JavaScript by replacing type annotations with whitespace (swc's strip-only
//! mode, as in Node.js), so lines and columns in errors stay those of the
//! TypeScript source. Syntax that needs code generated (`enum`, `namespace`
//! with values, parameter properties) is an error, as in Node.js.
//!
//! The host does this rather than a stripper in the guest, so that each JS
//! runtime (one per Worker) does not have to load one.

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use swc_common::{errors::Handler, sync::Lrc, SourceMap};
use swc_ts_fast_strip::{operate, Mode, Options};

pub const STRIP_TYPES: &str = "strip_types";

/// JavaScript for `source`, or the error messages.
pub fn strip(filename: &str, source: &[u8]) -> Result<String, String> {
    let source = std::str::from_utf8(source).map_err(|e| format!("{filename}: not UTF-8: {e}"))?;
    let cm: Lrc<SourceMap> = Default::default();
    let messages = Messages::default();
    let handler = Handler::with_emitter_writer(Box::new(messages.clone()), Some(cm.clone()));
    let options = Options { filename: Some(filename.into()), mode: Mode::StripOnly, ..Default::default() };
    operate(&cm, &handler, source.into(), options).map(|out| out.code).map_err(|e| {
        let messages = String::from_utf8_lossy(&messages.0.lock().unwrap()).into_owned();
        if messages.trim().is_empty() { format!("{filename}: {e}") } else { messages.trim_end().to_owned() }
    })
}

#[derive(Clone, Default)]
struct Messages(Arc<Mutex<Vec<u8>>>);

impl Write for Messages {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Results by file name and source, since every Worker that imports a module
/// loads it again.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<(String, Vec<u8>), Arc<Result<String, String>>>>);

impl Cache {
    pub fn strip(&self, filename: &str, source: Vec<u8>) -> Arc<Result<String, String>> {
        let key = (filename.to_owned(), source);
        if let Some(hit) = self.0.lock().unwrap().get(&key) {
            return hit.clone();
        }
        let result = Arc::new(strip(filename, &key.1));
        self.0.lock().unwrap().insert(key, result.clone());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::strip;

    #[test]
    fn keeps_positions() {
        let ts = "const n: number = 1;\nfunction f(a: string): void {}\n";
        let js = strip("a.ts", ts.as_bytes()).unwrap();
        assert_eq!(js.len(), ts.len());
        assert_eq!(js.lines().count(), 2);
        assert!(js.starts_with("const n         = 1;"));
    }

    #[test]
    fn enum_is_an_error() {
        let err = strip("a.ts", b"enum E { A }\n").unwrap_err();
        assert!(err.contains("a.ts"), "{err}");
    }
}
