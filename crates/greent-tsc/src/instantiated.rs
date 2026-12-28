//! `id<number>` as a value: `(x: number) => id<number>(x)` for a function of
//! the file. A class is passed on as it is, as its `new` says what it holds.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::type_maps::Put;

/// The type parameters and parameters of a function.
type Head = (ast::TsTypeParamDecl, Vec<ast::Pat>);

/// The generic functions of a file by name; `None` for a name that two have.
#[derive(Default)]
struct Heads(HashMap<String, Option<Head>>);

impl Heads {
    fn add(&mut self, name: &ast::Ident, params: Option<&ast::TsTypeParamDecl>, pats: Vec<ast::Pat>) {
        let head = params.map(|p| (p.clone(), pats));
        self.0.entry(name.sym.to_string()).and_modify(|h| *h = None).or_insert(head);
    }
}

impl Visit for Heads {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        // Not the signatures of an overloaded one.
        self.add(&f.ident, f.function.type_params.as_deref(), f.function.params.iter().map(|p| p.pat.clone()).collect());
        f.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Arrow(a))) = (&d.name, d.init.as_deref()) {
            self.add(&i.id, a.type_params.as_deref(), a.params.clone());
        }
        d.visit_children_with(self);
    }
}

struct Instantiated(HashMap<String, Option<Head>>);

impl Instantiated {
    fn arrow(&self, t: &ast::TsInstantiation) -> Option<ast::Expr> {
        let ast::Expr::Ident(name) = super::strip(&t.expr) else { return None };
        let (tps, pats) = self.0.get(&*name.sym)?.as_ref()?;
        if tps.params.len() != t.type_args.params.len() {
            return None;
        }
        let types = tps.params.iter().zip(&t.type_args.params).map(|(p, t)| (p.name.sym.to_string(), &**t)).collect();
        let mut put = Put(types);
        let mut params = Vec::new();
        let mut args = Vec::new();
        for (at, p) in pats.iter().enumerate() {
            let (of, spread) = match p {
                ast::Pat::Rest(r) => (&*r.arg, true),
                p => (p, false),
            };
            let (ann, optional) = match of {
                ast::Pat::Ident(i) => (i.type_ann.clone(), i.id.optional),
                ast::Pat::Object(o) => (o.type_ann.clone(), o.optional),
                ast::Pat::Array(a) => (a.type_ann.clone(), a.optional),
                _ => return None,
            };
            // The type of `...xs: T[]` can stand at the `...` itself.
            let ann = match p {
                ast::Pat::Rest(r) => r.type_ann.clone().or(ann),
                _ => ann,
            };
            let mut ann = ann?;
            ann.visit_mut_with(&mut put);
            let mut id = ast::Ident::new_no_ctxt(format!("x{at}").into(), t.span);
            args.push(ast::ExprOrSpread { spread: spread.then_some(t.span), expr: Box::new(ast::Expr::Ident(id.clone())) });
            id.optional = optional;
            params.push(if spread {
                let arg = Box::new(ast::Pat::Ident(ast::BindingIdent { id, type_ann: None }));
                ast::Pat::Rest(ast::RestPat { span: t.span, dot3_token: t.span, arg, type_ann: Some(ann) })
            } else {
                ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(ann) })
            });
        }
        let call = ast::CallExpr { span: t.span, callee: ast::Callee::Expr(t.expr.clone()), args, type_args: Some(t.type_args.clone()), ..Default::default() };
        let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(call))));
        Some(ast::Expr::Arrow(ast::ArrowExpr { span: t.span(), params, body, ..Default::default() }))
    }
}

impl VisitMut for Instantiated {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::TsInstantiation(t) = e {
            *e = self.arrow(t).unwrap_or_else(|| (*t.expr).clone());
        }
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    let mut heads = Heads::default();
    module.visit_with(&mut heads);
    module.visit_mut_with(&mut Instantiated(heads.0));
}
