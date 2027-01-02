//! `arguments` outside all functions of a CommonJS file, which Node runs as a
//! function with five parameters. Only where a function is asked what it is:
//! `isKind(arguments, "Arguments")`, `typeof arguments` and
//! `arguments.length`.

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_mut_type, VisitMut, VisitMutWith};

const NAME: &str = "arguments$file";

struct Uses(bool);

fn is(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Ident(i) if &*i.sym == "arguments")
}

impl VisitMut for Uses {
    noop_visit_mut_type!();
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_getter_prop(&mut self, _: &mut ast::GetterProp) {}
    fn visit_mut_setter_prop(&mut self, _: &mut ast::SetterProp) {}
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let found = match e {
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) => c.args.iter_mut().filter(|a| a.spread.is_none()).map(|a| &mut a.expr).find(|a| is(a)),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf => Some(&mut u.arg).filter(|a| is(a)),
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length") => Some(&mut m.obj).filter(|a| is(a)),
            _ => None,
        };
        if let Some(x) = found {
            let span = swc_common::Spanned::span(&**x);
            **x = super::records::ident(NAME, span);
            self.0 = true;
        }
    }
}

/// `const arguments$file = (function () { return arguments; })("", "", "", "", "");`
fn made(span: Span) -> ast::Stmt {
    let back = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(super::records::ident("arguments", span))) });
    let function = Box::new(ast::Function { span, body: Some(ast::FunctionBody { span, stmts: vec![back], ..Default::default() }), ..Default::default() });
    let f = ast::Expr::Fn(ast::FnExpr { ident: None, function });
    let args = (0..5).map(|_| super::records::arg(super::records::text("", span))).collect();
    let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
    let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(NAME.into(), span).into());
    let d = ast::VarDeclarator { span, name, init: Some(Box::new(call)), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })))
}

pub(super) fn rewrite(m: &mut ast::Module) {
    if m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) {
        return;
    }
    let mut uses = Uses(false);
    m.visit_mut_with(&mut uses);
    if uses.0 {
        m.body.insert(0, ast::ModuleItem::Stmt(made(Span::new(m.span.lo, m.span.lo))));
    }
}
