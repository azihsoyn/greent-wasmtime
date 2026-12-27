//! `const r = p as Record<string, unknown>; r[k] = v`: the store changes `p`.
//!
//! An object with fields is no record here, so that cast makes a copy. Where
//! the program stores in `r`, the variable holds the object itself, and each
//! use of `r` is one of `(r as Record<string, unknown>)`, in which
//! `records.rs` stores in the object. Whether `p` is such an object is only
//! known later: the cast of the declaration becomes `p as %same<Record<...>,
//! "x">`, with the names that are stored.
//!
//! Also here: the names of the properties that a program assigns.

use std::collections::HashSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// The type that stands for the cast of such a declaration.
pub(super) const SAME: &str = "%same";

/// How the statements use a variable.
struct Uses<'n> {
    name: &'n str,
    /// The keys that are stored; of those that are computed, none.
    stores: usize,
    keys: Vec<String>,
    /// It is declared again, or used in a type.
    other: bool,
}

impl Uses<'_> {
    fn target(&mut self, e: &ast::Expr) {
        let ast::Expr::Member(m) = strip(e) else { return };
        if !matches!(strip(&m.obj), ast::Expr::Ident(i) if &*i.sym == self.name) {
            return;
        }
        self.stores += 1;
        self.keys.extend(super::objects::field_name(&m.prop));
    }
    fn named(&mut self, i: &ast::Ident) {
        self.other |= &*i.sym == self.name;
    }
}

impl Visit for Uses<'_> {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.target(&ast::Expr::Member(m.clone()));
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.target(&u.arg);
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        // Fields of objects cannot be deleted.
        if u.op == ast::UnaryOp::Delete && matches!(strip(&u.arg), ast::Expr::Member(m) if matches!(strip(&m.obj), ast::Expr::Ident(i) if &*i.sym == self.name)) {
            self.other = true;
        }
        u.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.named(&i.id);
        i.visit_children_with(self);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.named(&p.key.id);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.named(&f.ident);
        f.visit_children_with(self);
    }
    fn visit_ts_type_query(&mut self, q: &ast::TsTypeQuery) {
        if let ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) = &q.expr_name {
            self.named(i);
        }
    }
    fn visit_export_named_specifier(&mut self, s: &ast::ExportNamedSpecifier) {
        if let ast::ModuleExportName::Ident(i) = &s.orig {
            self.named(i);
        }
    }
}

struct Cast<'n>(&'n str, &'n ast::TsType);

impl VisitMut for Cast<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) if &*i.sym == self.0 => {
                let span = i.span;
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
                let of = ast::TsAsExpr { span, expr: Box::new(ast::Expr::Ident(i.clone())), type_ann: Box::new(any) };
                let cast = ast::TsAsExpr { span, expr: Box::new(ast::Expr::TsAs(of)), type_ann: Box::new(self.1.clone()) };
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::TsAs(cast)) });
            }
            _ => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if &*i.sym == self.0 {
                let key = ast::PropName::Ident(i.clone().into());
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(i.clone())) });
            }
        }
        p.visit_mut_children_with(self);
    }
}

/// `r` and the cast of `const r = p as Record<string, unknown>`.
fn declared(s: Option<&ast::Stmt>) -> Option<(String, ast::TsAsExpr)> {
    let Some(ast::Stmt::Decl(ast::Decl::Var(v))) = s else { return None };
    let ([d], ast::VarDeclKind::Const) = (v.decls.as_slice(), v.kind) else { return None };
    let (ast::Pat::Ident(b), Some(ast::Expr::TsAs(a))) = (&d.name, d.init.as_deref().map(strip)) else { return None };
    let record = matches!(super::strip_ts(&a.type_ann), ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if &*i.sym == "Record"))
        || matches!(super::strip_ts(&a.type_ann), ast::TsType::TsTypeLit(l) if matches!(l.members.as_slice(), [ast::TsTypeElement::TsIndexSignature(_)]));
    // Not one that nothing else has.
    let shared = matches!(super::desugar::uncast(&a.expr), ast::Expr::Ident(_) | ast::Expr::This(_) | ast::Expr::Member(_) | ast::Expr::Call(_));
    (b.type_ann.is_none() && record && shared).then(|| (b.id.sym.to_string(), a.clone()))
}

struct Aliases;

impl Aliases {
    fn list<T>(&self, all: &mut [T], stmt: fn(&T) -> Option<&ast::Stmt>, stmt_mut: fn(&mut T) -> Option<&mut ast::Stmt>)
    where
        T: for<'n> VisitWith<Uses<'n>> + for<'n> VisitMutWith<Cast<'n>>,
    {
        for at in 0..all.len() {
            let Some((name, cast)) = declared(stmt(&all[at])) else { continue };
            let mut uses = Uses { name: &name, stores: 0, keys: Vec::new(), other: false };
            all.iter().enumerate().filter(|(i, _)| *i != at).for_each(|(_, s)| s.visit_with(&mut uses));
            if uses.stores == 0 || uses.other {
                continue;
            }
            let keys = uses.keys;
            all.iter_mut().enumerate().filter(|(i, _)| *i != at).for_each(|(_, s)| s.visit_mut_with(&mut Cast(&name, &cast.type_ann)));
            let Some(ast::Stmt::Decl(ast::Decl::Var(v))) = stmt_mut(&mut all[at]) else { unreachable!("as `declared` says") };
            v.decls[0].init = Some(Box::new(ast::Expr::TsAs(same(cast, keys))));
        }
    }
}

/// `p as %same<T, "a", "b">`
fn same(cast: ast::TsAsExpr, keys: Vec<String>) -> ast::TsAsExpr {
    let span: Span = cast.type_ann.span();
    let key = |k: String| {
        let lit = ast::TsLit::Str(ast::Str { span, value: k.into(), raw: None });
        Box::new(ast::TsType::TsLitType(ast::TsLitType { span, lit }))
    };
    let params = std::iter::once(cast.type_ann.clone()).chain(keys.into_iter().map(key)).collect();
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(SAME.into(), span));
    let type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params }));
    ast::TsAsExpr { type_ann: Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params })), ..cast }
}

/// The record type of such a cast, and the names that are stored.
pub(super) fn parts(t: &ast::TsType) -> Option<(&ast::TsType, Vec<String>)> {
    let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(p), .. }) = t else { return None };
    if &*i.sym != SAME {
        return None;
    }
    let keys = p.params[1..].iter().filter_map(|k| match &**k {
        ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Str(s), .. }) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    });
    Some((&p.params[0], keys.collect()))
}

impl VisitMut for Aliases {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        self.list(all, |s| Some(s), |s| Some(s));
        all.visit_mut_children_with(self);
    }
    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        self.list(all, |i| i.as_stmt(), |i| i.as_mut_stmt());
        all.visit_mut_children_with(self);
    }
}

pub(super) fn records(m: &mut ast::Module) {
    m.visit_mut_with(&mut Aliases);
}

#[derive(Default)]
struct Stored(HashSet<String>);

impl Visit for Stored {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.0.extend(super::objects::field_name(&m.prop));
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(m) = strip(&u.arg) {
            self.0.extend(super::objects::field_name(&m.prop));
        }
        u.visit_children_with(self);
    }
}

/// The names of the properties that the program assigns, outside the library.
pub(super) fn stored(m: &ast::Module, library: &dyn Fn(Span) -> bool) -> HashSet<String> {
    let mut s = Stored::default();
    m.body.iter().filter(|i| !library(i.span())).for_each(|i| i.visit_with(&mut s));
    s.0
}
