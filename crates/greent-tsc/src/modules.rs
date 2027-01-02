//! `import` and `export`. The files a program imports are joined into one
//! list of statements, in the order JS runs them: what a file imports comes
//! before it. An import is another name for what it imports, so every use
//! gets the name of the declaration, and a top-level name that means
//! something else in another file is renamed first (`count$m1`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use swc_common::{sync::Lrc, FileName, SourceMap, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_parser::{error::SyntaxError, Parser, StringInput, Syntax, TsSyntax};
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{desugar, resume, R};

/// The library that is written in TypeScript.
const LIBRARY: &str = include_str!("library.ts");

/// The name of `export default` with a value or with an unnamed declaration.
/// The names that a file declares or imports at its top.
fn declared_at_top(m: &ast::Module) -> HashSet<String> {
    let mut out = HashSet::new();
    for i in &m.body {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => declared(d, &mut out),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => out.extend(i.specifiers.iter().map(|s| s.local().sym.to_string())),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => declared(&e.decl, &mut out),
            _ => {}
        }
    }
    out
}

/// Adds an import of the module `from` as `local`. A `script` without imports
/// stays one, so it gets a `require`.
fn add_import(m: &mut ast::Module, local: &str, from: &str, script: bool) {
    let span = m.span;
    let local = ast::Ident::new_no_ctxt(local.into(), span);
    let from = ast::Str { span, value: from.into(), raw: None };
    let item = if !script || m.body.iter().any(|i| i.is_module_decl()) {
        let specifiers = vec![ast::ImportSpecifier::Namespace(ast::ImportStarAsSpecifier { span, local })];
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl { span, specifiers, src: Box::new(from), type_only: false, with: None, phase: Default::default() }))
    } else {
        let require = super::this::call("require", vec![ast::Expr::Lit(ast::Lit::Str(from))], span);
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(local.into()), init: Some(Box::new(require)), definite: false };
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))))
    };
    m.body.insert(0, item);
}

/// `type name = any;`
fn any_type(name: &ast::Ident, span: Span) -> ast::Stmt {
    let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
    ast::Stmt::Decl(ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl { span, declare: false, id: name.clone(), type_params: None, type_ann: Box::new(any) })))
}

/// The global `crypto`, if the file uses it, as an import of `node:crypto`.
fn global_crypto(m: &mut ast::Module) {
    let mut free = super::nested::Free::default();
    m.visit_with(&mut free);
    // `globalThis.crypto`
    struct Global(bool);
    impl VisitMut for Global {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Member(m) = &*e else { return };
            if matches!(&*m.obj, ast::Expr::Ident(g) if &*g.sym == "globalThis") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "crypto") {
                self.0 = true;
                *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("crypto".into(), m.span));
            }
        }
    }
    let mut global = Global(false);
    if !free.names.contains("crypto") && !declared_at_top(m).contains("crypto") {
        m.visit_mut_with(&mut global);
    }
    if (global.0 || free.names.contains("crypto")) && !declared_at_top(m).contains("crypto") {
        // `const c = crypto`
        struct Value(bool);
        impl Visit for Value {
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.0 |= &*i.sym == "crypto";
            }
            fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
                if !matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "crypto") {
                    m.obj.visit_with(self);
                }
                m.prop.visit_with(self);
            }
            fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
                if u.op != ast::UnaryOp::TypeOf || !u.arg.is_ident() {
                    u.visit_children_with(self);
                }
            }
        }
        let mut value = Value(false);
        m.visit_with(&mut value);
        if !value.0 {
            return add_import(m, "crypto", "node:crypto", true);
        }
        add_import(m, "crypto", "greent:webcrypto", true);
        // The one name of that module.
        if let Some(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i))) = m.body.first_mut() {
            if let Some(ast::ImportSpecifier::Namespace(n)) = i.specifiers.first() {
                let (span, local) = (n.span, n.local.clone());
                let imported = Some(ast::ModuleExportName::Ident(ast::Ident::new_no_ctxt("webcrypto".into(), span)));
                i.specifiers = vec![ast::ImportSpecifier::Named(ast::ImportNamedSpecifier { span, local, imported, is_type_only: false })];
            }
        } else if let Some(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v)))) = m.body.first_mut() {
            if let Some(e) = v.decls[0].init.take() {
                let span = v.span;
                let prop = ast::MemberProp::Ident(ast::IdentName::new("webcrypto".into(), span));
                v.decls[0].init = Some(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: e, prop })));
            }
        }
    }
}

/// `EventEmitter<{ done: [number] }>` as `EventEmitter`, whose listeners take
/// anything.
fn emitters(m: &mut ast::Module) {
    struct Plain(HashSet<String>);
    impl VisitMut for Plain {
        fn visit_mut_class(&mut self, c: &mut ast::Class) {
            if matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if self.0.contains(&*i.sym)) {
                c.super_type_params = None;
            }
            c.visit_mut_children_with(self);
        }
        fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
            if matches!(&*n.callee, ast::Expr::Ident(i) if self.0.contains(&*i.sym)) {
                n.type_args = None;
            }
            n.visit_mut_children_with(self);
        }
        fn visit_mut_ts_type_ref(&mut self, r: &mut ast::TsTypeRef) {
            if matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.0.contains(&*i.sym)) {
                r.type_params = None;
            }
            r.visit_mut_children_with(self);
        }
    }
    let mut names = HashSet::new();
    for i in &m.body {
        let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) = i else { continue };
        if matches!(&*i.src.value.to_string_lossy(), "events" | "node:events") {
            let emitter = |s: &&ast::ImportSpecifier| match s {
                ast::ImportSpecifier::Named(n) => n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string()) == "EventEmitter",
                ast::ImportSpecifier::Default(_) => true,
                ast::ImportSpecifier::Namespace(_) => false,
            };
            names.extend(i.specifiers.iter().filter(emitter).map(|s| s.local().sym.to_string()));
        }
    }
    if !names.is_empty() {
        m.visit_mut_with(&mut Plain(names));
    }
}

/// `process.stdin`, and what `node:fs` has for streams, as imports of modules
/// of their own, so that only programs that use them hold the code for them.
fn streams(m: &mut ast::Module, script: bool) {
    const FILES: [&str; 4] = ["createReadStream", "ReadStream", "createWriteStream", "WriteStream"];
    const INPUT: &str = "__stdin$";
    const OF_FS: &str = "__files$";
    const EXITS: &str = "__exits$";
    struct Parts {
        process: bool,
        /// The names of all of `node:fs`.
        fs: HashSet<String>,
        /// The same of `node:path`, which is its own `posix`.
        path: HashSet<String>,
        found: HashSet<&'static str>,
    }
    impl VisitMut for Parts {
        // `f(path.posix)`
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = e {
                if &*p.sym == "posix" && matches!(&**obj, ast::Expr::Ident(i) if self.path.contains(&*i.sym)) {
                    *e = (**obj).clone();
                }
            }
        }
        fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
            m.visit_mut_children_with(self);
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &*m.obj {
                if &*p.sym == "posix" && matches!(&**obj, ast::Expr::Ident(i) if self.path.contains(&*i.sym)) {
                    m.obj = obj.clone();
                    return;
                }
            }
            let (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return };
            let to = if self.process && &*of.sym == "process" && &*p.sym == "stdin" {
                INPUT
            } else if self.process && &*of.sym == "process" && matches!(&*p.sym, "on" | "once" | "off" | "addListener" | "removeListener" | "removeAllListeners" | "listenerCount" | "emit") {
                EXITS
            } else if FILES.contains(&&*p.sym) && self.fs.contains(&*of.sym) {
                OF_FS
            } else {
                return;
            };
            self.found.insert(to);
            let span = of.span;
            m.obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(to.into(), span)));
            if to == EXITS {
                let all = std::mem::replace(&mut m.obj, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
                m.obj = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: all, prop: ast::MemberProp::Ident(ast::IdentName::new("events".into(), span)) }));
            }
        }
    }
    let mut parts = Parts { process: !declared_at_top(m).contains("process"), fs: HashSet::new(), path: HashSet::new(), found: HashSet::new() };
    let mut own = Vec::new();
    // `const path = require("path")`, and `const { createReadStream } =
    // require("fs")`, whose streams become declarations of their own.
    for v in m.body.iter_mut().filter_map(|i| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i { Some(v) } else { None }) {
        let mut more = Vec::new();
        for d in &mut v.decls {
            let Some(ast::Expr::Call(c)) = d.init.as_deref() else { continue };
            let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { continue };
            let ast::Expr::Lit(ast::Lit::Str(of)) = &**expr else { continue };
            if !matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("require")) {
                continue;
            }
            let of = of.value.to_string_lossy();
            match (&mut d.name, of.strip_prefix("node:").unwrap_or(&of)) {
                (ast::Pat::Ident(i), "path") => _ = parts.path.insert(i.id.sym.to_string()),
                (ast::Pat::Ident(i), "fs") => _ = parts.fs.insert(i.id.sym.to_string()),
                (ast::Pat::Object(o), "fs") => o.props.retain(|p| {
                    let (key, name) = match p {
                        ast::ObjectPatProp::KeyValue(kv) => match (&kv.key, &*kv.value) {
                            (ast::PropName::Ident(k), ast::Pat::Ident(n)) => (k.sym.to_string(), n.id.clone()),
                            _ => return true,
                        },
                        ast::ObjectPatProp::Assign(a) if a.value.is_none() => (a.key.id.sym.to_string(), a.key.id.clone()),
                        _ => return true,
                    };
                    if !FILES.contains(&&*key) {
                        return true;
                    }
                    let (span, files) = (name.span, ast::Ident::new_no_ctxt(OF_FS.into(), name.span));
                    let init = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(files)), prop: ast::MemberProp::Ident(ast::IdentName::new(key.into(), span)) });
                    more.push(ast::VarDeclarator { span, name: ast::Pat::Ident(name.into()), init: Some(Box::new(init)), definite: false });
                    parts.found.insert(OF_FS);
                    false
                }),
                _ => {}
            }
        }
        v.decls.extend(more);
    }
    for i in &mut m.body {
        let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) = i else { continue };
        let from = i.src.value.to_string_lossy().into_owned();
        match from.strip_prefix("node:").unwrap_or(&from) {
            "process" => parts.process |= i.specifiers.iter().any(|s| &*s.local().sym == "process"),
            // `import { posix as path } from "node:path"`
            "path" => {
                let posix = |s: &ast::ImportSpecifier| matches!(s, ast::ImportSpecifier::Named(n) if &*n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string()) == "posix");
                let (taken, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.specifiers).into_iter().partition(posix);
                i.specifiers = rest;
                parts.path.extend(i.specifiers.iter().filter(|s| !s.is_named()).map(|s| s.local().sym.to_string()));
                for s in taken {
                    let all = ast::ImportSpecifier::Namespace(ast::ImportStarAsSpecifier { span: i.span, local: s.local().clone() });
                    own.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl { specifiers: vec![all], ..i.clone() })));
                }
            }
            "fs" => {
                let streams = |s: &ast::ImportSpecifier| match s {
                    ast::ImportSpecifier::Named(n) => FILES.contains(&&*n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string())),
                    _ => false,
                };
                let (taken, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.specifiers).into_iter().partition(streams);
                i.specifiers = rest;
                parts.fs.extend(i.specifiers.iter().filter(|s| !s.is_named()).map(|s| s.local().sym.to_string()));
                if !taken.is_empty() {
                    let src = Box::new(ast::Str { span: i.span, value: "greent:files".into(), raw: None });
                    own.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl { specifiers: taken, src, ..i.clone() })));
                }
            }
            _ => {}
        }
    }
    m.body.splice(0..0, own);
    m.visit_mut_with(&mut parts);
    for (name, from) in [(INPUT, "greent:stdin"), (OF_FS, "greent:files"), (EXITS, "greent:exits")] {
        if parts.found.contains(name) {
            add_import(m, name, from, script);
        }
    }
}

const DEFAULT: &str = "default";

/// Reads the file at a path, or says that there is none.
pub type Load<'a> = &'a dyn Fn(&Path) -> Option<String>;

/// A program joined into one module.
pub(super) struct Joined {
    pub(super) module: ast::Module,
    /// New names and what the program calls them, for error messages.
    renamed: Vec<(String, String)>,
    pub(super) needs: Needs,
}

/// What each part of the library declares and uses, and whether it is a
/// function; and the parts that the program names.
#[derive(Default)]
pub(super) struct Needs {
    /// The names that a file of JavaScript reads and does not declare, which
    /// another file can have.
    pub(super) undeclared: HashSet<String>,
    items: Vec<(HashSet<String>, HashSet<String>, bool)>,
    start: HashSet<String>,
    /// Where the files of JavaScript are, in which operators take values of
    /// any type.
    pub(super) javascript: Vec<Span>,
    /// Whether all files of the program are.
    pub(super) only_javascript: bool,
    /// The new names of what was renamed, and what the program calls it.
    pub(super) own: HashMap<String, String>,
    /// See `names.rs`.
    pub(super) functions: super::names::Functions,
    /// See `sources.rs`.
    pub(super) sources: HashMap<u32, String>,
    /// Where `Object.create(null)`, which is a `{}` now, was.
    pub(super) bare: HashSet<u32>,
    pub(super) long_lists: super::long_lists::Lists,
}

/// Whether something is stored in a field `stack`, as in an error.
struct StoresStack(bool);

impl Visit for StoresStack {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.0 |= matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "stack"));
        a.visit_children_with(self);
    }
}

/// Whether JavaScript has a `stack` in an object literal, which
/// `Object.assign(error, …)` stores.
struct GivesStack(bool);

impl Visit for GivesStack {
    fn visit_prop_name(&mut self, p: &ast::PropName) {
        self.0 |= matches!(p, ast::PropName::Ident(k) if matches!(&*k.sym, "stack" | "get.stack"));
        p.visit_children_with(self);
    }
}

/// Finds those.
struct Bare<'c>(&'c SourceMap, HashSet<u32>);

impl Visit for Bare<'_> {
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        use swc_common::SourceMapper;
        if self.0.span_to_snippet(original(o.span)).is_ok_and(|s| s.starts_with("Object.create(") || super::idle::begins_with_proto(&s)) {
            self.1.insert(o.span.lo.0);
        }
        o.visit_children_with(self);
    }
}

impl Needs {
    /// The library's classes and types that a program does not need if it
    /// calls the library's functions `called`.
    pub(super) fn unused(&self, called: &BTreeSet<String>) -> HashSet<String> {
        let mut wanted: HashSet<&String> = self.start.iter().chain(called).collect();
        loop {
            let before = wanted.len();
            for (names, uses, _) in &self.items {
                if names.iter().any(|n| wanted.contains(n)) {
                    wanted.extend(uses);
                }
            }
            if wanted.len() == before {
                break;
            }
        }
        let types = self.items.iter().filter(|i| !i.2).flat_map(|i| &i.0);
        types.filter(|n| !wanted.contains(n)).cloned().collect()
    }
}

/// Goes with `events.ts`.
const CUSTOM_EVENT: &str = "
class CustomEvent<T = any> extends Event {
  readonly detail: T;
  constructor(type: string, init?: { detail?: T; cancelable?: boolean; bubbles?: boolean; composed?: boolean }) {
    super(type, init);
    this.detail = (init !== undefined && init.detail !== undefined ? init.detail : null) as T;
  }
}
";

/// What the program calls `name`, which can have got a new one more than once.
fn own_name(renamed: &[(String, String)], name: &str) -> String {
    let mut at = name;
    for _ in 0..renamed.len() {
        match renamed.iter().find(|(new, old)| new == at && old != at) {
            Some((_, old)) => at = old,
            None => break,
        }
    }
    without_numbers(at.to_string())
}

/// All of them.
fn own_names(renamed: &[(String, String)]) -> HashMap<String, String> {
    // The first of several with one name counts.
    let first: HashMap<&str, &str> = renamed.iter().rev().filter(|(new, old)| new != old).map(|(new, old)| (&**new, &**old)).collect();
    let own = |name: &str| {
        let mut at = name;
        for _ in 0..renamed.len() {
            match first.get(at) {
                Some(old) => at = old,
                None => break,
            }
        }
        without_numbers(at.to_string())
    };
    renamed.iter().map(|(new, _)| (new.clone(), own(new))).collect()
}

/// `A%c3`, the name that `captures.rs` gives a class `A` of a function, is `A`.
pub(super) fn without_numbers(text: String) -> String {
    let mark = super::captures::MARK;
    if !text.contains(mark) {
        return text;
    }
    let mut parts = text.split(mark);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        // Only after a name, and with a number.
        let name = out.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'));
        if !name || rest.len() == part.len() {
            out.push_str(mark);
            out.push_str(part);
        } else {
            out.push_str(rest);
        }
    }
    out
}

impl Joined {
    /// `text` with the program's own names.
    pub(super) fn own_names(&self, mut text: String) -> String {
        for (new, own) in &self.renamed {
            text = text.replace(new, own);
        }
        without_numbers(text)
    }
}

/// The functions of JavaScript by where their bodies start, with their own
/// names if they have one: in `exports.Q = function Queue() { ... }`,
/// `new exports.Q()` is a `Queue`. One that is stored in an object without a
/// name has the name "".
#[derive(Default)]
struct Titles(HashMap<u32, (Option<String>, Span)>);

impl Titles {
    /// The function that became class `c`.
    fn of(&self, c: &ast::Class) -> Option<&(Option<String>, Span)> {
        let at = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { k.body.as_ref() } else { None });
        self.0.get(&original(at?.span).lo.0)
    }
}

impl Visit for Titles {
    fn visit_function(&mut self, f: &ast::Function) {
        if let Some(b) = &f.body {
            self.0.entry(b.span.lo.0).or_insert((None, f.span));
        }
        f.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        if let (Some(i), Some(b)) = (&f.ident, &f.function.body) {
            self.0.insert(b.span.lo.0, (Some(i.sym.to_string()), f.function.span));
        }
        f.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let (true, ast::Expr::Fn(ast::FnExpr { ident: None, function })) = (!matches!(a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(_))), super::strip(&a.right)) {
            if let Some(b) = &function.body {
                self.0.insert(b.span.lo.0, (Some(String::new()), function.span));
            }
        }
        a.visit_children_with(self);
    }
}

/// The names that `Object.defineProperty(C, "name", { value: "c" })` gives
/// classes, which their instances are shown with.
#[derive(Default)]
struct Named(HashMap<String, Option<String>>);

impl Visit for Named {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        let [to, key, about] = &c.args[..] else { return };
        let (ast::Expr::Ident(to), ast::Expr::Lit(ast::Lit::Str(key)), ast::Expr::Object(about)) = (super::strip(&to.expr), super::strip(&key.expr), super::strip(&about.expr)) else { return };
        if key.value != *"name" || !super::is_member(&c.callee, "Object", "defineProperty") {
            return;
        }
        let value = about.props.iter().find_map(|p| match &**p.as_prop()? {
            ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("value") => match super::strip(&kv.value) {
                ast::Expr::Lit(ast::Lit::Str(s)) => s.value.as_str().map(str::to_string),
                _ => None,
            },
            _ => None,
        });
        // Two of them: what it is depends on when.
        self.0.entry(to.sym.to_string()).and_modify(|old| if *old != value { *old = None }).or_insert(value);
    }
}

/// What an exported or imported name stands for.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Entity {
    /// A top-level declaration of a file.
    Decl(usize, String),
    /// All exports of a file.
    Namespace(usize),
}

/// Where a name comes from, and where the file says so.
struct Source {
    from: From,
    span: Span,
}

#[derive(Clone)]
enum From {
    /// This file.
    Local(String),
    /// A name another file exports.
    Name(usize, String),
    /// All of another file.
    Namespace(usize),
    /// A declaration of another file, whether it exports it or not.
    Decl(usize, String),
}

#[derive(Default)]
struct File {
    /// Stands for a `namespace` of another file (`namespaces.rs`).
    space: bool,
    /// The namespaces of this file that have the name of a type or class of
    /// it: `interface A { .. } declare namespace A { .. }`.
    merged: HashMap<String, usize>,
    /// 0 for the program, or 1 more than the number of the `Worker` file it
    /// is for: each has its own copy of what it imports.
    of: usize,
    /// One of the modules in `node/`.
    built_in: bool,
    javascript: bool,
    /// With `require` or `module.exports`.
    commonjs: bool,
    /// Whether it does not matter when it runs.
    quiet: bool,
    /// Whether it runs when a function first requires it (`lazy.rs`).
    lazy: bool,
    /// The files it imports, in order, that run before it.
    runs: Vec<usize>,
    /// The files it requires, which run where `RUN` says.
    requires: Vec<usize>,
    stmts: Vec<ast::Stmt>,
    imports: BTreeMap<String, Source>,
    exports: BTreeMap<String, Source>,
    /// `export * from`.
    stars: Vec<usize>,
    /// Its top-level names.
    decls: HashSet<String>,
}

impl File {
    /// Whether its default export, if there is one, has the others as
    /// properties: `assert(x)` and `assert.equal(x, y)`.
    fn mixed(&self) -> bool {
        self.built_in || self.commonjs
    }
}

/// The names that are read as values: not only called, extended, or asked for
/// a member.
#[derive(Default)]
struct Values(HashSet<String>);

impl Visit for Values {
    fn visit_expr(&mut self, e: &ast::Expr) {
        let skip = |e: &ast::Expr| super::strip(e).is_ident();
        match e {
            ast::Expr::Ident(i) => _ = self.0.insert(i.sym.to_string()),
            ast::Expr::Member(m) if skip(&m.obj) && !m.prop.is_computed() => {}
            // What the common base makes of `new f()` and `x instanceof f`.
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(c), args, .. }) if skip(c) => {
                let class = if c.is_ident_ref_to("__construct") { 0 } else if c.is_ident_ref_to("__isInstance") { 1 } else { usize::MAX };
                args.iter().enumerate().filter(|(i, a)| *i != class || !skip(&a.expr)).for_each(|(_, a)| a.visit_with(self));
            }
            ast::Expr::New(n) if skip(&n.callee) => n.args.visit_with(self),
            ast::Expr::Unary(u) if matches!(u.op, ast::UnaryOp::TypeOf | ast::UnaryOp::Bang) && skip(&u.arg) => {}
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && skip(&b.right) => b.left.visit_with(self),
            _ => e.visit_children_with(self),
        }
    }
    fn visit_class(&mut self, c: &ast::Class) {
        match c.super_class.as_deref() {
            Some(e) if e.is_ident() => c.body.visit_with(self),
            _ => c.visit_children_with(self),
        }
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
}

/// Names of the language that the library uses. A program that declares one
/// gets another name for its own.
const LANGUAGE: [&str; 44] = [
    "Array", "BigInt", "Boolean", "Float64Array", "Function", "Int32Array", "JSON", "Math", "Number", "Object", "Reflect", "String", "Symbol", "Uint8Array", "console", "globalThis",
    "AggregateError", "ArrayBuffer", "Date", "Error", "Generator", "Iterable", "IterableIterator", "Iterator", "IteratorResult", "Map", "Partial", "Pick", "Promise", "PromiseLike", "PromiseWithResolvers", "Proxy", "RangeError", "Readonly", "Record",
    "ReferenceError", "RegExp", "Set", "SyntaxError", "TypeError", "WeakMap", "WeakRef", "WeakSet", "DataView",
];

