//! The common base of JavaScript (docs/20-javascript-base.md): classes, and
//! functions that are constructors, as calls of the library that do what the
//! specification says. This works on the text of a file, before any other
//! pass. The library's part are the lines that start with `//%5 `.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::open_functions::OPEN;

thread_local!(static ON: Cell<bool> = Cell::new(std::env::var("GREENT_TSC_BASE").map_or(true, |v| v != "false")));

/// Whether files of JavaScript go through this. `GREENT_TSC_BASE=false` turns
/// it off, to compare.
pub(super) fn on() -> bool {
    ON.get()
}

thread_local!(static FILES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

/// What a function or class was before it was rewritten, if `text` has the
/// comment that `Base::mark` puts in it.
pub(super) fn original(text: &str) -> Option<String> {
    let (_, rest) = text.split_once(MARK)?;
    let mut numbers = rest.split_once("*/")?.0.split(':').map(|n| n.parse::<usize>().ok());
    let (file, lo, hi) = (numbers.next()??, numbers.next()??, numbers.next()??);
    FILES.with_borrow(|f| f.get(file)?.get(lo..hi).map(str::to_string))
}

/// Classes of the language that stay what they are in `new` and `instanceof`.
const NATIVE: [&str; 65] = [
    "Object", "Function", "Array", "Map", "Set", "WeakMap", "WeakSet", "WeakRef", "FinalizationRegistry", "Promise", "Proxy", "Date", "RegExp", "String", "Number", "Boolean", "Symbol", "BigInt", "Error",
    "TypeError", "RangeError", "SyntaxError", "ReferenceError", "EvalError", "URIError", "AggregateError", "ArrayBuffer", "SharedArrayBuffer", "DataView", "Int8Array", "Uint8Array", "Uint8ClampedArray",
    "Int16Array", "Uint16Array", "Int32Array", "Uint32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array", "TextEncoder", "TextDecoder", "URL", "URLSearchParams", "AbortController",
    "AbortSignal", "Event", "EventTarget", "Worker", "Buffer", "Intl", "Iterator", "Headers", "Blob", "MessageChannel", "BroadcastChannel", "Reflect", "Math", "JSON", "Atomics", "WebAssembly", "performance", "DOMException", "QuotaExceededError", "CustomEvent",
];
pub(super) fn is_native(name: &str) -> bool {
    NATIVE.contains(&name)
}

/// Those whose instances can have a prototype of the program.
const EXTENDED: [&str; 15] = ["String", "Number", "Boolean", "DOMException", "Map", "Set", "Promise", "EventTarget", "Event", "WeakMap", "Date", "RegExp", "Array", "Error", "AggregateError"];
/// The methods of Node's classes that a program can replace in its own.
const OF_EMITTERS: [&str; 8] = ["on", "once", "off", "emit", "addListener", "removeListener", "removeAllListeners", "listenerCount"];
const OF_STREAMS: [&str; 15] = ["push", "write", "end", "destroy", "pipe", "unpipe", "read", "pause", "resume", "_read", "_write", "_writev", "_transform", "_flush", "_final"];

/// What the name of a class ends with whose instances can have a prototype of
/// the program.
const BRIDGE: &str = "$b";
const MARK: &str = "/*%s";

pub(super) fn is_bridge(class: &str) -> bool {
    on() && plain_name(class).ends_with(BRIDGE)
}

/// `X$b` of `X$b$m3`, which it is in another file.
fn plain_name(class: &str) -> &str {
    let name = class.trim_end_matches(|c: char| c.is_ascii_digit());
    name.strip_suffix("$m").filter(|_| name.len() < class.len()).unwrap_or(class)
}

/// Leaves one bridge for each class of the language. Each file has its own.
pub(super) fn once(files: &mut [Vec<ast::Stmt>]) {
    if !on() {
        return;
    }
    struct Renamed<'g>(&'g HashMap<String, String>);
    impl VisitMut for Renamed<'_> {
        fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
            if let Some(kept) = self.0.get(&*i.sym) {
                i.sym = kept.as_str().into();
            }
        }
    }
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut gone = HashMap::new();
    for s in files.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let of = plain_name(&c.ident.sym).strip_suffix(BRIDGE).filter(|of| EXTENDED.contains(of) || of.ends_with("Error"));
        let parent = c.class.super_class.as_deref().and_then(|p| p.as_ident()).map(|p| &*p.sym);
        let Some(of) = of.filter(|_| of == parent) else { continue };
        let own = c.ident.sym.to_string();
        match seen.get(of) {
            Some(kept) => _ = gone.insert(own, kept.clone()),
            None => _ = seen.insert(of.into(), own),
        }
    }
    let gives = |s: &ast::Stmt| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => gone.contains_key(&*c.ident.sym),
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__baseOf")) && matches!(c.args.get(1).map(|a| &*a.expr), Some(ast::Expr::Ident(i)) if gone.contains_key(&*i.sym))),
        _ => false,
    };
    files.iter_mut().for_each(|f| f.retain(|s| !gives(s)));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Renamed(&gone)));
}

/// The parameters that such a method has in Node's class.
fn parameters(method: &str) -> &'static str {
    match method {
        "emit" | "removeAllListeners" => "...a",
        "pause" | "resume" => "",
        "read" | "unpipe" | "destroy" | "_read" | "_flush" | "_final" => "a",
        "write" | "end" | "_write" | "_transform" => "a, b, c",
        _ => "a, b",
    }
}

/// What the code around a place is in.
#[derive(Clone, Default)]
struct Around {
    /// The object whose prototype `super` looks in.
    home: Option<String>,
    is_static: bool,
    /// The variable with `this`, in the constructor of a class with a parent.
    this: Option<String>,
    /// The variable with `new.target`.
    target: Option<String>,
    /// In such a constructor: its class, and the function that makes the
    /// fields.
    class: String,
    fields: Option<String>,
    /// Directly in it, where `return` has to give `this`.
    derived: bool,
    /// In arguments, whose object literals can get more properties where
    /// nothing says so here: they are tables.
    tables: bool,
}

#[derive(Default)]
struct Names {
    declared: HashSet<String>,
    /// Functions that `new`, `instanceof` or `.prototype` is used with.
    made: HashSet<String>,
    /// Variables with a class or module of `events` or `stream`, and what
    /// gives the same.
    of_node: HashMap<String, Node>,
    /// Parameters that get one: `(function (_super) { ... }(stream.Transform))`.
    given_node: HashSet<String>,
    /// Classes of the language that are passed on.
    values: HashSet<String>,
    /// Constants that are `String`, `Number` or `Boolean`, which only `new`
    /// with that name makes objects of.
    aliases: HashMap<String, String>,
    /// Where literals begin that get more properties (`more_given.rs`).
    more_given: HashSet<u32>,
    /// Whether the file has an `inherits` of its own.
    inherits: bool,
}

/// Whether `visit` comes to the name `name`.
fn names(name: &str, visit: impl FnOnce(&mut Uses<'_>)) -> bool {
    let mut uses = Uses(name, false);
    visit(&mut uses);
    uses.1
}

struct Uses<'n>(&'n str, bool);

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 |= *i.sym == *self.0;
    }
}

/// Where `name = x` begins in a class with that name, which throws.
struct Stores<'n>(&'n str, Vec<BytePos>);

impl Visit for Stores<'_> {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if *i.id.sym == *self.0) {
            self.1.push(a.span.lo);
        }
        a.visit_children_with(self);
    }
}

/// Where each name is first.
#[derive(Default)]
struct First(HashMap<String, BytePos>);

impl Visit for First {
    fn visit_ident(&mut self, i: &ast::Ident) {
        let at = self.0.entry(i.sym.to_string()).or_insert(i.span.lo);
        *at = i.span.lo.min(*at);
    }
}

/// Whether something declares the name.
struct Hides<'n>(&'n str, bool);

impl Visit for Hides<'_> {
    // `name = x` declares nothing.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
            t.visit_children_with(self);
        }
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.1 |= *i.id.sym == *self.0;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.1 |= *p.key.id.sym == *self.0;
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.1 |= *f.ident.sym == *self.0;
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.1 |= *c.ident.sym == *self.0;
        c.visit_children_with(self);
    }
}

