//! Files of JavaScript that use `require` and `module.exports` get `import`
//! and `export` instead. A file that is required runs where the `import` is
//! (`modules.rs`), as in Node. In a function or a condition, only a file that
//! does no more than declare something can be required. Files that use their
//! exports as an object are made simpler first (`exports.rs`).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{nested::Rename, strip};

type Fail = (Span, String);

/// The export for `exports.default`. "default" is all of the exports.
pub(super) const OWN_DEFAULT: &str = "default%";

/// The name of the export for `exports.k`.
pub(super) fn own(k: &str) -> &str {
    if k == "default" { OWN_DEFAULT } else { k }
}

pub(super) fn is_undefined(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Unary(u) if u.op == ast::UnaryOp::Void && matches!(&*u.arg, ast::Expr::Lit(_)))
}

/// `e` in `exports.a = exports.b = e`, and the names.
fn chain(a: &ast::AssignExpr) -> Option<(Vec<String>, &ast::Expr)> {
    let mut names = vec![exported(&target(a)?)?.sym.to_string()];
    let mut value = &*a.right;
    while let ast::Expr::Assign(b) = value {
        names.push(exported(&target(b)?)?.sym.to_string());
        value = &b.right;
    }
    Some((names, value))
}

/// What a getter that is only `return e` gives, in `{ enumerable: true, get: function () { return e; } }`.
fn getter(e: &ast::Expr) -> Option<&ast::Expr> {
    let ast::Expr::Object(o) = e else { return None };
    o.props.iter().find_map(|p| {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let f = match &**p {
            ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("get") => match &*kv.value {
                ast::Expr::Fn(f) => &f.function,
                _ => return None,
            },
            ast::Prop::Method(m) if super::objects::prop_name(&m.key).as_deref() == Some("get") => &m.function,
            _ => return None,
        };
        match &f.body.as_ref()?.stmts[..] {
            [ast::Stmt::Return(r)] => r.arg.as_deref(),
            _ => None,
        }
    })
}

/// Whether a file uses `require`, `module` or `exports`, and does not declare
/// them.
struct Uses(bool);

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= matches!(&*i.sym, "require" | "module" | "exports" | "__dirname" | "__filename");
    }
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

/// `m` in `require("m")`.
pub(super) fn required(e: &ast::Expr) -> Option<&ast::Str> {
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match (&**f, &c.args[..]) {
        (ast::Expr::Ident(i), [ast::ExprOrSpread { spread: None, expr }]) if &*i.sym == "require" => match &**expr {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn is_name(e: &ast::Expr, name: &str) -> bool {
    matches!(e, ast::Expr::Ident(i) if &*i.sym == name)
}

/// `of.name`
fn member(e: &ast::Expr) -> Option<(&ast::Expr, &ast::IdentName)> {
    match e {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => Some((obj, p)),
        _ => None,
    }
}

/// `module.exports` or `exports`.
pub(super) fn all_exports(e: &ast::Expr) -> bool {
    is_name(e, "exports") || member(e).is_some_and(|(of, p)| is_name(of, "module") && &*p.sym == "exports")
}

/// `k` in `exports.k` and `module.exports.k`.
pub(super) fn exported(e: &ast::Expr) -> Option<&ast::IdentName> {
    member(e).filter(|(of, _)| all_exports(of)).map(|(_, k)| k)
}

pub(super) fn target(a: &ast::AssignExpr) -> Option<ast::Expr> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => Some(ast::Expr::Member(m.clone())),
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if a.op == ast::AssignOp::Assign => Some(ast::Expr::Ident(i.id.clone())),
        _ => None,
    }
}

/// Whether the test of `if (typeof module !== "undefined" && module.exports)`
/// is one that holds in such a file.
pub(super) fn holds(e: &ast::Expr) -> bool {
    let known = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if matches!(&*i.sym, "module" | "exports" | "require"));
    let kind = |e: &ast::Expr| matches!(e, ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && (known(&u.arg) || all_exports(&u.arg)));
    match e {
        ast::Expr::Paren(p) => holds(&p.expr),
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => holds(&b.left) && holds(&b.right),
        ast::Expr::Bin(b) => {
            // Minifiers write the text first.
            let (of, s) = match (&*b.left, &*b.right) {
                (of, ast::Expr::Lit(ast::Lit::Str(s))) | (ast::Expr::Lit(ast::Lit::Str(s)), of) => (of, s),
                _ => return false,
            };
            let same = match b.op {
                ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => true,
                ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => false,
                _ => return false,
            };
            let want = match of {
                ast::Expr::Unary(u) if is_name(&u.arg, "require") => "function",
                _ => "object",
            };
            kind(of) && (s.value == *want) == same
        }
        e => known(e) || all_exports(e),
    }
}

/// `true` for what holds in `e`, of which only the truth matters.
pub(super) fn settle(e: &mut ast::Expr, holds: &dyn Fn(&ast::Expr) -> bool) {
    match e {
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => {
            settle(&mut b.left, holds);
            settle(&mut b.right, holds);
        }
        ast::Expr::Paren(p) => settle(&mut p.expr, holds),
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => settle(&mut u.arg, holds),
        e if holds(e) => *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: e.span(), value: true })),
        _ => {}
    }
}

/// Whether a value is made without running code that could do more.
fn quiet(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Lit(_) | ast::Expr::Ident(_) | ast::Expr::Fn(_) | ast::Expr::Arrow(_) | ast::Expr::Class(_) => true,
        // `a.b.c` throws if there is no `a.b`.
        ast::Expr::Member(m) => quiet(&m.obj) && (!strip(&m.obj).is_member() || super::known::member(&m.obj, &|_| false).is_some()),
        ast::Expr::Unary(u) => quiet(&u.arg),
        ast::Expr::Paren(p) => quiet(&p.expr),
        ast::Expr::Array(a) => a.elems.iter().flatten().all(|e| quiet(&e.expr)),
        ast::Expr::Object(o) => o.props.iter().all(|p| match p {
            ast::PropOrSpread::Prop(p) => !matches!(&**p, ast::Prop::KeyValue(kv) if !quiet(&kv.value)),
            ast::PropOrSpread::Spread(s) => quiet(&s.expr),
        }),
        ast::Expr::New(n) => matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "Array")) && n.args.iter().flatten().all(|a| quiet(&a.expr)),
        ast::Expr::Assign(a) => quiet(&a.right),
        ast::Expr::Bin(b) => quiet(&b.left) && quiet(&b.right),
        ast::Expr::Cond(c) => quiet(&c.test) && quiet(&c.cons) && quiet(&c.alt),
        ast::Expr::Tpl(t) => t.exprs.iter().all(|e| quiet(e)),
        e => required(e).is_some(),
    }
}

/// `Object.defineProperty(exports, "k", ...)` and `__exportStar(require("m"), exports)`.
fn about_exports(e: &ast::Expr) -> bool {
    let ast::Expr::Call(c) = e else { return false };
    let star = matches!((&c.callee, &c.args[..]), (ast::Callee::Expr(f), [m, _]) if is_name(f, "__exportStar") && required(&m.expr).is_some());
    star || super::is_member(&c.callee, "Object", "defineProperty") && c.args.first().is_some_and(|a| all_exports(&a.expr))
}

pub(super) fn quiet_stmt(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Expr(e) if about_exports(&e.expr) => true,
        ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().all(|d| d.init.as_deref().is_none_or(quiet)),
        ast::Stmt::Decl(_) | ast::Stmt::Empty(_) => true,
        ast::Stmt::Expr(e) => quiet(&e.expr),
        _ => false,
    }
}

