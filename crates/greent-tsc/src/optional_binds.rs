//! `f?.bind(x)` of JavaScript as `f == null ? undefined : f.bind(x)`: `bind` is
//! no method of a value of any type, and only the call itself is looked for.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::strip;

pub(super) struct Binds;

impl VisitMut for Binds {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::OptChain(ast::OptChainExpr { optional: false, base, .. }) = &*e else { return };
        let ast::OptChainBase::Call(c) = &**base else { return };
        let ast::Expr::OptChain(ast::OptChainExpr { optional: true, base, .. }) = strip(&c.callee) else { return };
        let ast::OptChainBase::Member(m) = &**base else { return };
        // The arguments go in a function of their own.
        let quiet = |a: &ast::ExprOrSpread| a.spread.is_none() && super::decided::quiet(&a.expr);
        if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "bind") || !c.args.iter().all(quiet) {
            return;
        }
        let span = m.span;
        let bound = |f: ast::Expr| {
            let none = ast::Expr::Lit(ast::Lit::Null(ast::Null { span }));
            let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEq, left: Box::new(f.clone()), right: Box::new(none) });
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(f), prop: m.prop.clone() })));
            let call = ast::Expr::Call(ast::CallExpr { span: c.span, callee, args: c.args.clone(), ..Default::default() });
            ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons: Box::new(super::records::ident("undefined", span)), alt: Box::new(call) })
        };
        *e = match strip(&m.obj) {
            f @ ast::Expr::Ident(_) => bound(f.clone()),
            f => {
                let name = "$$f";
                let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(bound(super::records::ident(name, span)))));
                let params = vec![ast::Pat::Ident(ast::Ident::new_no_ctxt(name.into(), span).into())];
                let arrow = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() })) });
                ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(arrow)), args: vec![super::records::arg(f.clone())], ..Default::default() })
            }
        };
    }
}