fn is_prototype(m: &ast::MemberExpr) -> bool {
    matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")
}

/// A class of `events` or `stream`: what gives it, and its name.
#[derive(Clone)]
struct Node {
    text: String,
    kind: String,
}

/// What gives the same as `e` if that is `require("events")`, a member of it,
/// or what a bundler makes of it.
fn of_node(e: &ast::Expr, known: &HashMap<String, Node>) -> Option<Node> {
    match super::strip(e) {
        ast::Expr::Ident(i) => known.get(&*i.sym).cloned(),
        ast::Expr::Member(m) => {
            let (of, ast::MemberProp::Ident(p)) = (of_node(&m.obj, known)?, &m.prop) else { return None };
            Some(if &*p.sym == "default" { of } else { of.member(&p.sym) })
        }
        ast::Expr::Call(c) => {
            let (ast::Callee::Expr(f), Some(a)) = (&c.callee, c.args.first()) else { return None };
            let f = super::strip(f).as_ident()?;
            match &*a.expr {
                ast::Expr::Lit(ast::Lit::Str(s)) if &*f.sym == "require" && of_node_name(&s.value.to_string_lossy()) => Some(module(format!("require({})", quoted(&s.value.to_string_lossy())), &s.value.to_string_lossy())),
                a if ["__import", "__toESM", "nterop"].iter().any(|n| f.sym.contains(n)) => of_node(a, known),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What the parameters of a function that is called where it is get.
fn given(c: &ast::CallExpr) -> Vec<(&str, &ast::Expr)> {
    let ast::Callee::Expr(f) = &c.callee else { return Vec::new() };
    let params: Vec<&ast::Pat> = match super::strip(f) {
        ast::Expr::Fn(f) => f.function.params.iter().map(|p| &p.pat).collect(),
        ast::Expr::Arrow(f) => f.params.iter().collect(),
        _ => return Vec::new(),
    };
    params.into_iter().zip(c.args.iter().take_while(|a| a.spread.is_none())).filter_map(|(p, a)| Some((&*p.as_ident()?.id.sym, &*a.expr))).collect()
}

/// What the module itself is.
fn module(text: String, spec: &str) -> Node {
    Node { text, kind: if spec.ends_with("stream") { "Stream" } else if spec.ends_with("zlib") { "zlib" } else { "EventEmitter" }.into() }
}

impl Node {
    fn member(&self, name: &str) -> Node {
        Node { text: format!("{}.{name}", self.text), kind: name.into() }
    }
    /// The methods that a program can replace, if it is one of the classes.
    fn methods(&self) -> Option<Vec<&'static str>> {
        let more = match &*self.kind {
            "EventEmitter" => "",
            "Stream" => "pipe",
            "Readable" => "push pipe unpipe read pause resume destroy _read",
            "Writable" => "write end destroy _write _writev _final",
            "Duplex" => "push pipe unpipe read pause resume destroy _read write end _write _writev _final",
            "Transform" | "PassThrough" | "Gzip" | "Gunzip" | "Deflate" | "Inflate" | "DeflateRaw" | "InflateRaw" | "Unzip" => "push pipe unpipe read pause resume destroy _read write end _write _writev _final _transform _flush",
            _ => return None,
        };
        Some(OF_EMITTERS.into_iter().chain(more.split_whitespace()).collect())
    }
}

fn of_node_name(spec: &str) -> bool {
    matches!(spec.strip_prefix("node:").unwrap_or(spec), "events" | "stream" | "zlib")
}

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declared.insert(i.id.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared.insert(p.key.id.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.declared.insert(f.ident.sym.to_string());
        self.inherits |= &*f.ident.sym == "inherits";
        f.visit_children_with(self);
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        self.inherits |= super::objects::prop_name(&m.key).as_deref() == Some("inherits");
        m.visit_children_with(self);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        self.inherits |= super::objects::prop_name(&p.key).as_deref() == Some("inherits") && matches!(super::strip(&p.value), ast::Expr::Fn(_) | ast::Expr::Arrow(_));
        p.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.declared.extend(f.ident.iter().map(|i| i.sym.to_string()));
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.declared.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        self.declared.extend(c.ident.iter().map(|i| i.sym.to_string()));
        c.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        for (p, e) in given(c) {
            if of_node(e, &self.of_node).is_some_and(|n| n.methods().is_some()) {
                self.given_node.insert(p.to_string());
            }
        }
        c.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, d: &ast::ImportDecl) {
        for s in &d.specifiers {
            let local = s.local().sym.to_string();
            if of_node_name(&d.src.value.to_string_lossy()) {
                let spec = d.src.value.to_string_lossy();
                let mut of = module(local.clone(), &spec);
                if let ast::ImportSpecifier::Named(n) = s {
                    of.kind = match &n.imported {
                        Some(ast::ModuleExportName::Ident(i)) if &*i.sym != "default" => i.sym.to_string(),
                        Some(_) => of.kind,
                        None => local.clone(),
                    };
                }
                self.of_node.insert(local.clone(), of);
            }
            self.declared.insert(local);
        }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Ident(of))) = (&d.name, d.init.as_deref()) {
            if matches!(&*of.sym, "String" | "Number" | "Boolean") {
                self.aliases.insert(i.id.sym.to_string(), of.sym.to_string());
            }
        }
        // `const { from } = Array` does not pass it on.
        if d.name.is_object() && d.init.as_deref().is_some_and(|e| e.is_ident()) && d.init.as_deref().and_then(|e| of_node(e, &self.of_node)).is_none() {
            return d.name.visit_with(self);
        }
        if let Some(of) = d.init.as_deref().and_then(|e| of_node(e, &self.of_node)) {
            match &d.name {
                ast::Pat::Ident(i) => _ = self.of_node.insert(i.id.sym.to_string(), of),
                ast::Pat::Object(o) => {
                    for p in &o.props {
                        match p {
                            ast::ObjectPatProp::Assign(a) => _ = self.of_node.insert(a.key.id.sym.to_string(), of.member(&a.key.id.sym)),
                            ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key: ast::PropName::Ident(k), value }) => {
                                if let ast::Pat::Ident(i) = &**value {
                                    self.of_node.insert(i.id.sym.to_string(), of.member(&k.sym));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        d.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        match super::strip(&n.callee) {
            ast::Expr::Ident(i) => _ = self.made.insert(i.sym.to_string()),
            f => f.visit_with(self),
        }
        n.args.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        use ast::BinaryOp as O;
        if b.op == O::InstanceOf {
            self.made.extend(super::strip(&b.right).as_ident().map(|i| i.sym.to_string()));
        }
        // Comparing does not pass it on.
        let compares = matches!(b.op, O::InstanceOf | O::EqEq | O::NotEq | O::EqEqEq | O::NotEqEq | O::In);
        for e in [&b.left, &b.right] {
            if !compares || !super::strip(e).is_ident() {
                e.visit_with(self);
            }
        }
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if !u.arg.is_ident() {
            u.arg.visit_with(self);
        }
    }
    fn visit_callee(&mut self, c: &ast::Callee) {
        if !matches!(c, ast::Callee::Expr(f) if super::strip(f).is_ident()) {
            c.visit_children_with(self);
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) if EXTENDED.contains(&&*i.sym) => _ = self.values.insert(i.sym.to_string()),
            // `globalThis.Event`
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if obj.is_ident_ref_to("globalThis") && EXTENDED.contains(&&*p.sym) => _ = self.values.insert(format!("globalThis.{}", p.sym)),
            e => e.visit_children_with(self),
        }
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if is_prototype(m) {
            self.made.extend(super::strip(&m.obj).as_ident().map(|i| i.sym.to_string()));
        }
        if !super::strip(&m.obj).is_ident() {
            m.obj.visit_with(self);
        }
        m.prop.visit_with(self);
    }
}

/// Whether a function uses `this` or `new.target` itself.
#[derive(Default)]
struct Own {
    this: bool,
    target: bool,
}

impl Visit for Own {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, c: &ast::Class) {
        c.super_class.visit_with(self);
    }
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }
    fn visit_meta_prop_expr(&mut self, m: &ast::MetaPropExpr) {
        self.target |= m.kind == ast::MetaPropKind::NewTarget;
    }
}

struct Base<'s> {
    /// Its place in `FILES`.
    file: usize,
    /// Whether a class extends `Iterator`.
    iterators: std::cell::Cell<bool>,
    /// The classes that stay classes.
    kept: HashSet<String>,
    kept_at: Vec<Span>,
    source: &'s str,
    start: BytePos,
    names: Names,
    count: Cell<usize>,
    /// For each class of the language or of Node that the program extends: its
    /// text, and a class whose instances can have another prototype.
    bridges: RefCell<Vec<(String, String)>>,
    /// Where classes store in their own names.
    constant: RefCell<HashSet<BytePos>>,
    /// Where each name is first.
    first: HashMap<String, BytePos>,
}

/// Replaces what is special in a piece of the program.
struct Pieces<'b, 's> {
    base: &'b Base<'s>,
    around: Around,
    /// A name for a class or function that has none.
    name: Option<String>,
    /// A member that is called, changed or deleted, not read.
    target: Option<Span>,
    found: Vec<(BytePos, BytePos, String)>,
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.encode_utf16() {
        match char::from_u32(u32::from(c)) {
            Some(c) if c.is_ascii() && !c.is_ascii_control() && !matches!(c, '"' | '\\') => out.push(c),
            _ => out += &format!("\\u{c:04x}"),
        }
    }
    out + "\""
}

enum Key<'k> {
    Public(&'k ast::PropName),
    Private(&'k ast::PrivateName),
}

impl Key<'_> {
    /// The name that a function without one gets.
    fn name(&self) -> Option<String> {
        match self {
            Key::Public(k) => super::objects::prop_name(k),
            Key::Private(k) => Some(format!("#{}", k.name)),
        }
    }
}

/// A class in pieces: what comes before its function, the function, and what
/// comes after.
struct Made {
    name: String,
    before: String,
    function: String,
    after: String,
}

impl Base<'_> {
    fn slice(&self, lo: BytePos, hi: BytePos) -> &str {
        &self.source[(lo - self.start).0 as usize..(hi - self.start).0 as usize]
    }
    fn of(&self, s: Span) -> &str {
        self.slice(s.lo, s.hi)
    }
    fn number(&self) -> usize {
        self.count.set(self.count.get() + 1);
        self.count.get()
    }
    /// Whether `e` is the language's `name`.
    fn global(&self, e: &ast::Expr, name: &str) -> bool {
        e.is_ident_ref_to(name) && !self.names.declared.contains(name)
    }
    fn native(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if NATIVE.contains(&&*i.sym) && !self.names.declared.contains(&*i.sym)) || matches!(super::strip(e), ast::Expr::Member(m) if self.global(&m.obj, "Intl"))
    }

    /// One of Node's classes that is missing here (`unions.rs`).
    fn missing(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if super::unions::MISSING.contains(&&*i.sym) && !self.names.declared.contains(&*i.sym))
    }

    fn in_kept(&self, span: Span) -> bool {
        self.kept_at.iter().any(|k| k.lo <= span.lo && span.hi <= k.hi)
    }

    fn keeps(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if self.kept.contains(&*i.sym))
    }

    fn alias(&self, e: &ast::Expr) -> Option<&str> {
        let i = super::strip(e).as_ident()?;
        self.names.aliases.get(&*i.sym).map(|n| n.as_str()).filter(|n| !self.names.declared.contains(*n))
    }

    /// `Object.prototype.toString` and the like, as what every object has.
    fn of_all(&self, e: &ast::Expr) -> Option<String> {
        let (c, name) = of_prototype(e)?;
        (self.global(c, "Object") && matches!(name, "toString" | "valueOf" | "hasOwnProperty" | "propertyIsEnumerable" | "toLocaleString" | "isPrototypeOf")).then(|| format!("__ofAll({})", quoted(name)))
    }

    /// `found` put in place of what it replaces in a part of the source.
    fn splice(&self, span: Span, mut found: Vec<(BytePos, BytePos, String)>) -> String {
        found.sort_by_key(|f| f.0);
        let (mut out, mut at) = (String::new(), span.lo);
        for (lo, hi, text) in found {
            if lo < at {
                continue;
            }
            out += self.slice(at, lo);
            out += &text;
            at = hi;
        }
        out + self.slice(at, span.hi)
    }

    fn pieces(&self, around: &Around) -> Pieces<'_, '_> {
        Pieces { base: self, around: around.clone(), name: None, target: None, found: Vec::new() }
    }
    fn expr(&self, e: &ast::Expr, around: &Around) -> String {
        self.named(e, around, None)
    }
    /// Whether `e` is `Object.getPrototypeOf(async function* () {})`, or that
    /// of a generator that is not async.
    fn above_generators(&self, e: &ast::Expr) -> Option<bool> {
        let ast::Expr::Call(c) = super::strip(e) else { return None };
        let (true, [ast::ExprOrSpread { spread: None, expr }]) = (super::is_member(&c.callee, "Object", "getPrototypeOf"), &c.args[..]) else { return None };
        match super::strip(expr) {
            ast::Expr::Fn(f) if f.function.is_generator => Some(f.function.is_async),
            _ => None,
        }
    }
    /// The same where a class or function without a name gets `name`.
    fn named(&self, e: &ast::Expr, around: &Around, name: Option<String>) -> String {
        let mut p = self.pieces(around);
        p.name = name;
        p.visit_expr(e);
        self.splice(e.span(), p.found)
    }
    fn list(&self, args: &[ast::ExprOrSpread], around: &Around) -> String {
        let around = Around { tables: true, ..around.clone() };
        args.iter().map(|a| format!("{}{}", if a.spread.is_some() { "..." } else { "" }, self.expr(&a.expr, &around))).collect::<Vec<_>>().join(", ")
    }
    fn pats<'p>(&self, ps: impl Iterator<Item = &'p ast::Pat>, around: &Around) -> String {
        let one = |p: &ast::Pat| {
            let mut pieces = self.pieces(around);
            p.visit_with(&mut pieces);
            self.splice(p.span(), pieces.found)
        };
        ps.map(one).collect::<Vec<_>>().join(", ")
    }
    /// The body of a function without its braces.
    fn inside(&self, span: Span, stmts: &[ast::Stmt], around: &Around) -> String {
        let mut p = self.pieces(around);
        stmts.visit_with(&mut p);
        let text = self.splice(span, p.found);
        text[1..text.len() - 1].to_string()
    }
    /// A comment that says where the text of a function was.
    fn mark(&self, span: Span) -> String {
        format!("{MARK}{}:{}:{}*/", self.file, (span.lo - self.start).0, (span.hi - self.start).0)
    }
    fn method(&self, f: &ast::Function, span: Span, around: &Around) -> String {
        let Some(b) = &f.body else { return "undefined".into() };
        let params = self.pats(f.params.iter().map(|p| &p.pat), around);
        format!("{}function {}({params}) {{{} {} }}", if f.is_async { "async " } else { "" }, if f.is_generator { "*" } else { "" }, self.mark(span), self.inside(b.span, &b.stmts, around))
    }

    /// If the instances of `e` can have a prototype of the program: what gives
    /// the same as `e` anywhere in the file.
    fn can_bridge(&self, e: &ast::Expr) -> Option<Node> {
        match super::strip(e) {
            ast::Expr::Ident(i) if self.native(e) => (EXTENDED.contains(&&*i.sym) || i.sym.ends_with("Error") || i.sym.ends_with("Array") && self.source.contains(&format!("extends {}", i.sym))).then(|| Node { text: i.sym.to_string(), kind: String::new() }),
            e => of_node(e, &self.names.of_node).filter(|n| n.methods().is_some()),
        }
    }
    fn bridge(&self, e: &ast::Expr) {
        if let Some(of) = self.can_bridge(e) {
            self.bridge_of(of);
        }
    }
    fn bridge_of(&self, of: Node) {
        let text = of.text.clone();
        if self.bridges.borrow().iter().any(|b| b.0 == text) {
            return;
        }
        let name: String = text.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '$' }).chain(BRIDGE.chars()).collect();
        let mut methods = String::new();
        if let Some(all) = of.methods() {
            // Other files can replace the others, too. What starts with `_` is
            // only there if something defines it.
            for m in all.into_iter().filter(|m| !m.starts_with('_') || self.source.contains(*m)) {
                let params = parameters(m);
                let given = if params.starts_with("...") { format!("{}", params.trim_start_matches('.')) } else { format!("[{params}]") };
                // The program gives them what it likes: its first use says nothing.
                let typed = if params.is_empty() || params.starts_with("...") { params.to_string() } else { params.split(", ").map(|p| format!("{p}: any")).collect::<Vec<_>>().join(", ") };
                methods += &format!(" {m}({typed}) {{ return __overHere(this, \"{m}\") ? __overCall(this, \"{m}\", {given}) : super.{m}({params}); }} {m}$own({typed}) {{ return super.{m}({params}); }}");
            }
        }
        if text == "Array" {
            // These make a list of the same class.
            for (m, params) in [("map", "f"), ("filter", "f"), ("slice", "from, to"), ("concat", "...a"), ("flatMap", "f")] {
                let typed = params.replace("from, to", "from?: number, to?: number");
                methods += &format!(" {m}({typed}) {{ return __alike(this, super.{m}({params})); }}");
            }
        }
        let global = text.trim_start_matches("globalThis.");
        if global == "Promise" {
            methods += " then<U = any, V = U>(f?: ((value: any) => U | Promise<U>) | null, g?: ((reason: any) => V | Promise<V>) | null): Promise<U | V> { const made: any = __thenAs(this, f, g, (a: any, b: any): any => super.then<any, any>(a, b)); return made; } catch<V>(g?: ((reason: any) => V | Promise<V>) | null): Promise<any> { const made: any = __callThen(this, undefined, g); return made; } finally(f?: (() => unknown) | null): Promise<any> { const made: any = __finallyAs(this, f); return made; }";
        }
        // `new String(x)` and the like are objects of `library.ts` (`wrappers.rs`).
        let wrapped = match global {
            "String" => Some(("__WrappedText", "a.length === 0 ? \"\" : String(a[0])")),
            "Number" => Some(("__WrappedNumber", "a.length === 0 ? 0 : Number(a[0])")),
            "Boolean" => Some(("__Wrapped", "Boolean(a[0])")),
            _ => None,
        };
        let above = if global == "Promise" { "Promise<any>" } else if let Some(w) = wrapped { w.0 } else { &text };
        // What a collection is filled with can be of any type.
        let filled = match global {
            "Map" | "WeakMap" => "if (a[0] !== undefined && a[0] !== null) for (const e of a[0]) super.set(e[0], e[1]); ",
            "Set" => "if (a[0] !== undefined && a[0] !== null) for (const e of a[0]) super.add(e); ",
            _ => "",
        };
        let given = if let Some(w) = wrapped { w.1 } else if global == "Promise" { "a[0]" } else if filled.is_empty() { "...a" } else { "" };
        // Objects that are no instances of the class can have its prototype, too.
        let plain = if of.kind == "EventEmitter" && ["prototype", "setPrototypeOf"].iter().any(|n| self.source.contains(n)) { format!(", {text}.prototype") } else { String::new() };
        // The store makes the class one whose instances have a table.
        let class = format!("class {name} extends {above} {{ constructor(...a) {{ super({given}); {filled}if (a[0] === __takeThis) this[a[1]] = 1; }}{methods} }}\n__baseOf({text}, {name}{plain});\n");
        self.bridges.borrow_mut().push((text, class));
    }
    /// `C.prototype` of a class of the language, where a known one would be made
    /// into something else.
    fn prototype_value(&self, e: &ast::Expr) -> Option<String> {
        match super::strip(e) {
            ast::Expr::Member(m) if is_prototype(m) && self.native(&m.obj) => Some(format!("__itself({})", self.of(m.span))),
            _ => None,
        }
    }

    fn class(&self, c: &ast::Class, name: Option<&str>, title: &str, around: &Around) -> Made {
        let k = self.number();
        let (proto, fields, target, this) = (format!("p${k}"), format!("i${k}"), format!("nt${k}"), format!("t${k}"));
        let own = name.map_or(format!("C${k}"), str::to_string);
        let inner = Around { home: Some(proto.clone()), ..Around::default() };
        let of_class = Around { home: Some(own.clone()), is_static: true, ..Around::default() };
        let (mut before, mut after, mut init) = (String::new(), String::new(), String::new());
        // Static fields and blocks run when all methods are there.
        let mut statics = String::new();
        let mut constructor = None;
        if let Some(n) = name {
            let (mut stores, mut hides) = (Stores(n, Vec::new()), Hides(n, false));
            c.visit_with(&mut stores);
            if !stores.1.is_empty() {
                c.visit_with(&mut hides);
                self.constant.borrow_mut().extend(stores.1.into_iter().filter(|_| !hides.1));
            }
        }
        // Names are computed once, also those of fields.
        let key = |k: &Key, before: Option<&mut String>| match k {
            Key::Private(k) => quoted(&format!("#{}", k.name)),
            Key::Public(ast::PropName::Computed(c)) => match before {
                Some(before) => {
                    let name = format!("{fields}k{}", c.span.lo.0);
                    *before += &format!("const {name} = {};\n", self.expr(&c.expr, around));
                    name
                }
                None => self.expr(&c.expr, around),
            },
            Key::Public(k) => super::objects::prop_name(k).map_or_else(|| self.of(k.span()).into(), |k| quoted(&k)),
        };
        for m in &c.body {
            let (k, value, is_static) = match m {
                ast::ClassMember::Constructor(c) if c.body.is_some() => {
                    constructor = Some(c);
                    continue;
                }
                ast::ClassMember::Method(ast::ClassMethod { function, kind, is_static, .. }) | ast::ClassMember::PrivateMethod(ast::PrivateMethod { function, kind, is_static, .. }) => {
                    let k = match m {
                        ast::ClassMember::Method(m) => Key::Public(&m.key),
                        ast::ClassMember::PrivateMethod(m) => Key::Private(&m.key),
                        _ => unreachable!(),
                    };
                    let (on, within) = if *is_static { (&own, &of_class) } else { (&proto, &inner) };
                    let kind = match kind {
                        ast::MethodKind::Method => 0,
                        ast::MethodKind::Getter => 1,
                        ast::MethodKind::Setter => 2,
                    };
                    after += &format!("__member({on}, {}, {kind}, {});\n", key(&k, None), self.method(function, m.span(), within));
                    continue;
                }
                ast::ClassMember::StaticBlock(b) => {
                    statics += &format!("__callThis(function () {{ {} }}, {own}, []);\n", self.inside(b.body.span, &b.body.stmts, &of_class));
                    continue;
                }
                ast::ClassMember::ClassProp(p) => (Key::Public(&p.key), &p.value, p.is_static),
                ast::ClassMember::PrivateProp(p) => (Key::Private(&p.key), &p.value, p.is_static),
                _ => continue,
            };
            let kind = if matches!(k, Key::Private(_)) { 3 } else { 4 };
            let value = |within: &Around| value.as_ref().map_or("undefined".into(), |v| self.named(v, within, k.name()));
            if is_static {
                statics += &format!("__member({own}, {}, {kind}, __callThis(function () {{ return {}; }}, {own}, []));\n", key(&k, None), value(&of_class));
            } else {
                init += &format!("__member(this, {}, {kind}, {}); ", key(&k, Some(&mut before)), value(&inner));
            }
        }
        after += &statics;
        if !init.is_empty() {
            before += &format!("const {fields} = function () {{ {init}}};\n");
        }
        // A function can be called before its statement, but a class cannot.
        let early = name.filter(|n| self.first.get(*n).is_some_and(|at| *at < c.span.lo));
        let ready = early.map_or(String::new(), |n| {
            after.insert_str(0, &format!("var r${k} = true;\n"));
            format!(" if (r${k} !== true) throw new ReferenceError({});", quoted(&format!("Cannot access '{n}' before initialization")))
        });
        let need = format!("{}{};{ready} const {target} = __takeTarget(); if ({target} === undefined) throw new TypeError({});", self.mark(c.span), quoted(OPEN), quoted(&format!("Class constructor {title} cannot be invoked without 'new'")));
        let run = |this: &str| if init.is_empty() { String::new() } else { format!(" __callThis({fields}, {this}, []);") };
        let params = |c: &ast::Constructor, within: &Around| {
            let pats = c.params.iter().filter_map(|p| match p {
                ast::ParamOrTsParamProp::Param(p) => Some(&p.pat),
                _ => None,
            });
            self.pats(pats, within)
        };
        let body = |c: &ast::Constructor, within: &Around| c.body.as_ref().map_or(String::new(), |b| self.inside(b.span, &b.stmts, within));
        let function = match (c.super_class.is_some(), constructor) {
            (false, None) => format!("function {own}() {{ {need}{} }}", run("this")),
            (false, Some(c)) => {
                let within = Around { target: Some(target), ..inner };
                format!("function {own}({}) {{ {need}{} {} }}", params(c, &within), run("this"), body(c, &within))
            }
            (true, None) => format!("function {own}(...a$) {{ {need} const {this} = __superNew({own}, {target}, a$);{} return {this}; }}", run(&this)),
            (true, Some(c)) => {
                // `class t extends P { constructor(t) { super(t); } }`
                let mut hides = Hides(&own, false);
                c.visit_with(&mut hides);
                let class = if hides.1 { format!("K${k}") } else { own.clone() };
                if hides.1 {
                    after.insert_str(0, &format!("const {class} = {own};\n"));
                }
                let within = Around { target: Some(target), this: Some(this.clone()), class, fields: (!init.is_empty()).then(|| fields.clone()), ..inner };
                let params = params(c, &within);
                format!("function {own}({params}) {{ {need} let {this}; {}\nreturn __madeThis({this}); }}", body(c, &Around { derived: true, ..within }))
            }
        };
        let parent = c.super_class.as_deref().map_or("undefined".into(), |p| {
            if self.global(p, "Iterator") {
                self.iterators.set(true);
                return ITERATOR.into();
            }
            self.expr(p, around)
        });
        let after = format!("const {proto} = __classLink({own}, {}, {parent}, {});\n{after}", c.super_class.is_some(), quoted(title));
        Made { name: own, before, function, after }
    }

    /// A function that `new` can be called for, if it can be one.
    fn function(&self, f: &ast::Function, ident: Option<&ast::Ident>, name: Option<&str>) -> Option<String> {
        let b = f.body.as_ref()?;
        let mut own = Own::default();
        f.params.visit_with(&mut own);
        b.visit_with(&mut own);
        let made = ident.is_some_and(|i| self.names.made.contains(&*i.sym) || i.sym.starts_with(|c: char| c.is_ascii_uppercase())) || name.is_some_and(|n| self.names.made.contains(n));
        // `define(function () {}, { ... })`
        let empty = b.stmts.is_empty() && f.params.is_empty() && name.is_none() && self.source.contains(".prototype");
        if f.is_async || f.is_generator || !(own.this || own.target || made || empty) {
            return None;
        }
        let mut within = Around::default();
        let mut first = format!("{}{};", self.mark(f.span), quoted(OPEN));
        if own.target {
            let target = format!("nt${}", self.number());
            first += &format!(" const {target} = __takeTarget();");
            within.target = Some(target);
        }
        let params = self.pats(f.params.iter().map(|p| &p.pat), &within);
        Some(format!("function {}({params}) {{ {first} {} }}", ident.map_or("", |i| &*i.sym), self.inside(b.span, &b.stmts, &within)))
    }
}