/// What a statement starts with that runs a file: `"%run 3"`.
const RUN: &str = "%run ";

/// The number of the file that a statement runs.
fn run(s: &ast::Stmt) -> Option<usize> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Lit(ast::Lit::Str(s)) = &*e.expr else { return None };
    s.value.to_string_lossy().strip_prefix(RUN)?.parse().ok()
}

/// Puts the statements of files where they run first.
struct Runs {
    /// For each file, unless they are taken.
    files: HashMap<usize, Vec<ast::Stmt>>,
}

impl Runs {
    fn add(&mut self, id: usize, out: &mut Vec<ast::ModuleItem>) {
        for s in self.files.remove(&id).unwrap_or_default() {
            match run(&s) {
                Some(id) => self.add(id, out),
                None => out.push(ast::ModuleItem::Stmt(s)),
            }
        }
    }
}

/// The names that Node's module `name` has, functions with `()`.
fn node_names(name: &str) -> Option<&'static str> {
    include_str!("node/names.txt").lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
}

/// The source of one of the modules in `node/`.
/// Whether it is a module of Node that there is here.
pub(super) fn of_node(spec: &str) -> bool {
    node_module(spec).is_some()
}

/// Whether the module `spec` of Node is its own default export, as the class of
/// `events`.
pub(super) fn of_one(spec: &str) -> bool {
    node_module(spec).is_some_and(|text| text.contains("\nexport default "))
}

pub(super) fn is_node_module(spec: &str) -> bool {
    node_module(spec).is_some()
}

fn node_module(spec: &str) -> Option<&'static str> {
    Some(match spec.strip_prefix("node:").unwrap_or(spec) {
        "fs" => include_str!("node/fs.ts"),
        "assert" => include_str!("node/assert.ts"),
        "assert/strict" => include_str!("node/assert_strict.ts"),
        "events" => include_str!("node/events.ts"),
        "perf_hooks" => include_str!("node/perf_hooks.ts"),
        "util" => include_str!("node/util.ts"),
        "url" => include_str!("node/url.ts"),
        "module" => include_str!("node/module.ts"),
        "buffer" => include_str!("node/buffer.ts"),
        "greent:same" => include_str!("node/same.ts"),
        "fs/promises" => include_str!("node/fs_promises.ts"),
        "path" | "path/posix" => include_str!("node/path.ts"),
        "process" => include_str!("node/process.ts"),
        "greent:sys" => include_str!("node/sys.ts"),
        "greent:threads" => include_str!("node/threads.ts"),
        "worker_threads" => include_str!("node/worker_threads.ts"),
        "os" => include_str!("node/os.ts"),
        "tty" => include_str!("node/tty.ts"),
        "constants" => include_str!("node/constants.ts"),
        "timers" => include_str!("node/timers.ts"),
        "domain" => include_str!("node/domain.ts"),
        "timers/promises" => include_str!("node/timers_promises.ts"),
        "querystring" => include_str!("node/querystring.ts"),
        "readline" => include_str!("node/readline.ts"),
        "readline/promises" => include_str!("node/readline_promises.ts"),
        "greent:stdin" => include_str!("node/stdin.ts"),
        "greent:exits" => include_str!("node/exits.ts"),
        "greent:files" => include_str!("node/files.ts"),
        "greent:streams" => include_str!("node/streams.ts"),
        "stream" => include_str!("node/stream.ts"),
        "stream/promises" => include_str!("node/stream_promises.ts"),
        "crypto" => include_str!("node/crypto.ts"),
        "greent:webcrypto" => include_str!("node/webcrypto.ts"),
        "async_hooks" => include_str!("node/async_hooks.ts"),
        "diagnostics_channel" => include_str!("node/diagnostics_channel.ts"),
        "string_decoder" => include_str!("node/string_decoder.ts"),
        "zlib" => include_str!("node/zlib_streams.ts"),
        "greent:zlib" => include_str!("node/zlib.ts"),
        "child_process" => include_str!("node/child_process.ts"),
        _ => return None,
    })
}

/// What is in the text of programs that need all of `node:stream` for
/// `process.stdin` and files.
const STREAMS: [&str; 15] = [".Inflate", ".Deflate", ".Gunzip", ".Gzip", "createG", "createDeflate", "createInflate", "createUnzip", "node:stream", "\"stream", "'stream", ".pipe(", "createReadStream", "createWriteStream", "readable"];

struct Joiner<'a> {
    cm: &'a SourceMap,
    load: Load<'a>,
    files: Vec<File>,
    ids: HashMap<(usize, PathBuf), usize>,
    /// `File::of` of the files that are read now.
    of: usize,
    javascript: std::cell::RefCell<Vec<Span>>,
    /// The names of the classes that were declared in functions, and their
    /// own ones.
    lifted: std::cell::RefCell<Vec<(String, String)>>,
    titles: std::cell::RefCell<Titles>,
    /// The names that the program defines for classes.
    named: std::cell::RefCell<HashMap<String, String>>,
    undeclared: std::cell::RefCell<HashSet<String>>,
    /// The namespaces of the file that `parse` has just read.
    spaces: std::cell::RefCell<Vec<super::namespaces::Space>>,
    /// Names that JavaScript stores in what can be an error.
    on_errors: std::cell::RefCell<Vec<String>>,
    functions: std::cell::RefCell<super::names::Functions>,
    sources: std::cell::RefCell<super::sources::Sources>,
    /// The files that are strict as a whole.
    strict: std::cell::RefCell<Vec<Span>>,
    /// The files that `new Worker` starts.
    workers: Vec<PathBuf>,
    /// Why these files must be read again, once they are all read.
    failed: Option<String>,
    /// The files of CommonJS whose exports are used as one value, and those
    /// that turn out to be so.
    whole: HashSet<PathBuf>,
    /// Those whose function is used as a value, so that its properties have to
    /// be there, too.
    valued: &'a std::cell::RefCell<HashSet<PathBuf>>,
    more: std::rc::Rc<std::cell::RefCell<HashSet<PathBuf>>>,
    /// The files of CommonJS that run when a function first requires them.
    lazy: HashSet<PathBuf>,
    later: std::rc::Rc<std::cell::RefCell<HashSet<PathBuf>>>,
    /// Whether a file of the program uses streams in ways that need
    /// `node:stream`, and whether one had been given less by then.
    streams: &'a std::cell::Cell<bool>,
    small: &'a std::cell::Cell<bool>,
    /// Whether the JavaScript of the program makes symbols, which can be names
    /// of events, and whether an emitter took only strings by then.
    symbols: &'a (std::cell::Cell<bool>, std::cell::Cell<bool>),
    /// All of them, and those of the file that `parse` reads next.
    copies: &'a Copies,
    /// The classes that extend what is known only when the program runs.
    bases: &'a std::cell::RefCell<super::bases::Bases>,
    copied: std::cell::RefCell<Vec<super::mixins::Wanted>>,
    /// Whether there is a `%j`, which `console.log` writes as JSON.
    formats_json: std::cell::Cell<bool>,
    /// Whether the program compares `process.argv` with its own path.
    asks_path: std::cell::Cell<bool>,
    /// Whether the next file to parse is one of the program, not one that the
    /// compiler makes.
    of_program: std::cell::Cell<bool>,
    /// Whether there is a `new Proxy` in TypeScript.
    proxies: std::cell::Cell<bool>,
    /// Whether a function asks if an `Iterable` is an array (`asked.rs`).
    asks: std::cell::Cell<bool>,
    /// Whether it uses `node:async_hooks`.
    contexts: std::cell::Cell<bool>,
    bigints: std::cell::RefCell<super::bigint::Used>,
}

/// The name of a statement before the statements of `Worker` file `k`.
pub(super) const WORKER: &str = "__worker$";
/// What is in the names of the variables of `Worker` files. Each thread has
/// its own.
pub(super) const OWN: &str = "$w";

/// How far after its source a copy of some code is: functions and variables are
/// known by their places.
const COPY: u32 = u32::MAX / 2 + 50_000_000;

/// Gives a copy of some code its places.
pub(super) struct Copied(u32);

/// How far the places of one copy are from those of the next.
const APART: u32 = 20_000_000;
const COPIES: u32 = 95;

impl Copied {
    /// The copy with number `n`.
    pub(super) fn new(n: u32) -> Option<Copied> {
        (n < COPIES).then_some(Copied(COPY + n * APART))
    }
}

impl VisitMut for Copied {
    fn visit_mut_span(&mut self, s: &mut Span) {
        if !s.is_dummy() && s.hi.0 < APART {
            *s = Span::new(s.lo + swc_common::BytePos(self.0), s.hi + swc_common::BytePos(self.0));
        }
    }
}

/// `span`, or what it is a copy of.
pub(super) fn original(span: Span) -> Span {
    let back = swc_common::BytePos(match span.lo.0.checked_sub(COPY).map(|n| n / APART) {
        Some(n) if n < COPIES => COPY + n * APART,
        _ => 0,
    });
    Span::new(span.lo - back, span.hi - back)
}

/// Where `span` starts, as `file:line:column`.
pub(super) fn position(cm: &SourceMap, span: Span) -> String {
    let span = original(span);
    // What a pass makes may have a place after all source.
    if span.is_dummy() || span.lo.0 > u32::MAX / 2 {
        return "the generated code".into();
    }
    let loc = cm.lookup_char_pos(span.lo);
    let file = match &*loc.file.name {
        FileName::Custom(name) => name.clone(),
        name => name.to_string(),
    };
    format!("{file}:{}:{}", loc.line, loc.col_display + 1)
}

pub(super) fn join(cm: &Lrc<SourceMap>, filename: &str, source: String, load: Load) -> R<Joined> {
    super::certain::with(|| join_all(cm, filename, source.clone(), load))
}

fn join_all(cm: &Lrc<SourceMap>, filename: &str, source: String, load: Load) -> R<Joined> {
    let (mut whole, mut lazy) = (HashSet::new(), HashSet::new());
    let bundles = super::bundles::Bundles::new(load);
    let load: Load = &|path| bundles.read(path);
    let (streams, small) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
    let symbols = Default::default();
    let copies = Copies::default();
    let bases = Default::default();
    let valued = std::cell::RefCell::new(HashSet::new());
    loop {
        let known = (whole.len(), lazy.len(), copies.borrow().len());
        let (more, later): (std::rc::Rc<std::cell::RefCell<HashSet<PathBuf>>>, std::rc::Rc<std::cell::RefCell<HashSet<PathBuf>>>) = Default::default();
        let done = join_files(cm, filename, source.clone(), load, (whole.clone(), more.clone()), (lazy.clone(), later.clone()), (&streams, &small), &symbols, (&copies, &bases, &valued));
        if streams.get() && small.replace(false) {
            continue;
        }
        if symbols.0.get() && symbols.1.replace(false) {
            continue;
        }
        whole.extend(more.take());
        lazy.extend(later.take());
        if bases.borrow_mut().grown() {
            continue;
        }
        // A function of CommonJS with properties that is used as a value.
        let before = whole.len();
        whole.extend(valued.take());
        if whole.len() > before {
            continue;
        }
        if done.is_ok() || (whole.len(), lazy.len(), copies.borrow().len()) == known {
            return done;
        }
    }
}

/// Classes that extend what a function of another file gives for these
/// literals, `class extends f("x") {}`: that file, the function there, and the
/// arguments, also as text. The file has a class for each (`mixins.rs`).
type Copies = std::cell::RefCell<Vec<(PathBuf, String, Vec<ast::Expr>, String)>>;

/// Files that are known to be special, and those that turn out to be so.
type Special = (HashSet<PathBuf>, std::rc::Rc<std::cell::RefCell<HashSet<PathBuf>>>);

/// `join`, with the files of CommonJS whose exports are used as one value, and
/// those that run when a function requires them. If that fails, there can be
/// more of them.
fn join_files(cm: &Lrc<SourceMap>, filename: &str, source: String, load: Load, (whole, more): Special, (lazy, later): Special, (streams, small): (&std::cell::Cell<bool>, &std::cell::Cell<bool>), symbols: &(std::cell::Cell<bool>, std::cell::Cell<bool>), (copies, bases, valued): (&Copies, &std::cell::RefCell<super::bases::Bases>, &std::cell::RefCell<HashSet<PathBuf>>)) -> R<Joined> {
    let mut j = Joiner { undeclared: Default::default(), copies, bases, valued, copied: Default::default(), streams, small, symbols, whole, more, lazy, later, cm, load, files: Vec::new(), ids: HashMap::new(), of: 0, formats_json: Default::default(), asks_path: Default::default(), of_program: Default::default(), proxies: Default::default(), asks: Default::default(), contexts: Default::default(), bigints: Default::default(), javascript: Default::default(), lifted: Default::default(), titles: Default::default(), named: Default::default(), spaces: Default::default(), functions: Default::default(), sources: Default::default(), strict: Default::default(), on_errors: Default::default(), workers: Vec::new(), failed: None };
    let main = normal(Path::new(filename));
    let mut roots = vec![j.add(&main, filename, source.clone())?];
    while let Some(path) = j.workers.get(j.of).cloned() {
        j.of += 1;
        let text = if path == main { Some(source.clone()) } else { load(&path) };
        roots.push(j.add(&path, &path.to_string_lossy(), text.expect("found before"))?);
    }
    if let Some(e) = j.failed.take() {
        return Err(e);
    }
    j.check()?;
    let mut orders = Vec::new();
    let mut seen = HashSet::new();
    for root in roots {
        let mut order = Vec::new();
        j.order(root, &mut seen, &mut order);
        orders.push(order);
    }
    // A file imported only for its types does not run.
    for (id, file) in j.files.iter().enumerate() {
        if seen.contains(&id) {
            continue;
        }
        // Nothing can tell whether a constant like `{ a: 1 }` was made.
        let runs = |s: &&ast::Stmt| match s {
            ast::Stmt::Decl(ast::Decl::Var(v)) => !v.decls.iter().all(|d| d.name.is_ident() && d.init.as_deref().is_none_or(made_of_literals)),
            ast::Stmt::Empty(_) | ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_) | ast::Decl::TsInterface(_) | ast::Decl::TsTypeAlias(_)) => false,
            _ => true,
        };
        if let Some(s) = file.stmts.iter().find(runs) {
            return j.err(s.span(), "a file that is only imported with `import type` can only declare types, functions, classes and constants made of literals");
        }
        orders[file.of].push(id);
    }
    j.finish(&orders)
}

/// The value in `const name = value;`.
fn constant<'s>(s: &'s ast::Stmt, name: &str) -> Option<&'s ast::Expr> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [d] = &v.decls[..] else { return None };
    d.init.as_deref().filter(|_| matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == *name))
}

/// The first passes for a file of JavaScript, which go by the places of names.
/// `based`: a file on the common base (`base.rs`), whose classes are functions.
fn begin(module: &mut ast::Module, based: bool) {
    super::twice::rewrite(module);
    super::file_arguments::rewrite(module);
    if based {
        super::added_files::rewrite(module);
    }
    super::natives::of_function(module);
    if !based {
        super::named_makers::rewrite(module);
    }
    super::early::rewrite(module);
    if !based {
        super::given_prototypes::rewrite(module);
        super::init_calls::rewrite(module);
    }
    super::own_statics::rewrite(module);
    super::global_classes::rewrite(module);
    super::own_names::rewrite(module);
    super::tdz::rewrite(module, false);
    super::one_name::rewrite(module);
    if !based {
        super::this_args::borrowed(module);
        super::open_functions::in_functions(module);
        super::open_functions::of_values(module);
        super::bases::of_object(module);
    }
}

/// Whether `e` is a literal, a function, or an object or array of these.
fn made_of_literals(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
        ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Minus | ast::UnaryOp::Void) && made_of_literals(&u.arg),
        ast::Expr::TsAs(a) => made_of_literals(&a.expr),
        ast::Expr::TsConstAssertion(a) => made_of_literals(&a.expr),
        ast::Expr::TsSatisfies(a) => made_of_literals(&a.expr),
        ast::Expr::Array(a) => a.elems.iter().flatten().all(|e| e.spread.is_none() && made_of_literals(&e.expr)),
        ast::Expr::Object(o) => o.props.iter().all(|p| matches!(p, ast::PropOrSpread::Prop(p) if match &**p {
            ast::Prop::KeyValue(kv) => !kv.key.is_computed() && made_of_literals(&kv.value),
            ast::Prop::Method(m) => !m.key.is_computed(),
            _ => false,
        })),
        _ => false,
    }
}

