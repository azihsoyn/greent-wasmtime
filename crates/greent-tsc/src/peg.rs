//! What Peggy writes in the parsers that it generates: an error class made of
//! a function that returns another error, and a function that makes one class
//! extend another. This writes them as `prototypes.rs` understands them.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::strip;

fn member<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e str> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if *p.sym == *name => named(obj),
        _ => None,
    }
}

fn named(e: &ast::Expr) -> Option<&str> {
    if let ast::Expr::Ident(i) = strip(e) { Some(&i.sym) } else { None }
}

/// `a.name = value`, as `a` and the value.
fn stored<'s>(s: &'s ast::Stmt, name: &str) -> Option<(&'s str, &'s ast::Expr)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &*e.expr else { return None };
    match &m.prop {
        ast::MemberProp::Ident(p) if *p.sym == *name => Some((named(&m.obj)?, right)),
        _ => None,
    }
}

/// `function sub(child, parent) { function C() { this.constructor = child; }
/// C.prototype = parent.prototype; child.prototype = new C(); }`
fn extends(f: &ast::Function) -> bool {
    let [child, parent] = &f.params[..] else { return false };
    let (Some(child), Some(parent)) = (child.pat.as_ident(), parent.pat.as_ident()) else { return false };
    let Some(b) = &f.body else { return false };
    let [ast::Stmt::Decl(ast::Decl::Fn(c)), above, own] = &b.stmts[..] else { return false };
    let c = &*c.ident.sym;
    stored(above, "prototype").is_some_and(|(of, v)| of == c && member(v, "prototype") == Some(&*parent.id.sym))
        && stored(own, "prototype").is_some_and(|(of, v)| of == &*child.id.sym && matches!(strip(v), ast::Expr::New(n) if named(&n.callee) == Some(c)))
}

#[derive(Default)]
struct Found(HashSet<String>);

impl Visit for Found {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if extends(&f.function) {
            self.0.insert(f.ident.sym.to_string());
        }
        f.visit_children_with(self);
    }
}

/// `var self = Error.call(this, message);`, as `self` and the message.
fn other_error(s: &ast::Stmt) -> Option<(ast::Ident, ast::Expr)> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(e), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Call(c) = strip(e) else { return None };
    match &c.args[..] {
        [this, m] if super::is_member(&c.callee, "Error", "call") && this.expr.is_this() && m.expr.is_ident() => Some((i.id.clone(), (*m.expr).clone())),
        _ => None,
    }
}

/// Whether `s` is `Object.setPrototypeOf(self, P.prototype)`, perhaps only if
/// there is such a function.
fn sets_prototype(s: &ast::Stmt, own: &str, class: &str) -> bool {
    match s {
        ast::Stmt::If(i) if i.alt.is_none() && member(&i.test, "setPrototypeOf") == Some("Object") => sets_prototype(&i.cons, own, class),
        ast::Stmt::Block(b) => matches!(&b.stmts[..], [s] if sets_prototype(s, own, class)),
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "setPrototypeOf")
            && matches!(&c.args[..], [a, b] if named(&a.expr) == Some(own) && member(&b.expr, "prototype") == Some(class))),
        _ => false,
    }
}

fn store(of: ast::Expr, name: &str, value: ast::Expr, span: Span) -> ast::Stmt {
    let left = ast::MemberExpr { span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
    let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) }));
    ast::Stmt::Expr(ast::ExprStmt { span, expr })
}

/// Whether a function inside uses the variable.
struct Inside<'n>(&'n str, bool, usize);

impl Visit for Inside<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 |= self.2 > 0 && *i.sym == *self.0;
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.2 += 1;
        f.visit_children_with(self);
        self.2 -= 1;
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.2 += 1;
        c.visit_children_with(self);
        self.2 -= 1;
    }
}

/// `this` in the place of the variable.
struct This<'n>(&'n str);

impl VisitMut for This<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) if *i.sym == *self.0 => *e = ast::Expr::This(ast::ThisExpr { span: i.span }),
            e => e.visit_mut_children_with(self),
        }
    }
}

struct Classes(HashSet<String>);

impl VisitMut for Classes {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.visit_mut_children_with(self);
        let Some(b) = &mut f.function.body else { return };
        if self.0.contains(&*f.ident.sym) {
            // Nothing calls it any more.
            b.stmts.clear();
            return;
        }
        let Some((own, message)) = b.stmts.first().and_then(other_error) else { return };
        let gives = matches!(b.stmts.last(), Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })) if named(e) == Some(&*own.sym));
        if !gives || !b.stmts.get(1).is_some_and(|s| sets_prototype(s, &own.sym, &f.ident.sym)) {
            return;
        }
        let mut inside = Inside(&own.sym, false, 0);
        b.stmts.visit_with(&mut inside);
        if inside.1 {
            return;
        }
        let span = own.span;
        b.stmts.pop();
        b.stmts.remove(0);
        b.stmts.visit_mut_with(&mut This(&own.sym));
        b.stmts[0] = store(ast::Expr::This(ast::ThisExpr { span }), "message", message, span);
    }

    // `sub(A, B)` as `A.prototype = Object.create(B.prototype)`.
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        let ast::Stmt::Expr(e) = s else { return };
        let ast::Expr::Call(c) = &*e.expr else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ([a, b], true) = (&c.args[..], named(f).is_some_and(|f| self.0.contains(f))) else { return };
        let (Some(a), Some(b)) = (named(&a.expr), named(&b.expr)) else { return };
        let span = c.span;
        let of = |obj: ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
        let create = ast::Callee::Expr(Box::new(of(ident("Object", span), "create")));
        let made = ast::Expr::Call(ast::CallExpr { span, callee: create, args: vec![arg(of(ident(b, span), "prototype"))], ..Default::default() });
        *s = store(ident(a, span), "prototype", made, span);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut found = Found::default();
    m.visit_with(&mut found);
    if !found.0.is_empty() {
        m.visit_mut_with(&mut Classes(found.0));
    }
}