impl Pieces<'_, '_> {
    /// A function without a name that the file exports as its default, which
    /// `new` can use.
    fn default_function(&mut self, span: Span, f: &ast::Function) {
        let own = ast::Ident::new_no_ctxt(format!("default${}", self.base.number()).into(), span);
        let Some(text) = self.base.function(f, Some(&own), None) else { return };
        self.put(span, format!("{text}\n__titled({0}, \"default\");\nexport {{ {0} as default }};\n", own.sym));
    }
    fn put(&mut self, span: Span, text: String) {
        self.found.push((span.lo, span.hi, text));
    }
    fn this(&self) -> String {
        self.around.this.clone().unwrap_or_else(|| "this".into())
    }
    fn within(&mut self, around: Around, visit: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.around, around);
        visit(self);
        self.around = before;
    }
    fn super_key(&self, p: &ast::SuperProp) -> String {
        match p {
            ast::SuperProp::Ident(i) => quoted(&i.sym),
            ast::SuperProp::Computed(c) => self.base.expr(&c.expr, &self.around),
        }
    }

    /// `x.toString` and the other names that `Object.prototype` has, read by
    /// the library, so that there is one way to the end of a chain. What
    /// `x.constructor` is, `class_values.rs` arranges.
    fn common(&self, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Member(m) = e else { return None };
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        let key = &*p.sym;
        let native = self.base.native(&m.obj) || matches!(super::strip(&m.obj), ast::Expr::Member(p) if is_prototype(p) && self.base.native(&p.obj));
        if self.target == Some(m.span) && key != "isPrototypeOf" || native {
            return None;
        }
        let x = self.base.expr(&m.obj, &self.around);
        match key {
            // It is a getter of `Object.prototype`.
            "__proto__" if super::untyped::plain(&m.obj) => Some(format!("(__endsBare({x}) ? undefined : Object.getPrototypeOf({x}))")),
            "__proto__" => Some(format!("((o$) => __endsBare(o$) ? undefined : Object.getPrototypeOf(o$))({x})")),
            "isPrototypeOf" if self.target != Some(m.span) => Some(format!("__sharedBy({x}, \"isPrototypeOf\")")),
            "pipe" if matches!(super::strip(&m.obj), ast::Expr::Ident(_)) => Some(format!("__streamRead({x}, \"{key}\", {x}.{key})")),
            "toString" | "valueOf" | "hasOwnProperty" | "propertyIsEnumerable" | "toLocaleString" if matches!(super::strip(&m.obj), ast::Expr::Ident(_) | ast::Expr::This(_)) || matches!(super::strip(&m.obj), ast::Expr::Member(p) if is_prototype(p) && p.obj.is_ident()) => {
                let tabled = if matches!(key, "toString" | "toLocaleString") { "__tabled" } else { "__tabledOrList" };
                Some(format!("({tabled}({x}) ? __sharedBy({x}, \"{key}\") : {x}.{key})"))
            }
            _ => None,
        }
    }

    /// What replaces `e` as a whole.
    fn special(&self, e: &ast::Expr, name: Option<String>) -> Option<String> {
        let (base, around) = (self.base, &self.around);
        let of = |e: &ast::Expr| base.expr(e, around);
        Some(match e {
            ast::Expr::This(_) => around.this.clone()?,
            ast::Expr::MetaProp(m) if m.kind == ast::MetaPropKind::NewTarget => around.target.clone()?,
            ast::Expr::Class(c) => {
                let title = c.ident.as_ref().map(|i| i.sym.to_string()).or(name).unwrap_or_default();
                // `exports.Map = class Map {}` leaves the language's own alone.
                let own = c.ident.as_ref().map(|i| &*i.sym).filter(|i| !is_native(i) || names(i, |u| c.class.visit_with(u)));
                let made = base.class(&c.class, own, &title, around);
                format!("(() => {{ {}{}\n{}return {}; }})()", made.before, made.function, made.after, made.name)
            }
            ast::Expr::Fn(ast::FnExpr { ident: Some(i), function }) if is_native(&i.sym) && !names(&i.sym, |u| function.visit_with(u)) => {
                let (text, k) = (base.function(function, None, Some(&i.sym))?, base.number());
                format!("(() => {{ const f${k} = {text}; __titled(f${k}, {}); return f${k}; }})()", quoted(&i.sym))
            }
            ast::Expr::Fn(f) => base.function(&f.function, f.ident.as_ref(), name.as_deref())?,
            ast::Expr::Assign(a) if base.constant.borrow().contains(&a.span.lo) => format!("__noStore({})", of(&a.right)),
            ast::Expr::New(n) if base.alias(&n.callee).is_some() => format!("new {}({})", base.alias(&n.callee)?, base.list(n.args.as_deref().unwrap_or_default(), around)),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && base.alias(&b.right).is_some() => format!("({} instanceof {})", of(&b.left), base.alias(&b.right)?),
            ast::Expr::New(n) if !base.native(&n.callee) && !base.keeps(&n.callee) => format!("__construct({}, [{}])", of(&n.callee), base.list(n.args.as_deref().unwrap_or_default(), around)),
            // `x.toString === Object.prototype.toString`
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq | ast::BinaryOp::EqEq | ast::BinaryOp::NotEq) && [&b.left, &b.right].iter().any(|e| base.of_all(e).is_some()) => {
                let side = |e: &ast::Expr| base.of_all(e).unwrap_or_else(|| of(e));
                format!("({} {} {})", side(&b.left), b.op.as_str(), side(&b.right))
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && !base.native(&b.right) && !base.keeps(&b.right) && !base.missing(&b.right) => format!("__isInstance({}, {})", of(&b.left), of(&b.right)),
            // An object whose prototype is that of one of the language.
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && matches!(super::strip(&b.right), ast::Expr::Ident(c) if EXTENDED.contains(&&*c.sym) || base.source.contains(&format!("{}.prototype", c.sym)) || base.source.contains(&format!(".prototype = new {}(", c.sym))) => {
                let (x, c) = (of(&b.left), of(&b.right));
                if matches!(super::strip(&b.left), ast::Expr::Ident(_) | ast::Expr::This(_)) {
                    format!("({x} instanceof {c} || __isBelow({x}, {c}))")
                } else {
                    format!("((x$) => x$ instanceof {c} || __isBelow(x$, {c}))({x})")
                }
            }
            ast::Expr::Bin(b) if b.left.is_private_name() && !base.in_kept(b.span) => match &*b.left {
                ast::Expr::PrivateName(p) => format!("({} in {})", quoted(&format!("#{}", p.name)), of(&b.right)),
                _ => return None,
            },
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && base.global(&u.arg, "Reflect") => "\"object\"".into(),
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "construct") && base.global(&m.obj, "Reflect") => "__reflectConstruct".into(),
            ast::Expr::SuperProp(s) => format!("__superGet({}, {}, {})", around.home.as_ref()?, self.super_key(&s.prop), self.this()),
            // What all generators have above them.
            ast::Expr::Member(m) if is_prototype(m) && base.above_generators(&m.obj).is_some() => {
                let key = if base.above_generators(&m.obj)? { "asyncIterator" } else { "iterator" };
                format!("Object.create({{ ...__none, [Symbol.{key}]() {{ return this; }} }})")
            }
            ast::Expr::Member(m) if is_prototype(m) && !base.native(&m.obj) => format!("__protoIn({})", of(&m.obj)),
            ast::Expr::Assign(a) => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if is_prototype(m) && a.op == ast::AssignOp::Assign && !base.native(&m.obj) => {
                    // It gets more properties.
                    let proto = match super::strip(&a.right) {
                        ast::Expr::New(n) if base.can_bridge(&n.callee).is_some() => format!("__bridged({}, [{}])", of(&n.callee), base.list(n.args.as_deref().unwrap_or_default(), around)),
                        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") && matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Null(_)))) => "__create(null, undefined)".into(),
                        e => base.expr(e, &Around { tables: true, ..around.clone() }),
                    };
                    format!("__giveProtoTo({}, {proto})", of(&m.obj))
                }
                // It is a setter of `Object.prototype`, which takes objects only.
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "__proto__") => {
                    let set = "if (__endsBare(o$)) o$[\"__proto__\"] = p$; else if (p$ === null || typeof p$ === \"object\" || typeof p$ === \"function\") Object.setPrototypeOf(o$, p$);";
                    format!("((o$, p$) => {{ {set} return p$; }})({}, {})", of(&m.obj), of(&a.right))
                }
                // It stores in `this`.
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::SuperProp(s)) if around.home.is_some() => {
                    let (home, this, key) = (around.home.as_ref()?, self.this(), self.super_key(&s.prop));
                    let value = match a.op {
                        ast::AssignOp::Assign => of(&a.right),
                        op => format!("__superGet({home}, {key}, {this}) {} ({})", op.to_update()?.as_str(), of(&a.right)),
                    };
                    format!("__superSet({home}, {key}, {this}, {value})")
                }
                _ => return None,
            },
            ast::Expr::Call(c) => {
                let args = || base.list(&c.args, around);
                let f = match &c.callee {
                    ast::Callee::Super(_) => {
                        let (this, target) = (around.this.as_ref()?, around.target.as_ref()?);
                        let fields = around.fields.as_ref().map_or(String::new(), |f| format!(", __callThis({f}, {this}, [])"));
                        return Some(format!("({this} = __superNew({}, {target}, [{}]){fields}, {this})", around.class, args()));
                    }
                    ast::Callee::Expr(f) => super::strip(f),
                    _ => return None,
                };
                // What TypeScript writes for `extends`, also from `tslib`.
                let last = if let ast::Expr::Seq(s) = f { s.exprs.last().map_or(f, |e| super::strip(e)) } else { f };
                let helper = match last {
                    ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => &*p.sym == "__extends",
                    f => f.is_ident_ref_to("__extends"),
                };
                if helper && c.args.len() == 2 {
                    return Some(format!("__deriveFrom({})", args()));
                }
                match f {
                    ast::Expr::SuperProp(s) => {
                        let home = around.home.as_ref()?;
                        match &s.prop {
                            ast::SuperProp::Ident(m) if !around.is_static => {
                                let bridged = if OF_EMITTERS.contains(&&*m.sym) || OF_STREAMS.contains(&&*m.sym) { format!("o.{0}$own !== undefined ? o.{0}$own(...a) : ", m.sym) } else { String::new() };
                                format!("__superCall({home}, {}, {}, [{}], (o, a) => {bridged}o.{}(...a))", quoted(&m.sym), self.this(), args(), m.sym)
                            }
                            _ => format!("__callThis({}, {}, [{}])", of(f), self.this(), args()),
                        }
                    }
                    ast::Expr::Member(m) => {
                        let ast::MemberProp::Ident(p) = &m.prop else { return None };
                        match (&*p.sym, &c.args[..]) {
                            // No arguments.
                            ("apply", [x]) if matches!(super::strip(&m.obj), ast::Expr::Member(f) if matches!(super::strip(&f.obj), ast::Expr::Member(p) if is_prototype(p) && base.native(&p.obj))) => format!("{}.call({})", of(&m.obj), of(&x.expr)),
                            ("construct", [f, a, rest @ ..]) if base.global(&m.obj, "Reflect") => {
                                let made = rest.first().map_or(String::new(), |r| format!(", {}", of(&r.expr)));
                                format!("__reflectConstruct({}, {}{made})", of(&f.expr), of(&a.expr))
                            }
                            ("create" | "setPrototypeOf", all) if base.global(&m.obj, "Object") && all.iter().any(|a| base.prototype_value(&a.expr).is_some()) => {
                                let args = all.iter().map(|a| base.prototype_value(&a.expr).unwrap_or_else(|| of(&a.expr))).collect::<Vec<_>>().join(", ");
                                format!("Object.{}({args})", p.sym)
                            }
                            // A static method can have a name that functions have.
                            ("name" | "length", _) => format!("__callNamed({}, {}, [{}])", of(&m.obj), quoted(&p.sym), args()),
                            // `Stream.prototype.on.call(this, ...)`, where only the run tells what `Stream` is.
                            ("call" | "apply", [x, rest @ ..]) if called_method(&m.obj).is_some_and(|(c, _)| !base.native(c) && base.can_bridge(c).is_none()) => {
                                let (c, name) = called_method(&m.obj)?;
                                let rest = match rest {
                                    _ if &*p.sym == "call" => format!("[{}]", base.list(rest, around)),
                                    [a, ..] => format!("[...{}]", of(&a.expr)),
                                    [] => "[]".into(),
                                };
                                format!("__protoCall({}, {}, {}, {rest}, (o, a) => o.{name}$own !== undefined ? o.{name}$own(...a) : o.{name}(...a))", of(c), quoted(name), of(&x.expr))
                            }
                            // A class that extends `Map` can have another `set`.
                            ("call" | "apply", [x, rest @ ..]) if of_prototype(&m.obj).is_some_and(|(c, _)| base.native(c) && base.can_bridge(c).is_some() && base.source.contains(&format!("extends {}", base.of(c.span())))) => {
                                let (c, name) = of_prototype(&m.obj)?;
                                let rest = match rest {
                                    _ if &*p.sym == "call" => format!("[{}]", base.list(rest, around)),
                                    [a, ..] => format!("[...{}]", of(&a.expr)),
                                    [] => "[]".into(),
                                };
                                format!("__protoCall({}, {}, {}, {rest}, (o, a) => o.{name}(...a))", of(c), quoted(name), of(&x.expr))
                            }
                            ("isPrototypeOf", [x]) if !base.native(&m.obj) => format!("__standsAbove({}, {})", base.prototype_value(&m.obj).unwrap_or_else(|| of(&m.obj)), of(&x.expr)),
                            ("inherits", [_, _]) if !base.names.inherits => format!("__inheritsFrom({})", args()),
                            ("call" | "apply", [x, rest @ ..]) if base.can_bridge(&m.obj).is_some() || base.names.given_node.iter().any(|n| m.obj.is_ident_ref_to(n.as_str())) => {
                                let rest = match rest {
                                    _ if &*p.sym == "call" => format!("[{}]", base.list(rest, around)),
                                    [a, ..] => of(&a.expr),
                                    [] => "[]".into(),
                                };
                                format!("__initOf({}, {}, {rest})", of(&m.obj), of(&x.expr))
                            }
                            _ => return None,
                        }
                    }
                    f if (f.is_ident_ref_to("inherits") && !base.names.inherits || requires_inherits(f)) && c.args.len() == 2 => format!("__inheritsFrom({})", args()),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}

impl Visit for Pieces<'_, '_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        let name = self.name.take();
        if let Some(text) = self.common(e) {
            self.put(e.span(), text);
            return;
        }
        if let Some(text) = self.special(e, name) {
            self.put(e.span(), text);
            return;
        }
        if let ast::Expr::Object(o) = e {
            let named = |p: &ast::PropOrSpread| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("__proto__")));
            if (self.around.tables || self.base.names.more_given.contains(&o.span.lo.0)) && !o.props.is_empty() && !o.props.iter().any(named) {
                let at = o.span.lo + BytePos(1);
                self.found.push((at, at, " ...__none,".into()));
            }
        }
        e.visit_children_with(self);
    }
    fn visit_callee(&mut self, c: &ast::Callee) {
        if let ast::Callee::Expr(f) = c {
            self.target = Some(super::strip(f).span());
        }
        c.visit_children_with(self);
    }
    fn visit_tagged_tpl(&mut self, t: &ast::TaggedTpl) {
        self.target = Some(super::strip(&t.tag).span());
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.target = Some(super::strip(&u.arg).span());
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete {
            self.target = Some(super::strip(&u.arg).span());
        }
        u.visit_children_with(self);
    }
    /// Without a semicolon before it, a statement that now starts with a
    /// parenthesis would call what the line above ends with.
    fn visit_expr_stmt(&mut self, e: &ast::ExprStmt) {
        let first = self.found.len();
        e.visit_children_with(self);
        if let Some(f) = self.found[first..].iter_mut().filter(|f| f.0 == e.span.lo).find(|f| !f.2.is_empty()) {
            if f.2.trim_start().starts_with(['(', '[', '`', '+', '-', '/']) {
                f.2.insert_str(0, "0, ");
            }
        }
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        m.obj.visit_with(self);
        match &m.prop {
            ast::MemberProp::PrivateName(p) if !self.base.in_kept(p.span) => {
                let lo = m.obj.span().hi;
                let optional = if self.base.slice(lo, p.span.hi).contains("?.") { "?." } else { "" };
                let text = format!("{optional}[{}]", quoted(&format!("#{}", p.name)));
                self.found.push((lo, p.span.hi, text));
            }
            p => p.visit_with(self),
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        if let Some(b) = &f.body {
            let at = b.span.lo + BytePos(1);
            self.found.push((at, at, self.base.mark(f.span)));
        }
        self.within(Around::default(), |v| f.visit_children_with(v));
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        let at = a.body.span().lo;
        self.found.push((at, at, self.base.mark(a.span)));
        let around = Around { derived: false, ..self.around.clone() };
        self.within(around, |v| a.visit_children_with(v));
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        let (true, Some(this)) = (self.around.derived, self.around.this.clone()) else { return r.visit_children_with(self) };
        let text = match &r.arg {
            Some(e) => format!("return __givenBack({}, {this});", self.base.expr(e, &self.around)),
            None => format!("return __madeThis({this});"),
        };
        self.put(r.span, text);
    }
    fn visit_decl(&mut self, d: &ast::Decl) {
        match d {
            ast::Decl::Class(c) if self.base.kept.contains(&*c.ident.sym) => c.class.body.visit_with(self),
            ast::Decl::Class(c) => {
                let made = self.base.class(&c.class, Some(&c.ident.sym), &c.ident.sym, &self.around);
                self.put(d.span(), format!("{}{}\n{}", made.before, made.function, made.after));
            }
            ast::Decl::Fn(f) => match self.base.function(&f.function, Some(&f.ident), None) {
                Some(text) => self.put(d.span(), text),
                None => f.visit_children_with(self),
            },
            d => d.visit_children_with(self),
        }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.name.visit_with(self);
        if let Some(e) = &d.init {
            self.name = d.name.as_ident().map(|i| i.id.sym.to_string());
            self.visit_expr(e);
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        a.left.visit_with(self);
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            self.name = Some(i.id.sym.to_string());
        }
        self.visit_expr(&a.right);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        p.key.visit_with(self);
        self.name = super::objects::prop_name(&p.key);
        self.visit_expr(&p.value);
    }
    fn visit_module_decl(&mut self, d: &ast::ModuleDecl) {
        match d {
            ast::ModuleDecl::ExportDecl(e) => {
                if let ast::Decl::Class(c) = &e.decl {
                    let made = self.base.class(&c.class, Some(&c.ident.sym), &c.ident.sym, &self.around);
                    self.put(e.span, format!("{}{}\n{}export {{ {} }};\n", made.before, made.function, made.after, made.name));
                } else {
                    e.decl.visit_with(self);
                }
            }
            ast::ModuleDecl::ExportDefaultDecl(e) => match &e.decl {
                ast::DefaultDecl::Class(c) => {
                    let own = c.ident.as_ref().map(|i| &*i.sym);
                    let made = self.base.class(&c.class, own, own.unwrap_or("default"), &self.around);
                    self.put(e.span, format!("{}{}\n{}export default {};\n", made.before, made.function, made.after, made.name));
                }
                ast::DefaultDecl::Fn(f) => match self.base.function(&f.function, f.ident.as_ref(), None) {
                    Some(text) => match &f.ident {
                        Some(i) => self.put(e.span, format!("{text}\nexport {{ {} as default }};\n", i.sym)),
                        None => self.default_function(e.span, &f.function),
                    },
                    None => f.function.visit_with(self),
                },
                _ => {}
            },
            // `export default (function () {});`
            ast::ModuleDecl::ExportDefaultExpr(e) if matches!(super::strip(&e.expr), ast::Expr::Fn(f) if f.ident.is_none() && self.base.function(&f.function, None, None).is_some()) => {
                if let ast::Expr::Fn(f) = super::strip(&e.expr) {
                    self.default_function(e.span, &f.function);
                }
            }
            d => d.visit_children_with(self),
        }
    }
}