impl Joiner<'_> {
    fn err<T>(&self, span: Span, msg: impl std::fmt::Display) -> R<T> {
        Err(format!("{}: {msg}", position(self.cm, span)))
    }

    fn parse(&self, name: &str, source: String) -> R<ast::Module> {
        if name != "library.ts" && source.contains("%j") {
            self.formats_json.set(true);
        }
        if !name.starts_with("node:") && source.contains("argv") && ["import.meta", "__filename", "__dirname"].iter().any(|n| source.contains(n)) {
            self.asks_path.set(true);
        }
        if name != "library.ts" && !name.starts_with("node:") && STREAMS.iter().any(|s| source.contains(s)) {
            self.streams.set(true);
        }
        let javascript = super::untyped::is_javascript(name);
        let has_bare = source.contains("Object.create(null)");
        let source_requires = source.contains("createRequire") && !name.starts_with("node:");
        let copied = self.copied.take();
        let mut fm = self.cm.new_source_file(Lrc::new(FileName::Custom(name.into())), source);
        let mut parser = Parser::new(Syntax::Typescript(TsSyntax::default()), StringInput::from(&*fm), None);
        let mut module = parser.parse_module();
        let mut errors = parser.take_errors();
        let returns = errors.iter().any(|e| matches!(e.kind(), SyntaxError::ReturnNotAllowed));
        for again in [super::file_returns::rewrite, super::file_returns::exports_again] {
            if !javascript || name.ends_with(".mjs") || !returns && !fm.src.contains("var exports") {
                break;
            }
            if let Some(text) = module.as_ref().ok().and_then(|m| again(m, &fm.src, fm.start_pos)) {
                fm = self.cm.new_source_file(Lrc::new(FileName::Custom(name.into())), text);
                let mut parser = Parser::new(Syntax::Typescript(TsSyntax::default()), StringInput::from(&*fm), None);
                module = parser.parse_module();
                errors = parser.take_errors();
            }
        }
        if let Some(e) = errors.first() {
            return self.err(e.span(), e.kind().msg());
        }
        let mut module = module.or_else(|e| self.err(e.span(), e.kind().msg()))?;
        let of_program = self.of_program.take();
        let based = javascript && of_program && super::base::on();
        if based {
            let text = super::base::rewrite(&module, name, &fm.src, fm.start_pos);
            fm = self.cm.new_source_file(Lrc::new(FileName::Custom(name.into())), text);
            module = Parser::new(Syntax::Typescript(TsSyntax::default()), StringInput::from(&*fm), None).parse_module().or_else(|e| self.err(e.span(), e.kind().msg()))?;
            self.javascript.borrow_mut().push(Span::new(fm.start_pos, fm.end_pos));
        }
        if javascript {
            module.visit_with(&mut *self.titles.borrow_mut());
        }
        if name != "library.ts" && !name.starts_with("node:") {
            self.sources.borrow_mut().file(&module, &fm.src);
            if !javascript || name.ends_with(".mjs") || super::fixed_stores::strict(&module) {
                self.strict.borrow_mut().push(Span::new(fm.start_pos, fm.end_pos));
            }
        }
        if javascript {
            // First, as it goes by the places of the names.
            let strict = name.ends_with(".mjs") || super::fixed_stores::strict(&module);
            super::constants::rewrite(&mut module, strict);
            begin(&mut module, based);
        } else if name != "library.ts" && !name.starts_with("node:") {
            super::tdz::rewrite(&mut module, true);
        }
        let text = (name != "library.ts" && !name.starts_with("node:") && !based && (fm.src.contains("extends") || !copied.is_empty())).then(|| fm.src.to_string());
        if let Some(text) = text {
            let mut again = || {
                let fm = self.cm.new_source_file(Lrc::new(FileName::Custom(name.into())), text.clone());
                if javascript {
                    self.javascript.borrow_mut().push(Span::new(fm.start_pos, fm.end_pos));
                }
                let module = Parser::new(Syntax::Typescript(TsSyntax::default()), StringInput::from(&*fm), None).parse_module().ok()?;
                Some((module, fm.start_pos))
            };
            let names = super::mixins::expand(&mut module, fm.start_pos, &mut again, javascript, &copied);
            if !javascript && !names.is_empty() {
                super::mixins::typed(&mut module, &names);
            }
            self.lifted.borrow_mut().extend(names);
            if javascript {
                let mut whole = || {
                    let fm = self.cm.new_source_file(Lrc::new(FileName::Custom(name.into())), text.clone());
                    self.javascript.borrow_mut().push(Span::new(fm.start_pos, fm.end_pos));
                    let mut module = Parser::new(Syntax::Typescript(TsSyntax::default()), StringInput::from(&*fm), None).parse_module().ok()?;
                    let strict = name.ends_with(".mjs") || super::fixed_stores::strict(&module);
                    super::constants::rewrite(&mut module, strict);
                    begin(&mut module, based);
                    Some((module, fm.start_pos, fm.end_pos))
                };
                super::bases::expand(&mut module, fm.start_pos, name, &mut self.bases.borrow_mut(), &mut whole);
            }
        }
        if javascript {
            let own = super::undeclared::declared_in(&module);
            super::requires::outside(&mut module, &|spec| node_module(spec).is_some());
            super::natives::rewrite(&mut module, &own);
            super::kinds::in_javascript(&mut module, &own);
            if !based {
                self.lifted.borrow_mut().extend(super::kept_classes::rewrite(&mut module));
            }
            super::undeclared::of_global(&mut module);
            self.undeclared.borrow_mut().extend(super::undeclared::names(&module));
            super::undeclared::settled(&mut module);
            super::commonjs::converted(&mut module);
            super::commonjs::buffers(&mut module);
            super::commonjs::split(&mut module);
            super::quoted::fields(&mut module);
            if !based {
                super::inherited::rewrite(&mut module);
            }
        }
        if source_requires {
            super::create_require::rewrite(&mut module, &|spec| self.file_of(Path::new(name), spec));
        }
        if !javascript {
            // `declare global { ... }` only says what is there.
            module.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsModule(m))) if m.global));
            let (spaces, names) = super::namespaces::flatten(&mut module).or_else(|(span, why)| self.err(span, why))?;
            self.spaces.borrow_mut().extend(spaces);
            self.lifted.borrow_mut().extend(names);
            if name != "library.ts" && !name.starts_with("node:") {
                super::declared_classes::rewrite(&mut module);
                let named = super::published::rewrite(&mut module);
                self.lifted.borrow_mut().extend(named);
                module.visit_mut_with(&mut super::usings::Usings);
                super::known::ambient(&mut module);
                super::browser::rewrite(&mut module);
                super::named_literals::rewrite(&mut module.body, &mut []);
                super::call_forms::rewrite(&mut module);
                super::constructor_types::rewrite(&mut module);
                super::constructor_types::chained(&mut module);
                super::field_types::rewrite(&mut module);
                super::frozen_classes::rewrite(&mut module);
                super::given::rewrite(&mut module);
                super::guards::other_names(&mut module);
                super::never_fields::rewrite(&mut module);
                super::nested_any::rewrite(&mut module);
                super::array_likes::rewrite(&mut module);
                super::uncurried::rewrite(&mut module);
                super::this_args::rewrite(&mut module);
                super::given_args::rewrite(&mut module);
                super::known::typeofs(&mut module);
                super::instantiated::rewrite(&mut module);
                let mut typed = super::typed_proxies::Typed::default();
                module.visit_mut_with(&mut typed);
                if typed.any {
                    self.proxies.set(true);
                }
                super::lists::typed(&mut module);
                super::env_classes::rewrite(&mut module);
                super::globals::aliases_typed(&mut module);
                super::templates::calls(&mut module);
                super::generic_props::lift(&mut module);
                if !javascript {
                    module.visit_mut_with(&mut super::objects::LabeledRests::default());
                    module.visit_mut_with(&mut super::own_name::Satisfied);
                    module.visit_mut_with(&mut super::type_maps::NoInfer);
                    module.visit_mut_with(&mut super::guards::Truths::default());
                    module.visit_mut_with(&mut super::guards::OnlyTrue::default());
                    super::generic_members::name_results(&mut module.body);
                    module.visit_mut_with(&mut super::untyped_params::Untyped::default());
                    module.visit_mut_with(&mut super::begun::Casts);
                    module.visit_mut_with(&mut super::resume::FromAsync);
                    let own = super::undeclared::declared_in(&module);
                    self.lifted.borrow_mut().extend(super::error_fields::rewrite(&mut module, &own));
                    super::natives::rewrite(&mut module, &own);
                    super::kinds::rewrite(&mut module, &own);
                }
                module.visit_mut_with(&mut super::pairs::Pairs::new(&module));
                super::known_keys::rewrite(&mut module);
                super::class_values::targets(&mut module);
                super::known::values(&mut module);
                super::function_props::typed(&mut module);
                super::quoted::plain(&mut module);
                super::setters::typed(&mut module);
                super::growing::on_call(&mut module);
                super::peeks::rewrite(&mut module);
                module.visit_mut_with(&mut super::defaults::Defaults);
                super::defaults::computed(&mut module);
                super::defaults::iterators(&mut module);
                super::heirs::iterables(&mut module);
                super::compared::rewrite(&mut module);
                self.asks.set(self.asks.get() | super::asked::rewrite(&mut module));
                super::applied::rewrite(&mut module);
                super::deletes::copies(&mut module);
            }
        }
        if name.starts_with("node:") && has_bare {
            // `Object.create(null)`
            super::applied::rewrite(&mut module);
        }
        if name != "library.ts" && !name.starts_with("node:") {
            if javascript {
                super::arguments::defaults(&mut module);
            }
            super::compiled::called(&mut module);
            if javascript {
                super::compiled::assign_calls(&mut module);
            }
            super::by_name::instances(&mut module, javascript);
            if javascript {
                super::set_protos::plain(&mut module);
                super::env_classes::rewrite(&mut module);
                module.visit_mut_with(&mut super::pairs::TypedFrom);
                module.visit_mut_with(&mut super::optional_binds::Binds);
                module.visit_mut_with(&mut super::assigned_values::Values);
                super::frozen_classes::rewrite(&mut module);
                super::prototypes::quoted_in(&mut module);
                super::compiled::answered(&mut module);
                self.lifted.borrow_mut().extend(super::own_names::apart(&mut module));
                let names = super::factories::rewrite(&mut module);
                self.lifted.borrow_mut().extend(names);
                super::idle::rewrite(&mut module);
                super::own_iterators::rewrite(&mut module);
                module.visit_mut_with(&mut super::same_methods::OfRegExp);
                super::given_globals::rewrite(&mut module);
                super::globals::aliases_in(&mut module);
                super::commonjs::own_exports(&mut module);
                super::wrappers::rewrite(&mut module);
                super::by_name::looked(&mut module);
                super::proto_helpers::rewrite(&mut module);
                super::patched::rewrite(&mut module);
                module.visit_mut_with(&mut super::protos::Spread::default());
                super::compiled::rewrite(&mut module);
                super::open_functions::with_given_parents(&mut module);
                module.visit_mut_with(&mut super::accessors::Accessors);
                module.visit_mut_with(&mut super::hoist::Rests);
                super::hoist::functions(&mut module);
                super::hoist::rewrite(&mut module);
            }
            module.visit_with(&mut *self.functions.borrow_mut());
            if !javascript {
                module.visit_mut_with(&mut super::assigned_values::Values);
                super::import_types::rewrite(&mut module);
                super::global_this::rewrite(&mut module);
                super::node_forms::rewrite(&mut module);
                super::rest_overrides::rewrite(&mut module);
                // Before types of functions leave them.
                let mut queries = super::queries::Queries::locals(&module);
                module.visit_mut_with(&mut queries);
            }
            if javascript {
                super::symbols::of_functions(&mut module);
            }
            self.lifted.borrow_mut().extend(super::nested::lift(&mut module, javascript));
            module.visit_mut_with(&mut *self.bigints.borrow_mut());
            super::intl::rewrite(&mut module);
            super::symbols::rewrite(&mut module, javascript).or_else(|(span, why)| self.err(span, why))?;
            module.visit_with(&mut super::names::UnderSymbols(&mut self.functions.borrow_mut()));
        } else if name.starts_with("node:") {
            module.visit_with(&mut super::names::OfLibrary(&mut self.functions.borrow_mut()));
        } else if name == "library.ts" {
            module.visit_with(&mut super::names::OfLibrary(&mut self.functions.borrow_mut()));
            super::symbols::interfaces(&mut module);
        }
        if javascript {
            module.visit_mut_with(&mut super::nested::Members);
            // Its types come from the whole program (`finish`).
            self.javascript.borrow_mut().push(Span::new(fm.start_pos, fm.end_pos));
            return Ok(module);
        }
        let typed = name != "library.ts" && !name.starts_with("node:");
        if typed {
            super::int_uses::rewrite(&mut module);
            super::own_name::rewrite(&mut module);
        }
        let mut simpler = desugar::File::default();
        simpler.typed = typed;
        module.visit_mut_with(&mut simpler);
        let mut generators = resume::Rewrite::default();
        module.visit_mut_with(&mut generators);
        match simpler.error.or(generators.error) {
            Some((span, why)) => self.err(span, why),
            None => Ok(module),
        }
    }

    /// Parses a file and everything it imports.
    fn add(&mut self, path: &Path, name: &str, source: String) -> R<usize> {
        let id = self.files.len();
        self.files.push(File::default());
        self.ids.insert((self.of, path.to_path_buf()), id);
        let uses_crypto = source.contains("crypto") && !name.starts_with("node:");
        let has_emitters = source.contains("events") && !name.starts_with("node:") && !super::untyped::is_javascript(name);
        let has_streams = ["stdin", "ReadStream", "process.on", "process.emit", "posix"].iter().any(|n| source.contains(n)) && !name.starts_with("node:");
        if super::untyped::is_javascript(name) && (source.contains("Symbol(") || source.contains("Symbol.for(")) {
            self.symbols.0.set(true);
        }
        if !self.lazy.contains(path) {
            let of = self.copies.borrow().iter().enumerate().filter(|(_, c)| c.0 == path).map(|(k, c)| (c.1.clone(), super::mixins::copy_name(&c.1, k), c.2.clone())).collect();
            self.copied.replace(of);
        }
        self.of_program.set(true);
        let mut module = self.parse(name, source)?;
        let spaces = self.spaces.take();
        if uses_crypto {
            global_crypto(&mut module);
        }
        if has_emitters {
            emitters(&mut module);
        }
        if has_streams {
            streams(&mut module, super::untyped::is_javascript(name));
        }
        let mut made = None;
        if super::untyped::is_javascript(name) {
            let entry = id == 0;
            let common = !module.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_)));
            if common {
                made = super::commonjs::to_modules(&mut module, path, entry, &super::commonjs::About {
                    there: &|spec| self.found(path, spec).is_some(),
                    file: &|spec| self.file_of(path, spec),
                    lazy: &|spec| matches!(self.found(path, spec), Some(Some(p)) if self.lazy.contains(&p)),
                    whole: self.whole.contains(path),
                    own_lazy: self.lazy.contains(path),
                }).or_else(|(span, why)| self.err(span, why))?;
            }
            if made.is_none() {
                module.visit_mut_with(&mut super::untyped::TopThis(common));
            }
        }
        let commonjs = made.is_some();
        // A file that runs late, and has `import` and `export`.
        let late = !commonjs && self.lazy.contains(path);
        let mut dynamic = HashSet::new();
        // Whether Node takes it for a module: also with an `await` outside functions.
        let first = module.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) || name.ends_with(".mjs") || name.ends_with(".mts") || super::resume::yields(&module);
        let mut silent = made.as_ref().is_some_and(|m| m.quiet);
        if name != "library.ts" && !name.starts_with("node:") {
            if !commonjs {
                silent = super::dynamic_imports::quiet(&module);
            }
            let mut imports = super::dynamic_imports::Imports { there: &|spec| self.found(path, spec).is_some(), made: Vec::new(), defaults: super::dynamic_imports::defaults(&module) };
            module.visit_mut_with(&mut imports);
            dynamic = super::dynamic_imports::spans(&imports.made);
            if super::untyped::is_javascript(name) && super::base::on() {
                imports.made.extend(super::added_files::imports(&module));
            }
            module.body.extend(imports.made.into_iter().map(|d| ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(d))));
        }
        // The names of parts of what `require` gives.
        let mut parts = 0;
        // The functions that run files, by where the imports are.
        let mut loads: HashMap<u32, String> = HashMap::new();
        let mut file = File { of: self.of, commonjs, quiet: commonjs && silent, built_in: name.starts_with("node:"), javascript: super::untyped::is_javascript(name), ..File::default() };
        self.add_spaces(id, &mut file, spaces)?;
        // Jobs come before those of `process.nextTick` after the program, but
        // not in a file without `import` and `export`.
        let jobs_first = id == 0 && !commonjs && first;
        // A class is no value, and a function is better not to be one.
        let mut fixed = HashSet::new();
        // Nor is a type, also with a constant of the same name.
        let (mut types, mut changing) = (HashSet::new(), HashSet::new());
        for item in &module.body {
            let d = match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
                _ => continue,
            };
            match d {
                ast::Decl::Class(_) | ast::Decl::Fn(_) => declared(d, &mut fixed),
                ast::Decl::TsInterface(_) | ast::Decl::TsTypeAlias(_) => declared(d, &mut types),
                ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Const => declared(d, &mut changing),
                _ => {}
            }
        }
        fixed.extend(types.into_iter().filter(|n| !changing.contains(n)));
        for item in module.body {
            let d = match item {
                ast::ModuleItem::Stmt(s) => {
                    file.stmts.push(s);
                    continue;
                }
                ast::ModuleItem::ModuleDecl(d) => d,
            };
            match d {
                ast::ModuleDecl::Import(d) => {
                    if d.with.is_some() || d.phase != ast::ImportPhase::Evaluation {
                        return self.err(d.span, "this kind of import is not supported yet");
                    }
                    // Types of a package that is not installed: nothing is known
                    // of them.
                    let spec = d.src.value.to_string_lossy();
                    let named = |s: &ast::ImportSpecifier| matches!(s, ast::ImportSpecifier::Named(n) if d.type_only || n.is_type_only);
                    if !d.specifiers.is_empty() && d.specifiers.iter().all(named) && node_module(&spec).is_none() && spec != "greent:threads" && !spec.starts_with('.') && self.packages(path, &spec, false).is_empty() {
                        for s in &d.specifiers {
                            file.stmts.push(any_type(s.local(), s.span()));
                        }
                        continue;
                    }
                    let from = self.import(path, &d.src, d.type_only, &mut file)?;
                    let called = dynamic.contains(&d.span);
                    let maybe = called || late || made.as_ref().is_some_and(|m| m.maybe.contains(&d.span));
                    if maybe && !self.files[from].built_in && !self.files[from].quiet && !self.files[from].lazy && !self.being_read(from) {
                        // One that exports nothing becomes one when it is lazy.
                        let nothing = |f: &File| f.javascript && f.exports.is_empty() && f.stars.is_empty();
                        if called || late || self.files[from].commonjs || commonjs && self.files[from].javascript || nothing(&self.files[from]) {
                            self.later.borrow_mut().extend(self.path_of(from));
                        }
                        // Going on finds the others, too.
                        let found: R<()> = self.err(d.span, "`require` in a function or a condition is only supported yet for files of CommonJS");
                        if found.is_err() && self.later.borrow().is_empty() {
                            return found.map(|()| 0);
                        }
                        self.failed.get_or_insert(found.expect_err("it is one"));
                        continue;
                    }
                    // Also one that requires this file, whose end is not known yet.
                    let runs_late = self.files[from].lazy || self.being_read(from) && self.path_of(from).is_some_and(|p| self.lazy.contains(&p));
                    if runs_late {
                        let name = format!("%load{from}");
                        file.imports.entry(name.clone()).or_insert(Source { from: From::Name(from, super::lazy::LOAD.into()), span: d.span });
                        if maybe && !late || called {
                            loads.insert(d.span.lo.0, name);
                        } else {
                            let expr = Box::new(super::lazy::call(&name, d.span));
                            file.stmts.push(ast::Stmt::Expr(ast::ExprStmt { span: d.span, expr }));
                        }
                    }
                    let mut of_all = None;
                    for s in d.specifiers {
                        // `const { a } = require("m")`, where `a` is a property
                        // of all that `m` exports.
                        let takes_parts = commonjs || self.files[from].javascript && !d.type_only && !matches!(&s, ast::ImportSpecifier::Named(n) if n.is_type_only);
                        if let (true, ast::ImportSpecifier::Named(n)) = (takes_parts, &s) {
                            let name = n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string());
                            if self.part(from, &name) {
                                // "default" is all of the exports here.
                                let name = if commonjs { super::commonjs::own(&name) } else { &name };
                                let span = s.span();
                                let ns = of_all.get_or_insert_with(|| {
                                    let ns = format!("%all{parts}");
                                    parts += 1;
                                    file.imports.insert(ns.clone(), Source { from: From::Namespace(from), span });
                                    ns
                                });
                                let obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(ns.as_str().into(), span)));
                                let value = ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
                                let var = ast::VarDeclarator { span, name: ast::Pat::Ident(n.local.clone().into()), init: Some(Box::new(value)), definite: false };
                                file.stmts.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![var], ..Default::default() }))));
                                continue;
                            }
                        }
                        // A type of a package in JavaScript, which only its
                        // `.d.ts` declares: nothing is known of it.
                        if let ast::ImportSpecifier::Named(n) = &s {
                            let name = n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string());
                            if !file.javascript && (d.type_only || n.is_type_only) && self.files[from].javascript && self.no_type(from, &name, s.span()) {
                                file.stmts.push(any_type(&n.local, s.span()));
                                continue;
                            }
                        }
                        let from = match &s {
                            ast::ImportSpecifier::Named(n) => {
                                let name = n.imported.as_ref().map_or(n.local.sym.to_string(), |i| i.atom().to_string());
                                let spec = d.src.value.to_string_lossy();
                                let all = spec.strip_prefix("node:").unwrap_or(&spec);
                                if name == "promises" && self.files[from].built_in && all == "fs" {
                                    From::Namespace(self.built_in(&format!("{all}/promises"))?.expect("in the list"))
                                } else if name == "strict" && matches!(&*d.src.value.to_string_lossy(), "assert" | "node:assert") {
                                    From::Namespace(self.built_in("assert/strict")?.expect("in the list"))
                                } else if commonjs && name == DEFAULT {
                                    // `require("m").default` is `exports.default`.
                                    From::Name(from, super::compiled::EITHER_DEFAULT.into())
                                } else {
                                    From::Name(from, name)
                                }
                            }
                            // `import fs from "node:fs"` is all of it, and so
                            // is what `require` gives.
                            ast::ImportSpecifier::Default(_) if commonjs || self.files[from].mixed() => From::Namespace(from),
                            ast::ImportSpecifier::Default(_) => From::Name(from, DEFAULT.into()),
                            ast::ImportSpecifier::Namespace(_) => From::Namespace(from),
                        };
                        let source = Source { from, span: s.span() };
                        let local = s.local();
                        if file.imports.insert(local.sym.to_string(), source).is_some() {
                            return self.err(local.span, format!("`{}` is imported twice", local.sym));
                        }
                    }
                }
                ast::ModuleDecl::ExportDecl(d) => {
                    let mut names = HashSet::new();
                    declared(&d.decl, &mut names);
                    // The signatures of an overloaded function come before it.
                    let overload = matches!(&d.decl, ast::Decl::Fn(f) if f.function.body.is_none());
                    for n in names.into_iter().filter(|_| !overload) {
                        self.export(&mut file, d.span, n.clone(), From::Local(n))?;
                    }
                    file.stmts.push(ast::Stmt::Decl(d.decl));
                }
                ast::ModuleDecl::ExportNamed(d) => {
                    let from = match &d.src {
                        Some(src) => Some(self.import(path, src, d.type_only, &mut file)?),
                        None => None,
                    };
                    for s in d.specifiers {
                        let (name, source) = match (&s, from) {
                            (ast::ExportSpecifier::Named(n), _) => {
                                let orig = n.orig.atom().to_string();
                                let name = n.exported.as_ref().map_or(orig.clone(), |e| e.atom().to_string());
                                (name, from.map_or(From::Local(orig.clone()), |f| From::Name(f, orig)))
                            }
                            (ast::ExportSpecifier::Namespace(n), Some(f)) => (n.name.atom().to_string(), From::Namespace(f)),
                            _ => return self.err(s.span(), "this kind of export is not supported yet"),
                        };
                        self.export(&mut file, s.span(), name, source)?;
                    }
                }
                ast::ModuleDecl::ExportAll(d) => {
                    let from = self.import(path, &d.src, d.type_only, &mut file)?;
                    file.stars.push(from);
                }
                ast::ModuleDecl::ExportDefaultDecl(d) => {
                    let unnamed = |ident: Option<ast::Ident>| ident.unwrap_or(ast::Ident::new_no_ctxt(DEFAULT.into(), d.span));
                    let decl = match d.decl {
                        ast::DefaultDecl::Class(c) => {
                            ast::Decl::Class(ast::ClassDecl { ident: unnamed(c.ident), declare: false, class: c.class })
                        }
                        ast::DefaultDecl::Fn(f) => {
                            ast::Decl::Fn(ast::FnDecl { ident: unnamed(f.ident), declare: false, function: f.function })
                        }
                        ast::DefaultDecl::TsInterfaceDecl(i) => ast::Decl::TsInterface(i),
                    };
                    let mut names = HashSet::new();
                    declared(&decl, &mut names);
                    for n in names {
                        self.export(&mut file, d.span, DEFAULT.into(), From::Local(n))?;
                    }
                    file.stmts.push(ast::Stmt::Decl(decl));
                }
                ast::ModuleDecl::ExportDefaultExpr(ast::ExportDefaultExpr { span, expr }) if matches!(&*expr, ast::Expr::Ident(i) if fixed.contains(&*i.sym)) => {
                    let ast::Expr::Ident(i) = *expr else { unreachable!() };
                    self.export(&mut file, span, DEFAULT.into(), From::Local(i.sym.to_string()))?;
                }
                ast::ModuleDecl::ExportDefaultExpr(d) => {
                    self.export(&mut file, d.span, DEFAULT.into(), From::Local(DEFAULT.into()))?;
                    let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(DEFAULT.into(), d.span).into());
                    let var = ast::VarDeclarator { span: d.span, name, init: Some(d.expr), definite: false };
                    file.stmts.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl {
                        span: d.span,
                        kind: ast::VarDeclKind::Const,
                        decls: vec![var],
                        ..Default::default()
                    }))));
                }
                d => return self.err(d.span(), "this kind of import or export is not supported"),
            }
        }
        if commonjs || !dynamic.is_empty() {
            file.stmts.visit_mut_with(&mut super::lazy::Calls(&|at| loads.get(&at).cloned()));
        }
        // What it runs first counts too. One that is being read has begun.
        file.quiet = silent && file.runs.iter().chain(&file.requires).all(|f| self.files[*f].quiet || self.files[*f].built_in || self.files[*f].lazy || commonjs && self.being_read(*f));
        if (commonjs || late) && self.lazy.contains(path) {
            file.lazy = true;
            file.stmts = super::lazy::wrap(std::mem::take(&mut file.stmts), |s| run(s).is_some() || file.javascript && !super::base::on() && super::prototypes::of_class(s), !file.javascript);
            self.export(&mut file, Span::default(), super::lazy::LOAD.into(), From::Local(super::lazy::LOAD.into()))?;
        }
        for s in &file.stmts {
            if let ast::Stmt::Decl(d) = s {
                declared(d, &mut file.decls);
            }
        }
        if file.javascript {
            super::untyped::var_names(&file.stmts, &mut file.decls);
        }
        let same: Vec<String> = file.imports.iter().filter(|(n, s)| file.decls.contains(*n) && matches!(s.from, From::Namespace(f) if self.files[f].space)).map(|(n, _)| n.clone()).collect();
        for name in same {
            let source = file.imports.remove(&name).expect("it is from there");
            let From::Namespace(f) = source.from else { unreachable!("checked above") };
            if let Some(e) = file.exports.get_mut(&name).filter(|e| matches!(e.from, From::Namespace(_))) {
                e.from = From::Local(name.clone());
            }
            file.merged.insert(name, f);
        }
        // An import that a local variable hides somewhere gets another name.
        let mut locals = Locals::default();
        file.stmts.iter().for_each(|s| locals.top(s));
        let hidden: Vec<String> = file.imports.keys().filter(|n| locals.0.contains(*n) && !file.decls.contains(*n)).cloned().collect();
        for name in hidden {
            let new = format!("{name}%import");
            file.stmts.visit_mut_with(&mut super::nested::Global::one(&name, &new));
            let source = file.imports.remove(&name).expect("it is from there");
            file.imports.insert(new.clone(), source);
            for s in file.exports.values_mut() {
                if matches!(&s.from, From::Local(n) if *n == name) {
                    s.from = From::Local(new.clone());
                }
            }
            self.lifted.borrow_mut().push((new, name));
        }
        let module = self.ids.get(&(self.of, PathBuf::from("node:worker_threads"))).copied();
        let started = |s: &Source| matches!(&s.from, From::Name(f, n) if Some(*f) == module && n == "Worker");
        if let Some(name) = file.imports.iter().find(|(_, s)| started(s)).map(|(n, _)| n.clone()) {
            let mut starts = Starts { joiner: self, path, name, error: None, javascript: file.javascript };
            file.stmts.visit_mut_with(&mut starts);
            if let Some(e) = starts.error {
                return Err(e);
            }
        }
        // `process` needs no import.
        let mut used = Idents::default();
        file.stmts.visit_with(&mut used);
        if used.0.contains("process") && !file.decls.contains("process") && !file.imports.contains_key("process") {
            let mut locals = Locals::default();
            file.stmts.iter().for_each(|s| locals.top(s));
            if !locals.0.contains("process") {
                let from = self.built_in("process")?.expect("in the list");
                file.runs.push(from);
                file.imports.insert("process".into(), Source { from: From::Name(from, DEFAULT.into()), span: Span::default() });
            }
        }
        if jobs_first && self.ids.contains_key(&(self.of, PathBuf::from("node:process"))) {
            file.stmts.insert(0, super::desugar::ticks_later());
        }
        if let Some(n) = self.handed_on(&file) {
            file.stmts.retain(|s| constant(s, "%default").is_none());
            let from = file.imports[&n].from.clone();
            file.exports.get_mut(DEFAULT).expect("just seen").from = from;
        }
        self.files[id] = file;
        Ok(id)
    }

    /// The `namespace`s of file `id`, each as what a file of its own exports.
    fn add_spaces(&mut self, id: usize, file: &mut File, spaces: Vec<super::namespaces::Space>) -> R<()> {
        let first = self.files.len();
        let at: HashMap<String, usize> = spaces.iter().enumerate().map(|(i, s)| (s.name.clone(), first + i)).collect();
        for s in spaces {
            let mut own = File { space: true, of: self.of, ..File::default() };
            for (name, new) in s.members {
                let from = at.get(&new).map_or_else(|| From::Decl(id, new.clone()), |f| From::Namespace(*f));
                own.exports.insert(name, Source { from, span: s.span });
            }
            self.files.push(own);
            let f = at[&s.name];
            if s.exported {
                self.export(file, s.span, s.name.clone(), From::Namespace(f))?;
            }
            file.imports.insert(s.name, Source { from: From::Namespace(f), span: s.span });
        }
        Ok(())
    }

    fn export(&self, file: &mut File, span: Span, name: String, from: From) -> R<()> {
        if let Some(before) = file.exports.get(&name) {
            // `export interface A` and `export const A` are one name.
            if matches!((&before.from, &from), (From::Local(a), From::Local(b)) if a == b) {
                return Ok(());
            }
            // So are an interface and the namespace with its other types.
            let space = |from: &From| matches!(from, From::Namespace(f) if self.files[*f].space);
            match (&before.from, &from) {
                (From::Local(n), of) if *n == name && space(of) => return Ok(()),
                (of, From::Local(n)) if *n == name && space(of) => {}
                _ => return self.err(span, format!("`{name}` is exported twice")),
            }
        }
        file.exports.insert(name, Source { from, span });
        Ok(())
    }

    /// `x` where a file is `module.exports = require("./other.js")`, which is
    /// `import x` here, and the other has a `default` among its exports.
    fn handed_on(&self, file: &File) -> Option<String> {
        let only = file.commonjs && file.exports.len() == 1 && matches!(&file.exports.get(DEFAULT)?.from, From::Local(n) if n == "%default");
        let ast::Expr::Ident(x) = file.stmts.iter().filter(|_| only).find_map(|s| constant(s, "%default"))? else { return None };
        let From::Namespace(f) = file.imports.get(&*x.sym)?.from else { return None };
        self.files[f].exports.contains_key(super::commonjs::OWN_DEFAULT).then(|| x.sym.to_string())
    }

    /// Whether file `id` is being read, as one of those that need it.
    fn being_read(&self, id: usize) -> bool {
        let f = &self.files[id];
        f.stmts.is_empty() && f.exports.is_empty() && f.imports.is_empty()
    }

    /// Whether `name` is only a property of what file `id` exports.
    fn part(&self, id: usize, name: &str) -> bool {
        // Each of both requires the other: it is known from the last time.
        if self.being_read(id) {
            return self.path_of(id).is_some_and(|p| self.whole.contains(&p));
        }
        let f = &self.files[id];
        // `__exportStar(require("./types"), exports)` next to a new
        // `module.exports`
        let in_star = || {
            let whole = self.path_of(id).is_some_and(|p| self.whole.contains(&p));
            !whole || f.stars.iter().any(|s| !matches!(self.exported(*s, name, Span::default(), &mut HashSet::new()), Ok(None)))
        };
        f.commonjs && f.exports.contains_key(DEFAULT) && !f.exports.contains_key(super::commonjs::own(name)) && (f.stars.is_empty() || !in_star())
    }

    /// Reads file `id` again as one whose exports are one value, if it can be.
    fn needs_whole(&self, id: usize) {
        if self.files[id].commonjs && self.failed.is_none() {
            self.more.borrow_mut().extend(self.path_of(id).filter(|p| !self.whole.contains(p)));
        }
    }

    /// Notes which functions of CommonJS files, `module.exports = f`, that have
    /// properties, `module.exports.g = g`, these statements use as values.
    fn note_values(&self, stmts: &[ast::Stmt], names: &HashMap<String, Entity>) {
        let mut used = Values::default();
        stmts.iter().for_each(|s| s.visit_with(&mut used));
        for e in used.0.iter().filter_map(|n| names.get(n)) {
            let (Entity::Namespace(f) | Entity::Decl(f, _)) = e;
            let file = &self.files[*f];
            let more = file.exports.keys().any(|k| !matches!(&**k, DEFAULT | "__esModule" | super::commonjs::OWN_DEFAULT));
            if file.commonjs && !file.built_in && more && file.exports.contains_key(DEFAULT) && !matches!(e, Entity::Decl(_, n) if file.exports.contains_key(n) && n != DEFAULT) {
                self.valued.borrow_mut().extend(self.path_of(*f).filter(|p| !self.whole.contains(p)));
            }
        }
    }

    /// Whether file `id` and those whose exports it hands on are ES modules of
    /// the program.
    fn only_exports(&self, id: usize) -> bool {
        let (mut files, mut seen) = (vec![id], HashSet::new());
        while let Some(f) = files.pop() {
            let file = &self.files[f];
            if file.commonjs || file.built_in || file.space || file.exports.is_empty() && file.stars.is_empty() {
                return false;
            }
            if seen.insert(f) {
                files.extend(&file.stars);
            }
        }
        true
    }

    fn path_of(&self, id: usize) -> Option<PathBuf> {
        self.ids.iter().find(|(_, i)| **i == id).map(|((_, path), _)| path.clone())
    }

    /// One of the modules in `node/`.
    fn built_in(&mut self, spec: &str) -> R<Option<usize>> {
        let name = spec.strip_prefix("node:").unwrap_or(spec);
        let names = node_names(name).filter(|_| super::lenient::on());
        let Some(mut source) = node_module(spec).or(names.map(|_| "")) else { return Ok(None) };
        if name == "async_hooks" {
            self.contexts.set(true);
        }
        if name == "greent:streams" && !self.streams.get() {
            source = include_str!("node/stdin_stream.ts");
            self.small.set(true);
        }
        if name == "zlib" && !self.streams.get() {
            source = include_str!("node/zlib.ts");
            self.small.set(true);
        }
        // No file has this path.
        let path = PathBuf::from(format!("node:{name}"));
        if let Some(id) = self.ids.get(&(self.of, path.clone())) {
            return Ok(Some(*id));
        }
        let mut source = source.to_string();
        if matches!(name, "events" | "stream" | "readline" | "greent:streams" | "zlib") {
            if self.symbols.0.get() {
                for (text, any) in [("name: string, f: ", "name: any, f: "), ("emit(name: string", "emit(name: any"), ("isteners(name: string", "isteners(name: any"), ("istenerCount(name: string", "istenerCount(name: any"), ("__text(names[0])", "names[0]"), ("Map<string, Entry[]>", "Map<any, Entry[]>"), ("  #name: string;", "  #name: any;"), ("of: EventEmitter, name: string", "of: EventEmitter, name: any"), ("eventNames(): string[]", "eventNames(): any[]")] {
                    source = source.replace(text, any);
                }
            } else {
                self.symbols.1.set(true);
            }
        }
        // On the common base a class is a function with a prototype.
        if spec.strip_prefix("node:").unwrap_or(spec) == "util" && super::base::on() {
            let start = source.find("  throw new Error(\"util.inherits").expect("`util.ts` has it");
            let end = start + source[start..].find('\n').expect("a line");
            source.replace_range(start..end, "  __inheritsNow(ctor, superCtor);");
        }
        if name == "events" && !self.javascript.borrow().is_empty() {
            // JavaScript gives emitters and streams properties of its own.
            source = source.replacen("  #most: number = 10;\n", "  #most: number = 10;\n  declare __more?: Record<string, unknown>;\n", 1);
        }
        let id = self.add(&path, &format!("node:{name}"), source)?;
        self.add_missing(id, name, names.unwrap_or_default())?;
        Ok(Some(id))
    }

    /// The functions of Node's module `module` that it does not have here yet:
    /// each says so when it is called. `names` are those of Node.
    fn add_missing(&mut self, id: usize, module: &str, names: &str) -> R<()> {
        let missing: Vec<&str> = names.split(' ').filter_map(|n| n.strip_suffix("()")).filter(|n| matches!(self.exported(id, n, Span::default(), &mut HashSet::new()), Ok(None))).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let text: String = missing.iter().map(|n| format!("const __lacks_{n}: any = __lacks(\"node:{module}.{n}\");\n")).collect();
        let made = self.parse(&format!("node:{module}"), text)?;
        let file = &mut self.files[id];
        file.stmts.extend(made.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }));
        for n in missing {
            file.decls.insert(format!("__lacks_{n}"));
            file.exports.insert(n.into(), Source { from: From::Local(format!("__lacks_{n}")), span: Span::default() });
        }
        Ok(())
    }

    /// The paths that `spec` can stand for in the file at `path`, which is
    /// one of CommonJS or not. As TypeScript finds files: `./a.ts`, `./a.js`
    /// for a.ts, `./a`, and `./a` for a/index.ts.
    fn paths(&self, base: PathBuf, commonjs: bool) -> Vec<PathBuf> {
        let text = base.to_string_lossy().into_owned();
        let mut paths = Vec::new();
        if text.ends_with(".ts") {
            paths.push(base.clone());
        }
        if let Some(stem) = text.strip_suffix(".js") {
            paths.push(format!("{stem}.ts").into());
        }
        if super::untyped::is_javascript(&text) || text.ends_with(".json") {
            paths.push(base.clone());
        }
        paths.push(format!("{text}.ts").into());
        paths.push(base.join("index.ts"));
        if commonjs {
            paths.push(format!("{text}.js").into());
            paths.push(format!("{text}.json").into());
            paths.push(base.join("index.js"));
        }
        paths
    }

    /// The paths that a package's name, such as `ms` or `@a/b/lib/c.js`, can
    /// stand for: in `node_modules` of the folders around the file.
    fn packages(&self, path: &Path, spec: &str, commonjs: bool) -> Vec<PathBuf> {
        if spec.starts_with('#') {
            let whole = std::path::absolute(path).unwrap_or(path.to_path_buf());
            let own = path.ancestors().skip(1);
            let above = whole.ancestors().skip(path.components().count()).skip(1);
            let about = own.chain(above).find_map(|f| Some((f, (self.load)(&f.join("package.json"))?)));
            let Some((folder, json)) = about else { return Vec::new() };
            return match super::packages::Package::read(&json).and_then(|p| p.inside(spec, commonjs)) {
                Some(to) if to.starts_with("./") => vec![normal(&folder.join(to))],
                Some(to) if !to.starts_with('#') => self.packages(path, &to, commonjs),
                _ => Vec::new(),
            };
        }
        let parts = if spec.starts_with('@') { 2 } else { 1 };
        let at = spec.match_indices('/').nth(parts - 1).map_or(spec.len(), |(i, _)| i);
        let (name, rest) = (&spec[..at], spec[at..].trim_start_matches('/'));
        if name.is_empty() || name.starts_with('/') || name.contains(':') {
            return Vec::new();
        }
        let whole = std::path::absolute(path).unwrap_or(path.to_path_buf());
        // Relative while it can be, for shorter messages.
        let own = path.ancestors().skip(1).map(Path::to_path_buf);
        let above = whole.ancestors().skip(path.components().count()).skip(1).map(Path::to_path_buf);
        for folder in own.chain(above).filter(|f| !f.ends_with("node_modules")) {
            let base = normal(&folder.join("node_modules").join(name));
            let about = (self.load)(&base.join("package.json")).and_then(|t| super::packages::Package::read(&t));
            if let Some(about) = &about {
                if let Some(to) = about.exported(rest, commonjs) {
                    return vec![normal(&base.join(to))];
                }
            }
            // V8 gives the callers of a function to `Error.prepareStackTrace`,
            // which `depd` needs; its file for browsers does without them.
            let looks_up = |p: &PathBuf| (self.load)(p).is_some_and(|t| t.contains("Error.prepareStackTrace"));
            let plain = about.as_ref().filter(|_| rest.is_empty()).and_then(|a| Some((a.browser.as_ref()?, a.main.as_deref().unwrap_or("index.js"))));
            if let Some((browser, main)) = plain {
                if self.paths(normal(&base.join(main)), true).iter().any(looks_up) {
                    return self.paths(normal(&base.join(browser)), true);
                }
            }
            let paths = match (rest, about.and_then(|a| a.main)) {
                ("", Some(main)) => [self.paths(normal(&base.join(main)), true), vec![base.join("index.js")]].concat(),
                ("", None) => vec![base.join("index.js"), base.join("index.ts"), base.join("index.json")],
                (rest, _) => self.paths(normal(&base.join(rest)), true),
            };
            if paths.iter().any(|p| (self.load)(p).is_some()) {
                return paths;
            }
        }
        Vec::new()
    }

    /// Whether the file at `path` is a source in TypeScript of a package, or
    /// names one: `./node_modules/@noble/curves/src/ed25519.ts`. What it
    /// imports from packages then comes from their sources too, as JavaScript
    /// says no types, and so that no package is there twice.
    fn takes_sources(&self, path: &Path) -> bool {
        let source = |p: &Path| p.extension().is_some_and(|e| e == "ts") && p.components().any(|c| c.as_os_str() == "node_modules");
        let names = |t: String| t.split(['"', '\'']).skip(1).step_by(2).any(|s| s.starts_with('.') && source(Path::new(s)));
        source(path) || path.extension().is_some_and(|e| e == "ts") && (self.load)(path).is_some_and(names)
    }

    /// `src/x.ts` in the package for its `x.js`, `dist/x.js` or `lib/x.js`.
    fn sources_of(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let of = |p: &PathBuf| {
            let text = p.to_string_lossy();
            let at = text.rfind("node_modules/")? + "node_modules/".len();
            let parts = if text[at..].starts_with('@') { 2 } else { 1 };
            let (i, _) = text[at..].match_indices('/').nth(parts - 1)?;
            let (base, file) = (&text[..at + i], text[at + i + 1..].strip_suffix(".js")?);
            let file = file.strip_prefix("dist/").or(file.strip_prefix("lib/")).unwrap_or(file);
            Some(PathBuf::from(format!("{base}/src/{file}.ts")))
        };
        paths.iter().filter_map(of).filter(|p| (self.load)(p).is_some()).collect()
    }

    /// The paths that `./x` can stand for: a file, or a folder, of which
    /// `package.json` can name the file.
    fn relative(&self, base: PathBuf) -> Vec<PathBuf> {
        let main = (self.load)(&base.join("package.json")).and_then(|t| super::packages::Package::read(&t)).and_then(|a| a.main);
        let paths = self.paths(base.clone(), true);
        let Some(main) = main else { return paths };
        let (index, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.parent() == Some(&base));
        [files, self.paths(normal(&base.join(main)), true), index].concat()
    }

    /// Whether `spec` in the file at `path` stands for something, and the file
    /// if it is one of the program.
    fn found(&self, path: &Path, spec: &str) -> Option<Option<PathBuf>> {
        let paths = match spec {
            _ if node_module(spec).is_some() => return Some(None),
            _ if spec.starts_with("./") || spec.starts_with("../") => self.relative(normal(&path.parent().unwrap_or(Path::new("")).join(spec))),
            _ => self.packages(path, spec, true),
        };
        paths.into_iter().find(|p| (self.load)(p).is_some()).map(Some)
    }

    /// What `require.resolve(spec)` gives in the file at `path`.
    fn file_of(&self, path: &Path, spec: &str) -> Option<String> {
        Some(match self.found(path, spec)? {
            Some(p) => std::path::absolute(&p).unwrap_or(p).to_string_lossy().into_owned(),
            None => spec.into(),
        })
    }

    /// The file that `src` names in the file at `path`.
    fn import(&mut self, path: &Path, src: &ast::Str, type_only: bool, file: &mut File) -> R<usize> {
        let spec = src.value.to_string_lossy().into_owned();
        // The variables of the file are only there on its own thread.
        if self.of > 0 && spec == "greent:threads" {
            return self.err(src.span, "the file of a `Worker` cannot use `greent:threads` yet");
        }
        if let Some(id) = self.built_in(&spec)? {
            if !type_only {
                file.runs.push(id);
            }
            return Ok(id);
        }
        if let Some((name, text)) = super::added_files::source(&spec) {
            let path = PathBuf::from(format!("greent/{name}"));
            let id = match self.ids.get(&(self.of, path.clone())) {
                Some(id) => *id,
                None => self.add(&path, &format!("greent/{name}"), text.into())?,
            };
            if file.commonjs {
                file.requires.push(id);
            }
            file.runs.push(id);
            return Ok(id);
        }
        let paths = if spec.starts_with("./") || spec.starts_with("../") {
            let base = normal(&path.parent().unwrap_or(Path::new("")).join(&spec));
            if file.commonjs {
                self.relative(base)
            } else {
                // `./pgn` for pgn.js, as bundlers take it.
                let more = [format!("{}.js", base.to_string_lossy()).into(), base.join("index.js")];
                [self.paths(base, false), more.into()].concat()
            }
        } else {
            let paths = self.packages(path, &spec, file.commonjs);
            let sources = if self.takes_sources(path) { self.sources_of(&paths) } else { Vec::new() };
            [sources, paths].concat()
        };
        if paths.is_empty() {
            return self.err(src.span, format!("cannot import `{spec}`: it is not in `node_modules`, and not one of Node's modules that are supported yet"));
        }
        let mut found = paths.iter().find_map(|p| self.ids.get(&(self.of, p.clone())).copied());
        if found.is_none() {
            if let Some((p, source)) = paths.iter().find_map(|p| Some((p, (self.load)(p)?))) {
                let name = p.to_string_lossy();
                found = Some(match name.ends_with(".json") {
                    true => self.add(p, &format!("{name}.js"), format!("module.exports = {source}"))?,
                    false => self.add(p, &name, source)?,
                });
            }
        }
        let Some(id) = found else {
            return self.err(src.span, format!("cannot find `{spec}`"));
        };
        if file.commonjs && self.files[id].javascript {
            file.requires.push(id);
            let name = super::records::text(&format!("{RUN}{id}"), src.span);
            file.stmts.push(ast::Stmt::Expr(ast::ExprStmt { span: src.span, expr: Box::new(name) }));
        } else if !type_only {
            file.runs.push(id);
        }
        Ok(id)
    }

    /// What `name` exported by file `id` stands for.
    fn exported(&self, id: usize, name: &str, span: Span, seen: &mut HashSet<(usize, String)>) -> R<Option<Entity>> {
        if !seen.insert((id, name.to_string())) {
            return Ok(None);
        }
        let file = &self.files[id];
        let name = match name {
            super::compiled::EITHER_DEFAULT if file.exports.contains_key(super::commonjs::OWN_DEFAULT) => super::commonjs::OWN_DEFAULT,
            super::compiled::EITHER_DEFAULT => DEFAULT,
            name => name,
        };
        if let Some(source) = file.exports.get(name) {
            return self.entity(id, source, seen).map(Some);
        }
        let mut found = None;
        // `export *` leaves out the default export.
        for &star in file.stars.iter().filter(|_| name != DEFAULT) {
            let e = self.exported(star, name, span, seen)?;
            if e.is_some() && found.is_some() && e != found {
                return self.err(span, format!("`{name}` is exported by more than one `export *`"));
            }
            found = found.or(e);
        }
        Ok(found)
    }

    /// What file `id` exports, in the order of the names, if it can be an
    /// object: a module with nothing that changes. `constants` are
    /// the names in each file that keep their values.
    fn whole_space(&self, id: usize, constants: &[HashSet<String>]) -> Option<Vec<(String, Entity)>> {
        let mut names = std::collections::BTreeSet::new();
        let (mut files, mut seen) = (vec![id], HashSet::new());
        while let Some(f) = files.pop() {
            let file = &self.files[f];
            // The default export of a module of Node can be all of it.
            let whole = file.built_in && file.exports.contains_key(DEFAULT);
            if file.commonjs || whole || file.space {
                return None;
            }
            if seen.insert(f) {
                names.extend(file.exports.keys().filter(|n| f == id || *n != DEFAULT).cloned());
                files.extend(&file.stars);
            }
        }
        let mut out = Vec::new();
        for name in names.into_iter().filter(|n| n != super::lazy::LOAD) {
            let (f, own) = match self.exported(id, &name, Span::default(), &mut HashSet::new()).ok()?? {
                Entity::Decl(f, own) => (f, own),
                // `export * as inner from "./inner.js"`
                inner => {
                    out.push((name, inner));
                    continue;
                }
            };
            // `export { URL }` of what the library has.
            let of_library = self.files[f].built_in && !self.files[f].decls.contains(&own);
            // One that runs late has its values when `import()` gives them.
            let late = self.files[id].lazy && !constants[f].contains(&format!("type {own}"));
            if constants[f].contains(&own) || of_library || late {
                out.push((name, Entity::Decl(f, own)));
            } else if !constants[f].contains(&format!("type {own}")) {
                return None;
            }
        }
        Some(out)
    }

    /// Whether what the JavaScript file `id` exports as `name` is no class:
    /// `import type { K }` is then of its `.d.ts` only.
    fn no_type(&self, id: usize, name: &str, span: Span) -> bool {
        match self.exported(id, name, span, &mut HashSet::new()) {
            Ok(None) => true,
            Ok(Some(Entity::Decl(f, name))) => {
                let class = |s: &ast::Stmt| match s {
                    ast::Stmt::Decl(ast::Decl::Class(c)) => *c.ident.sym == *name,
                    ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().any(|d| {
                        matches!(&d.name, ast::Pat::Ident(b) if *b.id.sym == *name) && matches!(d.init.as_deref(), Some(ast::Expr::Class(_) | ast::Expr::Ident(_)))
                    }),
                    // One can be a constructor.
                    ast::Stmt::Decl(ast::Decl::Fn(f)) => *f.ident.sym == *name,
                    _ => false,
                };
                self.files[f].javascript && !self.files[f].stmts.iter().any(class)
            }
            _ => false,
        }
    }

    /// The name for a `name` that Node's module `f` does not have here: that
    /// of a variable that is not declared, or `undefined` if Node has none.
    fn not_there(&self, f: usize, name: &str) -> String {
        let module = self.ids.iter().find(|(_, i)| **i == f).map_or(String::new(), |((_, p), _)| p.to_string_lossy().into_owned());
        match node_names(module.trim_start_matches("node:")) {
            Some(names) if name != DEFAULT && !names.split(' ').any(|n| n.trim_end_matches("()") == name) => "undefined".into(),
            _ => format!("{module}.{name}"),
        }
    }

    /// What `source` stands for in file `id`.
    fn entity(&self, id: usize, source: &Source, seen: &mut HashSet<(usize, String)>) -> R<Entity> {
        let span = source.span;
        match &source.from {
            From::Namespace(f) => Ok(Entity::Namespace(*f)),
            From::Decl(f, name) => Ok(Entity::Decl(*f, name.clone())),
            From::Name(f, name) => match self.exported(*f, name, span, seen)? {
                Some(e) => Ok(e),
                // `export { default as path } from "node:path"` is all of it.
                None if name == DEFAULT && self.files[*f].built_in => Ok(Entity::Namespace(*f)),
                // The statements that use it end the program (`lenient.rs`).
                None if super::lenient::on() && self.files[id].javascript && self.files[*f].built_in => Ok(Entity::Decl(*f, self.not_there(*f, name))),
                None => {
                    self.needs_whole(*f);
                    self.err(span, format!("the imported file has no export `{name}`"))
                }
            },
            From::Local(name) => match self.files[id].imports.get(name) {
                Some(source) => self.entity(id, source, seen),
                None if self.files[id].decls.contains(name) => Ok(Entity::Decl(id, name.clone())),
                // `Worker` of `node:worker_threads` is a class of the library.
                None if self.files[id].built_in => Ok(Entity::Decl(id, name.clone())),
                None => self.err(span, format!("`{name}` is exported but not declared")),
            },
        }
    }

    /// Checks the exports that nothing imports, too.
    fn check(&self) -> R<()> {
        for (id, file) in self.files.iter().enumerate() {
            for (name, source) in file.imports.iter().filter(|(n, _)| file.decls.contains(*n)) {
                return self.err(source.span, format!("`{name}` is both imported and declared"));
            }
            for source in file.imports.values().chain(file.exports.values()) {
                self.entity(id, source, &mut HashSet::new())?;
            }
        }
        Ok(())
    }

    /// Adds file `id` after what it imports, as JS runs them.
    fn order(&self, id: usize, seen: &mut HashSet<usize>, order: &mut Vec<usize>) {
        if seen.insert(id) {
            for &f in self.files[id].runs.iter().chain(&self.files[id].requires) {
                self.order(f, seen, order);
            }
            order.push(id);
        }
    }

    /// Adds the types to the files of JavaScript, and simplifies them as
    /// `parse` does the others.
    fn typed(&self, scripts: &mut [Vec<ast::Stmt>], (outside, elsewhere): (Option<&HashSet<String>>, &HashSet<String>), of_node: &super::own_methods::OfNode, renamed: &[(String, String)], fixes: &mut super::fixed_stores::Fixes) -> R<(bool, bool, bool, (bool, bool), Vec<(String, String)>)> {
        let mut named = Named::default();
        scripts.iter().for_each(|f| f.visit_with(&mut named));
        *self.named.borrow_mut() = named.0.into_iter().filter_map(|(c, name)| Some((c, name?))).collect();
        if let Some(text) = super::globals::rewrite(scripts, outside, elsewhere) {
            let module = self.parse("globals.js", text)?;
            let stmts = module.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None });
            scripts[0].splice(0..0, stmts);
        }
        let mut looked = MethodNames::default();
        scripts.iter().for_each(|s| s.visit_with(&mut looked));
        if !looked.read.is_empty() {
            let text = looked.read.iter().map(|n| format!("function {METHOD}{n}(...a) {{ return this.{n}(...a); }}\n")).collect();
            let module = self.parse("methods.js", text)?;
            let stmts = module.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None });
            scripts[0].splice(0..0, stmts);
        }
        // What `builtin_protos.rs` adds.
        let mut methods = BTreeSet::new();
        let mut wrong = None;
        let mut prototypes = |scripts: &mut [Vec<ast::Stmt>]| {
            let old = |n: &str| renamed.iter().find(|(new, _)| new == n).map_or(n.into(), |(_, old)| old.clone());
            let mut parse = |name: &str, text: String| match self.parse(name, text) {
                Ok(m) => m.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect(),
                Err(e) => {
                    wrong = Some(e);
                    Vec::new()
                }
            };
            if let Some(class) = of_node.emitter() {
                super::emitters::rewrite(scripts, class, of_node.stream(), &mut parse);
            }
            methods = super::builtin_protos::rewrite(scripts, &old, &mut parse);
        };
        if self.bases.borrow().any() {
            let place = |span: Span| {
                let at = self.cm.lookup_byte_offset(span.lo);
                match &*at.sf.name {
                    FileName::Custom(name) => Some((name.clone(), at.pos.0)),
                    _ => None,
                }
            };
            let old = |n: &str| renamed.iter().find(|(new, _)| new == n).map_or(n.into(), |(_, old)| old.clone());
            super::bases::find(scripts, &mut self.bases.borrow_mut(), &place, &old);
            super::bases::resolve(scripts, &self.bases.borrow(), &place);
        }
        let super::untyped::Added { taken, gives_this, by_name, on_values, reflects, in_functions, on_errors, mut names } = super::untyped::add_types(scripts, outside, of_node, &mut prototypes);
        if let Some(e) = wrong {
            return Err(e);
        }
        self.on_errors.replace(on_errors);
        names.extend(looked.read.iter().map(|n| (format!("{METHOD}{n}"), n.clone())));
        names.extend(methods.iter().map(|(c, n)| (super::builtin_protos::function(c, n), n.clone())));
        // They take any number of arguments.
        for s in &scripts[0] {
            let ast::Stmt::Decl(ast::Decl::Fn(f)) = s else { continue };
            let name = f.ident.sym.strip_prefix(METHOD).or_else(|| super::builtin_protos::method(&f.ident.sym).map(|m| m.1));
            if let Some(n) = name {
                let mut functions = self.functions.borrow_mut();
                let about = functions.0.entry(f.function.span.lo.0).or_default();
                about.1 = about.1 & !0xffff | super::builtin_protos::length(n);
                let length = about.1;
                functions.1.insert(f.ident.sym.to_string(), length);
            }
        }
        if !taken.is_empty() {
            let mut functions = self.functions.borrow_mut();
            let mut names = Vec::new();
            for s in scripts.iter().flatten() {
                if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                    if taken.contains(&f.function.span.lo.0) {
                        names.push(f.ident.sym.to_string());
                    }
                }
            }
            for name in names {
                let own = renamed.iter().find(|(new, _)| *new == name).and_then(|(_, own)| functions.1.get(own)).copied();
                *functions.1.entry(name).or_insert(own.unwrap_or_default()) |= super::this::TAKES;
            }
            for at in taken {
                functions.0.entry(at).or_default().1 |= super::this::TAKES;
            }
        }
        self.functions.borrow_mut().0.insert(super::this::AROUND.lo.0, (String::new(), super::this::TAKES));
        if !gives_this {
            self.functions.borrow_mut().0.insert(super::this::NOT_GIVEN, Default::default());
        }
        let titles: HashMap<String, String> = {
            let all = self.titles.borrow();
            let classes = scripts.iter().flatten().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c) } else { None });
            classes.filter_map(|c| Some((c.ident.sym.to_string(), all.of(&c.class)?.0.clone()?))).collect()
        };
        let shown = |c: &str| titles.get(c).cloned().unwrap_or_else(|| own_name(renamed, c));
        let source = |c: &ast::Class| {
            let of = self.titles.borrow().of(c).map(|t| t.1);
            (self.sources.borrow().text(self.cm, original(of.unwrap_or(c.span)).lo.0), of.is_some())
        };
        let found = super::class_values::replace(scripts, shown, reflects, &source);
        let values = found.is_some();
        if let Some(found) = found {
            let mut module = self.parse("classes.js", found.text)?;
            module.visit_mut_with(&mut super::class_values::Named(&found.names));
            let mut functions = self.functions.borrow_mut();
            let mut stmts: Vec<ast::Stmt> = module.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
            for (s, about) in stmts.iter().zip(found.shown) {
                if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                    functions.0.insert(v.decls[0].init.as_ref().expect("it has a value").span().lo.0, about);
                }
            }
            functions.0.extend(found.bound);
            scripts[0].append(&mut stmts);
        }
        if let Some((text, names)) = super::shown::rewrite(scripts) {
            let mut module = self.parse("shown.ts", text)?;
            module.visit_mut_with(&mut super::class_values::Named(&names));
            scripts[0].extend(module.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }));
        }
        if fixes.any {
            scripts.iter().for_each(|s| s.visit_with(fixes));
            let strict = self.strict.borrow();
            let is_strict = |s: Span| strict.iter().any(|f| f.contains(original(s)));
            scripts.iter_mut().for_each(|s| super::fixed_stores::rewrite(s, fixes, &is_strict));
        }
        let mut simpler = desugar::File::last();
        let mut generators = resume::Rewrite::for_javascript();
        for s in scripts {
            let body = std::mem::take(s).into_iter().map(ast::ModuleItem::Stmt).collect();
            let mut module = ast::Module { body, ..Default::default() };
            module.visit_mut_with(&mut simpler);
            module.visit_mut_with(&mut generators);
            *s = module.body.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
        }
        match simpler.error.take().or(generators.error.take()) {
            Some((span, why)) => self.err(span, why),
            None => Ok((by_name, on_values, values, (reflects, in_functions), names)),
        }
    }

    /// `f(require("stream"))` in JavaScript gives the class `Stream`, which
    /// has the other exports as static members. It gets them here.
    fn whole_classes(&mut self, meanings: &[HashMap<String, Entity>]) {
        let mut found = BTreeSet::new();
        for (id, file) in self.files.iter().enumerate().filter(|(_, f)| f.javascript && !f.built_in) {
            let spaces: HashMap<&str, usize> = meanings[id].iter().filter_map(|(n, e)| if let Entity::Namespace(f) = e { Some((n.as_str(), *f)) } else { None }).filter(|(_, f)| self.files[*f].built_in && self.files[*f].exports.contains_key(DEFAULT)).collect();
            if !spaces.is_empty() {
                let mut values = SpaceValues { spaces: &spaces, found: &mut found };
                file.stmts.visit_with(&mut values);
            }
        }
        for f in found {
            let Some(Source { from: From::Local(class), .. }) = self.files[f].exports.get(DEFAULT) else { continue };
            let class = class.clone();
            let names: Vec<(String, String)> = self.files[f].exports.iter().filter(|(n, _)| *n != DEFAULT && **n != *super::lazy::LOAD).filter_map(|(n, s)| if let From::Local(own) = &s.from { Some((n.clone(), own.clone())) } else { None }).collect();
            let stmts = &mut self.files[f].stmts;
            let mut values = HashSet::new();
            for s in stmts.iter() {
                if let ast::Stmt::Decl(d @ (ast::Decl::Class(_) | ast::Decl::Fn(_) | ast::Decl::Var(_))) = s {
                    declared(d, &mut values);
                }
            }
            let Some(c) = stmts.iter_mut().find_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c).filter(|c| *c.ident.sym == *class) } else { None }) else { continue };
            let span = c.class.span;
            let has: HashSet<String> = c.class.body.iter().filter_map(|m| match m {
                ast::ClassMember::ClassProp(p) if p.is_static => super::objects::prop_name(&p.key),
                ast::ClassMember::Method(m) if m.is_static => super::objects::prop_name(&m.key),
                _ => None,
            }).collect();
            let mut out = Vec::new();
            for (name, own) in names.into_iter().filter(|(n, own)| !has.contains(n) && values.contains(own)) {
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                let key = ast::IdentName::new(name.as_str().into(), span);
                c.class.body.push(ast::ClassMember::ClassProp(ast::ClassProp { span, key: ast::PropName::Ident(key.clone()), is_static: true, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(any) })), ..Default::default() }));
                let to = ast::MemberExpr { span, obj: Box::new(super::records::ident(&class, span)), prop: ast::MemberProp::Ident(key) };
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
                out.push(super::protos::statement(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(super::records::ident(&own, span)) })));
            }
            stmts.append(&mut out);
        }
    }

    fn finish(mut self, orders: &[Vec<usize>]) -> R<Joined> {
        if !self.bigints.borrow().any {
            self.files.iter_mut().filter(|f| !f.built_in).for_each(|f| f.stmts.visit_mut_with(&mut super::bits::Functions));
        }
        // Objects that are frozen, and what stores in them.
        let mut fixes = super::fixed_stores::Fixes::default();
        self.files.iter().filter(|f| !f.built_in).for_each(|f| f.stmts.visit_with(&mut fixes));
        if fixes.any {
            // Those of JavaScript follow in `typed`, when classes are classes.
            self.files.iter_mut().filter(|f| !f.built_in && !f.javascript).for_each(|f| super::fixed_stores::rewrite(&mut f.stmts, &fixes, &|_| true));
        }
        // What each file's names mean, for those that are not its own locals.
        let mut meanings = Vec::new();
        let mut used = Vec::new();
        for (id, file) in self.files.iter().enumerate() {
            let mut names = HashMap::new();
            for (local, source) in &file.imports {
                names.insert(local.clone(), self.entity(id, source, &mut HashSet::new())?);
            }
            for name in &file.decls {
                names.insert(name.clone(), Entity::Decl(id, name.clone()));
            }
            meanings.push(names);
            let mut idents = Idents::default();
            file.stmts.visit_with(&mut idents);
            used.push(idents.0);
        }
        self.whole_classes(&meanings);
        let all: HashSet<&String> = used.iter().flatten().collect();
        let mut new_names: HashMap<(usize, String), String> = HashMap::new();
        let mut renamed = Vec::new();
        for (id, file) in self.files.iter().enumerate() {
            let mut hides = HashSet::new();
            for s in &file.stmts {
                if let ast::Stmt::Decl(d @ (ast::Decl::Class(_) | ast::Decl::Fn(_) | ast::Decl::Var(_))) = s {
                    declared(d, &mut hides);
                }
            }
            // On the common base, a class of the program is a function, which has
            // no type for what the library names.
            hides.retain(|n| LANGUAGE.contains(&&**n) || super::globals::is_function(n) || super::base::on() && file.javascript && super::base::is_native(n));
            for name in &file.decls {
                let entity = Entity::Decl(id, name.clone());
                let taken = |other: usize| {
                    other != id && used[other].contains(name) && meanings[other].get(name) != Some(&entity)
                };
                // The compiler knows its own functions by this.
                let like_own = name.starts_with("__") && !file.built_in;
                if file.of == 0 && name != DEFAULT && !like_own && !hides.contains(name) && !(0..self.files.len()).any(taken) {
                    continue;
                }
                let mut new = format!("{}{name}{}{id}", if like_own { "_$" } else { "" }, if file.of == 0 { "$m" } else { OWN });
                while all.contains(&new) {
                    new.push('_');
                }
                renamed.push((new.clone(), name.clone()));
                new_names.insert((id, name.clone()), new);
            }
        }
        // Several files can have a function with the same name.
        for (id, file) in self.files.iter().enumerate() {
            let mut functions = self.functions.borrow_mut();
            for s in &file.stmts {
                let mut found: Vec<(&str, u32)> = Vec::new();
                match s {
                    ast::Stmt::Decl(ast::Decl::Fn(f)) => found.push((&f.ident.sym, f.function.span.lo.0)),
                    ast::Stmt::Decl(ast::Decl::Var(v)) => found.extend(v.decls.iter().filter_map(|d| match (&d.name, d.init.as_deref()) {
                        (ast::Pat::Ident(i), Some(ast::Expr::Arrow(a))) => Some((&*i.id.sym, a.span.lo.0)),
                        (ast::Pat::Ident(i), Some(ast::Expr::Fn(f))) => Some((&*i.id.sym, f.function.span.lo.0)),
                        _ => None,
                    })),
                    _ => {}
                }
                for (name, at) in found {
                    let Some(length) = functions.0.get(&at).map(|f| f.1) else { continue };
                    let now = new_names.get(&(id, name.to_string())).cloned().unwrap_or(name.to_string());
                    functions.1.insert(now, length);
                }
            }
        }
        let lifted = self.lifted.take();
        for (_, own) in &mut renamed {
            if let Some((_, old)) = lifted.iter().find(|(new, _)| new == own) {
                own.clone_from(old);
            }
        }
        renamed.extend(lifted);
        // `a$m1` is a part of `a$m12`, and of `aa$m1`.
        renamed.sort_by_key(|(new, _)| std::cmp::Reverse(new.len()));
        let mut body = Vec::new();
        // Where the statements of each file of JavaScript go in `body`.
        let (mut scripts, mut places) = (Vec::new(), Vec::new());
        let mut own_locale = false;
        let mut required: HashSet<usize> = self.files.iter().flat_map(|f| &f.requires).copied().collect();
        self.files.iter().flat_map(|f| &f.runs).for_each(|id| _ = required.remove(id));
        let constants: Vec<HashSet<String>> = self.files.iter().map(|f| constants_of(&f.stmts)).collect();
        for (k, id) in orders.iter().enumerate().flat_map(|(k, o)| o.iter().enumerate().map(move |(i, id)| ((i == 0).then_some(k), *id))) {
            if let Some(k) = k.filter(|k| *k > 0) {
                let name = ast::Expr::Ident(ast::Ident::new_no_ctxt(format!("{WORKER}{}", k - 1).into(), Span::default()));
                body.push(ast::ModuleItem::Stmt(ast::Stmt::Expr(ast::ExprStmt { span: Span::default(), expr: Box::new(name) })));
            }
            // The objects for the namespaces that this file uses as values.
            let spaces: HashMap<usize, Vec<(String, Entity)>> = match self.files[id].commonjs && !super::lenient::on() {
                true => HashMap::new(),
                false => {
                    let mut all = HashMap::new();
                    let mut waiting: Vec<usize> = meanings[id].values().filter_map(|e| if let Entity::Namespace(f) = e { Some(*f) } else { None }).collect();
                    let mut seen = HashSet::new();
                    while let Some(f) = waiting.pop() {
                        if !seen.insert(f) {
                            continue;
                        }
                        // `ns.inner` can be a value where `ns` cannot.
                        for source in self.files[f].exports.values() {
                            if let Ok(Entity::Namespace(inner)) = self.entity(f, source, &mut HashSet::new()) {
                                waiting.push(inner);
                            }
                        }
                        if let Some(has) = self.whole_space(f, &constants) {
                            all.insert(f, has);
                        }
                    }
                    all
                }
            };
            let mut stmts = std::mem::take(&mut self.files[id].stmts);
            let mut locals = Locals::default();
            for s in &stmts {
                locals.top(s);
            }
            if self.files[id].javascript && !self.files[id].built_in {
                self.note_values(&stmts, &meanings[id]);
            }
            let mut r = Rename { joiner: &self, names: &meanings[id], locals: &locals.0, javascript: self.files[id].javascript, imports: &self.files[id].imports, new_names: &new_names, error: None, id, spaces: &spaces, used: BTreeMap::new() };
            let whole = |id: usize| self.path_of(id).map(|p| std::path::absolute(&p).unwrap_or(p));
            if let (false, Some(path)) = (self.files[id].built_in, whole(id)) {
                stmts.visit_mut_with(&mut super::import_meta::Members { path, entry: id == 0 });
            }
            if self.files[id].built_in && self.path_of(id).is_some_and(|p| p == Path::new("node:process")) {
                let main = whole(0).filter(|_| self.asks_path.get()).map_or(String::new(), |p| p.to_string_lossy().into_owned());
                stmts.visit_mut_with(&mut super::import_meta::Main(main));
            }
            r.check_locals(&stmts)?;
            stmts.visit_mut_with(&mut r);
            if let Some(e) = r.error {
                return Err(e);
            }
            // `const %space3 = { a, b: b$m3 }`
            for (name, value) in std::mem::take(&mut r.used).into_iter().rev() {
                let at = stmts.iter().take_while(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).count();
                stmts.insert(at, super::captures::constant(&name, value, Span::default()));
            }
            if self.files[id].javascript {
                places.push((body.len(), id));
                scripts.push(stmts);
            } else {
                body.extend(stmts.into_iter().map(ast::ModuleItem::Stmt));
            }
        }
        let mut wanted: HashSet<String> = HashSet::new();
        let mut library_text = LIBRARY.to_string();
        if self.asks.get() {
            library_text = library_text.replace("//%N ", "");
        }
        if self.proxies.get() {
            library_text = library_text.replace("//%y ", "");
        }
        if super::by_name::asks_iterators(&body) {
            library_text = library_text.replace("//%C ", "");
        }
        if self.contexts.get() {
            library_text = library_text.replace("//%K ", "");
        }
        if self.formats_json.get() {
            let none = "function __formatJson(x: unknown): string {";
            library_text = library_text.replacen(none, &format!("{none} if (true) return __JSON_stringify(x) ?? \"undefined\";"), 1);
        }
        let mut methods: Vec<String> = Vec::new();
        let mut on_errors = super::untyped::on_errors(&scripts);
        let loose_errors = super::grown::on_errors(&scripts);
        let mut gives_stack = GivesStack(false);
        if loose_errors {
            scripts.iter().for_each(|f| f.visit_with(&mut gives_stack));
        }
        let mut replaced: &[&str] = &[];
        let mut with_setters = Vec::new();
        let mut script_values = false;
        let mut script_classes = HashSet::new();
        if scripts.is_empty() && super::by_name::finds_methods(&body) {
            let mut names = MethodNames::default();
            body.iter().for_each(|i| i.visit_with(&mut names));
            names.of_proxies();
            names.choose();
            methods = names.find_in(&mut library_text);
        }
        if !scripts.is_empty() {
            if super::wrappers::any(&mut scripts) {
                library_text = library_text.replace("//%W ", "").replace("//%j ", "");
                if super::base::on() {
                    library_text = library_text.replace("//%g ", "");
                }
            }
            super::js_enums::rewrite(&mut scripts, &mut body);
            super::named_literals::rewrite(&mut body, &mut scripts);
            if super::base::on() {
                super::base::from_typescript(&mut body, &scripts);
            }
            let mut outside = Idents::default();
            body.iter().for_each(|i| i.visit_with(&mut outside));
            let typed = self.files.iter().any(|f| !f.javascript && !f.built_in);
            let of_node = super::own_methods::of_node(&mut body, &scripts);
            let mut elsewhere = HashSet::new();
            for d in body.iter().filter_map(|i| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i { Some(d) } else { None }) {
                declared(d, &mut elsewhere);
            }
            let (by_name, on_values, values, (reflects, in_functions), names) = self.typed(&mut scripts, (typed.then_some(&outside.0), &elsewhere), &of_node, &renamed, &mut fixes)?;
            renamed.splice(0..0, names);
            script_values = values;
            let class = |s: &ast::Stmt| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c.ident.sym.to_string()) } else { None };
            script_classes = scripts.iter().flatten().filter_map(class).collect();
            if values {
                replaced = &super::class_values::ASKED;
                library_text = library_text.replace("//%c ", "");
            }
            let mut names = MethodNames::default();
            scripts.iter().for_each(|s| s.visit_with(&mut names));
            names.of_proxies();
            if !names.read.is_empty() {
                let cases: String = names.read.iter().map(|n| (n, names.of_value(n))).filter(|n| !n.1.is_empty()).map(|(n, is)| format!(" case \"{n}\": return {is};")).collect();
                let none = "function __hasMethod(x: any, key: string): boolean {";
                library_text = library_text.replacen(none, &format!("{none} switch (key) {{{cases} }}"), 1);
            }
            // Those of the classes that the language's modules give.
            if names.computed {
                let mut others = MethodNames::default();
                body.iter().filter(|i| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(_))))).for_each(|i| i.visit_with(&mut others));
                let named: Vec<String> = others.classes.into_iter().filter(|n| !n.starts_with(['#', '@']) && !n.starts_with("__") && names.named(n)).collect();
                names.classes.extend(named);
            }
            // What an object has from a prototype that is an instance.
            let by_name = by_name || super::set_protos::any(&scripts) || super::open_functions::any(&scripts);
            // `x[k]` and `k in x` of an `x` that can be anything: only the
            // methods whose names are among the strings.
            let some = !by_name && names.computed && names.classes.iter().any(|n| names.named(n));
            // `n in map` and `typeof map[n]`, without a call.
            let on_values = on_values || names.computed && super::base::on();
            if names.computed && names.all.contains("size") && ["Map", "Set"].iter().any(|n| names.used.contains(*n)) {
                library_text = library_text.replace("//%T ", "");
            }
            if by_name || on_values || some {
                names.choose();
                if some {
                    let named: BTreeSet<String> = names.classes.iter().filter(|n| names.named(n)).cloned().collect();
                    names.classes = named;
                } else if !by_name {
                    names.classes.clear();
                }
                if !on_values {
                    names.texts.clear();
                }
                methods = names.find_in(&mut library_text);
            }
            (library_text, with_setters) = super::grown::with_setters(library_text, &scripts);
            if super::prototypes::any_marked(&scripts) {
                library_text = library_text.replace("//%v ", "");
            }
            if super::grown::any(&scripts) || super::grown::protos(&scripts) {
                library_text = library_text.replace("//%g ", "");
                if super::grown::protos(&scripts) {
                    library_text = library_text.replace("//%w ", "");
                }
            }
            let (on_lists, odd) = super::grown::on_lists(&scripts);
            let below = odd || super::grown::below_lists(&scripts);
            if below {
                library_text = library_text.replace("//%d ", "");
            }
            // On the base `Object.defineProperty` works on all objects.
            let defines = super::base::on() && (scripts.iter().any(|f| super::base::defines(f)) || super::grown::on_others(&scripts));
            if below || on_lists || defines {
                library_text = library_text.replace("//%r ", "");
            }
            if reflects {
                library_text = super::reflect::library(&library_text);
                if below || on_lists || defines {
                    library_text = library_text.replace("//%r ", "");
                }
                if super::grown::any(&scripts) || super::grown::protos(&scripts) {
                    library_text = library_text.replace("//%g ", "");
                    if super::grown::protos(&scripts) {
                        library_text = library_text.replace("//%w ", "");
                    }
                }
            }
            if super::grown::late_json(&scripts) {
                library_text = library_text.replace("//%S ", "").replace("//%j ", "");
            }
            if super::set_protos::any(&scripts) {
                library_text = library_text.replace("//%z ", "").replace("//%q ", "");
            }
            if super::arguments::any(&scripts) {
                library_text = library_text.replace("//%R ", "");
            }
            if in_functions {
                library_text = library_text.replace("//%q ", "");
            }
            if let Some(names) = super::late_accessors::names(&scripts) {
                let empty = super::late_accessors::NAMES;
                library_text = library_text.replace("//%6 ", "").replace("//%g ", "").replacen(empty, &format!("{empty}{names}"), 1);
            }
            if super::open_functions::any(&scripts) {
                library_text = library_text.replace("//%5 ", "").replace("//%g ", "").replace("//%z ", "").replace("//%q ", "");
            }
            if super::bases::asks(&scripts) {
                library_text = library_text.replace("//%Q ", "").replace("//%q ", "");
            }
            let primitives = super::primitives::defined(&scripts);
            if !primitives.is_empty() {
                let known = methods.iter().position(|m| m == super::primitives::TO_PRIMITIVE);
                let at = known.unwrap_or_else(|| {
                    methods.push(super::primitives::TO_PRIMITIVE.into());
                    methods.len() - 1
                });
                library_text = super::primitives::library(&library_text, &primitives, &format!("{NAMED}{at}"));
            }
            if super::primitives::has_key(&scripts, super::primitives::CUSTOM) {
                let at = methods.iter().position(|m| m == super::primitives::CUSTOM).unwrap_or_else(|| {
                    methods.push(super::primitives::CUSTOM.into());
                    methods.len() - 1
                });
                library_text = super::primitives::customized(&library_text, &format!("{NAMED}{at}"));
            }
            if super::primitives::has_key(&scripts, super::primitives::TAG) {
                let at = methods.iter().position(|m| m == super::primitives::TAG).unwrap_or_else(|| {
                    methods.push(super::primitives::TAG.into());
                    methods.len() - 1
                });
                library_text = super::primitives::tagged(&library_text, &format!("{NAMED}{at}"));
            }
            let mut names = Idents::default();
            scripts.iter().for_each(|s| s.visit_with(&mut names));
            wanted = names.0;
            own_locale = super::primitives::has_key(&scripts, "toLocaleString");
            // A file runs where the first statement that runs it is.
            // The first file has what stands for `globalThis` and the like, and
            // another one can run before it.
            let (first, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut scripts[0]).into_iter().partition(super::globals::made_here);
            scripts[0] = rest;
            let mut runs = Runs { files: places.iter().map(|p| p.1).zip(scripts).collect() };
            let mut ready = vec![(places.iter().map(|p| p.0).min().unwrap_or(0), first.into_iter().map(ast::ModuleItem::Stmt).collect())];
            for &(at, id) in places.iter().filter(|(_, id)| !required.contains(id)) {
                let mut stmts = Vec::new();
                runs.add(id, &mut stmts);
                ready.push((at, stmts));
            }
            for &(at, id) in &places {
                let mut stmts = Vec::new();
                runs.add(id, &mut stmts);
                ready.push((at, stmts));
            }
            ready.sort_by_key(|r| r.0);
            for (at, stmts) in ready.into_iter().rev() {
                body.splice(at..at, stmts);
            }
            for i in &body {
                if let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i {
                    let mut own = HashSet::new();
                    declared(d, &mut own);
                    wanted.retain(|n| !own.contains(n));
                }
            }
        }
        if places.is_empty() {
            super::globals::generic_functions(&mut body);
            if !self.files.iter().any(|f| f.javascript) {
                super::given_back::rewrite(&mut body);
            }
            super::globals::argument_counts(&mut body);
            super::globals::method_argument_counts(&mut body);
        }
        super::error_classes::rewrite(&mut body);
        super::heirs::wider_params(&mut body);
        super::heirs::optional_params(&mut body);
        super::method_slots::rewrite(&mut body);
        super::symbols::joined(&mut body);
        if places.is_empty() {
            super::named_literals::rewrite(&mut body, &mut []);
        }
        super::retyped::rewrite(&mut body);
        let mut calls = super::static_this::rewrite(&mut body);
        if !self.files.iter().any(|f| f.javascript) {
            super::taken_out::rewrite(&mut body);
        }
        super::generic_members::rewrite(&mut body);
        // Before classes that are values become functions.
        let plain = with_setters.is_empty() && !self.files.iter().any(|f| f.javascript);
        let mut throws = plain && super::again::rewrite(&mut body);
        let above = super::kinds::parents(&body, &|n| own_name(&renamed, n));
        if !above.is_empty() {
            let none = "function __parentName(name: string): string {";
            library_text = library_text.replacen(none, &format!("{none}{above}"), 1);
        }
        super::ctors::types(&mut body);
        let promises;
        // `typed` has done this for the classes of JavaScript.
        {
            let first = if script_values { self.functions.borrow().0.values().map(|f| f.1 / super::class_values::FIRST).max().unwrap_or(0) } else { 0 };
            let named = if script_values { 0 } else { with_setters.len() };
            let made = super::ctors::rewrite(&mut body, &|n| own_name(&renamed, n), &script_classes, first, named, &mut calls);
            throws |= made.throws;
            for (n, (name, needed, shown)) in made.functions.into_iter().enumerate() {
                self.functions.borrow_mut().1.insert(name.clone(), needed + super::class_values::FIRST * (first + n + 1));
                renamed.push((name, shown));
            }
            promises = made.promises;
            if !made.classes.is_empty() && script_values {
                // The functions that `class_values.rs` has made know the
                // classes of JavaScript.
                for (name, params, some) in [("__classIs", "n: number, x: any, f: any", &made.is), ("__classMember", "n: number, key: string", &made.member)] {
                    let mut module = self.parse("classes.ts", format!("function {name}({params}): any {{{some} }}"))?;
                    module.visit_mut_with(&mut super::class_values::Named(&made.classes));
                    let function = |i: ast::ModuleItem| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i { Some(f.function) } else { None };
                    let Some(made) = module.body.into_iter().find_map(function) else { continue };
                    let names = |f: &ast::Function| f.params.iter().filter_map(|p| p.pat.as_ident()).map(|i| i.id.sym.to_string()).collect::<Vec<_>>();
                    for i in &mut body {
                        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i {
                            if *f.ident.sym != *name {
                                continue;
                            }
                            // A class with the name of a parameter has changed
                            // it in one of the two.
                            let mut made = made.clone();
                            for (a, b) in names(&made).into_iter().zip(names(&f.function)) {
                                if a != b {
                                    let to = format!("{b}$of");
                                    made.visit_mut_with(&mut super::class_values::Renamed(&a, &to));
                                    f.function.visit_mut_with(&mut super::class_values::Renamed(&b, &to));
                                }
                            }
                            if let (Some(b), Some(first)) = (&mut f.function.body, made.body.take()) {
                                b.stmts.splice(0..0, first.stmts);
                            }
                        }
                    }
                }
            } else if !made.classes.is_empty() {
                for (none, some) in [("__classIs(n: number, x: any, f: any): boolean {", &made.is), ("__classMember(n: number, key: string): any {", &made.member)] {
                    library_text = library_text.replacen(none, &format!("{none}{some}"), 1);
                }
                with_setters.extend(made.classes);
            }
        }
        if super::grown::has_any(&body) {
            library_text = library_text.replace("//%g ", "");
        }
        if plain && super::function_props::given_as_any(&body) {
            library_text = library_text.replace("//%q ", "");
        }
        if self.bigints.borrow().any {
            library_text = super::bigint::library(&library_text, &self.bigints.borrow());
        }
        for x in self.on_errors.take() {
            if !on_errors.contains(&x) {
                on_errors.push(x);
            }
        }
        // Symbols are no names of fields.
        let loose_errors = loose_errors || on_errors.iter().any(|x| x.starts_with('@'));
        // Nor are those of the methods of the library's class.
        let of_class = super::base::on() && on_errors.iter().any(|x| x == "toString");
        let loose_errors = loose_errors || of_class;
        on_errors.retain(|x| !x.starts_with('@') && !(of_class && x == "toString"));
        if loose_errors {
            // The same for names that are only known at run time.
            library_text = library_text.replace("//%g ", "").replacen("  cause?: unknown;\n", "  cause?: unknown; declare __more?: Record<string, unknown>;\n", 1);
        }
        if !on_errors.is_empty() {
            super::untyped::from_error(&mut body, &mut on_errors);
            let fields: String = on_errors.iter().map(|n| format!(" declare {n}?: any;")).collect();
            library_text = library_text.replacen("  cause?: unknown;", &format!("  cause?: unknown;{fields}"), 1);
        }
        if self.files.iter().any(|f| f.javascript) {
            let with = super::own_methods::of_dates(library_text.clone(), &body);
            if with != library_text {
                library_text = with.replace("//%g ", "");
            }
        }
        let long_lists = super::long_lists::rewrite(&mut body);
        let mut parents = Parents(false);
        body.iter().for_each(|i| i.visit_with(&mut parents));
        if parents.0 {
            library_text = library_text.replace("//%m ", "");
        }
        // The library's functions, and its classes that the program uses
        // and does not declare, after the program.
        let mut library = Vec::new();
        for (id, names) in used.iter().enumerate() {
            wanted.extend(names.iter().filter(|n| !meanings[id].contains_key(*n)).cloned());
        }
        for file in self.files.iter().filter(|f| f.built_in) {
            let local = |s: &Source| if let From::Local(n) = &s.from { Some(n.clone()) } else { None };
            wanted.extend(file.exports.values().filter_map(local).filter(|n| !file.decls.contains(n) && !file.imports.contains_key(n)));
        }
        // An array's method `sort` may call the library's `__array_sort` and
        // `__array_sortNumbers`, but a field `s` calls neither.
        if promises {
            wanted.insert("__promiseMade".into());
        }
        if !long_lists.is_empty() {
            wanted.extend(["__jsonAs".into(), "__JSON_parse".into()]);
        }
        let mut props = Props::default();
        body.iter().for_each(|i| i.visit_with(&mut props));
        props.0.extend(methods.iter().cloned());
        if props.0.contains("maxArrayLength") {
            // `inspect` with options.
            library_text = library_text.replace("//%O ", "").replace("100/*items*/", "this.items");
        }
        if wanted.contains("__genSet") {
            library_text = library_text.replace("//%H ", "");
        }
        if wanted.contains("__template") {
            library_text = library_text.replace("//%J ", "");
        }
        if ["__symbolsOf", "__ownKeys"].iter().any(|f| wanted.contains(*f)) {
            library_text = library_text.replace("//%e ", "");
        }
        // Threads of `go` have the same symbols.
        if wanted.contains("__go") {
            library_text = library_text.replace("//%o ", "");
        }
        if wanted.contains("__setAtExit") {
            library_text = library_text.replace("//%A ", "");
        }
        if props.0.contains("toJSON") {
            library_text = library_text.replace("//%j ", "");
        }
        // `err.stack = ...`
        let mut stores = StoresStack(false);
        body.iter().for_each(|i| i.visit_with(&mut stores));
        if stores.0 || gives_stack.0 {
            library_text = library_text.replace("  get stack(): string { return this.toString()", "  __ownStack(): string { return this.toString()").replace("//%B ", "");
        }
        let mut bare = Bare(self.cm, HashSet::new());
        body.iter().for_each(|i| i.visit_with(&mut bare));
        if !bare.1.is_empty() || ["groupBy", "setPrototypeOf"].iter().any(|n| props.0.contains(*n)) || library_text.contains("class __Proxy ") {
            library_text = library_text.replace("//%b ", "");
        }
        if wanted.contains("URL") || wanted.contains("URLSearchParams") {
            library_text = library_text.replace("//%u ", "") + include_str!("url.ts");
        }
        if ["EventTarget", "Event", "CustomEvent", "AbortController", "AbortSignal"].iter().any(|n| wanted.contains(*n)) {
            library_text = library_text.replace("//%F ", "") + include_str!("events.ts");
        }
        if wanted.contains("CustomEvent") {
            library_text += CUSTOM_EVENT;
        }
        library_text = super::primitives::typed(library_text, &body);
        if super::primitives::extends_date(&body) {
            library_text = library_text.replace("if (__typeName(x) === \"Date\") return __valueToNumber(", "if (x instanceof Date) return __valueToNumber(");
        }
        let mut with_fields = super::function_props::WithFields(false);
        body.iter().for_each(|i| i.visit_with(&mut with_fields));
        if with_fields.0 {
            library_text = library_text.replace("//%2 ", "");
        }
        let mut keys = Keys::default();
        body.iter().for_each(|i| i.visit_with(&mut keys));
        // `console.log` shows the properties that have symbols as names.
        if ["__symbol", "__symbolAt", "__symbolFor"].iter().any(|f| wanted.contains(*f)) || keys.0.iter().any(|k| super::symbols::is_key(k)) {
            library_text = library_text.replace("//%3 ", "");
        }
        // The classes that extend `RegExp`, and whether one has its own `exec`.
        let heirs: Vec<&ast::Class> = body.iter().filter_map(|i| match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. })) => Some(&*c.class),
            _ => None,
        }).filter(|c| matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "RegExp")).collect();
        if !heirs.is_empty() || super::symbols::asks(&keys.0) || super::symbols::asks(&props.0) {
            library_text = library_text.replace("//%P ", "");
        }
        if heirs.iter().any(|c| c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && matches!(&m.key, ast::PropName::Ident(k) if &*k.sym == "exec")))) {
            library_text = library_text.replace("//%E ", "").replace("return this.__find(s); }", "return this.exec(s) !== null; }");
        }
        // Threads can share a `RegExp`.
        if ["__go", "__startWorker", "Worker"].iter().any(|f| wanted.contains(*f)) {
            let own = |text: String, re: &str| text.replace(&format!("{re}.pattern/*own*/"), &format!("__ownPattern({re})"));
            library_text = own(own(library_text.replace("//%4 ", ""), "re"), "this");
        }
        let promises = body.iter().any(|i| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) if matches!(c.class.super_class.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "Promise")));
        if keys.0.contains("then") || promises {
            library_text = library_text.replace("//%h ", "");
        }
        let atomics = super::typed::atomics(&wanted);
        if atomics || super::typed::names().any(|n| wanted.contains(n) && !super::big_typed::NAMES.contains(&n)) {
            library_text = library_text.replace("//%a ", "");
        }
        if super::big_typed::NAMES.iter().any(|n| wanted.contains(*n)) {
            library_text = library_text.replace("//%1 ", "");
        }
        if atomics {
            library_text = library_text.replace("//%x ", "");
            if super::typed::only_words(&wanted, &props.0) {
                library_text = library_text.replace("//%0 ", "");
            }
        }
        if props.0.contains("indices") {
            library_text = library_text.replace("//%i ", "");
        }
        if super::typed::buffers(&wanted) {
            // `atob` and `btoa` work on these.
            wanted.extend(["Buffer", "Uint8Array"].map(String::from));
            library_text = library_text.replace("//%f ", "") + include_str!("buffer.ts");
        }
        if wanted.contains(super::lists::LIST) {
            library_text = library_text.replace("//%l ", "").replace("//%M ", "") + include_str!("list.ts");
        }
        if wanted.contains(super::lists::LIST_OF) {
            library_text = library_text.replace("//%L ", "").replace("//%M ", "") + include_str!("list_of.ts");
        }
        if super::intl::wanted(&wanted) {
            let text = include_str!("intl.ts");
            let text = &if library_text.contains("class __BigInt ") { text.replace("//%n ", "") } else { text.to_string() };
            // The rewritten calls no longer have the name.
            if own_locale {
                library_text.push_str(&text.replace("//%y ", ""));
            } else {
                library_text.push_str(text);
            }
        }
        let mut items: Vec<(HashSet<String>, HashSet<String>, bool, ast::ModuleItem)> = Vec::new();
        let mut properties = super::unicode::Properties::default();
        body.iter().for_each(|i| i.visit_with(&mut properties));
        library_text.push_str(&properties.table());
        if properties.sets() {
            library_text = library_text.replace("//%D ", "");
        }
        if fixes.any {
            library_text = library_text.replace("//%G ", "");
        }
        if wanted.contains("__Intl_Segmenter") {
            library_text.push_str(&super::unicode::clusters());
        }
        for item in self.parse("library.ts", format!("{library_text}{}{}{}{}", super::typed::library(&wanted), super::big_typed::library(&wanted), case_tables(), if props.0.contains("normalize") { normal_tables() } else { String::new() }))?.body {
            let mut item = item;
            if !with_setters.is_empty() {
                item.visit_mut_with(&mut super::class_values::Named(&with_setters));
            }
            if !methods.is_empty() {
                item.visit_mut_with(&mut NamedMethods(&methods));
            }
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = &mut item {
                if &*c.ident.sym == "Buffer" {
                    super::typed::only_called(&mut c.class, &body);
                }
            }
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = &item else { continue };
            let (mut names, mut uses) = (HashSet::new(), Idents::default());
            declared(d, &mut names);
            if replaced.iter().any(|r| names.contains(*r)) {
                continue;
            }
            item.visit_with(&mut uses);
            let called = |n: &String| match n.strip_prefix("__array_") {
                Some(m) => props.0.iter().any(|p| m.strip_prefix(p.as_str()).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_lowercase()))),
                None => false,
            };
            let is_fn = matches!(d, ast::Decl::Fn(_));
            let start = names.iter().any(|n| wanted.contains(n) || (atomics && n == super::typed::WORDS) || (is_fn && called(n)));
            items.push((names, uses.0, start, item));
        }
        // The members of these become variables with their names, so nothing
        // may hide them.
        let mut hidden = desugar::Bound::default();
        body.iter().for_each(|i| i.visit_with(&mut hidden));
        items.iter().for_each(|i| i.3.visit_with(&mut hidden));
        let hides: Vec<String> = body.iter().filter_map(desugar::with_statics).filter(|n| hidden.0.contains(n)).collect();
        for name in hides {
            let new = format!("{name}%static");
            body.iter_mut().for_each(|i| i.visit_mut_with(&mut super::nested::Global::one(&name, &new)));
            // What the library asks the classes that are values.
            for (names, uses, _, item) in &mut items {
                if with_setters.contains(&name) && names.iter().any(|n| super::class_values::ASKED.contains(&n.as_str())) {
                    item.visit_mut_with(&mut super::nested::Global::one(&name, &new));
                    if uses.remove(&name) {
                        uses.insert(new.clone());
                    }
                }
            }
            let shown = own_name(&renamed, &name);
            renamed.insert(0, (new, shown));
        }
        if !plain {
            throws |= super::again::rewrite(&mut body);
        }
        if plain {
            for (name, parent) in super::grown_results::rewrite(&mut body) {
                let shown = own_name(&renamed, &parent);
                renamed.retain(|(n, _)| *n != name);
                renamed.insert(0, (name, shown));
            }
        }
        super::heirs::records(&mut body);
        super::heirs::getters(&mut body);
        super::heirs::arrows(&mut body);
        let mut own = HashSet::new();
        for item in &body {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = item {
                declared(d, &mut own);
            }
        }
        let javascript = self.javascript.take();
        let titles = self.titles.take();
        let mut shown = own_names(&renamed);
        for item in &body {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = item else { continue };
            if let Some((Some(title), _)) = titles.of(&c.class) {
                shown.insert(c.ident.sym.to_string(), title.clone());
            }
            if let Some(name) = self.named.borrow().get(&*c.ident.sym) {
                shown.insert(c.ident.sym.to_string(), name.clone());
            }
        }
        let only_javascript = self.files.iter().all(|f| f.javascript || f.built_in);
        let mut needs = Needs { only_javascript, undeclared: self.undeclared.take(), javascript, functions: self.functions.take(), sources: self.sources.borrow().all(self.cm), own: shown, bare: bare.1, long_lists, ..Needs::default() };
        if promises {
            needs.start.insert("__promiseMade".into());
        }
        if !needs.long_lists.is_empty() {
            needs.start.extend(["__jsonAs".into(), "__JSON_parse".into()]);
        }
        if self.proxies.get() {
            needs.start.insert("ProxyHandler".into());
        }
        if throws {
            needs.start.insert("TypeError".into());
        }
        for (names, uses, start, item) in items {
            if start {
                needs.start.extend(names.iter().cloned());
            }
            let is_fn = matches!(&item, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(_))));
            let keep = is_fn || names.is_disjoint(&own);
            if keep {
                // The program's own `Iterator` is not the library's.
                needs.items.push((names, uses, is_fn));
                library.push(item);
            }
        }
        body.extend(library);
        // The library's variables first: the program uses them as it starts.
        let (mut first, rest): (Vec<_>, Vec<_>) = body.into_iter().partition(
            |i| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if matches!(&v.decls[0].name, ast::Pat::Ident(n) if n.id.sym.starts_with("__"))),
        );
        first.extend(rest);
        let body = first;
        let mut module = ast::Module { body, ..Default::default() };
        let mut program = desugar::Program::default();
        program.run(&mut module);
        if let Some((span, why)) = program.error {
            return self.err(span, why);
        }
        Ok(Joined { module, renamed, needs })
    }
}

