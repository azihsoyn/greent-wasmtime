//! Names that JavaScript reads and that nothing declares: a program throws a
//! `ReferenceError` when it comes there. A name that Node has, and that is not
//! supported here, stays an error of the compiler.

use std::collections::{BTreeSet, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{Compiler, Func};

/// The global names of Node, those of a CommonJS module, and those of the
/// language that are no variables.
const NODE: &str = "Object Function Array Number parseFloat parseInt Infinity NaN undefined Boolean String Symbol Date Promise RegExp Error AggregateError EvalError RangeError \
    ReferenceError SyntaxError TypeError URIError globalThis JSON Math Intl ArrayBuffer Atomics Uint8Array Int8Array Uint16Array Int16Array Uint32Array Int32Array BigUint64Array \
    BigInt64Array Uint8ClampedArray Float32Array Float64Array DataView Map BigInt Set Iterator WeakMap WeakSet Proxy Reflect FinalizationRegistry WeakRef decodeURI \
    decodeURIComponent encodeURI encodeURIComponent escape unescape eval isFinite isNaN console process global Buffer clearImmediate setImmediate URL URLSearchParams \
    DOMException QuotaExceededError AbortController AbortSignal Event EventTarget CustomEvent TextEncoder TextDecoder TransformStream TransformStreamDefaultController \
    WritableStream WritableStreamDefaultController WritableStreamDefaultWriter ReadableStream ReadableStreamDefaultReader ReadableStreamBYOBReader ReadableStreamBYOBRequest \
    ReadableByteStreamController ReadableStreamDefaultController ByteLengthQueuingStrategy CountQueuingStrategy TextEncoderStream TextDecoderStream CompressionStream \
    DecompressionStream clearInterval clearTimeout setInterval setTimeout queueMicrotask structuredClone atob btoa BroadcastChannel MessageChannel MessagePort Blob File \
    Performance PerformanceEntry PerformanceMark PerformanceMeasure PerformanceObserver PerformanceObserverEntryList PerformanceResourceTiming performance URLPattern fetch \
    FormData Headers Request Response MessageEvent CloseEvent ErrorEvent WebSocket crypto Crypto CryptoKey SubtleCrypto Temporal SuppressedError DisposableStack \
    AsyncDisposableStack Float16Array SharedArrayBuffer WebAssembly Navigator navigator Storage localStorage sessionStorage EventSource \
    require module exports __filename __dirname arguments";

/// The names that expressions read, and those that anything declares.
#[derive(Default)]
struct Found {
    read: HashSet<String>,
    declared: HashSet<String>,
    stored: HashSet<String>,
}

impl Visit for Found {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                self.read.insert(i.sym.to_string());
            }
            ast::Expr::Fn(f) => self.declared.extend(f.ident.iter().map(|i| i.sym.to_string())),
            ast::Expr::Class(c) => self.declared.extend(c.ident.iter().map(|i| i.sym.to_string())),
            _ => {}
        }
        e.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declared.insert(i.sym.to_string());
        i.visit_children_with(self);
    }
    /// `{ a }` and `{ a = 1 }`
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared.insert(p.key.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        // `x += 1` reads it first.
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left else { return a.visit_children_with(self) };
        if a.op == ast::AssignOp::Assign {
            self.stored.insert(i.sym.to_string());
        }
        a.right.visit_with(self);
    }
    fn visit_decl(&mut self, d: &ast::Decl) {
        let name = match d {
            ast::Decl::Fn(f) => Some(&f.ident),
            ast::Decl::Class(c) => Some(&c.ident),
            ast::Decl::TsEnum(e) => Some(&e.id),
            _ => None,
        };
        self.declared.extend(name.map(|i| i.sym.to_string()));
        d.visit_children_with(self);
    }
}

/// The names that `x = 1` stores in and that nothing declares.
pub(super) fn only_stored(stmts: &[ast::Stmt]) -> BTreeSet<String> {
    let mut found = Found::default();
    stmts.visit_with(&mut found);
    let Found { declared, stored, .. } = found;
    stored.into_iter().filter(|n| !declared.contains(n) && !of_node(n)).collect()
}

/// Whether Node has this name.
pub(super) fn of_node(name: &str) -> bool {
    NODE.split_whitespace().any(|n| n == name)
}

/// The names that these files declare anywhere.
pub(super) fn declared(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    let mut found = Found::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.declared
}

/// The names that `module` declares anywhere.
pub(super) fn declared_in(module: &ast::Module) -> HashSet<String> {
    let mut found = Found::default();
    module.visit_with(&mut found);
    found.declared
}

/// The names that `module` reads and does not declare anywhere, also not in
/// another function, without those of Node and of this compiler.
pub(super) fn names(module: &ast::Module) -> HashSet<String> {
    let mut found = Found::default();
    module.visit_with(&mut found);
    // Node has these only since a while: programs ask for them in a `try`.
    let node: HashSet<&str> = NODE.split_whitespace().filter(|n| !matches!(*n, "localStorage" | "sessionStorage" | "navigator")).collect();
    let Found { read, declared, stored } = found;
    read.into_iter().filter(|n| !declared.contains(n) && !stored.contains(n) && !node.contains(&**n) && !n.starts_with("__") && !n.contains(['%', '@', '$', '.'])).collect()
}

impl Compiler<'_> {
    /// Whether nothing has this name, and the code is JavaScript or asks for
    /// it with `typeof`.
    pub(super) fn is_absent(&self, func: &Func, name: &str) -> bool {
        if self.absent.borrow().contains(name) {
            return true;
        }
        self.loose_arrays(func) && self.nowhere.contains(name) && self.is_unknown_name(func, name)
    }
}