/// What the program extends of the language and of Node.
struct Bridges<'b, 's>(&'b Base<'s>);

impl Visit for Bridges<'_, '_> {
    fn visit_class(&mut self, c: &ast::Class) {
        c.super_class.iter().for_each(|p| self.0.bridge(p));
        c.visit_children_with(self);
    }
    /// `module.exports = require("stream")`: other files can extend it.
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match super::strip(&a.right) {
            ast::Expr::Call(_) => self.0.bridge(&a.right),
            ast::Expr::New(n) if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if is_prototype(m)) => self.0.bridge(&n.callee),
            _ => {}
        }
        a.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if is_prototype(m) {
            self.0.bridge(&m.obj);
        }
        m.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            let (obj, name) = match super::strip(f) {
                ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => (Some(obj), &*p.sym),
                ast::Expr::Ident(i) => (None, &*i.sym),
                f if requires_inherits(f) => (None, "inherits"),
                _ => (None, ""),
            };
            for (p, e) in given(c) {
                if self.0.names.given_node.contains(p) {
                    self.0.bridge(e);
                }
            }
            match (name, obj, &c.args[..]) {
                ("call" | "apply", Some(obj), _) => self.0.bridge(obj),
                ("inherits", _, [_, p]) => self.0.bridge(&p.expr),
                ("construct", Some(_), [p, _, _]) => self.0.bridge(&p.expr),
                _ => {}
            }
        }
        c.visit_children_with(self);
    }
}

