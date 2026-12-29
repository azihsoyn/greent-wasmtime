//! `Object.freeze(C);` and `Object.freeze(C.prototype);` of a class of the
//! file. Nothing in TypeScript can give a class other members, so there is
//! nothing to do, and the class need not be a value for that.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::nested::{direct, heads};

/// For each scope around, its names, and whether each is such a class.
struct Frozen(Vec<HashMap<String, bool>>);

/// Whether freezing it changes nothing: a static field could be stored.
fn fixed(c: &ast::Class) -> bool {
    c.body.iter().all(|m| !matches!(m, ast::ClassMember::ClassProp(p) if p.is_static && !p.readonly) && !matches!(m, ast::ClassMember::StaticBlock(_)))
}

impl Frozen {
    fn is(&self, s: &ast::Stmt) -> bool {
        let ast::Stmt::Expr(e) = s else { return false };
        let ast::Expr::Call(c) = &*e.expr else { return false };
        let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return false };
        let of = match &**expr {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj,
            _ => expr,
        };
        let ast::Expr::Ident(i) = &**of else { return false };
        super::is_member(&c.callee, "Object", "freeze") && self.0.iter().rev().find_map(|s| s.get(&*i.sym)) == Some(&true)
    }

    /// The names that these statements declare.
    fn scope<'s>(stmts: impl Iterator<Item = &'s ast::Stmt> + Clone) -> HashMap<String, bool> {
        let mut all: HashMap<String, bool> = direct(stmts.clone()).into_iter().map(|n| (n, false)).collect();
        for s in stmts {
            if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
                all.insert(c.ident.sym.to_string(), fixed(&c.class));
            }
        }
        all
    }

    fn within(&mut self, names: HashMap<String, bool>, n: &mut impl VisitMutWith<Self>) {
        self.0.push(names);
        n.visit_mut_children_with(self);
        self.0.pop();
    }
}

impl VisitMut for Frozen {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if self.is(s) {
            *s = ast::Stmt::Empty(ast::EmptyStmt { span: swc_common::Spanned::span(s) });
        }
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let names = Self::scope(stmts.iter());
        self.within(names, stmts);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(heads(&f.params).into_iter().map(|n| (n, false)).collect(), f);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        self.within(heads(&f.params).into_iter().map(|n| (n, false)).collect(), f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.within(heads(&c.params).into_iter().map(|n| (n, false)).collect(), c);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut top = HashMap::new();
    for i in &m.body {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            _ => continue,
        };
        let s = ast::Stmt::Decl(d.clone());
        top.extend(Frozen::scope([&s].into_iter()));
    }
    m.visit_mut_with(&mut Frozen(vec![top]));
}