/// What `const x = require("m")`, `const { a, b: c } = require("m")` and
/// `const x = require("m").a` import.
fn imported(d: &ast::VarDeclarator) -> Option<(ast::Str, Vec<ast::ImportSpecifier>)> {
    let span = d.span;
    let named = |local: &ast::BindingIdent, name: Option<&str>| {
        let imported = name.map(|n| ast::ModuleExportName::Ident(ident(n, span)));
        ast::ImportSpecifier::Named(ast::ImportNamedSpecifier { span, local: local.id.clone(), imported, is_type_only: false })
    };
    let init = d.init.as_deref()?;
    match (&d.name, required(init)) {
        (ast::Pat::Ident(i), Some(src)) => Some((src.clone(), vec![ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local: i.id.clone() })])),
        (ast::Pat::Object(o), Some(src)) => {
            let names: Option<Vec<_>> = o
                .props
                .iter()
                .map(|p| match p {
                    ast::ObjectPatProp::Assign(a) if a.value.is_none() => Some(named(&a.key, None)),
                    ast::ObjectPatProp::KeyValue(kv) => match (super::objects::prop_name(&kv.key), &*kv.value) {
                        (Some(k), ast::Pat::Ident(i)) => Some(named(i, Some(&k))),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            Some((src.clone(), names?))
        }
        (ast::Pat::Ident(i), None) => {
            let (of, name) = member(init)?;
            Some((required(of)?.clone(), vec![named(i, Some(&name.sym))]))
        }
        _ => None,
    }
}

/// What the file needs to know of the others.
pub(super) struct About<'p> {
    /// Whether there is a module of this name.
    pub(super) there: &'p dyn Fn(&str) -> bool,
    /// The file of that module.
    pub(super) file: &'p dyn Fn(&str) -> Option<String>,
    /// Whether that runs when a function first requires it.
    pub(super) lazy: &'p dyn Fn(&str) -> bool,
    /// All exports are used as one value.
    pub(super) whole: bool,
    /// This file runs when a function first requires it.
    pub(super) own_lazy: bool,
}

struct File<'p> {
    entry: bool,
    path: &'p Path,
    /// Its top-level names.
    declared: HashSet<String>,
    /// The functions among them.
    functions: HashSet<String>,
    out: Vec<ast::ModuleItem>,
    /// The variable for each `exports.k`.
    exports: HashMap<String, String>,
    /// The same for all that the statements of the file set.
    later: HashMap<String, String>,
    /// The names that are set in one place.
    once: HashSet<String>,
    /// The names of those that getters give, which come from other files.
    given: HashSet<String>,
    /// The files whose exports variables hold.
    modules: HashMap<String, ast::Str>,
    /// The names that get another value later: they are variables, not imports.
    changed: HashSet<String>,
    whole: bool,
    /// The names of modules that are required inside expressions.
    inline: HashMap<String, (String, Span)>,
    /// The imports that may never run.
    maybe: HashSet<Span>,
    about: &'p About<'p>,
    /// How many names functions and blocks import.
    inner: usize,
    in_function: bool,
    /// Whether it is in a part of a statement that may not run.
    in_part: bool,
    /// Whether errors are caught here.
    in_try: bool,
    /// The exports that are given after everything else.
    last: Vec<(Span, String, Box<ast::Expr>)>,
    fail: Option<Fail>,
    /// Whether the exports are an object already (`exports.rs`).
    last_try: bool,
}