/// `__upperFrom` and `__upperTo`, and the same for `lower`: the characters
/// that have another case, in order, and that.
/// Stands for method `i` in the text of the library: its name need not be one
/// that can be written after a dot.
const NAMED: &str = "__named";

struct NamedMethods<'a>(&'a [String]);

impl VisitMut for NamedMethods<'_> {
    fn visit_mut_ident_name(&mut self, n: &mut ast::IdentName) {
        if let Some(i) = n.sym.strip_prefix(NAMED).and_then(|i| i.parse::<usize>().ok()) {
            n.sym = self.0[i].as_str().into();
        }
    }
}

/// The names of the methods of classes, and the strings of the program that
/// are names of methods of arrays, strings or numbers.
#[derive(Default)]
pub(super) struct MethodNames {
    classes: BTreeSet<String>,
    texts: BTreeSet<String>,
    /// All strings, and those that are joined with others.
    all: BTreeSet<String>,
    parts: BTreeSet<String>,
    /// The names that are used, such as `Map`.
    used: HashSet<String>,
    /// Those of the properties that are read, as in `const m = x.map`.
    read: BTreeSet<String>,
    /// Whether there is an `x[k]` or a `k in x` with a `k` that is computed.
    computed: bool,
    /// The names of all properties that are read by name.
    members: BTreeSet<String>,
}

