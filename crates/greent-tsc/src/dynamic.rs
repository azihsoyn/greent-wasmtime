//! Operators on an `any`: what they do depends on the values, so functions
//! of the library do it.

use swc_common::Span;
use swc_ecma_ast as ast;

use super::{Compiler, Func, Ty, R};

impl<'a> Compiler<'a> {
    /// Calls the library's `name` with what is on the stack, of type `l`,
    /// with what the code in `right` gives, and with the number `op`.
    pub(super) fn dynamic_call(&mut self, func: &mut Func, span: Span, name: &str, l: Ty, right: (Ty, String), op: Option<f64>) -> R<Ty> {
        let unknown = self.unknown();
        let ident = |name: &str| ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span));
        let arg = |e: ast::Expr| ast::ExprOrSpread { spread: None, expr: Box::new(e) };
        func.scopes.push(Default::default());
        self.coerce(func, span, unknown, l)?;
        self.bind_local(func, "%l", unknown);
        func.code.push_str(&right.1);
        self.coerce(func, span, unknown, right.0)?;
        self.bind_local(func, "%r", unknown);
        let mut args = vec![arg(ident("%l")), arg(ident("%r"))];
        args.extend(op.map(|value| arg(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None })))));
        let r = self.call(func, &ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(name))), args, ..Default::default() });
        func.scopes.pop();
        r
    }
}