impl File<'_> {
    fn error(&mut self, span: Span, why: &str) {
        self.fail.get_or_insert((span, why.into()));
    }

    /// Visits what may not run.
    fn part(&mut self, visit: impl FnOnce(&mut Self)) {
        let was = std::mem::replace(&mut self.in_part, true);
        visit(self);
        self.in_part = was;
    }

    fn import(&mut self, span: Span, src: &ast::Str, specifiers: Vec<ast::ImportSpecifier>) {
        if self.in_function || self.in_part {
            self.maybe.insert(span);
        }
        let d = ast::ImportDecl { span, specifiers, src: Box::new(src.clone()), type_only: false, with: None, phase: ast::ImportPhase::Evaluation };
        self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(d)));
    }

    /// `require` as a statement of the file. If the file itself runs late, the
    /// other one runs when this statement does.
    fn import_first(&mut self, span: Span, src: &ast::Str, specifiers: Vec<ast::ImportSpecifier>) {
        if self.about.own_lazy {
            let expr = Box::new(super::lazy::after(span, super::records::ident("undefined", span)));
            self.out.push(ast::ModuleItem::Stmt(ast::Stmt::Expr(ast::ExprStmt { span, expr })));
        }
        self.import(span, src, specifiers);
    }

    fn export(&mut self, span: Span, local: &str, name: &str) {
        let of = |n: &str| ast::ModuleExportName::Ident(ident(n, span));
        let s = ast::ExportNamedSpecifier { span, orig: of(local), exported: Some(of(name)), is_type_only: false };
        let specifiers = vec![ast::ExportSpecifier::Named(s)];
        let d = ast::NamedExport { span, specifiers, src: None, type_only: false, with: None };
        self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(d)));
    }

    fn push(&mut self, mut s: ast::Stmt) {
        s.visit_mut_with(self);
        // `module.exports.get.x = get.x` after `module.exports.get = get`.
        if let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = &s {
            if let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), right, .. }) = &**expr {
                let to = path(&ast::Expr::Member(to.clone())).filter(|p| self.modules.contains_key(&p[0]));
                if to.is_some() && to == path(right) {
                    return;
                }
            }
        }
        self.out.push(ast::ModuleItem::Stmt(s));
    }

    /// `exports.name = value`, or all of the exports if `name` is "default".
    fn give(&mut self, span: Span, name: &str, value: Box<ast::Expr>) {
        self.give_one(span, name, value);
        // `module.exports = f; module.exports.name = value;`: the function has
        // it wherever it goes.
        let whole = self.exports.get("default").filter(|f| name != "default" && self.functions.contains(*f));
        if let (Some(f), Some(local)) = (whole.cloned(), self.exports.get(name).cloned()) {
            let to = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident(&f, span))), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
            let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::Ident(ident(&local, span))) };
            self.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }));
        }
    }

    fn give_one(&mut self, span: Span, name: &str, value: Box<ast::Expr>) {
        if let Some(local) = self.exports.get(name) {
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(local, span).into()));
            let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value };
            return self.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }));
        }
        let mut local = format!("%{name}");
        match *value {
            ast::Expr::Ident(i) if self.declared.contains(&*i.sym) => local = i.sym.to_string(),
            ast::Expr::Class(c) => {
                let own = c.ident.as_ref().map(|i| i.sym.to_string()).filter(|n| !self.declared.contains(n));
                local = own.unwrap_or(local);
                self.push(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident(&local, span), declare: false, class: c.class })));
            }
            value => {
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ident(&local, span).into()), init: Some(Box::new(value)), definite: false };
                let v = ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() };
                self.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
            }
        }
        self.export(span, &local, name);
        self.exports.insert(name.into(), local);
    }

    /// `module.exports = { a, b: 1, c() {} }`
    fn give_all(&mut self, span: Span, value: Box<ast::Expr>) {
        if std::mem::replace(&mut self.whole, true) || !self.exports.is_empty() {
            return self.error(span, "`module.exports` is set after other exports");
        }
        // `var buffer = require("buffer"); module.exports = buffer;`
        let module = match &*value {
            ast::Expr::Ident(i) => self.modules.get(&*i.sym).cloned(),
            e => required(e).cloned(),
        };
        if let Some(src) = module.filter(|s| super::modules::of_node(&s.value.to_string_lossy())) {
            let d = ast::ExportAll { span, src: Box::new(src), type_only: false, with: None };
            return self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportAll(d)));
        }
        let ast::Expr::Object(o) = *value else { return self.give(span, "default", value) };
        for p in o.props {
            let at = p.span();
            let ast::PropOrSpread::Prop(p) = p else { return self.error(at, "a spread in `module.exports` is not supported yet") };
            let (key, value) = match *p {
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i)),
                ast::Prop::KeyValue(kv) => match super::objects::prop_name(&kv.key) {
                    Some(k) => (k, *kv.value),
                    None => return self.error(at, "a computed name in `module.exports` is not supported yet"),
                },
                ast::Prop::Method(m) => match super::objects::prop_name(&m.key) {
                    Some(k) => (k, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function })),
                    None => return self.error(at, "a computed name in `module.exports` is not supported yet"),
                },
                _ => return self.error(at, "a getter in `module.exports` is not supported yet"),
            };
            let mut this = This(false);
            if let ast::Expr::Fn(f) = &value {
                f.function.visit_children_with(&mut this);
            }
            if this.0 {
                return self.error(at, "`this` in a function in `module.exports` is not supported yet");
            }
            self.give(at, own(&key), Box::new(value));
        }
    }

    fn declarator(&mut self, kind: ast::VarDeclKind, mut d: ast::VarDeclarator) {
        // `const stream = require("stream"); const { Readable } = stream;`
        if let (ast::Pat::Object(_), Some(ast::Expr::Ident(i))) = (&d.name, d.init.as_deref()) {
            if let Some(src) = self.modules.get(&*i.sym).filter(|s| super::modules::of_node(&s.value.to_string_lossy())) {
                let span = i.span;
                let args = vec![ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Lit(ast::Lit::Str(src.clone()))) }];
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("require", span))));
                d.init = Some(Box::new(ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() })));
            }
        }
        let changes = |names: &[ast::ImportSpecifier]| names.iter().any(|n| self.changed.contains(&*n.local().sym));
        match imported(&d).filter(|(_, names)| !changes(names)) {
            Some((src, names)) => {
                if let [ast::ImportSpecifier::Default(m)] = &names[..] {
                    self.modules.insert(m.local.sym.to_string(), src.clone());
                }
                self.import_first(d.span, &src, names)
            }
            None => self.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind, decls: vec![d], ..Default::default() })))),
        }
    }

    fn stmt(&mut self, s: ast::Stmt) {
        match s {
            ast::Stmt::Decl(ast::Decl::Var(v)) => {
                let kind = v.kind;
                v.decls.into_iter().for_each(|d| self.declarator(kind, d));
            }
            ast::Stmt::If(i) if holds(&i.test) => match *i.cons {
                ast::Stmt::Block(b) => b.stmts.into_iter().for_each(|s| self.stmt(s)),
                s => self.stmt(s),
            },
            ast::Stmt::Expr(e) => self.expr(e.span, e.expr),
            s => self.push(s),
        }
    }

    /// A statement that is an expression.
    fn expr(&mut self, span: Span, mut e: Box<ast::Expr>) {
        if let Some(src) = required(&e) {
            return self.import_first(span, &src.clone(), Vec::new());
        }
        if let ast::Expr::Call(c) = &*e {
            // `__exportStar(require("m"), exports)`
            if let (ast::Callee::Expr(f), [m, _]) = (&c.callee, &c.args[..]) {
                if let (true, Some(src)) = (is_name(f, "__exportStar"), required(&m.expr)) {
                    let d = ast::ExportAll { span, src: Box::new(src.clone()), type_only: false, with: None };
                    return self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportAll(d)));
                }
            }
            // `Object.defineProperty(exports, "a", { get: function () { return m.a; } })`
            if let [to, name, about] = &c.args[..] {
                if let (true, true, ast::Expr::Lit(ast::Lit::Str(name)), Some(value)) = (super::is_member(&c.callee, "Object", "defineProperty"), all_exports(&to.expr), &*name.expr, getter(&about.expr)) {
                    let name = own(&name.value.to_string_lossy()).to_string();
                    // `export { a } from "m"`
                    if let Some((src, k)) = member(value).and_then(|(m, k)| if let ast::Expr::Ident(m) = m { Some((self.modules.get(&*m.sym)?, k)) } else { None }) {
                        let of = |n: &str| ast::ModuleExportName::Ident(ident(n, span));
                        let s = ast::ExportNamedSpecifier { span, orig: of(own(&k.sym)), exported: Some(of(&name)), is_type_only: false };
                        let d = ast::NamedExport { span, specifiers: vec![ast::ExportSpecifier::Named(s)], src: Some(Box::new(src.clone())), type_only: false, with: None };
                        return self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(d)));
                    }
                    // The getter runs when the export is read.
                    self.last.push((span, name, Box::new(value.clone())));
                    return;
                }
            }
        }
        // `Object.defineProperty(exports, "__esModule", { value: true })`
        if matches!(&*e, ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperty") && c.args.first().is_some_and(|a| all_exports(&a.expr))) {
            return;
        }
        if let ast::Expr::Assign(a) = &mut *e {
            let to = target(a);
            if let Some((names, value)) = chain(a).filter(|(names, value)| is_undefined(value) || names.len() > 1) {
                // `exports.a = exports.b = void 0`: they are set later.
                if is_undefined(value) && names.iter().all(|n| self.later.contains_key(own(n)) || self.given.contains(own(n))) {
                    return;
                }
                let value = value.clone();
                if is_undefined(&value) {
                    // Each has a variable of its own: they are set apart.
                    for n in names.iter().rev() {
                        self.give(span, own(n), Box::new(value.clone()));
                    }
                    return;
                }
                let mut names = names.iter().rev();
                let first = own(names.next().expect("has one")).to_string();
                self.give(span, &first, Box::new(value));
                for n in names {
                    let local = self.exports[&first].clone();
                    self.declared.insert(local.clone());
                    self.give(span, own(n), Box::new(ast::Expr::Ident(ident(&local, span))));
                }
                return;
            }
            if to.as_ref().is_some_and(all_exports) {
                // `module.exports = exports = value`
                while let ast::Expr::Assign(b) = &mut *a.right {
                    if !target(b).as_ref().is_some_and(all_exports) {
                        break;
                    }
                    a.right = std::mem::replace(&mut b.right, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
                }
                return self.give_all(span, a.right.clone());
            }
            // `exports.A = require("m").B`: a class stays one.
            if let (Some(k), Some((of, name))) = (to.as_ref().and_then(exported), member(&a.right)) {
                let k = own(&k.sym).to_string();
                if let (Some(src), false, true) = (required(of), self.exports.contains_key(&k), self.once.contains(&k)) {
                    let (src, local) = (src.clone(), format!("%{k}"));
                    let named = ast::ImportNamedSpecifier { span, local: ident(&local, span), imported: Some(ast::ModuleExportName::Ident(ident(own(&name.sym), span))), is_type_only: false };
                    self.import_first(span, &src, vec![ast::ImportSpecifier::Named(named)]);
                    self.export(span, &local, &k);
                    self.exports.insert(k, local);
                    return;
                }
            }
            if let Some(k) = to.as_ref().and_then(exported) {
                return match &*k.sym {
                    "__esModule" => {}
                    k => self.give(span, own(k), a.right.clone()),
                };
            }
        }
        self.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: e }));
    }
}

