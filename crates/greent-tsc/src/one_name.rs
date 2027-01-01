//! `let a = 1, f = (x) => f(x - 1);` in JavaScript as a statement for each
//! name, if a value is a function, a class or an object with methods: what looks at functions in
//! variables then has only one form to know.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

struct Split;

fn split(s: ast::Stmt) -> Vec<ast::Stmt> {
    let function = |d: &ast::VarDeclarator| matches!(d.init.as_deref().map(super::strip), Some(ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Class(_)))
        || matches!(d.init.as_deref().map(super::strip), Some(ast::Expr::Object(o)) if o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if match &**p {
            ast::Prop::KeyValue(kv) => matches!(super::strip(&kv.value), ast::Expr::Arrow(_) | ast::Expr::Fn(_)),
            p => !p.is_shorthand(),
        })));
    match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.len() > 1 && v.decls.iter().any(function) => {
            let (span, kind, ctxt, declare) = (v.span, v.kind, v.ctxt, v.declare);
            v.decls.into_iter().map(|d| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, ctxt, kind, declare, decls: vec![d] })))).collect()
        }
        s => vec![s],
    }
}

impl VisitMut for Split {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        *stmts = std::mem::take(stmts).into_iter().flat_map(split).collect();
    }
}

/// In functions and blocks. Those at the top level are taken apart elsewhere.
pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Split);
}
