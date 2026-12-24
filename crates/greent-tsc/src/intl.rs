//! `Intl`, and the methods that take a locale and options. The classes are in
//! `intl.ts`: `Intl.X` is `__Intl_X`, and `x.toLocaleString(locale, options)`
//! is a call of `__toLocale`.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

/// Methods that a file has itself, and whether it has its own `Intl`.
#[derive(Default)]
struct Own(HashSet<String>);

impl Visit for Own {
    fn visit_prop_name(&mut self, p: &ast::PropName) {
        if let ast::PropName::Ident(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
        i.visit_children_with(self);
    }
}

struct Rewrite(HashSet<String>);

impl Rewrite {
    fn named(&self, of: &ast::Ident, name: &ast::IdentName) -> Option<ast::Ident> {
        (&*of.sym == "Intl" && !self.0.contains("Intl")).then(|| ast::Ident::new_no_ctxt(format!("__Intl_{}", name.sym).into(), name.span))
    }
}

fn number(n: f64, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: n, raw: None }))
}

impl VisitMut for Rewrite {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::Member(m) => {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    if let Some(i) = self.named(o, p) {
                        *e = ast::Expr::Ident(i);
                    }
                }
            }
            ast::Expr::Call(c) => {
                let ast::Callee::Expr(f) = &c.callee else { return };
                // The formats can be made without `new`.
                if matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, "__Intl_NumberFormat" | "__Intl_DateTimeFormat" | "__Intl_Collator")) {
                    *e = ast::Expr::New(ast::NewExpr { span: c.span, callee: f.clone(), args: Some(std::mem::take(&mut c.args)), ..Default::default() });
                    return;
                }
                let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
                if self.0.contains(&*p.sym) || c.args.iter().any(|a| a.spread.is_some()) || matches!(&**obj, ast::Expr::SuperProp(_)) {
                    return;
                }
                let needs = match (&*p.sym, c.args.len()) {
                    ("toLocaleString", 1 | 2) => 3.0,
                    ("toLocaleDateString", 1 | 2) => 5.0,
                    ("toLocaleTimeString", 1 | 2) => 6.0,
                    ("localeCompare", 2 | 3) => 0.0,
                    _ => return,
                };
                let mut args = vec![arg((**obj).clone())];
                if needs > 0.0 {
                    args.push(arg(number(needs, c.span)));
                }
                args.append(&mut c.args);
                let name = if needs > 0.0 { "__toLocale" } else { "__localeCompare" };
                *e = ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(ident(name, p.span))), args, ..Default::default() });
            }
            _ => {}
        }
    }

    fn visit_mut_ts_entity_name(&mut self, t: &mut ast::TsEntityName) {
        if let ast::TsEntityName::TsQualifiedName(q) = t {
            if let ast::TsEntityName::Ident(o) = &q.left {
                if let Some(i) = self.named(o, &q.right) {
                    *t = ast::TsEntityName::Ident(i);
                    return;
                }
            }
        }
        t.visit_mut_children_with(self);
    }
}

/// Whether a name of `intl.ts` is one of `names`.
pub(super) fn wanted(names: &HashSet<String>) -> bool {
    names.iter().any(|n| n.starts_with("__Intl_") || n == "__toLocale" || n == "__localeCompare")
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut own = Own::default();
    m.visit_with(&mut own);
    m.visit_mut_with(&mut Rewrite(own.0));
}
