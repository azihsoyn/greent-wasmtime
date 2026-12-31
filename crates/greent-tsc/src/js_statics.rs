//! Static members of classes in functions of JavaScript. Each call of the
//! function makes another class with members of its own, so they are put on the
//! function that the class is as a value (`captures.rs`):
//!
//! ```js
//! function f(k) { class A { static n = 0; static of(x) { A.n++; return new A(x * k); } .. } return A; }
//! // class A { .. } (A).n = 0;
//! // Object.defineProperty((A), "of", { value: { of(x) { (A).n++; return new A(x * k); } }.of, ... }); return A;
//! ```
//!
//! With the parentheses, `(A).n` is a member of the value.

use std::collections::{BTreeMap, HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{Free, Global, Rename};
use super::objects::prop_name;

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn value(class: &str, span: Span) -> ast::Expr {
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Ident(ident(class, span))) })
}

fn free(n: &impl VisitWith<Free>) -> HashSet<String> {
    let mut f = Free::default();
    n.visit_with(&mut f);
    f.names
}

fn is_static(m: &ast::ClassMember) -> bool {
    match m {
        ast::ClassMember::Method(m) => m.is_static,
        ast::ClassMember::PrivateMethod(m) => m.is_static,
        ast::ClassMember::ClassProp(p) => p.is_static,
        ast::ClassMember::PrivateProp(p) => p.is_static,
        ast::ClassMember::StaticBlock(_) => true,
        _ => false,
    }
}

/// `this` of a static member as the class `.0`. `.1` is whether there is
/// something that cannot be moved.
struct This<'n>(&'n str, bool);

impl VisitMut for This<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = value(self.0, t.span);
            return;
        }
        self.1 |= matches!(e, ast::Expr::MetaProp(_));
        e.visit_mut_children_with(self);
    }
    fn visit_mut_super(&mut self, _: &mut ast::Super) {
        self.1 = true;
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `A.n` as `(A).n`, for the members `.1`.
struct OfValue<'n>(&'n str, &'n HashSet<String>);

impl VisitMut for OfValue<'_> {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if *o.sym == *self.0 && self.1.contains(&*p.sym)) {
            *m.obj = value(self.0, m.span);
        }
    }
}

/// Whether a class extends `.0`.
struct Extends<'n>(&'n str, bool);

impl Visit for Extends<'_> {
    fn visit_class(&mut self, c: &ast::Class) {
        self.1 |= matches!(c.super_class.as_deref().map(super::strip), Some(ast::Expr::Ident(i)) if *i.sym == *self.0);
        c.visit_children_with(self);
    }
}

fn expr(e: ast::Expr, span: Span) -> ast::Stmt {
    ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) })
}

fn pair(key: &str, value: ast::Expr, span: Span) -> ast::PropOrSpread {
    let key = ast::PropName::Ident(ast::IdentName::new(key.into(), span));
    ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) })))
}

/// `Object.defineProperty((A), key, { about, configurable: true })`
fn define(class: &str, key: &str, mut about: Vec<ast::PropOrSpread>, span: Span) -> ast::Stmt {
    about.push(pair("configurable", ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true })), span));
    let callee = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Object", span))), prop: ast::MemberProp::Ident(ast::IdentName::new("defineProperty".into(), span)) };
    let args = [value(class, span), super::records::text(key, span), ast::Expr::Object(ast::ObjectLit { span, props: about })];
    expr(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args: args.into_iter().map(super::records::arg).collect(), ..Default::default() }), span)
}

/// The same for method `m` of the class, whose function has its name.
fn method(class: &str, key: &str, m: ast::ClassMethod) -> ast::Stmt {
    let span = m.span;
    let method = ast::Prop::Method(ast::MethodProp { key: m.key, function: m.function });
    let object = ast::Expr::Object(ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(method))] });
    let f = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(object), prop: ast::MemberProp::Ident(ast::IdentName::new(key.into(), span)) });
    let writable = pair("writable", ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true })), span);
    define(class, key, vec![pair("value", f, span), writable], span)
}

/// What cannot be moved, but with `this` as it is.
struct Kept<'a, 'n>(&'a mut This<'n>);