/// Before the name of the function that stands for a method of the language.
pub(super) const METHOD: &str = "$$m$";

/// Whether values of the language have a method of this name.
pub(super) fn is_method(name: &str) -> bool {
    OF_VALUES.iter().chain(&OF_CLASSES).any(|t| t.1.contains(&name))
}

/// The methods of the values of a class of the language.
pub(super) fn methods_of(class: &str) -> Vec<&'static str> {
    let test = match class {
        "Array" => "__kind(x) === 6".to_string(),
        "String" | "Number" => format!("typeof x === \"{}\"", class.to_lowercase()),
        c => format!("x instanceof {c}"),
    };
    OF_VALUES.iter().chain(&OF_CLASSES).filter(|t| t.0 == test).flat_map(|t| t.1.iter().copied()).collect()
}

impl MethodNames {
    /// `e` is only looked at.
    fn look(&mut self, e: &ast::Expr) {
        if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(e) {
            if is_method(&p.sym) && !matches!(&**obj, ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype") {
                self.read.insert(p.sym.to_string());
                if matches!(&*p.sym, "catch" | "finally" | "then") {
                    // Async functions make them without the name.
                    self.used.insert("Promise".into());
                }
            }
        }
    }

    /// A proxy looks for `x` in `p.x` by its name.
    fn of_proxies(&mut self) {
        if self.used.contains("Proxy") {
            self.all.append(&mut self.members);
            self.computed = true;
        }
    }