/// The names in `a.b.c`.
fn path(e: &ast::Expr) -> Option<Vec<String>> {
    match strip(e) {
        ast::Expr::Ident(i) => Some(vec![i.sym.to_string()]),
        e => {
            let (of, name) = member(e)?;
            let mut p = path(of)?;
            p.push(name.sym.to_string());
            Some(p)
        }
    }
}

/// How often each `exports.k` is set.
#[derive(Default)]
struct Set(HashMap<String, usize>);

impl Visit for Set {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let Some(k) = target(a).as_ref().and_then(exported) {
            *self.0.entry(own(&k.sym).to_string()).or_default() += 1;
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let Some(k) = exported(&u.arg) {
            *self.0.entry(own(&k.sym).to_string()).or_default() += 2;
        }
    }
}

/// `this`, but not that of functions inside.
struct This(bool);

impl Visit for This {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// What is left inside statements.
impl VisitMut for File<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let was = std::mem::replace(&mut self.in_function, true);
        f.visit_mut_children_with(self);
        self.in_function = was;
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let was = std::mem::replace(&mut self.in_function, true);
        c.visit_mut_children_with(self);
        self.in_function = was;
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let was = std::mem::replace(&mut self.in_function, true);
        f.visit_mut_children_with(self);
        self.in_function = was;
    }

    /// `const x = require("m")` in a function or block: the import gets a name
    /// that is used nowhere else.
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut names = Vec::new();
        let imports = |s: &ast::Stmt| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(|d| imported(d).is_some()));
        let changed = if stmts.iter().any(imports) { super::requires::changed(stmts) } else { HashSet::new() };
        for s in stmts.iter_mut() {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            for d in std::mem::take(&mut v.decls) {
                let Some((src, mut specifiers)) = imported(&d).filter(|(src, names)| {
                    let name = src.value.to_string_lossy();
                    let changes = names.iter().any(|n| changed.contains(&*n.local().sym));
                    !changes && !(self.about.lazy)(&name) && (!self.in_try && !super::lenient::on() || (self.about.there)(&name))
                }) else {
                    v.decls.push(d);
                    continue;
                };
                for s in &mut specifiers {
                    let (ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { local, .. }) | ast::ImportSpecifier::Named(ast::ImportNamedSpecifier { local, .. })) = s else { continue };
                    let name = local.sym.to_string();
                    let new = format!("{name}%{}", self.inner);
                    self.inner += 1;
                    local.sym = new.as_str().into();
                    if let ast::ImportSpecifier::Named(n) = s {
                        n.imported.get_or_insert(ast::ModuleExportName::Ident(ident(&name, n.span)));
                    }
                    names.push((name, new));
                }
                self.import(d.span, &src, specifiers);
            }
            if v.decls.is_empty() {
                *s = ast::Stmt::Empty(ast::EmptyStmt { span: v.span });
            }
        }
        for (name, new) in names {
            stmts.visit_mut_with(&mut super::nested::Global::one(&name, &new));
        }
        stmts.visit_mut_children_with(self);
    }

    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            let e = ast::Expr::Member(m.clone());
            if let Some(k) = exported(&e) {
                match self.exports.get(own(&k.sym)) {
                    Some(local) => *t = ast::SimpleAssignTarget::Ident(ident(local, m.span).into()),
                    None => self.error(m.span, "an export that is first set inside a statement is not supported yet"),
                }
                return;
            }
        }
        t.visit_mut_children_with(self);
    }

    fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
        settle(&mut i.test, &holds);
        i.test.visit_mut_with(self);
        self.part(|f| {
            i.cons.visit_mut_with(f);
            i.alt.visit_mut_with(f);
        });
    }
    fn visit_mut_try_stmt(&mut self, t: &mut ast::TryStmt) {
        let was = std::mem::replace(&mut self.in_try, t.handler.is_some());
        t.block.visit_mut_with(self);
        self.in_try = was;
        t.handler.visit_mut_with(self);
        t.finalizer.visit_mut_with(self);
    }
    fn visit_mut_switch_case(&mut self, c: &mut ast::SwitchCase) {
        self.part(|f| c.visit_mut_children_with(f));
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        self.part(|f| c.visit_mut_children_with(f));
    }
    fn visit_mut_cond_expr(&mut self, c: &mut ast::CondExpr) {
        c.test.visit_mut_with(self);
        self.part(|f| {
            c.cons.visit_mut_with(f);
            c.alt.visit_mut_with(f);
        });
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        b.left.visit_mut_with(self);
        match b.op {
            ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing => self.part(|f| b.right.visit_mut_with(f)),
            _ => b.right.visit_mut_with(self),
        }
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if let Some(src) = required(e).cloned() {
            let name = src.value.to_string_lossy().into_owned();
            // `try { x = require("x"); } catch {}`
            if (self.in_try || super::lenient::on()) && !(self.about.there)(&name) {
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("__noModule", span))));
                let args = vec![ast::ExprOrSpread { spread: None, expr: Box::new(super::records::text(&name, span)) }];
                *e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
                return;
            }
            let (local, at) = match self.inline.get(&name) {
                Some(l) => l.clone(),
                None => {
                    let local = format!("%require{}", self.inline.len());
                    self.import(span, &src, vec![ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local: ident(&local, span) })]);
                    self.inline.insert(name, (local.clone(), span));
                    (local, span)
                }
            };
            *e = super::lazy::after(at, ast::Expr::Ident(ident(&local, span)));
            return;
        }
        // `typeof module !== "undefined" && module.exports && f()`
        match e {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => settle(&mut b.left, &holds),
            ast::Expr::Bin(_) if holds(e) => settle(e, &holds),
            ast::Expr::Cond(c) => settle(&mut c.test, &holds),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf => {
                let of = match strip(&u.arg) {
                    ast::Expr::Ident(i) if self.declared.contains(&*i.sym) => None,
                    f if is_name(f, "require") => Some("function"),
                    f if is_name(f, "module") || all_exports(f) => Some("object"),
                    _ => None,
                };
                if let Some(of) = of {
                    *e = super::records::text(of, span);
                    return;
                }
            }
            _ => {}
        }
        // `require.resolve("name")`: a file that is there has a name.
        if let ast::Expr::Call(c) = e {
            let resolve = matches!(&c.callee, ast::Callee::Expr(f) if member(f).is_some_and(|(of, p)| is_name(of, "require") && &*p.sym == "resolve"));
            if let (true, false, [ast::ExprOrSpread { spread: None, expr }, ..]) = (resolve, self.declared.contains("require"), &c.args[..]) {
                if let ast::Expr::Lit(ast::Lit::Str(s)) = &**expr {
                    let name = s.value.to_string_lossy().into_owned();
                    if let Some(file) = (self.about.file)(&name) {
                        *e = super::records::text(&file, span);
                        return;
                    } else {
                        let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("__noModule", span))));
                        let args = vec![super::records::arg(super::records::text(&name, span))];
                        *e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
                        return;
                    }
                }
            }
        }
        // `require.resolve(name)`: the same.
        if let ast::Expr::Call(c) = e {
            let resolve = matches!(&c.callee, ast::Callee::Expr(f) if member(f).is_some_and(|(of, p)| is_name(of, "require") && &*p.sym == "resolve"));
            if resolve && !self.declared.contains("require") && matches!(&c.args[..], [a, ..] if a.spread.is_none()) {
                c.callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("__noModule", span))));
                c.args.truncate(1);
                c.args.visit_mut_with(self);
                return;
            }
        }
        // `require(name)`: only files that the compiler knows are there.
        if let ast::Expr::Call(c) = e {
            if matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, "require")) && !self.declared.contains("require") && matches!(&c.args[..], [a] if a.spread.is_none()) {
                c.callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("__noModule", span))));
                c.args.visit_mut_with(self);
                return;
            }
        }
        // `require.main === module`
        if let ast::Expr::Bin(b) = e {
            if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq) && is_name(&b.right, "module") && member(&b.left).is_some_and(|(of, p)| is_name(of, "require") && &*p.sym == "main") {
                *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: self.entry }));
                return;
            }
        }
        if let Some(k) = exported(e) {
            let name = own(&k.sym);
            match self.exports.get(name).or_else(|| self.later.get(name).filter(|_| self.in_function)) {
                Some(local) => *e = ast::Expr::Ident(ident(local, span)),
                None => self.error(span, "an export that is not set yet is read"),
            }
            return;
        }
        if let ast::Expr::Ident(i) = e {
            if self.declared.contains(&*i.sym) {
                return;
            }
            // This asks the system, so not for every name.
            let whole = || std::path::absolute(self.path).unwrap_or(self.path.to_path_buf());
            match &*i.sym {
                "__filename" => *e = super::records::text(&whole().to_string_lossy(), span),
                "__dirname" => *e = super::records::text(&whole().parent().unwrap_or(&whole()).to_string_lossy(), span),
                // `exports.rs` gets a try at the others first.
                "require" | "module" | "exports" if super::lenient::on() && (self.last_try || &*i.sym == "require") => {}
                "require" | "module" | "exports" => self.error(span, "this use of `require`, `module` or `exports` is not supported yet"),
                _ => {}
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// `exports["default"]` as `exports.default`: compilers for old engines write
/// the first.
struct Dotted;

impl VisitMut for Dotted {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if all_exports(&m.obj) {
            dot_default(m);
        }
    }
}

/// `x["default"]` as `x.default`.
pub(super) fn dot_default(m: &mut ast::MemberExpr) {
    if let ast::MemberProp::Computed(k) = &m.prop {
        if matches!(strip(&k.expr), ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *"default") {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new("default".into(), k.span));
        }
    }
}

