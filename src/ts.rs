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

/// Deepest nesting of brackets, or longest run of prefix operators, that
/// `strip` parses. swc's parser recurses on both and has no limit of its own;
/// past the stack it would abort the process.
const MAX_NESTING: usize = 1000;
/// The stack `strip` parses on: the guest's fiber stack is too small for
/// `MAX_NESTING` levels. Reserved, not committed, until used.
const STRIP_STACK: usize = 256 << 20;

/// JavaScript for `source`, or the error messages.
pub fn strip(filename: &str, source: &[u8]) -> Result<String, String> {
    let source = std::str::from_utf8(source).map_err(|e| format!("{filename}: not UTF-8: {e}"))?;
    if nesting(source) > MAX_NESTING {
        return Err(format!("{filename}: nested more than {MAX_NESTING} levels deep"));
    }
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("greent-strip-types".into())
            .stack_size(STRIP_STACK)
            .spawn_scoped(s, || strip_on_this_thread(filename, source))
            .map_err(|e| format!("{filename}: {e}"))?
            .join()
            .unwrap_or_else(|_| Err(format!("{filename}: the TypeScript parser failed")))
    })
}

/// The deeper of the bracket nesting (`(`, `[`, `{`, `${`) and the longest
/// run of prefix operators (`!`, `~`, `+`, `-`), outside strings and
/// comments. Brackets in regular expressions count too, which can only
/// make it larger.
fn nesting(source: &str) -> usize {
    enum In {
        Code,
        Str(u8),
        Template,
        LineComment,
        BlockComment,
    }
    let b = source.as_bytes();
    let (mut state, mut depth, mut deepest, mut run) = (In::Code, 0usize, 0usize, 0usize);
    // For each open `${`, the bracket depth to return to the template at.
    let mut templates: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        match state {
            In::Code => match c {
                b'/' if next == Some(b'/') => state = In::LineComment,
                b'/' if next == Some(b'*') => state = In::BlockComment,
                b'\'' | b'"' => state = In::Str(c),
                b'`' => state = In::Template,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b'}' => {
                    if templates.last() == Some(&depth) {
                        templates.pop();
                        state = In::Template;
                    }
                    depth = depth.saturating_sub(1);
                }
                b'!' | b'~' | b'+' | b'-' => {
                    run += 1;
                    deepest = deepest.max(run);
                }
                _ => {}
            },
            In::Str(q) => match c {
                b'\\' => i += 1,
                _ if c == q || c == b'\n' => state = In::Code,
                _ => {}
            },
            In::Template => match c {
                b'\\' => i += 1,
                b'`' => state = In::Code,
                b'$' if next == Some(b'{') => {
                    i += 1;
                    depth += 1;
                    templates.push(depth);
                    state = In::Code;
                }
                _ => {}
            },
            In::LineComment => {
                if c == b'\n' {
                    state = In::Code;
                }
            }
            In::BlockComment => {
                if c == b'*' && next == Some(b'/') {
                    i += 1;
                    state = In::Code;
                }
            }
        }
        if !matches!(c, b'!' | b'~' | b'+' | b'-' | b' ' | b'\t' | b'\n' | b'\r') {
            run = 0;
        }
        deepest = deepest.max(depth);
        i += 1;
    }
    deepest
}

fn strip_on_this_thread(filename: &str, source: &str) -> Result<String, String> {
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
pub struct Cache(Mutex<Entries>);

#[derive(Default)]
struct Entries {
    map: HashMap<(String, Vec<u8>), Arc<Result<String, String>>>,
    /// Bytes of names, sources and results kept.
    bytes: usize,
}

/// The cache starts over past this, so a guest that strips ever new sources
/// cannot grow the host's memory without bound.
const MAX_CACHE_BYTES: usize = 64 << 20;

impl Cache {
    pub fn strip(&self, filename: &str, source: Vec<u8>) -> Arc<Result<String, String>> {
        let key = (filename.to_owned(), source);
        if let Some(hit) = self.0.lock().unwrap().map.get(&key) {
            return hit.clone();
        }
        let result = Arc::new(strip(filename, &key.1));
        let size = key.0.len() + key.1.len() + result.as_ref().as_ref().map_or_else(String::len, String::len);
        let mut entries = self.0.lock().unwrap();
        if entries.bytes + size > MAX_CACHE_BYTES {
            entries.map.clear();
            entries.bytes = 0;
        }
        if size <= MAX_CACHE_BYTES && entries.map.insert(key, result.clone()).is_none() {
            entries.bytes += size;
        }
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
    fn deep_nesting_is_an_error() {
        let deep = format!("{}1", "(".repeat(super::MAX_NESTING + 1));
        assert!(strip("a.ts", deep.as_bytes()).unwrap_err().contains("nested more than"));
        let unary = format!("let x = {}1;", "!".repeat(super::MAX_NESTING + 1));
        assert!(strip("a.ts", unary.as_bytes()).unwrap_err().contains("nested more than"));
        // At the limit it parses, on the parser's own stack.
        let ok = format!("let x = {}1{};", "(".repeat(super::MAX_NESTING), ")".repeat(super::MAX_NESTING));
        assert!(strip("a.ts", ok.as_bytes()).is_ok());
        let ok = format!("let x = {}1;", "!".repeat(super::MAX_NESTING));
        assert!(strip("a.ts", ok.as_bytes()).is_ok());
    }

    #[test]
    fn brackets_in_strings_comments_and_templates_do_not_count() {
        let src = format!(
            "const s = '{0}';\n// {0}\n/* {0} */\nconst t = `{0}${{(1)}}{0}`;\n",
            "(".repeat(super::MAX_NESTING + 1)
        );
        assert!(strip("a.ts", src.as_bytes()).is_ok(), "{:?}", strip("a.ts", src.as_bytes()));
    }

    #[test]
    fn enum_is_an_error() {
        let err = strip("a.ts", b"enum E { A }\n").unwrap_err();
        assert!(err.contains("a.ts"), "{err}");
    }
}