    fn member(&mut self, m: &ast::MemberExpr) {
        if let ast::MemberProp::Ident(p) = &m.prop {
            self.members.insert(p.sym.to_string());
        }
        self.computed |= matches!(&m.prop, ast::MemberProp::Computed(k) if !matches!(super::strip(&k.expr), ast::Expr::Lit(_) | ast::Expr::Update(_)));
        m.visit_children_with(self);
    }

    /// Whether `n` is one of the strings, or two of them.
    fn named(&self, n: &str) -> bool {
        let n = n.strip_suffix(super::own_methods::OWN).unwrap_or(n);
        let known = |rest: Option<&str>| rest.is_some_and(|r| self.all.contains(r) || self.parts.contains(r));
        self.all.contains(n) || self.parts.iter().any(|p| known(n.strip_prefix(p.as_str())) || known(n.strip_suffix(p.as_str())))
    }

    /// `texts` from all the strings. A name can also be two of them.
    fn choose(&mut self) {
        let tables = || OF_VALUES.iter().chain(OF_CLASSES.iter().filter(|(c, _)| self.used.contains(c.rsplit(' ').next().expect("a name"))));
        self.texts = tables().flat_map(|t| t.1).filter(|n| self.named(n)).map(|n| n.to_string()).collect();
    }