/// The function that stands for `Iterator` where a class extends it.
const ITERATOR: &str = "Iterator$o";

fn iterator() -> String {
    let mut out = format!("function {ITERATOR}() {{ {}; }}\nconst {ITERATOR}p = __classLink({ITERATOR}, false, undefined, \"Iterator\");\n", quoted(OPEN));
    // One method in a line: `name(params) { body }`.
    for line in super::own_iterators::METHODS.lines().map(str::trim) {
        let Some((head, body)) = line.split_once(") {") else { continue };
        let Some((name, params)) = head.split_once('(') else { continue };
        let name = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')).map_or_else(|| quoted(name), str::to_string);
        out += &format!("__member({ITERATOR}p, {name}, 0, function ({params}) {{{body});\n");
    }
    out
}

/// `C` and `m` of `C.prototype.m`.
fn of_prototype(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(name), .. }) = super::strip(e) else { return None };
    let ast::Expr::Member(p) = super::strip(obj) else { return None };
    is_prototype(p).then_some((&*p.obj, &*name.sym))
}

/// `C` and `on` of `C.prototype.on`, a method that bridges have.
fn called_method(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(name), .. }) = super::strip(e) else { return None };
    let ast::Expr::Member(p) = super::strip(obj) else { return None };
    (is_prototype(p) && (OF_EMITTERS.contains(&&*name.sym) || OF_STREAMS.contains(&&*name.sym))).then_some((&*p.obj, &*name.sym))
}