/// Gives locals with the names of the module's own variables other names.
/// Those are `exports` and others, or the variables that this holds for the
/// names of exports: `var a = exports.a()` in a function reads the outer `a`.
struct Hiding(Option<HashMap<String, String>>);

/// The exports that are read, by name.
struct Reads<'n>(&'n mut HashSet<String>);

impl Visit for Reads<'_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.0.extend(exported(e).map(|k| k.sym.to_string()));
        e.visit_children_with(self);
    }
}

impl Hiding {
    fn within<N>(&self, n: &mut N)
    where
        N: VisitWith<super::nested::Bound> + for<'n> VisitWith<Reads<'n>> + for<'n> VisitMutWith<Rename<'n>>,
    {
        let own = super::nested::bound(n);
        if let Some(exports) = &self.0 {
            if !exports.values().any(|v| own.contains(v)) {
                return;
            }
            let mut read = HashSet::new();
            n.visit_with(&mut Reads(&mut read));
            for v in read.iter().filter_map(|k| exports.get(k)).filter(|v| own.contains(*v)).collect::<HashSet<_>>() {
                n.visit_mut_with(&mut Rename(v, &format!("{v}%1")));
            }
            return;
        }
        for (name, new) in [("exports", "exports%1"), ("module", "module%1"), ("require", "require%1")] {
            if own.contains(name) {
                n.visit_mut_with(&mut Rename(name, new));
            }
        }
    }
}

impl VisitMut for Hiding {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(f);
        f.visit_mut_children_with(self);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        self.within(f);
        f.visit_mut_children_with(self);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.within(c);
        c.visit_mut_children_with(self);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.within(b);
        b.visit_mut_children_with(self);
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        self.within(f);
        f.visit_mut_children_with(self);
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        self.within(f);
        f.visit_mut_children_with(self);
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        self.within(c);
        c.visit_mut_children_with(self);
    }
}

/// The same for the variables of functions, before a wrapper that runs such a
/// function once becomes what it does (`wrappers.rs`): they would be those of
/// the file.
pub(super) fn own_exports(m: &mut ast::Module) {
    struct Own;
    impl VisitMut for Own {
        fn visit_mut_function(&mut self, f: &mut ast::Function) {
            let (own, given) = (super::nested::bound(f), super::nested::bound(&mut f.params));
            if own.contains("exports") && !given.contains("exports") {
                f.visit_mut_with(&mut Rename("exports", "exports%1"));
            }
            f.visit_mut_children_with(self);
        }
    }
    m.visit_mut_with(&mut Own);
}

/// What a file with `require` or `module.exports` is like.
pub(super) struct Made {
    /// The imports that may never run.
    pub(super) maybe: HashSet<Span>,
    /// Whether it only declares things, so that it does not matter when it
    /// runs.
    pub(super) quiet: bool,
}

/// What esbuild writes for the exports of a module,
///
/// ```js
/// __export(all, { a: () => a });
/// module.exports = __toCommonJS(all);
/// 0 && (module.exports = { a });
/// ```
///
/// as `Object.defineProperty(exports, "a", { get: function () { return a; } })`.
fn getters(stmts: &mut Vec<ast::Stmt>) {
    fn call<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e [ast::ExprOrSpread]> {
        match e {
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, name)) => Some(&c.args),
            _ => None,
        }
    }
    let of = |s: &ast::Stmt| {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Assign(a) = &*e.expr else { return None };
        let [all] = call(&a.right, "__toCommonJS").filter(|_| target(a).as_ref().is_some_and(all_exports))? else { return None };
        all.expr.as_ident().map(|i| i.sym.clone())
    };
    let Some((at, all)) = stmts.iter().enumerate().find_map(|(i, s)| Some((i, of(s)?))) else { return };
    /// How often a name is used.
    struct Times<'n>(&'n str, usize);
    impl Visit for Times<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 += usize::from(&*i.sym == self.0);
        }
    }
    let mut times = Times(&all, 0);
    stmts.visit_with(&mut times);
    let given = |s: &ast::Stmt| {
        let ast::Stmt::Expr(e) = s else { return None };
        let [to, ast::ExprOrSpread { expr, .. }] = call(&e.expr, "__export")? else { return None };
        let ast::Expr::Object(o) = &**expr else { return None };
        let all: Option<Vec<_>> = o
            .props
            .iter()
            .map(|p| {
                let ast::PropOrSpread::Prop(p) = p else { return None };
                let ast::Prop::KeyValue(kv) = &**p else { return None };
                let ast::Expr::Arrow(f) = &*kv.value else { return None };
                let ast::ArrowFunctionBody::Expr(value) = &*f.body else { return None };
                Some((super::objects::prop_name(&kv.key)?, value.clone()))
            })
            .collect();
        is_name(&to.expr, &all_name(stmts, at)?).then_some(all?)
    };
    let Some((from, exports)) = stmts.iter().enumerate().find_map(|(i, s)| Some((i, given(s)?))) else { return };
    // Its declaration and the two above.
    if times.1 != 3 {
        return;
    }
    let span = stmts[at].span();
    let word = |n: &str| ast::IdentName::new(n.into(), span);
    let new = exports.into_iter().map(|(name, value)| {
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(value) })], ..Default::default() };
        let function = Box::new(ast::Function { span, body: Some(body), ..Default::default() });
        let get = ast::KeyValueProp { key: ast::PropName::Ident(word("get")), value: Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function })) };
        let about = ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(get)))] };
        let define = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Object", span))), prop: ast::MemberProp::Ident(word("defineProperty")) };
        let args = [ast::Expr::Ident(ident("exports", span)), super::records::text(&name, span), ast::Expr::Object(about)];
        let c = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(define))), args: args.into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect(), ..Default::default() };
        ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(c)) })
    });
    let new: Vec<ast::Stmt> = new.collect();
    let never = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd && matches!(&*b.left, ast::Expr::Lit(ast::Lit::Num(n)) if n.value == 0.0)));
    let old = std::mem::take(stmts);
    for (i, s) in old.into_iter().enumerate() {
        if i == at {
            stmts.extend(new.iter().cloned());
        } else if i != from && !never(&s) {
            stmts.push(s);
        }
    }
}

