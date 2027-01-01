//! `const { return: old } = g; g.return = function (v) { ...; return
//! old.call(g, v); }` for an async generator `g`, in JavaScript: its methods
//! then ask first whether the program gave `g` one of its own. The lines of
//! `library.ts` for this start with `//%H `.
//!
//! This is done in files that have an async generator and store such a method
//! in something other than `this`. There, reading one gives a function that is
//! still the one of the language after the store.

use std::collections::HashSet;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::text;
use super::this::call;

const NAMES: [&str; 3] = ["next", "return", "throw"];

/// `x` and the name in `x.next`.
fn method(m: &ast::MemberExpr) -> Option<(&ast::Expr, &str)> {
    let ast::MemberProp::Ident(p) = &m.prop else { return None };
    let obj = super::strip(&m.obj);
    NAMES.iter().find(|n| ***n == *p.sym).filter(|_| !matches!(obj, ast::Expr::This(_) | ast::Expr::Member(_))).map(|n| (obj, *n))
}

#[derive(Default)]
struct Found {
    makes: bool,
    stored: HashSet<&'static str>,
}

impl Visit for Found {
    fn visit_function(&mut self, f: &ast::Function) {
        self.makes |= f.is_async && f.is_generator;
        f.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), true) = (&a.left, matches!(super::strip(&a.right), ast::Expr::Fn(_) | ast::Expr::Arrow(_))) {
            let name = method(m).and_then(|(_, name)| NAMES.into_iter().find(|n| *n == name));
            self.stored.extend(name);
        }
        a.visit_children_with(self);
    }
}

struct Methods(HashSet<&'static str>);

impl Methods {
    fn of<'m>(&self, m: &'m ast::MemberExpr) -> Option<(&'m ast::Expr, &'m str)> {
        method(m).filter(|m| self.0.contains(m.1))
    }
}

impl VisitMut for Methods {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        if let ast::Callee::Expr(e) = c {
            if let ast::Expr::Member(m) = &mut **e {
                m.obj.visit_mut_with(self);
                m.prop.visit_mut_with(self);
                return;
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let new = match &*e {
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.of(m).map(|(x, name)| call("__genSet", vec![x.clone(), text(name, span), (*a.right).clone()], span)),
                _ => None,
            },
            ast::Expr::Member(m) => self.of(m).map(|(x, name)| call("__genGet", vec![x.clone(), text(name, span)], span)),
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
    /// `const { return: r } = g` as `const r = g.return`
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        let mut out = Vec::with_capacity(v.decls.len());
        for mut d in std::mem::take(&mut v.decls) {
            let mut taken = Vec::new();
            if let (ast::Pat::Object(o), Some(ast::Expr::Ident(from))) = (&mut d.name, d.init.as_deref()) {
                let rest = o.props.iter().any(|p| matches!(p, ast::ObjectPatProp::Rest(_)));
                o.props.retain(|p| {
                    let ast::ObjectPatProp::KeyValue(kv) = p else { return true };
                    let name = super::objects::prop_name(&kv.key).filter(|n| !rest && self.0.contains(n.as_str()) && kv.value.is_ident());
                    let Some(name) = name else { return true };
                    let read = ast::MemberExpr { span: d.span, obj: Box::new(ast::Expr::Ident(from.clone())), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), d.span)) };
                    taken.push(ast::VarDeclarator { span: d.span, name: (*kv.value).clone(), init: Some(Box::new(ast::Expr::Member(read))), definite: false });
                    false
                });
            }
            let empty = !taken.is_empty() && matches!(&d.name, ast::Pat::Object(o) if o.props.is_empty());
            if !empty {
                out.push(d);
            }
            out.extend(taken);
        }
        v.decls = out;
        v.visit_mut_children_with(self);
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    for f in files {
        let mut found = Found::default();
        f.visit_with(&mut found);
        if found.makes && !found.stored.is_empty() {
            f.visit_mut_with(&mut Methods(found.stored));
        }
    }
}