/// `require("inherits")`, which gives the function of `node:util`.
fn requires_inherits(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("require")) && matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *"inherits")))
}

/// Whether a program calls `Object.defineProperty` or `setPrototypeOf`.
pub(super) fn defines(file: &[ast::Stmt]) -> bool {
    struct Calls(bool);
    impl Visit for Calls {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__define") || f.is_ident_ref_to("__setProto") || f.is_ident_ref_to("__defineAll"));
            self.0 |= ["defineProperty", "defineProperties", "setPrototypeOf"].iter().any(|n| ["Object", "Reflect"].iter().any(|o| super::is_member(&c.callee, o, n)));
            c.visit_children_with(self);
        }
    }
    let mut calls = Calls(false);
    file.iter().for_each(|s| s.visit_with(&mut calls));
    calls.0
}

/// The text of a file of JavaScript on the base.
pub(super) fn rewrite(module: &ast::Module, name: &str, source: &str, start: BytePos) -> String {
    let mut names = Names::default();
    module.visit_with(&mut names);
    let mut first = First::default();
    module.visit_with(&mut first);
    names.more_given = super::more_given::literals(module);
    let file = FILES.with_borrow_mut(|f| {
        f.push(source.to_string());
        f.len() - 1
    });
    let kept = super::certain::classes(module, name);
    let kept_at = module.body.iter().filter_map(|i| i.as_stmt()?.as_decl()?.as_class()).filter(|c| kept.contains(&*c.ident.sym)).map(|c| c.class.span).collect();
    let base = Base { file, kept, kept_at, iterators: Default::default(), source, start, names, count: Cell::new(0), bridges: RefCell::default(), constant: RefCell::default(), first: first.0 };
    module.visit_with(&mut Bridges(&base));
    let mut top = super::nested::direct(module.body.iter().filter_map(|i| i.as_stmt()));
    for i in module.body.iter().filter_map(|i| i.as_module_decl()) {
        match i {
            ast::ModuleDecl::Import(d) => top.extend(d.specifiers.iter().map(|s| s.local().sym.to_string())),
            ast::ModuleDecl::ExportDecl(d) => super::modules::declared(&d.decl, &mut top),
            _ => {}
        }
    }
    for v in base.names.values.iter().filter(|v| !base.names.declared.contains(*v)).collect::<std::collections::BTreeSet<_>>() {
        // A function may have its own `Event`.
        let text = v.strip_prefix("globalThis.").filter(|n| !top.contains(*n)).unwrap_or(v);
        base.bridge_of(Node { text: text.to_string(), kind: String::new() });
    }
    let mut bridges: String = base.bridges.take().into_iter().map(|b| b.1).collect();
    let mut pieces = base.pieces(&Around::default());
    module.visit_with(&mut pieces);
    let mut found = pieces.found;
    if base.iterators.get() {
        bridges += &iterator();
    }
    let uses = |f: &(BytePos, BytePos, String)| ["__reflectConstruct", "__inheritsFrom", "__initOf", "__itself", "__deriveFrom", "__none", "__isBelow", "__sharedBy", "__standsAbove", "__callNamed", "__ofAll"].iter().any(|n| f.2.contains(n));
    if !bridges.is_empty() || found.iter().any(uses) {
        let directive = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))));
        // What is imported is there from the start.
        let at = module.body.iter().find(|i| !directive(i)).map_or(module.span.hi, |i| i.span().lo);
        found.insert(0, (at, at, format!("function B$ase() {{ {}; }}\n{bridges}", quoted(OPEN))));
    }
    let end = start + BytePos(source.len() as u32);
    let text = base.splice(Span::new(start, end), found);
    if std::env::var("GREENT_TSC_BASE_TEXT").is_ok() {
        eprintln!("{text}");
    }
    text
}

