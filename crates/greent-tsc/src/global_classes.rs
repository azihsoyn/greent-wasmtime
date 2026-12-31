//! `var Event = globalThis.Event ? globalThis.Event : require("./Event")` at
//! the top level of a file of JavaScript, where there is such a class.
//!
//! The variable is that class: it is not declared, and its uses name the class
//! itself. So another class can extend it.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMutWith, VisitWith};

use super::class_values::KNOWN;
use super::strip;

/// `X` in `globalThis.X`.
fn on_global(e: &ast::Expr) -> Option<&str> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(e) else { return None };
    (matches!(&**obj, ast::Expr::Ident(g) if &*g.sym == "globalThis") && KNOWN.contains(&&*p.sym)).then_some(&*p.sym)
}

/// The class that `e` asks for, which is there.
fn there(e: &ast::Expr) -> Option<&str> {
    match strip(e) {
        // `typeof globalThis !== "undefined" && globalThis.X`
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd && asks(&b.left) => there(&b.right),
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => there(&b.left),
        ast::Expr::Cond(c) => there(&c.test).filter(|x| on_global(&c.cons) == Some(x)),
        e => on_global(e),
    }
}

/// `typeof globalThis !== "undefined"`
fn asks(e: &ast::Expr) -> bool {
    let of_global = |e: &ast::Expr| matches!(strip(e), ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && matches!(strip(&u.arg), ast::Expr::Ident(g) if &*g.sym == "globalThis"));
    let text = |e: &ast::Expr, is: &str| matches!(strip(e), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str() == Some(is));
    match strip(e) {
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq) => of_global(&b.left) && text(&b.right, "undefined"),
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq) => of_global(&b.left) && text(&b.right, "object"),
        _ => false,
    }
}

/// How often each name is declared, and the properties of `globalThis` that
/// the file stores.
#[derive(Default)]
struct Names {
    declared: HashMap<String, usize>,
    stored: Vec<String>,
}

impl Names {
    fn add(&mut self, name: &str) {
        *self.declared.entry(name.to_string()).or_default() += 1;
    }
}

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.add(&i.id.sym);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.add(&p.key.id.sym);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.add(&f.ident.sym);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(&c.ident.sym);
        c.visit_children_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            self.stored.extend(on_global(&ast::Expr::Member(m.clone())).map(str::to_string));
        }
        t.visit_children_with(self);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut found: Vec<(String, String)> = Vec::new();
    for i in &m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in &v.decls {
            if let (ast::Pat::Ident(x), Some(of)) = (&d.name, d.init.as_deref().and_then(there)) {
                found.push((x.id.sym.to_string(), of.to_string()));
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let mut names = Names::default();
    m.visit_with(&mut names);
    let assigned = super::captures::assigned(m);
    let count = |n: &str| names.declared.get(n).copied().unwrap_or(0);
    found.retain(|(x, of)| count(x) == 1 && !assigned.contains(x) && !names.stored.contains(of) && count("globalThis") == 0 && (x == of || count(of) == 0));
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        v.decls.retain(|d| !matches!((&d.name, d.init.as_deref().and_then(there)), (ast::Pat::Ident(x), Some(_)) if found.iter().any(|f| *f.0 == *x.id.sym)));
    }
    m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.is_empty()));
    for (x, of) in found.iter().filter(|(x, of)| x != of) {
        m.visit_mut_with(&mut super::nested::Rename(x, of));
    }
}
