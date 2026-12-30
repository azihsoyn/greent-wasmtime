//! `new String(x)`, `new Number(x)` and `new Boolean(x)` in JavaScript:
//! objects of `__Wrapped` in `library.ts`, and `x instanceof String`, which
//! asks for one. The library has the class only if the program makes some.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::text, strip, this};

fn class<'e>(e: &'e ast::Expr, own: &HashSet<String>) -> Option<&'e str> {
    let ast::Expr::Ident(i) = strip(e) else { return None };
    (matches!(&*i.sym, "String" | "Number" | "Boolean") && !own.contains(&*i.sym)).then_some(&*i.sym)
}

struct Made(HashSet<String>);

impl VisitMut for Made {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let new = match &*e {
            ast::Expr::New(n) => class(&n.callee, &self.0).map(|c| {
                let given = n.args.iter().flatten().next();
                if given.is_some_and(|a| a.spread.is_some()) {
                    return None;
                }
                let value = match (given, c) {
                    (Some(a), _) => this::call(c, vec![(*a.expr).clone()], n.span),
                    (None, "String") => text("", n.span),
                    (None, "Number") => ast::Expr::Lit(ast::Lit::Num(ast::Number { span: n.span, value: 0.0, raw: None })),
                    (None, _) => super::known::boolean(false, n.span),
                };
                Some(this::call("__wrapped", vec![value], n.span))
            }).flatten(),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf => class(&b.right, &self.0).map(|c| this::call("__isWrapped", vec![(*b.left).clone(), text(&c.to_lowercase(), b.span)], b.span)),
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let own = super::undeclared::declared_in(m);
    m.visit_mut_with(&mut Made(own));
}

fn calls<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::CallExpr> {
    let ast::Expr::Call(c) = e else { return None };
    matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to(name)).then_some(c)
}

#[derive(Default)]
struct Any(bool);

impl Visit for Any {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.0 |= calls(e, "__wrapped").is_some();
        e.visit_children_with(self);
    }
}

struct Never;

impl VisitMut for Never {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let Some(c) = calls(e, "__isWrapped") else { return };
        let no = Box::new(super::known::boolean(false, c.span));
        let both = ast::Expr::Seq(ast::SeqExpr { span: c.span, exprs: vec![c.args[0].expr.clone(), no] });
        *e = ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(both) });
    }
}

/// Whether the program makes such objects. If not, nothing is one.
pub(super) fn any(files: &mut [Vec<ast::Stmt>]) -> bool {
    let mut any = Any::default();
    files.iter().for_each(|f| f.visit_with(&mut any));
    if !any.0 {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Never));
    }
    any.0
}