/// The `all` of `module.exports = __toCommonJS(all)`, statement `at`.
fn all_name(stmts: &[ast::Stmt], at: usize) -> Option<String> {
    let ast::Stmt::Expr(e) = &stmts[at] else { return None };
    let ast::Expr::Assign(a) = &*e.expr else { return None };
    let ast::Expr::Call(c) = &*a.right else { return None };
    c.args.first()?.expr.as_ident().map(|i| i.sym.to_string())
}

/// `exports.a = a; ... module.exports = f; module.exports.a = a;`: what was
/// stored in the first object is gone, if nothing else uses it.
fn replaced(stmts: &mut Vec<ast::Stmt>) {
    /// The uses of the first object as `exports`.
    struct Bare(usize);
    impl Visit for Bare {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 += usize::from(&*i.sym == "exports");
        }
        fn visit_ident_name(&mut self, _: &ast::IdentName) {}
    }
    fn stored(s: &ast::Stmt) -> Option<&ast::AssignExpr> {
        let ast::Stmt::Expr(e) = s else { return None };
        if let ast::Expr::Assign(a) = &*e.expr { Some(a) } else { None }
    }
    let by_module = |e: &ast::Expr| !is_name(e, "exports") && all_exports(e);
    let Some(at) = stmts.iter().position(|s| stored(s).is_some_and(|a| target(a).as_ref().is_some_and(by_module) && matches!(strip(&a.right), ast::Expr::Ident(i) if &*i.sym != "exports"))) else { return };
    // `exports.a = exports.b = a`, where `a` is a name.
    let dead = |s: &ast::Stmt| {
        let Some(mut a) = stored(s) else { return false };
        loop {
            if !target(a).is_some_and(|to| exported(&to).is_some() && member(&to).is_some_and(|(of, _)| is_name(of, "exports"))) {
                return false;
            }
            match strip(&a.right) {
                ast::Expr::Assign(b) => a = b,
                v => return v.is_ident() || is_undefined(v),
            }
        }
    };
    let mut bare = Bare(0);
    stmts.iter().enumerate().filter(|(i, s)| *i > at || !dead(s) && !marked(s)).for_each(|(_, s)| s.visit_with(&mut bare));
    if bare.0 == 0 {
        let mut n = 0;
        stmts.retain(|s| {
            n += 1;
            n > at || !dead(s)
        });
    }
}

/// `Object.defineProperty(exports, "__esModule", ...)`
fn marked(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Expr(e) => about_exports(&e.expr) && matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.args.get(1).map(|a| &*a.expr), Some(ast::Expr::Lit(ast::Lit::Str(s))) if s.value == *"__esModule")),
        _ => false,
    }
}

/// `exports.default = undefined; exports.default = value; module.exports =
/// exports.default;` as `module.exports = value;`, if `value` is no function
/// or name (`one_export`) and nothing else is exported.
fn only_default(stmts: &mut Vec<ast::Stmt>) {
    fn stored(s: &ast::Stmt) -> Option<(ast::Expr, &ast::Expr)> {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Assign(a) = &*e.expr else { return None };
        Some((target(a)?, &a.right))
    }
    let is_default = |e: &ast::Expr| exported(e).is_some_and(|k| &*k.sym == "default");
    let nothing = |e: &ast::Expr| is_undefined(e) || is_name(e, "undefined");
    let at = |f: &dyn Fn(&ast::Expr, &ast::Expr) -> bool| -> Vec<usize> { (0..stmts.len()).filter(|i| stored(&stmts[*i]).is_some_and(|(to, v)| f(&to, v))).collect() };
    let whole = at(&|to, v| all_exports(to) && is_default(v));
    let first = at(&|to, v| is_default(to) && nothing(v));
    let sets = at(&|to, v| is_default(to) && !nothing(v) && !matches!(strip(v), ast::Expr::Fn(_) | ast::Expr::Arrow(_) | ast::Expr::Ident(_)));
    let ([whole], [set]) = (&whole[..], &sets[..]) else { return };
    /// How often `exports` is used.
    struct Times(usize);
    impl Visit for Times {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 += usize::from(matches!(&*i.sym, "exports" | "module"));
        }
        fn visit_ident_name(&mut self, _: &ast::IdentName) {}
    }
    let mut times = Times(0);
    let gone: Vec<usize> = first.iter().copied().chain((0..stmts.len()).filter(|i| marked(&stmts[*i]))).chain([*whole]).collect();
    (0..stmts.len()).filter(|i| !gone.contains(i)).for_each(|i| stmts[i].visit_with(&mut times));
    if times.0 != 1 || set > whole {
        return;
    }
    if let ast::Stmt::Expr(e) = &mut stmts[*set] {
        if let ast::Expr::Assign(a) = &mut *e.expr {
            let exports = ast::MemberExpr { span: a.span, obj: Box::new(ast::Expr::Ident(ident("module", a.span))), prop: ast::MemberProp::Ident(ast::IdentName::new("exports".into(), a.span)) };
            a.left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(exports));
        }
    }
    let mut n = 0;
    stmts.retain(|_| {
        n += 1;
        !gone.contains(&(n - 1))
    });
}

/// The variable for a function that is the default export.
const ONE: &str = "%one";