/// Classes of JavaScript that TypeScript uses: `new Box(1)`, `x instanceof Box`,
/// `Box.of(1)` and the type `Box`.
pub(super) fn from_typescript(body: &mut [ast::ModuleItem], scripts: &[Vec<ast::Stmt>]) {
    let opens = |f: &ast::Function| f.body.as_ref().and_then(|b| b.stmts.first()).is_some_and(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *OPEN)));
    let functions = scripts.iter().flatten().filter_map(|s| s.as_decl()?.as_fn_decl()).filter(|f| opens(&f.function));
    let names: HashSet<String> = functions.map(|f| f.ident.sym.to_string()).collect();
    if !names.is_empty() {
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut Typed(&names)));
    }
}

struct Typed<'n>(&'n HashSet<String>);

impl Typed<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if self.0.contains(&*i.sym))
    }
}

fn any_type(span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })
}

impl VisitMut for Typed<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::New(n) if self.is(&n.callee) => {
                n.args.visit_mut_with(self);
                let elems = n.args.take().unwrap_or_default().into_iter().map(Some).collect();
                let list = ast::Expr::Array(ast::ArrayLit { span: n.span, elems });
                *e = super::this::call("__construct", vec![super::strip(&n.callee).clone(), list], n.span);
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && self.is(&b.right) => {
                b.left.visit_mut_with(self);
                *e = super::this::call("__isInstance", vec![(*b.left).clone(), super::strip(&b.right).clone()], b.span);
            }
            ast::Expr::Ident(i) if self.0.contains(&*i.sym) => {
                let span = i.span;
                *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Ident(i.clone())), type_ann: Box::new(any_type(span)) });
            }
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        match t {
            ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.0.contains(&*i.sym)) => *t = any_type(r.span),
            ast::TsType::TsTypeQuery(q) if matches!(&q.expr_name, ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) if self.0.contains(&*i.sym)) => *t = any_type(q.span),
            t => t.visit_mut_children_with(self),
        }
    }
}