    /// Lets the library's `__methodNamed` find these methods.
    fn find_in(&self, library_text: &mut String) -> Vec<String> {
        let methods: Vec<String> = self.classes.union(&self.texts).cloned().collect();
        let case = |(i, n): (usize, &String)| {
            // What these do depends on how many arguments there are.
            let few = match n.as_str() {
                "sort" => format!("a[0] === undefined ? of.{NAMED}{i}() : "),
                "fill" | "splice" => format!("a.length === 1 ? of.{NAMED}{i}(a[0]) : a.length === 2 ? of.{NAMED}{i}(a[0], a[1]) : "),
                _ => String::new(),
            };
            let value = self.texts.contains(n).then(|| format!(" if ({}) return (...a: any[]): any => {few}of.{NAMED}{i}(...a);", self.of_value(n)));
            let of_class = self.classes.contains(n).then(|| {
                // That of the class, which is not what the object got instead.
                let own = methods.iter().position(|m| m.strip_suffix(super::own_methods::OWN) == Some(n));
                let own = own.map_or(String::new(), |o| format!(" {{ const own: unknown = x.{NAMED}{o}; if (own !== undefined) return own; }}"));
                format!("{own} return x.{NAMED}{i};")
            });
            format!(" case {n:?}:{}{}", value.unwrap_or_default(), of_class.unwrap_or(" return undefined;".into()))
        };
        // By their lengths first, which takes one comparison.
        let mut lengths: std::collections::BTreeMap<usize, String> = Default::default();
        for m in methods.iter().enumerate() {
            lengths.entry(m.1.encode_utf16().count()).or_default().push_str(&case(m));
        }
        let cases: String = lengths.iter().map(|(n, all)| format!(" case {n}: switch (key) {{{all} }} return undefined;")).collect();
        let none = "function __methodNamed(x: any, key: string): unknown {";
        *library_text = library_text.replacen(none, &format!("{none} const of: any = x; switch (key.length) {{{cases} }}"), 1);
        methods
    }

    /// The condition that `x` is a value with the method `name`.
    fn of_value(&self, name: &str) -> String {
        let classes = OF_CLASSES.iter().filter(|(c, _)| self.used.contains(c.rsplit(' ').next().expect("a name")));
        OF_VALUES.iter().chain(classes).filter(|(_, names)| names.contains(&name)).map(|v| v.0).collect::<Vec<_>>().join(" || ")
    }
}

/// The methods that `x[name](...)` finds: those of arrays, strings and numbers.
const OF_VALUES: [(&str, &[&str]); 5] = [
    ("__kind(x) === 6", &[
        "at", "concat", "copyWithin", "entries", "every", "fill", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat",
        "flatMap", "forEach", "includes", "indexOf", "join", "keys", "lastIndexOf", "map", "pop", "push", "reduce", "reduceRight", "reverse",
        "shift", "slice", "some", "sort", "splice", "toReversed", "toSorted", "toSpliced", "toString", "unshift", "values", "with",
    ]),
    ("typeof x === \"string\"", &[
        "at", "charAt", "charCodeAt", "codePointAt", "concat", "endsWith", "includes", "indexOf", "isWellFormed", "lastIndexOf",
        "localeCompare", "match", "matchAll", "normalize", "padEnd", "padStart", "repeat", "replace", "replaceAll", "search", "slice", "split",
        "startsWith", "substr", "substring", "toLocaleLowerCase", "toLocaleUpperCase", "toLowerCase", "toString", "toUpperCase", "toWellFormed",
        "trim", "trimEnd", "trimLeft", "trimRight", "trimStart",
    ]),
    ("x instanceof __Iterator", &["drop", "every", "filter", "find", "flatMap", "forEach", "map", "reduce", "some", "take", "toArray"]),
    ("typeof x === \"number\"", &["toExponential", "toFixed", "toPrecision", "toString"]),
    ("(__kind(x) === 6 || typeof x === \"string\" || typeof x === \"number\")", &["toLocaleString", "valueOf"]),
];

/// And those of classes of the library, if the program names them.
const OF_CLASSES: [(&str, &[&str]); 5] = [
    ("x instanceof Promise", &["catch", "finally", "then"]),
    ("x instanceof Map", &["clear", "delete", "entries", "forEach", "get", "has", "keys", "set", "values"]),
    ("x instanceof Set", &["add", "clear", "delete", "entries", "forEach", "has", "keys", "values"]),
    ("x instanceof RegExp", &["exec", "test"]),
    ("x instanceof Date", &[
        "getDate", "getDay", "getFullYear", "getHours", "getMilliseconds", "getMinutes", "getMonth", "getSeconds", "getTime", "getUTCDate",
        "getUTCDay", "getUTCFullYear", "getUTCHours", "getUTCMilliseconds", "getUTCMinutes", "getUTCMonth", "getUTCSeconds", "setDate",
        "getYear", "setYear", "toGMTString", "setFullYear", "setHours", "setMilliseconds", "setMinutes", "setMonth", "setSeconds", "setTime", "setUTCDate", "setUTCFullYear",
        "setUTCHours", "setUTCMinutes", "setUTCMonth", "setUTCSeconds", "toISOString", "toString",
        "getTimezoneOffset", "toDateString", "toJSON", "toLocaleDateString", "toLocaleString", "toLocaleTimeString", "toTimeString", "toUTCString", "valueOf",
    ]),
];

impl Visit for MethodNames {
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        // `__property` does not know getters either.
        if let (ast::PropName::Ident(i), ast::MethodKind::Method | ast::MethodKind::Getter, false) = (&m.key, m.kind, m.is_static) {
            if !i.sym.starts_with("set.") {
                self.classes.insert(i.sym.strip_prefix("get.").unwrap_or(&i.sym).to_string());
            }
        }
        m.visit_children_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.all.insert(s.value.to_string_lossy().into_owned());
    }
    fn visit_prop_name(&mut self, n: &ast::PropName) {
        // `{ sort: 1 }` can give a name to `Object.keys`.
        if let ast::PropName::Ident(i) = n {
            self.all.insert(i.sym.to_string());
        }
        n.visit_children_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        use ast::BinaryOp as B;
        self.computed |= b.op == B::In && !matches!(super::strip(&b.left), ast::Expr::Lit(_));
        if b.op == ast::BinaryOp::Add {
            for e in [&b.left, &b.right] {
                if let ast::Expr::Lit(ast::Lit::Str(s)) = &**e {
                    self.parts.insert(s.value.to_string_lossy().into_owned());
                }
            }
        }
        b.visit_children_with(self);
    }
    // What is called or stored in is not read.
    fn visit_callee(&mut self, c: &ast::Callee) {
        match c {
            ast::Callee::Expr(e) => match &**e {
                ast::Expr::Member(m) => self.member(m),
                e => e.visit_with(self),
            },
            c => c.visit_children_with(self),
        }
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => self.member(m),
            t => t.visit_children_with(self),
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.look(e);
        e.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.member(m);
    }
    fn visit_tpl(&mut self, t: &ast::Tpl) {
        self.parts.extend(t.quasis.iter().map(|q| q.raw.to_string()).filter(|q| !q.is_empty()));
        t.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.used.insert(i.sym.to_string());
    }
    fn visit_regex(&mut self, _: &ast::Regex) {
        self.used.insert("RegExp".into());
    }
}

fn case_tables() -> String {
    fn table(name: &str, other: impl Fn(char) -> String) -> String {
        let (mut from, mut to) = (String::new(), String::new());
        for c in (0x80..0x1FFFF).filter_map(char::from_u32) {
            let o = other(c);
            if !o.chars().eq([c]) {
                from.push(c);
                to.push_str(&o);
                to.push(',');
            }
        }
        format!("function __{name}From(): string {{ return \"{from}\"; }}\nfunction __{name}To(): string {{ return \"{to}\"; }}\n")
    }
    table("upper", |c| c.to_uppercase().collect()) + &table("lower", |c| c.to_lowercase().collect())
}

/// Whether a class extends `Map` or `Set`.
struct Parents(bool);

impl Visit for Parents {
    fn visit_class(&mut self, c: &ast::Class) {
        self.0 |= matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if matches!(&*i.sym, "Map" | "Set"));
        c.visit_children_with(self);
    }
}

/// What `normalize` needs: the parts of characters, canonical ones and
/// others, the pairs that become one, and the classes of marks. Hangul is
/// computed.
fn normal_tables() -> String {
    use icu_normalizer::properties::{CanonicalCombiningClassMap, CanonicalComposition, CanonicalDecomposition, Decomposed};
    let (canonical, compatible) = (icu_normalizer::DecomposingNormalizer::new_nfd(), icu_normalizer::DecomposingNormalizer::new_nfkd());
    let (parts, whole, classes) = (CanonicalDecomposition::new(), CanonicalComposition::new(), CanonicalCombiningClassMap::new());
    let (mut from, mut to, mut from_k, mut to_k) = (String::new(), String::new(), String::new(), String::new());
    let (mut pairs, mut made, mut marks, mut orders) = (String::new(), String::new(), String::new(), String::new());
    for c in (0x80..0x30000).filter_map(char::from_u32).filter(|c| !('\u{AC00}'..='\u{D7A3}').contains(c)) {
        let s = c.to_string();
        let (d, k) = (canonical.normalize(&s), compatible.normalize(&s));
        if d != s {
            from.push(c);
            to.push_str(&d);
            to.push(',');
        }
        if k != d {
            from_k.push(c);
            to_k.push_str(&k);
            // No character has U+FFFF, and some have a comma, among their parts.
            to_k.push('\u{FFFF}');
        }
        if let Decomposed::Expansion(a, b) = parts.decompose(c) {
            if whole.compose(a, b) == Some(c) {
                pairs.extend([a, b]);
                made.push(c);
            }
        }
        let class = classes.get_u8(c);
        if class != 0 {
            marks.push(c);
            orders.push(char::from_u32(0x100 + class as u32).expect("a character"));
        }
    }
    [("From", from), ("To", to), ("FromK", from_k), ("ToK", to_k), ("Pairs", pairs), ("Made", made), ("Marks", marks), ("Orders", orders)]
        .iter()
        .map(|(name, text)| format!("function __normal{name}(): string {{ return \"{}\"; }}\n", text.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect()
}

/// Gives `new Worker(file)` the number of the file.
struct Starts<'a, 'b> {
    joiner: &'a mut Joiner<'b>,
    path: &'a Path,
    /// What the file calls `Worker`.
    name: String,
    error: Option<String>,
    javascript: bool,
}

impl Starts<'_, '_> {
    /// The file that `e` names: `new URL("./a.ts", import.meta.url)`,
    /// `"./a.ts"`, or this file, by `import.meta.url`,
    /// `import.meta.filename` or `__filename`.
    fn file(&self, e: &ast::Expr) -> Option<PathBuf> {
        let meta = |e: &ast::Expr, names: &[&str]| matches!(e, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::MetaProp(p) if p.kind == ast::MetaPropKind::ImportMeta) && matches!(&m.prop, ast::MemberProp::Ident(i) if names.contains(&&*i.sym)));
        let next = |s: &ast::Str| {
            let s = s.value.to_string_lossy().into_owned();
            (s.starts_with("./") || s.starts_with("../")).then(|| normal(&self.path.parent().unwrap_or(Path::new("")).join(s)))
        };
        match e {
            ast::Expr::Lit(ast::Lit::Str(s)) => next(s),
            ast::Expr::Ident(i) if &*i.sym == "__filename" => Some(self.path.to_path_buf()),
            ast::Expr::New(n) if matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "URL") => match n.args.as_deref()? {
                [url] if meta(&url.expr, &["url"]) => Some(self.path.to_path_buf()),
                [file, url] if meta(&url.expr, &["url"]) => match &*file.expr {
                    ast::Expr::Lit(ast::Lit::Str(s)) => next(s),
                    _ => None,
                },
                _ => None,
            },
            e if meta(e, &["filename"]) => Some(self.path.to_path_buf()),
            _ => None,
        }
    }
}

impl VisitMut for Starts<'_, '_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::New(n) = e else { return };
        // A path that is only known at run time is an error there.
        let named = matches!(&*n.callee, ast::Expr::Ident(i) if *i.sym == *self.name);
        if let (true, true, Some(arg)) = (named, super::lenient::on() && self.javascript, n.args.as_ref().and_then(|a| a.first())) {
            if self.file(&arg.expr).is_none() {
                let why = "the file of a `Worker` must be `new URL(\"./file.js\", import.meta.url)`, a relative path, or `__filename`";
                *e = super::this::call("__notHere", vec![super::records::text(why, n.span)], n.span);
            }
        }
    }

    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        if !matches!(&*n.callee, ast::Expr::Ident(i) if *i.sym == *self.name) {
            return;
        }
        let span = n.span;
        let Some(arg) = n.args.as_mut().and_then(|a| a.first_mut()) else { return };
        let Some(path) = self.file(&arg.expr) else {
            if super::lenient::on() && self.javascript {
                return; // `visit_mut_expr`
            }
            let e = self.joiner.err::<()>(span, "the file of a `Worker` must be `new URL(\"./file.ts\", import.meta.url)`, a relative path, or `import.meta.filename`");
            self.error = self.error.take().or(e.err());
            return;
        };
        let known = self.joiner.workers.iter().position(|p| *p == path);
        // The program's own file may be only in memory.
        if known.is_none() && path != self.path && (self.joiner.load)(&path).is_none() {
            let e = self.joiner.err::<()>(span, format!("cannot find `{}`", path.display()));
            self.error = self.error.take().or(e.err());
            return;
        }
        let k = known.unwrap_or_else(|| {
            self.joiner.workers.push(path);
            self.joiner.workers.len() - 1
        });
        *arg.expr = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: k as f64, raw: None }));
    }
}

/// The names of properties.
#[derive(Default)]
struct Props(HashSet<String>);

impl Visit for Props {
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.0.insert(i.sym.to_string());
    }
}

/// The names of the members of classes and object literals.
#[derive(Default)]
struct Keys(HashSet<String>);

impl Visit for Keys {
    fn visit_prop_name(&mut self, p: &ast::PropName) {
        if let ast::PropName::Ident(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
    // On the common base (`base.rs`) methods are defined by calls, and those of
    // functions by assignments.
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if super::base::on() {
            self.0.extend(super::primitives::defined_key(c));
        }
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let (true, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m))) = (super::base::on(), &a.left) {
            if let ast::MemberProp::Ident(p) = &m.prop {
                self.0.insert(p.sym.to_string());
            }
        }
        a.visit_children_with(self);
    }
}

/// The names a declaration declares.
pub(super) fn declared(d: &ast::Decl, names: &mut HashSet<String>) {
    match d {
        ast::Decl::Class(c) => _ = names.insert(c.ident.sym.to_string()),
        ast::Decl::Fn(f) => _ = names.insert(f.ident.sym.to_string()),
        ast::Decl::Var(v) => {
            for d in &v.decls {
                let mut found = super::infer::Names::default();
                d.name.visit_with(&mut found);
                names.extend(found.0.iter().map(|i| i.sym.to_string()));
            }
        }
        ast::Decl::TsInterface(i) => _ = names.insert(i.id.sym.to_string()),
        ast::Decl::TsTypeAlias(t) => _ = names.insert(t.id.sym.to_string()),
        ast::Decl::TsEnum(e) => _ = names.insert(e.id.sym.to_string()),
        _ => {}
    }
}

/// Every identifier, but no property names.
#[derive(Default)]
pub(super) struct Idents(pub(super) HashSet<String>);

impl Visit for Idents {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }

    // `Date.now` does not need the class.
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if !matches!((&*m.obj, &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Date" && &*p.sym == "now") {
            m.visit_children_with(self);
        }
    }
}

/// Every `a.b`, in expressions and types.
#[derive(Default)]
struct Members(HashSet<(String, String)>);

impl Visit for Members {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let (ast::Expr::Ident(a), ast::MemberProp::Ident(b)) = (&*m.obj, &m.prop) {
            self.0.insert((a.sym.to_string(), b.sym.to_string()));
        }
        m.visit_children_with(self);
    }

    fn visit_ts_qualified_name(&mut self, q: &ast::TsQualifiedName) {
        if let ast::TsEntityName::Ident(a) = &q.left {
            self.0.insert((a.sym.to_string(), q.right.sym.to_string()));
        }
        q.visit_children_with(self);
    }
}

/// The names declared below the top level: parameters, variables, type
/// parameters and the names of function expressions.
#[derive(Default)]
struct Locals(HashSet<String>);

impl Locals {
    fn top(&mut self, s: &ast::Stmt) {
        match s {
            ast::Stmt::Decl(ast::Decl::Var(v)) => {
                for d in &v.decls {
                    d.init.visit_with(self);
                }
            }
            ast::Stmt::Decl(ast::Decl::Fn(f)) => f.function.visit_with(self),
            ast::Stmt::Decl(ast::Decl::Class(c)) => c.class.visit_with(self),
            ast::Stmt::Decl(d) => d.visit_children_with(self),
            s => s.visit_with(self),
        }
    }
}

impl Visit for Locals {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.insert(b.id.sym.to_string());
    }

    // An assignment's target is not a declaration.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
            t.visit_children_with(self);
        }
    }

    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.0.extend(f.ident.iter().map(|i| i.sym.to_string()));
        f.visit_children_with(self);
    }

    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.0.insert(p.name.sym.to_string());
        p.visit_children_with(self);
    }

    fn visit_decl(&mut self, d: &ast::Decl) {
        declared(d, &mut self.0);
        d.visit_children_with(self);
    }
}

/// The names at the top of a file whose values stay, and `type T` for each type.
#[derive(Default)]
struct Assigned(HashSet<String>);

impl Visit for Assigned {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        struct Names<'n>(&'n mut HashSet<String>);
        impl Visit for Names<'_> {
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.0.insert(i.sym.to_string());
            }
        }
        // `x.y = 1` leaves `x` as it is.
        if !matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(_))) {
            a.left.visit_with(&mut Names(&mut self.0));
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Ident(i) = super::strip(&u.arg) {
            self.0.insert(i.sym.to_string());
        }
        u.visit_children_with(self);
    }
    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if let ast::ForHead::Pat(p) = h {
            if let Some(i) = p.as_ident() {
                self.0.insert(i.id.sym.to_string());
            }
            if let ast::Pat::Expr(e) = &**p {
                if let ast::Expr::Ident(i) = super::strip(e) {
                    self.0.insert(i.sym.to_string());
                }
            }
        }
        h.visit_children_with(self);
    }
}