impl VisitMut for Kept<'_, '_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        self.0 .1 |= matches!(e, ast::Expr::MetaProp(_));
        e.visit_mut_children_with(self);
    }
    fn visit_mut_super(&mut self, _: &mut ast::Super) {
        self.0 .1 = true;
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Whether a function has a `this` of its own, and whether it can be moved.
struct OwnThis {
    this: bool,
    stays: bool,
}

impl Visit for OwnThis {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }
    fn visit_super(&mut self, _: &ast::Super) {
        self.stays = true;
    }
    fn visit_private_name(&mut self, _: &ast::PrivateName) {
        self.stays = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

impl OwnThis {
    fn of(f: &ast::Function) -> OwnThis {
        let mut this = OwnThis { this: false, stays: false };
        f.visit_children_with(&mut this);
        this
    }
    fn is_in(f: &ast::Function) -> bool {
        OwnThis::of(f).this
    }
}

/// When all files are joined: the static methods with `this` that a class in a
/// function has from others, or that were not moved above, become members of
/// each class that the function makes. There `this` is that class, which has
/// the variables of the function, and in the class itself it is not.
pub(super) fn with_this(files: &mut [Vec<ast::Stmt>]) {
    let mut own: HashMap<String, (Option<String>, Vec<(String, Option<ast::ClassMethod>)>)> = HashMap::new();
    let mut made = false;
    for s in files.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        made |= super::captures::taken(&c.class) > 0;
        let statics = c.class.body.iter().filter(|m| is_static(m)).filter_map(|m| match m {
            ast::ClassMember::Method(m) => {
                let this = OwnThis::of(&m.function);
                let moves = this.this && !this.stays && m.kind == ast::MethodKind::Method;
                Some((prop_name(&m.key)?, moves.then(|| m.clone())))
            }
            ast::ClassMember::ClassProp(p) => Some((prop_name(&p.key)?, None)),
            _ => None,
        });
        let parent = c.class.super_class.as_deref().and_then(|p| super::strip(p).as_ident()).map(|p| p.sym.to_string());
        own.insert(c.ident.sym.to_string(), (parent, statics.collect()));
    }
    if !made || own.values().all(|c| c.1.iter().all(|m| m.1.is_none())) {
        return;
    }
    let of = |class: &str| {
        let (mut at, mut seen, mut out) = (Some(class), HashSet::new(), Vec::new());
        while let Some((parent, statics)) = at.and_then(|c| own.get(c)).filter(|_| seen.len() < 10000) {
            for (name, m) in statics {
                if seen.insert(name.clone()) {
                    out.extend(m.iter().map(|m| (name.clone(), m.clone())));
                }
            }
            at = parent.as_deref().filter(|p| *p != class);
        }
        out
    };
    struct Put<'a>(&'a dyn Fn(&str) -> Vec<(String, ast::ClassMethod)>, HashMap<String, String>);
    impl VisitMut for Put<'_> {
        fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
            let mut at = 0;
            while at < stmts.len() {
                super::captures::bound_in(&stmts[at], &mut self.1);
                let class = super::captures::given(&stmts[at], &self.1);
                at += 1;
                if let Some((bound, class)) = class {
                    let new: Vec<ast::Stmt> = (self.0)(&class).into_iter().map(|(name, m)| method(&bound.sym, &name, m)).collect();
                    let n = new.len();
                    stmts.splice(at..at, new);
                    at += n;
                }
            }
            stmts.visit_mut_children_with(self);
        }
    }
    let mut put = Put(&of, HashMap::new());
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut put));
}

