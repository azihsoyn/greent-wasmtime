//! `Intl`, and the methods that take a locale and options. The classes are in
//! `intl.ts`: `Intl.X` is `__Intl_X`, and `x.toLocaleString(locale, options)`
//! is a call of `__toLocale`.

use std::collections::HashSet;

use swc_common::{Span, Spanned};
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

/// The classes of `intl.ts`, with what their prototypes have.
const CLASSES: [(&str, &[&str]); 8] = [
    ("Collator", &["compare", "resolvedOptions"]),
    ("DateTimeFormat", &["format", "formatToParts", "resolvedOptions"]),
    ("ListFormat", &["format", "formatToParts", "resolvedOptions"]),
    ("Locale", &["baseName", "getWeekInfo", "language", "region", "toString"]),
    ("NumberFormat", &["format", "formatToParts", "resolvedOptions"]),
    ("PluralRules", &["resolvedOptions", "select"]),
    ("RelativeTimeFormat", &["format", "formatToParts", "resolvedOptions"]),
    ("Segmenter", &["resolvedOptions", "segment"]),
];

/// `globalThis.Intl` and `Intl?.x` as `Intl` and `Intl.x`: it is always there.
fn plain(e: &mut ast::Expr) {
    let global = |e: &ast::Expr| matches!(e, ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(g), ast::MemberProp::Ident(p)) if matches!(&*g.sym, "globalThis" | "global") && &*p.sym == "Intl"));
    if global(e) {
        *e = ident("Intl", e.span());
    }
    if let ast::Expr::OptChain(o) = e {
        if let ast::OptChainBase::Member(m) = &mut *o.base {
            if global(&m.obj) || matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "Intl") {
                m.obj = Box::new(ident("Intl", m.obj.span()));
                *e = ast::Expr::Member(m.clone());
            }
        }
    }
}

impl Rewrite {
    /// `x` of `Intl.x`.
    fn member<'a>(&self, e: &'a ast::Expr) -> Option<&'a str> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(e) else { return None };
        (matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Intl") && !self.0.contains("Intl")).then_some(&*p.sym)
    }

    fn plain(&self, e: &mut ast::Expr) {
        if !self.0.contains("Intl") && !self.0.contains("globalThis") {
            plain(e);
        }
    }

    /// Answers `Intl.x` where a program only asks whether it is there.
    fn asked(&self, e: &mut ast::Expr) {
        self.plain(e);
        if matches!(e, ast::Expr::Ident(i) if &*i.sym == "Intl" && !self.0.contains("Intl")) {
            *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: e.span(), value: true }));
        }
        let Some(name) = self.member(e) else { return };
        let there = CLASSES.iter().any(|c| c.0 == name);
        *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: e.span(), value: there }));
    }

    /// `typeof Intl.x` and `"m" in Intl.x.prototype`.
    fn answer(&self, e: &ast::Expr) -> Option<ast::Lit> {
        let span = e.span();
        match e {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf => {
                let name = self.member(&u.arg)?;
                let text = if CLASSES.iter().any(|c| c.0 == name) { "function" } else { "undefined" };
                Some(ast::Lit::Str(ast::Str { span, value: text.into(), raw: None }))
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::In => {
                let (ast::Expr::Lit(ast::Lit::Str(key)), ast::Expr::Member(m)) = (super::strip(&b.left), super::strip(&b.right)) else { return None };
                if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                    return None;
                }
                let name = self.member(&m.obj)?;
                let has = CLASSES.iter().find(|c| c.0 == name)?.1.iter().any(|k| key.value == *k);
                Some(ast::Lit::Bool(ast::Bool { span, value: has }))
            }
            _ => None,
        }
    }

    fn named(&self, of: &ast::Ident, name: &ast::IdentName) -> Option<ast::Ident> {
        (&*of.sym == "Intl" && !self.0.contains("Intl")).then(|| ast::Ident::new_no_ctxt(format!("__Intl_{}", name.sym).into(), name.span))
    }
}

fn number(n: f64, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: n, raw: None }))
}

impl VisitMut for Rewrite {
    fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
        self.asked(&mut i.test);
        i.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        self.plain(e);
        if let ast::Expr::Unary(u) = e {
            self.plain(&mut u.arg);
        }
        if let Some(l) = self.answer(e) {
            *e = ast::Expr::Lit(l);
            return;
        }
        match e {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.asked(&mut u.arg),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => self.asked(&mut b.left),
            ast::Expr::Cond(c) => self.asked(&mut c.test),
            _ => {}
        }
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

/// Whether `name` is what `Intl.x` became, where `x` is a class that is here.
pub(super) fn is_class(name: &str) -> bool {
    name.strip_prefix("__Intl_").is_some_and(|n| CLASSES.iter().any(|c| c.0 == n))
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
