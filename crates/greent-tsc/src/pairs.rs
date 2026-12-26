//! `new Map(xs.map((x) => [x.name, x]))` and `Object.fromEntries` of such a
//! list, in TypeScript: `[a, b]` is a pair there, which TypeScript sees from
//! what takes it. It becomes `__pair(a, b)` (`library.ts`).

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::ident;

/// `[a, b]`, also with `as const`, as a pair.
fn pair(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => return pair(&mut p.expr),
        ast::Expr::TsConstAssertion(a) => {
            pair(&mut a.expr);
            if a.expr.is_call() {
                *e = (*a.expr).clone();
            }
            return;
        }
        ast::Expr::Array(_) => {}
        _ => return,
    }
    let ast::Expr::Array(a) = e else { return };
    if a.elems.len() == 2 && a.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) {
        let args = a.elems.drain(..).flatten().collect();
        let callee = ast::Callee::Expr(Box::new(ident("__pair", a.span)));
        *e = ast::Expr::Call(ast::CallExpr { span: a.span, callee, args, ..Default::default() });
    }
}

/// What a function itself returns.
struct Returns;

impl VisitMut for Returns {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        if let Some(e) = &mut r.arg {
            pair(e);
        }
    }
    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `xs.map((x) => [a, b])`
fn mapped(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => mapped(&mut p.expr),
        ast::Expr::Call(c) if c.type_args.is_none() => {
            let map = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "map")));
            let Some(ast::ExprOrSpread { spread: None, expr }) = c.args.first_mut().filter(|_| map) else { return };
            let ast::Expr::Arrow(f) = &mut **expr else { return };
            if f.return_type.is_some() {
                return;
            }
            match &mut *f.body {
                ast::ArrowFunctionBody::Expr(e) => pair(e),
                ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut Returns),
            }
        }
        _ => {}
    }
}

pub(super) struct Pairs;

impl VisitMut for Pairs {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let first = match e {
            ast::Expr::New(n) if n.type_args.is_none() && matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "WeakMap")) => n.args.as_mut().and_then(|a| a.first_mut()),
            ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "fromEntries") => c.args.first_mut(),
            _ => None,
        };
        if let Some(ast::ExprOrSpread { spread: None, expr }) = first {
            mapped(expr);
        }
    }
}