/// The statements that class `at` of `stmts` becomes with the others, or
/// `None` if its members can stay.
fn take(stmts: &[ast::Stmt], at: usize, captured: &str) -> Option<Vec<ast::Stmt>> {
    let ast::Stmt::Decl(ast::Decl::Class(c)) = &stmts[at] else { return None };
    let name = c.ident.sym.to_string();
    let (statics, rest): (Vec<_>, Vec<_>) = c.class.body.iter().cloned().partition(is_static);
    let uses = |m: &ast::ClassMember| free(m).iter().any(|n| *n == name || n.contains(captured)) || matches!(m, ast::ClassMember::Method(m) if OwnThis::is_in(&m.function));
    if !statics.iter().any(|m| matches!(m, ast::ClassMember::ClassProp(_) | ast::ClassMember::StaticBlock(_)) || uses(m)) {
        return None;
    }
    // One that is only used here needs nothing if its members change nothing.
    let fixed = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Method(_));
    if statics.iter().all(fixed) && !super::captures::is_value(stmts, &name, &HashSet::new()) {
        return None;
    }
    let of_static = |m: &ast::ClassMember| match m {
        ast::ClassMember::Method(m) => prop_name(&m.key),
        ast::ClassMember::ClassProp(p) => prop_name(&p.key),
        ast::ClassMember::StaticBlock(_) => Some("%block".into()),
        _ => None,
    };
    let all: HashSet<String> = statics.iter().map(of_static).collect::<Option<_>>()?;
    // A function has those of its own.
    if ["name", "length", "prototype", "caller", "arguments"].iter().any(|n| all.contains(*n)) {
        return None;
    }
    if c.class.super_class.as_deref().is_some_and(|p| !matches!(p, ast::Expr::Ident(i) if i.sym.starts_with(super::bases::BASE))) {
        return None;
    }
    let marked = format!("{name}%own");
    let mut out = stmts.to_vec();
    out.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(&name, &marked)));
    let mut extends = Extends(&marked, false);
    out.iter().for_each(|s| s.visit_with(&mut extends));
    if extends.1 {
        return None;
    }
    let ast::Stmt::Decl(ast::Decl::Class(c)) = &mut out[at] else { unreachable!("just matched") };
    c.class.body = rest;
    c.class.body.iter_mut().for_each(|m| m.visit_mut_with(&mut Global::one(&name, &marked)));
    let mut new = Vec::new();
    let mut accessors: BTreeMap<String, Vec<ast::PropOrSpread>> = BTreeMap::new();
    for mut m in statics {
        m.visit_mut_with(&mut Global::one(&name, &marked));
        let key = of_static(&m)?;
        let mut this = This(&marked, false);
        match m {
            ast::ClassMember::Method(mut m) => {
                if m.kind == ast::MethodKind::Method {
                    // It is called with the class, which can be one that
                    // extends this one.
                    m.function.visit_mut_children_with(&mut Kept(&mut this));
                } else {
                    m.function.visit_mut_children_with(&mut this);
                }
                let span = m.span;
                if m.kind != ast::MethodKind::Method {
                    let kind = if m.kind == ast::MethodKind::Getter { "get" } else { "set" };
                    let f = ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function });
                    accessors.entry(key).or_default().push(pair(kind, f, span));
                } else {
                    new.push(method(&marked, &key, m));
                }
            }
            ast::ClassMember::ClassProp(mut p) => {
                p.value.visit_mut_with(&mut this);
                let span = p.span;
                let left = ast::MemberExpr { span, obj: Box::new(value(&marked, span)), prop: ast::MemberProp::Ident(ast::IdentName::new(key.into(), span)) };
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
                let right = p.value.unwrap_or_else(|| Box::new(ast::Expr::Ident(ident("undefined", span))));
                new.push(expr(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right }), span));
            }
            ast::ClassMember::StaticBlock(mut b) => {
                b.body.visit_mut_with(&mut this);
                new.push(ast::Stmt::Block(b.body));
            }
            _ => return None,
        }
        if this.1 {
            return None;
        }
    }
    // Fields that are made can use methods and accessors.
    let (methods, fields): (Vec<_>, Vec<_>) = new.into_iter().partition(|s| matches!(s, ast::Stmt::Expr(e) if e.expr.is_call()));
    let span = stmts_span(&out[at]);
    let accessors = accessors.into_iter().map(|(k, about)| define(&marked, &k, about, span));
    let new: Vec<ast::Stmt> = methods.into_iter().chain(accessors).chain(fields).collect();
    out.splice(at + 1..at + 1, new);
    out.iter_mut().for_each(|s| s.visit_mut_with(&mut OfValue(&marked, &all)));
    out.iter_mut().for_each(|s| s.visit_mut_with(&mut Rename(&marked, &name)));
    Some(out)
}

fn stmts_span(s: &ast::Stmt) -> Span {
    swc_common::Spanned::span(s)
}

/// Moves the static members of the classes that `stmts` of a function declare.
/// The names of variables that classes use have `captured` in them.
pub(super) fn take_out(stmts: &mut Vec<ast::Stmt>, captured: &str) {
    let mut at = 0;
    while at < stmts.len() {
        if let Some(new) = take(stmts, at, captured) {
            *stmts = new;
        }
        at += 1;
    }
}
