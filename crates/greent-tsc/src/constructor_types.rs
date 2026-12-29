//! Declarations of functions and methods that take a constructor of the
//! language: `every<T>(predicate: BooleanConstructor): ...` beside
//! `every<T>(predicate: (value: T) => boolean): ...`. `Boolean` is a function
//! like others here, so the second one takes it as well, and the first is left
//! out. The same for `toPromise(PromiseCtor: typeof Promise)`.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::strip_ts;

/// `BooleanConstructor`, or `typeof Promise`.
fn constructor(t: &ast::TsType) -> bool {
    match strip_ts(t) {
        ast::TsType::TsTypeRef(r) => r.type_params.is_none() && r.type_name.as_ident().is_some_and(|i| matches!(&*i.sym, "BooleanConstructor" | "PromiseConstructorLike" | "PromiseConstructor")),
        ast::TsType::TsTypeQuery(q) => matches!(&q.expr_name, ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) if &*i.sym == "Promise"),
        _ => false,
    }
}

fn takes(f: &ast::Function) -> bool {
    f.body.is_none() && f.params.iter().any(|p| matches!(&p.pat, ast::Pat::Ident(b) if b.type_ann.as_ref().is_some_and(|t| constructor(&t.type_ann))))
}

fn declared(i: &ast::ModuleItem) -> Option<&ast::FnDecl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) => Some(f),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => e.decl.as_fn_decl(),
        _ => None,
    }
}

/// The names that have a declaration without a body to keep.
fn kept<'a>(all: impl Iterator<Item = (&'a str, &'a ast::Function)>) -> HashMap<String, bool> {
    let mut names = HashMap::new();
    for (name, f) in all.filter(|(_, f)| f.body.is_none()) {
        *names.entry(name.to_string()).or_insert(false) |= !takes(f);
    }
    names
}

struct Constructors;

impl VisitMut for Constructors {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        let names = kept(m.body.iter().filter_map(declared).map(|f| (&*f.ident.sym, &*f.function)));
        m.body.retain(|i| declared(i).is_none_or(|f| !takes(&f.function) || !names[&*f.ident.sym]));
        m.visit_mut_children_with(self);
    }

    // Functions that are declared in a block.
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        fn function(s: &ast::Stmt) -> Option<&ast::FnDecl> {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f) } else { None }
        }
        let names = kept(stmts.iter().filter_map(function).map(|f| (&*f.ident.sym, &*f.function)));
        stmts.retain(|s| function(s).is_none_or(|f| !takes(&f.function) || !names[&*f.ident.sym]));
        stmts.visit_mut_children_with(self);
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        fn method(m: &ast::ClassMember) -> Option<(&str, &ast::Function)> {
            let ast::ClassMember::Method(m) = m else { return None };
            Some((&*m.key.as_ident().filter(|_| !m.is_abstract)?.sym, &*m.function))
        }
        let names = kept(c.body.iter().filter_map(method));
        c.body.retain(|m| method(m).is_none_or(|(name, f)| !takes(f) || !names[name]));
        c.visit_mut_children_with(self);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Constructors);
}

/// `a = b = undefined` as `a = (b = undefined, undefined)`: what is stored in
/// `a` has no type of `b`.
struct Chained;

impl VisitMut for Chained {
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        let ast::Expr::Assign(b) = super::strip(&a.right) else { return };
        let mut value = &b.right;
        // `(c = undefined, undefined)` of `a = b = c = undefined`
        if let ast::Expr::Seq(s) = super::strip(value) {
            value = s.exprs.last().expect("a list with something in it");
        }
        let nothing = match super::strip(value) {
            ast::Expr::Lit(ast::Lit::Null(_)) => true,
            ast::Expr::Ident(i) => &*i.sym == "undefined",
            _ => false,
        };
        if nothing && a.op == ast::AssignOp::Assign && b.op == ast::AssignOp::Assign {
            let value = value.clone();
            let first = a.right.clone();
            *a.right = ast::Expr::Seq(ast::SeqExpr { span: b.span, exprs: vec![first, value] });
        }
    }
}

pub(super) fn chained(m: &mut ast::Module) {
    m.visit_mut_with(&mut Chained);
}
