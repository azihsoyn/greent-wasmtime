//! `const own = C.prototype.m;`, which only tells whether an object has
//! another `m`: `this.m === own`. A method is no value of its own here, so each
//! comparison gets what the constant holds.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// `C` and `m` in `C.prototype.m`.
pub(super) fn of_prototype(e: &ast::Expr) -> Option<(&str, &str)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(m), .. }) = strip(e) else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(obj) else { return None };
    match strip(obj) {
        ast::Expr::Ident(c) if &*p.sym == "prototype" => Some((&c.sym, &m.sym)),
        _ => None,
    }
}

fn compares(op: ast::BinaryOp) -> bool {
    matches!(op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq | ast::BinaryOp::EqEq | ast::BinaryOp::NotEq)
}

/// How often each name is used, and how often next to `===`.
#[derive(Default)]
struct Uses {
    all: HashMap<String, usize>,
    compared: HashMap<String, usize>,
}

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        *self.all.entry(i.sym.to_string()).or_default() += 1;
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        if compares(b.op) {
            for i in [&b.left, &b.right].into_iter().filter_map(|e| strip(e).as_ident()) {
                *self.compared.entry(i.sym.to_string()).or_default() += 1;
            }
        }
        b.visit_children_with(self);
    }
}

struct Put(HashMap<String, ast::Expr>);

impl VisitMut for Put {
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        b.visit_mut_children_with(self);
        if compares(b.op) {
            for e in [&mut b.left, &mut b.right] {
                if let Some(value) = strip(e).as_ident().and_then(|i| self.0.get(&*i.sym)) {
                    **e = value.clone();
                }
            }
        }
    }
}

fn holds(i: &ast::ModuleItem) -> Option<(&str, &ast::Expr)> {
    let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { return None };
    let ([d], ast::VarDeclKind::Const) = (&v.decls[..], v.kind) else { return None };
    let (name, value) = (d.name.as_ident()?, d.init.as_deref()?);
    of_prototype(value)?;
    Some((&name.id.sym, value))
}

pub(super) fn rewrite(m: &mut ast::Module) {
    if !m.body.iter().any(|i| holds(i).is_some()) {
        return;
    }
    let mut classes = HashSet::new();
    for i in &m.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. })) = i {
            classes.insert(c.ident.sym.to_string());
        }
    }
    let mut uses = Uses::default();
    m.visit_with(&mut uses);
    // One use is the declaration.
    let only = |name: &str| uses.compared.get(name).is_some_and(|n| n + 1 == uses.all[name]);
    let found = m.body.iter().filter_map(holds).filter(|(name, value)| only(name) && of_prototype(value).is_some_and(|(c, _)| classes.contains(c)));
    let mut put = Put(found.map(|(name, value)| (name.to_string(), value.clone())).collect());
    m.body.retain(|i| holds(i).is_none_or(|(name, _)| !put.0.contains_key(name)));
    m.visit_mut_with(&mut put);
}
