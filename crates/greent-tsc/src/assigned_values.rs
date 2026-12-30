//! `while (!({ value } = next()).done)` and `() => ([a, b] = [b, a])`: an
//! assignment to a pattern whose value is used. It becomes a call of an arrow
//! function that assigns and gives the right side. One that is a statement
//! stays, as `desugar.rs` has less to do for it.

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_type, Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

pub(super) struct Values;

/// Whether there is a `yield` or an `await`, which cannot go in a function.
#[derive(Default)]
struct Waits(bool);

impl Visit for Waits {
    noop_visit_type!();
    fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
        self.0 = true;
    }
    fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
}

fn to_pattern(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Pat(p), .. }) if !matches!(p, ast::AssignTargetPat::Invalid(_)))
}

impl Values {
    /// An expression whose value nothing uses.
    fn unused(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Paren(p) => self.unused(&mut p.expr),
            ast::Expr::Seq(s) => s.exprs.iter_mut().for_each(|e| self.unused(e)),
            ast::Expr::Assign(a) if matches!(a.left, ast::AssignTarget::Pat(_)) => a.visit_mut_children_with(self),
            e => e.visit_mut_with(self),
        }
    }
}

fn called(e: &ast::Expr, span: Span) -> Option<ast::Expr> {
    let ast::Expr::Assign(a) = strip(e) else { return None };
    let mut waits = Waits::default();
    a.left.visit_with(&mut waits);
    if waits.0 {
        return None;
    }
    let given = ast::Ident::new_no_ctxt("$$given".into(), span);
    let value = || Box::new(ast::Expr::Ident(given.clone()));
    let store = ast::Expr::Assign(ast::AssignExpr { right: value(), ..a.clone() });
    let store = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(store) });
    let stmts = vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(store) }), ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(value()) })];
    let body = Box::new(ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() }));
    let arrow = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(given.clone().into())], body, ..Default::default() });
    let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(arrow) })));
    Some(ast::Expr::Call(ast::CallExpr { span, callee, args: vec![super::records::arg((*a.right).clone())], ..Default::default() }))
}

impl VisitMut for Values {
    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        self.unused(&mut s.expr);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if to_pattern(e) {
            let span = swc_common::Spanned::span(e);
            if let Some(new) = called(e, span) {
                *e = new;
            }
        }
    }
}