/// `exports.default = f; ... module.exports = exports.default;
/// module.exports.default = exports.default;`, which a plugin of Babel adds, as
/// `module.exports = f; f.default = f;`.
fn one_export(stmts: &mut Vec<ast::Stmt>) {
    fn stored(s: &ast::Stmt) -> Option<(ast::Expr, &ast::Expr)> {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Assign(a) = &*e.expr else { return None };
        Some((target(a)?, &a.right))
    }
    let is_default = |e: &ast::Expr| exported(e).is_some_and(|k| &*k.sym == "default");
    let Some(mut all) = stmts.iter().position(|s| stored(s).is_some_and(|(to, v)| all_exports(&to) && is_default(v))) else { return };
    // `exports.default = function () {}`
    if let Some(at) = stmts[..all].iter().rposition(|s| stored(s).is_some_and(|(to, v)| is_default(&to) && matches!(v, ast::Expr::Fn(_) | ast::Expr::Arrow(_)))) {
        if let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = &mut stmts[at] {
            if let ast::Expr::Assign(a) = &mut **expr {
                let span = a.span;
                let value = std::mem::replace(&mut a.right, Box::new(ast::Expr::Ident(ident(ONE, span))));
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ident(ONE, span).into()), init: Some(value), definite: false };
                let v = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() };
                stmts.insert(at, ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
                all += 1;
            }
        }
    }
    let named = |s: &ast::Stmt| stored(s).is_some_and(|(to, v)| is_default(&to) && v.is_ident());
    let Some(at) = stmts.iter().rposition(named) else { return };
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = &mut stmts[at] else { return };
    let ast::Expr::Assign(a) = &mut **expr else { return };
    let (span, value) = (a.span, a.right.clone());
    let exports = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("module", span))), prop: ast::MemberProp::Ident(ast::IdentName::new("exports".into(), span)) };
    a.left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(exports));
    let own = ast::MemberExpr { span, obj: value.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new("default".into(), span)) };
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(own));
    let own = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value });
    stmts[all] = ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(own) });
    // What is left stores the same again.
    let mut n = 0;
    stmts.retain(|s| {
        n += 1;
        !(n > all && stored(s).is_some_and(|(to, v)| is_default(&to) && is_default(v)))
    });
}

/// Rewrites a file. Gives nothing if it is not one with `require` or
/// `module.exports`.
pub(super) fn to_modules(m: &mut ast::Module, path: &Path, entry: bool, about: &About) -> Result<Option<Made>, Fail> {
    let mut uses = Uses(false);
    m.visit_with(&mut uses);
    if uses.0 {
        m.visit_mut_with(&mut Hiding(None));
        uses.0 = false;
        m.visit_with(&mut uses);
    }
    // It exports nothing, but does not run before the others.
    uses.0 |= about.own_lazy;
    if !uses.0 || m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) {
        return Ok(None);
    }
    let mut stmts: Vec<ast::Stmt> = std::mem::take(&mut m.body).into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
    let mut declared = HashSet::new();
    for s in &stmts {
        if let ast::Stmt::Decl(d) = s {
            super::modules::declared(d, &mut declared);
        }
    }
    super::untyped::var_names(&stmts, &mut declared);
    if ["require", "module", "exports"].iter().any(|n| declared.contains(*n)) {
        stmts.visit_mut_with(&mut super::untyped::TopThis(true));
        m.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
        return Ok(None);
    }
    stmts.visit_mut_with(&mut Dotted);
    super::env_classes::exports(&mut stmts);
    super::requires::rewrite(&mut stmts);
    getters(&mut stmts);
    replaced(&mut stmts);
    only_default(&mut stmts);
    one_export(&mut stmts);
    let mut same = HashMap::new();
    for s in &stmts {
        let ast::Stmt::Expr(e) = s else { continue };
        let ast::Expr::Assign(a) = &*e.expr else { continue };
        if let Some((names, ast::Expr::Ident(i))) = chain(a) {
            if declared.contains(&*i.sym) {
                same.extend(names.into_iter().map(|n| (n, i.sym.to_string())));
            }
        }
    }
    if !same.is_empty() {
        stmts.visit_mut_with(&mut Hiding(Some(same)));
    }
    let quiet = stmts.iter().all(quiet_stmt);
    let made = |(body, maybe)| (body, Made { maybe, quiet });
    let parts = !about.whole && (!about.own_lazy || whole_first(&stmts));
    let first = parts.then(|| {
        let mut plain = stmts.clone();
        plain.visit_mut_with(&mut super::untyped::TopThis(true));
        convert(plain, declared.clone(), path, entry, about, Vec::new())
    });
    let (body, made) = match first {
        Some(Ok(done)) => made(done),
        _ => {
            stmts.visit_mut_with(&mut ThisExports);
            let (stmts, exports) = super::exports::rewrite(stmts, &declared);
            for s in &stmts {
                if let ast::Stmt::Decl(d) = s {
                    super::modules::declared(d, &mut declared);
                }
            }
            made(convert(stmts, declared, path, entry, about, exports)?)
        }
    };
    m.body = body;
    Ok(Some(made))
}

/// Whether a file starts with `module.exports = F` for a function `F` that it
/// declares, and does nothing else to its exports. Then nobody can see them
/// without it, also where the file runs later.
fn whole_first(stmts: &[ast::Stmt]) -> bool {
    // What calls nothing cannot lead to another file.
    let calls_nothing = |s: &ast::Stmt| match s {
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))),
        ast::Stmt::Decl(ast::Decl::Fn(_)) | ast::Stmt::Empty(_) => true,
        ast::Stmt::Decl(ast::Decl::Var(_)) => {
            let mut calls = CallsNow(false);
            s.visit_with(&mut calls);
            !calls.0
        }
        _ => false,
    };
    let mut rest = stmts.iter().skip_while(|s| calls_nothing(s));
    let Some(ast::Stmt::Expr(e)) = rest.next() else { return false };
    let ast::Expr::Assign(a) = &*e.expr else { return false };
    let (Some(to), ast::Expr::Ident(f)) = (target(a), &*a.right) else { return false };
    let hoisted = stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(d)) if d.ident.sym == f.sym));
    let mut others = Exported(false);
    rest.for_each(|s| s.visit_with(&mut others));
    hoisted && all_exports(&to) && !is_name(&to, "exports") && !others.0 && !super::captures::assigned(&stmts.to_vec()).contains(&*f.sym)
}

/// Whether something is called, outside of functions.
struct CallsNow(bool);

impl Visit for CallsNow {
    fn visit_call_expr(&mut self, _: &ast::CallExpr) {
        self.0 = true;
    }
    fn visit_new_expr(&mut self, _: &ast::NewExpr) {
        self.0 = true;
    }
    fn visit_tagged_tpl(&mut self, _: &ast::TaggedTpl) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
}

/// Whether `module` or `exports` is used.
struct Exported(bool);

impl Visit for Exported {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= matches!(&*i.sym, "module" | "exports");
    }
}

/// `this` outside functions as `exports`.
struct ThisExports;

impl VisitMut for ThisExports {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => *e = ast::Expr::Ident(ident("exports", t.span)),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// The statements with `import` and `export`, and the imports that may never
/// run. `exports` are more exports: the variables, and their names.
fn convert(stmts: Vec<ast::Stmt>, declared: HashSet<String>, path: &Path, entry: bool, about: &About, exports: Vec<(String, String)>) -> Result<(Vec<ast::ModuleItem>, HashSet<Span>), Fail> {
    let mut later = HashMap::new();
    let mut given = HashSet::new();
    for s in &stmts {
        let ast::Stmt::Expr(e) = s else { continue };
        if let ast::Expr::Call(c) = &*e.expr {
            if let (true, Some(ast::Expr::Lit(ast::Lit::Str(name)))) = (about_exports(&e.expr), c.args.get(1).map(|a| &*a.expr)) {
                given.insert(own(&name.value.to_string_lossy()).to_string());
            }
        }
        let ast::Expr::Assign(a) = &*e.expr else { continue };
        let Some((names, value)) = chain(a).filter(|(_, v)| !is_undefined(v)) else { continue };
        for name in names {
            let local = match value {
                ast::Expr::Ident(i) if declared.contains(&*i.sym) => i.sym.to_string(),
                ast::Expr::Class(c) => c.ident.as_ref().map(|i| i.sym.to_string()).filter(|n| !declared.contains(n)).unwrap_or(format!("%{}", own(&name))),
                _ => format!("%{}", own(&name)),
            };
            later.entry(own(&name).to_string()).or_insert(local);
        }
    }
    let mut set = Set::default();
    stmts.iter().for_each(|s| s.visit_with(&mut set));
    let mut f = File {
        entry,
        path,
        once: set.0.into_iter().filter(|(_, n)| *n == 1).map(|(k, _)| k).collect(),
        declared,
        functions: stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f.ident.sym.to_string()) } else { None }).collect(),
        out: Vec::new(),
        exports: HashMap::new(),
        later,
        given,
        modules: HashMap::new(),
        changed: super::requires::changed(&stmts),
        whole: false,
        inline: HashMap::new(),
        maybe: HashSet::new(),
        about,
        inner: 0,
        in_function: false,
        in_part: about.own_lazy,
        in_try: false,
        last: Vec::new(),
        fail: None,
        last_try: !exports.is_empty(),
    };
    stmts.into_iter().for_each(|s| f.stmt(s));
    for (span, name, value) in std::mem::take(&mut f.last) {
        f.give(span, &name, value);
    }
    match f.fail {
        Some(e) => Err(e),
        None => {
            for (local, name) in exports {
                f.export(Span::default(), &local, &name);
            }
            Ok((f.out, f.maybe))
        }
    }
}