/// The variables that these store something in, besides where they are declared.
pub(super) fn assigned(stmts: &[ast::Stmt]) -> HashSet<String> {
    let mut all = Assigned::default();
    stmts.iter().for_each(|s| s.visit_with(&mut all));
    all.0
}

/// `util` in `(function (util) { ... })(util || (util = {}))`, which is what
/// TypeScript makes of a namespace.
fn filled(s: &ast::Stmt) -> Option<&str> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = &*e.expr else { return None };
    let [a] = &c.args[..] else { return None };
    let ast::Expr::Bin(b) = &*a.expr else { return None };
    let (ast::Expr::Ident(i), ast::BinaryOp::LogicalOr, ast::Expr::Assign(set)) = (&*b.left, b.op, super::strip(&b.right)) else { return None };
    let same = set.left.as_ident().is_some_and(|to| to.id.sym == i.sym) && matches!(&*set.right, ast::Expr::Object(o) if o.props.is_empty());
    same.then_some(&*i.sym)
}

fn constants_of(stmts: &[ast::Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut assigned: Option<HashSet<String>> = None;
    for s in stmts {
        let ast::Stmt::Decl(d) = s else { continue };
        match d {
            // One that nothing else is stored in is as good as a constant.
            ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Const => {
                let mut names = HashSet::new();
                let space = |d: &ast::VarDeclarator| matches!(&d.name, ast::Pat::Ident(i) if stmts.iter().any(|s| filled(s) == Some(&*i.id.sym)));
                v.decls.iter().filter(|d| d.init.is_some() || space(d)).for_each(|d| declared(&ast::Decl::Var(Box::new(ast::VarDecl { decls: vec![d.clone()], ..Default::default() })), &mut names));
                if !names.is_empty() {
                    let assigned = assigned.get_or_insert_with(|| {
                        let mut all = Assigned::default();
                        for s in stmts {
                            match s {
                                // This is what gives it its value.
                                ast::Stmt::Expr(e) if filled(s).is_some() => {
                                    if let ast::Expr::Call(c) = &*e.expr {
                                        c.callee.visit_with(&mut all);
                                    }
                                }
                                s => s.visit_with(&mut all),
                            }
                        }
                        all.0
                    });
                    out.extend(names.into_iter().filter(|n| !assigned.contains(n)));
                }
            }
            ast::Decl::TsInterface(i) => _ = out.insert(format!("type {}", i.id.sym)),
            ast::Decl::TsTypeAlias(t) => _ = out.insert(format!("type {}", t.id.sym)),
            d => declared(d, &mut out),
        }
    }
    out
}

/// Gives every use of an import the name of what it stands for, and renamed
/// declarations their new names. A local that hides one of these is renamed
/// along with it, everywhere, which changes nothing.
/// The modules of Node, by the names they have, that a file uses as values.
struct SpaceValues<'a> {
    spaces: &'a HashMap<&'a str, usize>,
    found: &'a mut BTreeSet<usize>,
}

impl SpaceValues<'_> {
    /// `e`, unless it is only a name for the module or class.
    fn besides(&mut self, e: &ast::Expr) {
        if !matches!(super::strip(e), ast::Expr::Ident(_)) {
            e.visit_with(self);
        }
    }
}

impl Visit for SpaceValues<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found.extend(self.spaces.get(&*i.sym));
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match &m.prop {
            ast::MemberProp::Computed(k) if !k.expr.is_lit() => m.visit_children_with(self),
            _ => self.besides(&m.obj),
        }
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.besides(&n.callee);
        n.args.visit_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        self.besides(&u.arg);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if b.op == ast::BinaryOp::InstanceOf {
            self.besides(&b.right);
        } else {
            b.right.visit_with(self);
        }
    }
    fn visit_class(&mut self, c: &ast::Class) {
        if let Some(p) = &c.super_class {
            self.besides(p);
        }
        c.body.visit_with(self);
    }
}

struct Rename<'a> {
    joiner: &'a Joiner<'a>,
    names: &'a HashMap<String, Entity>,
    locals: &'a HashSet<String>,
    javascript: bool,
    imports: &'a BTreeMap<String, Source>,
    new_names: &'a HashMap<(usize, String), String>,
    error: Option<String>,
    /// The file.
    id: usize,
    /// What the namespaces have that can be objects, by file.
    spaces: &'a HashMap<usize, Vec<(String, Entity)>>,
    /// Those that are used as one, with a name for each.
    used: BTreeMap<String, ast::Expr>,
}

impl Rename<'_> {
    /// Renaming a hiding local along is wrong if what it hides has another
    /// name in the file too, and a local cannot stand for a namespace.
    fn check_locals(&self, stmts: &[ast::Stmt]) -> R<()> {
        let mut members = Members::default();
        stmts.visit_with(&mut members);
        let mut by_member = HashSet::new();
        for (ns, name) in &members.0 {
            if let Some(Entity::Namespace(f)) = self.names.get(ns) {
                // What is not exported is an error where it is used.
                by_member.extend(self.joiner.exported(*f, name, self.imports[ns].span, &mut HashSet::new()).ok().flatten());
            }
        }
        for (name, e) in self.names.iter().filter(|(n, _)| self.locals.contains(*n)) {
            let twice = by_member.contains(e) || self.names.iter().any(|(n, other)| n != name && other == e);
            if twice || matches!(e, Entity::Namespace(_)) {
                // Two names of one thing: at least one of them is an import.
                let source = self.imports.get(name).or_else(|| self.imports.values().next()).expect("has one");
                let span = source.span;
                return self.joiner.err(span, format!("`{name}` is also the name of a local variable; rename one of them"));
            }
        }
        Ok(())
    }

    fn fail(&mut self, span: Span, msg: String) {
        if self.error.is_none() {
            self.error = self.joiner.err::<()>(span, msg).err();
        }
    }

    fn name_of(&self, e: &Entity) -> Option<String> {
        let (id, name) = match e {
            Entity::Decl(id, name) => (id, name),
            // The default export stands for all of them.
            Entity::Namespace(f) if self.joiner.files[*f].mixed() => {
                let Some(e) = self.joiner.exported(*f, DEFAULT, Span::default(), &mut HashSet::new()).ok()? else {
                    self.joiner.needs_whole(*f);
                    return None;
                };
                return self.name_of(&e);
            }
            Entity::Namespace(f) => {
                self.joiner.needs_whole(*f);
                return None;
            }
        };
        Some(self.new_names.get(&(*id, name.clone())).unwrap_or(name).clone())
    }

    /// `m.default` as `m`, where `__importDefault` gave `m` for a module
    /// without a default export of its own.
    fn either_default(&self, e: &mut ast::Expr) {
        let ast::Expr::Member(m) = e else { return };
        let (ast::Expr::Ident(ns), ast::MemberProp::Ident(name)) = (&*m.obj, &m.prop) else { return };
        if &*name.sym != super::compiled::EITHER_DEFAULT {
            return;
        }
        let own = matches!(self.names.get(&*ns.sym), Some(Entity::Namespace(f)) if self.joiner.files[*f].exports.contains_key(super::commonjs::OWN_DEFAULT));
        if !own {
            *e = ast::Expr::Ident(ns.clone());
        }
    }

    /// The file that `e` is the namespace of: `ns`, or `ns.name` for
    /// `export * as name from "./file.js"` in that of `ns`.
    fn namespace(&self, e: &ast::Expr) -> Option<usize> {
        let entity = match e {
            ast::Expr::Ident(i) => match self.names.get(&*i.sym) {
                Some(Entity::Decl(f, n)) => return self.joiner.files[*f].merged.get(n).copied(),
                Some(e) => e.clone(),
                None => return self.joiner.files[self.id].merged.get(&*i.sym).copied(),
            },
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => {
                let f = self.namespace(obj)?;
                // All paths are those of POSIX here.
                if &*p.sym == "posix" && self.joiner.path_of(f).is_some_and(|p| p.as_os_str() == "node:path") {
                    return Some(f);
                }
                self.joiner.exported(f, &p.sym, p.span, &mut HashSet::new()).ok()??
            }
            _ => return None,
        };
        let Entity::Namespace(mut f) = entity else { return None };
        // One that hands on the exports of another.
        for _ in 0..self.joiner.files.len() {
            let file = &self.joiner.files[f];
            match file.exports.get(DEFAULT) {
                Some(Source { from: From::Namespace(g), .. }) if file.commonjs && file.exports.len() == 1 => f = *g,
                _ => break,
            }
        }
        Some(f)
    }

    /// `f("x")`, which a class extends, with a function `f` of another file:
    /// the class that is there for it.
    fn copied(&mut self, e: &mut ast::Expr) {
        let ast::Expr::Call(call) = super::strip(e) else { return };
        let ast::Callee::Expr(f) = &call.callee else { return };
        let ast::Expr::Ident(f) = super::strip(f) else { return };
        let Some(key) = super::mixins::key_of(&call.args) else { return };
        // The names are new ones here.
        let of = |(id, file): (usize, &File)| {
            let own = self.new_names.iter().find(|((i, _), new)| *i == id && ***new == *f.sym).map(|((_, own), _)| own.clone());
            own.or_else(|| (file.decls.contains(&*f.sym) && !self.new_names.contains_key(&(id, f.sym.to_string()))).then(|| f.sym.to_string())).map(|own| (id, own))
        };
        let Some((id, own)) = self.joiner.files.iter().enumerate().filter(|(id, file)| *id != self.id && file.javascript).find_map(of) else { return };
        let Some(path) = self.joiner.path_of(id) else { return };
        let mut copies = self.joiner.copies.borrow_mut();
        let Some(k) = copies.iter().position(|c| (&c.0, &c.1, &c.3) == (&path, &own, &key)) else {
            let args = call.args.iter().map(|a| (*a.expr).clone()).collect();
            copies.push((path, own, args, key));
            let span = call.span;
            drop(copies);
            return self.fail(span, "only a class name can be extended".into());
        };
        let name = super::mixins::copy_name(&own, k);
        if self.joiner.files[id].decls.contains(&name) {
            let new = self.new_names.get(&(id, name.clone())).cloned().unwrap_or(name);
            *e = ast::Expr::Ident(ast::Ident::new_no_ctxt(new.into(), call.span));
        }
    }

    /// The declaration that `ns.name` stands for, if `ns` is a namespace.
    fn member(&mut self, ns: &ast::Expr, name: &ast::IdentName) -> Option<ast::Ident> {
        let f = &self.namespace(ns)?;
        // `C.x` can also be a static member of the class `C`.
        let merged = matches!(ns, ast::Expr::Ident(i) if !matches!(self.names.get(&*i.sym), Some(Entity::Namespace(_))));
        if merged && !self.joiner.files[*f].exports.contains_key(&*name.sym) {
            return None;
        }
        let own = self.joiner.files[*f].exports.contains_key(super::commonjs::OWN_DEFAULT);
        let wanted = match &*name.sym {
            "default" | super::compiled::EITHER_DEFAULT if own => super::commonjs::OWN_DEFAULT,
            // What `require` gives has it only as a property.
            "default" if self.joiner.files[self.id].commonjs && self.joiner.files[*f].commonjs => super::commonjs::OWN_DEFAULT,
            n => n,
        };
        match self.joiner.exported(*f, wanted, name.span, &mut HashSet::new()) {
            Ok(Some(e)) => match self.whole(&e, name.span).or_else(|| self.name_of(&e)) {
                Some(new) => return Some(ast::Ident::new_no_ctxt(new.into(), name.span)),
                None => self.fail(name.span, format!("`{}` is a namespace; only its members are supported yet", name.sym)),
            },
            Ok(None) if self.joiner.files[*f].mixed() && self.joiner.files[*f].exports.contains_key(DEFAULT) => {}
            // All that an ES module exports is known.
            Ok(None) if self.javascript && self.joiner.only_exports(*f) => return Some(ast::Ident::new_no_ctxt("undefined".into(), name.span)),
            // And all that a module of Node has.
            Ok(None) if self.javascript && self.joiner.files[*f].built_in && self.joiner.not_there(*f, &name.sym) == "undefined" => return Some(ast::Ident::new_no_ctxt("undefined".into(), name.span)),
            Ok(None) => {
                self.joiner.needs_whole(*f);
                let shown = match ns {
                    ast::Expr::Ident(i) => i.sym.to_string(),
                    ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => p.sym.to_string(),
                    _ => "the namespace".into(),
                };
                self.fail(name.span, format!("`{shown}` has no export `{}`", name.sym));
            }
            Err(e) => _ = self.error.get_or_insert(e),
        }
        None
    }

    /// `fs.f`, in JavaScript, of a module of Node that has no `f` here yet: a
    /// function that says so when it is called. Or `undefined` if Node has
    /// none either.
    fn lacks(&self, ns: &ast::Expr, name: &ast::IdentName, inside: bool) -> Option<ast::Expr> {
        let f = self.namespace(ns)?;
        let file = &self.joiner.files[f];
        if !self.javascript || !file.built_in || file.exports.contains_key(DEFAULT) || !file.stars.is_empty() || file.exports.contains_key(&*name.sym) || &*name.sym == "default" {
            return None;
        }
        let (_, path) = self.joiner.ids.iter().find(|(_, i)| **i == f)?.0;
        // All paths are those of POSIX here.
        if path.as_os_str() == "node:path" && &*name.sym == "posix" {
            return Some(ns.clone());
        }
        // What Node has there, if it has anything. What is no function stops
        // the program where something of it is read (`inside`).
        let mut helper = "__lacks";
        if let Some(names) = node_names(path.display().to_string().trim_start_matches("node:")) {
            match names.split(' ').find(|n| n.trim_end_matches("()") == &*name.sym) {
                None => return Some(super::records::ident("undefined", name.span)),
                Some(n) if !n.ends_with("()") && (inside || n == "constants") => helper = "__lacksNow",
                _ => {}
            }
        }
        let text = super::records::text(&format!("{}.{}", path.display(), name.sym), name.span);
        let callee = ast::Callee::Expr(Box::new(super::records::ident(helper, name.span)));
        Some(ast::Expr::Call(ast::CallExpr { span: name.span, callee, args: vec![super::records::arg(text)], ..Default::default() }))
    }

    /// The name of the constant with what the namespace `e` has.
    fn whole(&mut self, e: &Entity, span: Span) -> Option<String> {
        self.whole_in(e, span, &mut Vec::new())
    }

    /// `around` are the namespaces that this one is in.
    fn whole_in(&mut self, e: &Entity, span: Span, around: &mut Vec<usize>) -> Option<String> {
        let Entity::Namespace(f) = e else { return None };
        let spaces = self.spaces;
        // Those inside come first in the order of the names.
        let depth = 9usize.checked_sub(around.len())?;
        let name = format!("%space{depth}{f}_{}", self.id);
        if around.contains(f) {
            return None;
        }
        if !self.used.contains_key(&name) {
            let mut props = Vec::new();
            for (key, e) in spaces.get(f)? {
                let value = if let Entity::Namespace(_) = e {
                    around.push(*f);
                    let inner = self.whole_in(e, span, around);
                    around.pop();
                    inner?
                } else {
                    self.name_of(e)?
                };
                let value = Box::new(super::records::ident(&value, span));
                let key = ast::PropName::Ident(ast::IdentName::new(key.as_str().into(), span));
                props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value }))));
            }
            // The type of an object goes by where it is, so each one inside
            // another has a place of its own.
            let span = if around.is_empty() { span } else {
                let place = self.joiner.cm.new_source_file(FileName::Custom("namespace".into()).into(), "{}".to_string());
                Span::new(place.start_pos, place.end_pos)
            };
            self.used.insert(name.clone(), ast::Expr::Object(ast::ObjectLit { span, props }));
        }
        Some(name)
    }

    fn assigned(&mut self, i: &ast::Ident) {
        if self.imports.contains_key(&*i.sym) && !self.locals.contains(&*i.sym) {
            self.fail(i.span, format!("cannot assign to the import `{}`", i.sym));
        }
    }

    fn member_assigned(&mut self, m: &ast::MemberExpr) {
        // `process.exitCode = 1` stores in what `node:process` has as its default.
        let named = |f: &File| matches!(&m.prop, ast::MemberProp::Ident(p) if f.exports.contains_key(&*p.sym));
        let of_default = |f: &File| f.mixed() && f.exports.contains_key(DEFAULT) && !named(f);
        if let ast::Expr::Ident(ns) = &*m.obj {
            if matches!(self.names.get(&*ns.sym), Some(Entity::Namespace(f)) if !self.joiner.files[*f].space && !of_default(&self.joiner.files[*f])) {
                self.assigned(ns);
            }
        }
    }
}

impl VisitMut for Rename<'_> {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if let Some(e) = c.super_class.as_mut().filter(|_| self.javascript) {
            self.copied(e);
        }
    }

    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        let Some(e) = self.names.get(&*i.sym) else { return };
        if let Some(whole) = self.whole(e, i.span) {
            i.sym = whole.into();
            return;
        }
        match self.name_of(e) {
            Some(new) => {
                if *new != *i.sym {
                    i.sym = new.into();
                }
            }
            None => self.fail(i.span, format!("`{}` is a namespace; only `{}.name` is supported yet", i.sym, i.sym)),
        }
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // A namespace is an object, so it is there: `typeof ns !==
        // "undefined" && ns && ns.f`. What `module.exports` is set to can be
        // anything.
        let is = |e: &ast::Expr| e.is_ident() && self.namespace(e).is_some_and(|f| !(self.joiner.files[f].mixed() && self.joiner.files[f].exports.contains_key(DEFAULT)));
        match e {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && is(super::strip(&u.arg)) => {
                *e = super::records::text("object", u.span);
                return;
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => super::commonjs::settle(&mut u.arg, &is),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => super::commonjs::settle(&mut b.left, &is),
            ast::Expr::Cond(c) => super::commonjs::settle(&mut c.test, &is),
            _ => {}
        }
        // What `import("./a.js")` gives is made after the file has run.
        if let ast::Expr::Ident(i) = &*e {
            if i.sym.starts_with(super::dynamic_imports::NAME) {
                let names = self.names;
                let Some(entity) = names.get(&*i.sym) else { return };
                let mixed = self.namespace(e).is_some_and(|f| self.joiner.files[f].mixed());
                if let Some(o) = self.whole(entity, i.span).and_then(|n| self.used.remove(&n)) {
                    *e = o;
                } else {
                    e.visit_mut_children_with(self);
                }
                if mixed {
                    *e = super::this::call("__asModule", vec![e.clone()], e.span());
                }
                return;
            }
        }
        if let ast::Expr::Member(m) = e {
            if self.namespace(&m.obj).is_some_and(|f| self.joiner.files[f].exports.contains_key(super::commonjs::OWN_DEFAULT)) {
                super::commonjs::dot_default(m);
            }
            self.either_default(&mut m.obj);
        }
        self.either_default(e);
        if let ast::Expr::Member(m) = e {
            if let (ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(name), .. }), None) = (&*m.obj, self.namespace(&m.obj)) {
                let of_path = self.namespace(obj).and_then(|f| self.joiner.path_of(f)).is_some_and(|p| p.as_os_str() == "node:path");
                let known = match &m.prop {
                    ast::MemberProp::Ident(p) if of_path && &*name.sym == "win32" => ["sep", "delimiter"].iter().position(|n| **n == *p.sym),
                    _ => None,
                };
                if let Some(which) = known {
                    *e = super::records::text(["\\", ";"][which], m.span);
                    return;
                }
                if let Some(new) = self.lacks(obj, name, true) {
                    m.obj = Box::new(new);
                }
            }
        }
        // Node shows that it is a module.
        if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = e {
            if let (ast::Expr::Member(m), Some(a)) = (&**f, args.iter().find(|a| is(&a.expr))) {
                if m.obj.is_ident_ref_to("console") {
                    self.fail(a.expr.span(), "a namespace cannot be shown yet".into());
                }
            }
        }
        if let ast::Expr::Member(m) = e {
            if let ast::MemberProp::Ident(name) = &m.prop {
                // `a.b` is one of its own in `a.b.c`.
                let inner = matches!(&*m.obj, ast::Expr::Member(_)) && self.namespace(&m.obj).is_none();
                if let Some(new) = (!inner).then(|| self.lacks(&m.obj, name, false)).flatten() {
                    *e = new;
                    if e.is_ident() || e.is_member() {
                        e.visit_mut_with(self);
                    }
                    return;
                }
                if let Some(i) = (!inner).then(|| self.member(&m.obj, name)).flatten() {
                    *e = ast::Expr::Ident(i);
                    return;
                }
                if &*name.sym == super::commonjs::OWN_DEFAULT {
                    m.prop = ast::MemberProp::Ident(ast::IdentName::new("default".into(), name.span));
                }
            }
        }
        e.visit_mut_children_with(self);
    }

    // The names of fields and methods stay: only `[a]` is a variable.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_mut_with(self);
        }
        p.type_ann.visit_mut_with(self);
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if m.computed {
            m.key.visit_mut_with(self);
        }
        m.params.visit_mut_with(self);
        m.type_ann.visit_mut_with(self);
        m.type_params.visit_mut_with(self);
    }

    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
            let mut value = ast::Expr::Ident(i.clone());
            value.visit_mut_with(self);
            if !matches!(&value, ast::Expr::Ident(v) if v.sym == i.sym) {
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }

    // `{ a = 1 }` in a pattern.
    fn visit_mut_object_pat_prop(&mut self, p: &mut ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            let key = ast::PropName::Ident(ast::IdentName::new(a.key.id.sym.clone(), a.span));
            let mut to = a.key.clone();
            to.id.visit_mut_with(self);
            a.value.visit_mut_with(self);
            if to.id.sym != a.key.id.sym {
                let to = ast::Pat::Ident(to);
                let value = match a.value.take() {
                    Some(right) => ast::Pat::Assign(ast::AssignPat { span: a.span, left: Box::new(to), right }),
                    None => to,
                };
                *p = ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key, value: Box::new(value) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_ts_entity_name(&mut self, t: &mut ast::TsEntityName) {
        if let ast::TsEntityName::TsQualifiedName(q) = t {
            if let ast::TsEntityName::Ident(ns) = &q.left {
                if let Some(i) = self.member(&ast::Expr::Ident(ns.clone()), &q.right) {
                    *t = ast::TsEntityName::Ident(i);
                    return;
                }
            }
        }
        t.visit_mut_children_with(self);
    }

    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Ident(b) => self.assigned(&b.id),
            ast::SimpleAssignTarget::Member(m) => self.member_assigned(m),
            _ => {}
        }
        // `N.x = 1`, of a `namespace`.
        if let ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = t {
            if self.namespace(obj).is_some_and(|f| self.joiner.files[f].space) {
                if let Some(i) = self.member(&obj.clone(), &p.clone()) {
                    *t = ast::SimpleAssignTarget::Ident(i.into());
                }
                return;
            }
        }
        t.visit_mut_children_with(self);
    }

    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        match &*u.arg {
            ast::Expr::Ident(i) => self.assigned(i),
            ast::Expr::Member(m) => self.member_assigned(m),
            _ => {}
        }
        u.visit_mut_children_with(self);
    }
}

/// `path` without `.` and, where possible, `..`.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => _ = out.pop(),
            c => out.push(c),
        }
    }
    out
}