/// `var F = module.exports = function () { ... };` as `var F = function () {
/// ... }; module.exports = F;`, and the same with `exports.F`: what is stored
/// in `F.prototype` then makes `F` a class.
pub(super) fn split(m: &mut ast::Module) {
    if !m.body.iter().any(|i| parts(i).is_some()) {
        return;
    }
    for i in std::mem::take(&mut m.body) {
        match parts(&i) {
            Some(all) => m.body.extend(all.into_iter().map(ast::ModuleItem::Stmt)),
            None => m.body.push(i),
        }
    }
}

fn parts(i: &ast::ModuleItem) -> Option<Vec<ast::Stmt>> {
    let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { return None };
    let split = |d: &ast::VarDeclarator| -> Option<(ast::Ident, Vec<ast::AssignExpr>, ast::Expr)> {
        let ast::Pat::Ident(name) = &d.name else { return None };
        let (mut e, mut to) = (d.init.as_deref()?, Vec::new());
        while let ast::Expr::Assign(a) = super::strip(e) {
            let of = target(a)?;
            if a.op != ast::AssignOp::Assign || !(all_exports(&of) || exported(&of).is_some()) {
                return None;
            }
            to.push(a.clone());
            e = &a.right;
        }
        let made = matches!(super::strip(e), ast::Expr::Fn(_) | ast::Expr::Class(_));
        (made && !to.is_empty()).then(|| (name.id.clone(), to, super::strip(e).clone()))
    };
    v.decls.iter().find_map(split)?;
    let mut out = Vec::new();
    for d in &v.decls {
        let found = split(d);
        let init = found.as_ref().map_or(d.init.clone(), |f| Some(Box::new(f.2.clone())));
        out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { decls: vec![ast::VarDeclarator { init, ..d.clone() }], ..(**v).clone() }))));
        let Some((name, to, _)) = found else { continue };
        for a in to.into_iter().rev() {
            let expr = ast::Expr::Assign(ast::AssignExpr { right: Box::new(ast::Expr::Ident(name.clone())), ..a.clone() });
            out.push(ast::Stmt::Expr(ast::ExprStmt { span: a.span, expr: Box::new(expr) }));
        }
    }
    Some(out)
}

/// `var Buffer = require("buffer").Buffer;` is the `Buffer` that every file
/// has, so it goes. Then `if (Buffer.from && Buffer.alloc) { ... } else { ...
/// }` at the top of a file, as in `safe-buffer`, is what comes first.
pub(super) fn buffers(m: &mut ast::Module) {
    let of_node = |e: &ast::Expr| required(e).is_some_and(|s| s.value == *"buffer" || s.value == *"node:buffer");
    let vars = |m: &ast::Module| -> Vec<ast::VarDeclarator> {
        m.body.iter().filter_map(|i| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i { Some(v.decls.clone()) } else { None }).flatten().collect()
    };
    let named = |d: &ast::VarDeclarator, name: &str| matches!(&d.name, ast::Pat::Ident(i) if &*i.id.sym == name);
    let all = vars(m);
    let spaces: Vec<String> = all.iter().filter(|d| d.init.as_deref().is_some_and(of_node)).filter_map(|d| if let ast::Pat::Ident(i) = &d.name { Some(i.id.sym.to_string()) } else { None }).collect();
    let is_buffer = |d: &ast::VarDeclarator| {
        named(d, "Buffer") && d.init.as_deref().and_then(member).is_some_and(|(of, p)| &*p.sym == "Buffer" && (of_node(of) || matches!(of, ast::Expr::Ident(i) if spaces.iter().any(|s| *s == *i.sym))))
    };
    if all.iter().filter(|d| named(d, "Buffer")).count() != 1 || !all.iter().any(is_buffer) {
        return;
    }
    let mut stored = Stored(false);
    m.visit_with(&mut stored);
    if stored.0 {
        return;
    }
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        v.decls.retain(|d| !is_buffer(d));
    }
    m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.is_empty()));
    fn has(e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Bin(b) => b.op == ast::BinaryOp::LogicalAnd && has(&b.left) && has(&b.right),
            e => member(e).is_some_and(|(of, _)| is_name(of, "Buffer")) && super::known::member(e, &|_| false).is_some(),
        }
    }
    for i in std::mem::take(&mut m.body) {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::If(i)) if has(&i.test) => match *i.cons {
                ast::Stmt::Block(b) => m.body.extend(b.stmts.into_iter().map(ast::ModuleItem::Stmt)),
                s => m.body.push(ast::ModuleItem::Stmt(s)),
            },
            i => m.body.push(i),
        }
    }
}

/// Whether something is stored in a variable `Buffer`.
struct Stored(bool);

impl Visit for Stored {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        self.0 |= matches!(t, ast::SimpleAssignTarget::Ident(i) if &*i.id.sym == "Buffer");
        t.visit_children_with(self);
    }
}

/// `let x = require("m"); x = __toESM(x);`, which some bundlers write, as `let
/// x = __toESM(require("m"));`.
pub(super) fn converted(m: &mut ast::Module) {
    fn again(i: &ast::ModuleItem) -> Option<(&str, &ast::CallExpr)> {
        let ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) = i else { return None };
        let ast::Expr::Assign(a) = &*e.expr else { return None };
        let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(to)), ast::Expr::Call(c)) = (&a.left, strip(&a.right)) else { return None };
        let is = matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, "__toESM")) && c.args.first().is_some_and(|a| is_name(&a.expr, &to.id.sym));
        (is && a.op == ast::AssignOp::Assign).then_some((&*to.id.sym, c))
    }
    let found: HashMap<String, ast::CallExpr> = m.body.iter().filter_map(again).map(|(n, c)| (n.to_string(), c.clone())).collect();
    if found.is_empty() {
        return;
    }
    let mut done = HashSet::new();
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in &mut v.decls {
            let ast::Pat::Ident(name) = &d.name else { continue };
            let (Some(c), Some(init)) = (found.get(&*name.id.sym), &mut d.init) else { continue };
            if required(init).is_some() {
                let mut c = c.clone();
                c.args[0].expr = init.clone();
                **init = ast::Expr::Call(c);
                done.insert(name.id.sym.to_string());
            }
        }
    }
    m.body.retain(|i| !again(i).is_some_and(|(n, _)| done.contains(n)));
}
