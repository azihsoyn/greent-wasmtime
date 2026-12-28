//! `const swap = swap32 as unknown as (u: Int32Array) => void;`, where
//! `swap32` takes a `Uint32Array`. JavaScript runs the same code for both, but
//! here a function is compiled for one of them. So `swap` becomes a copy of
//! the function that says `Int32Array` wherever `swap32` says `Uint32Array`,
//! and reads the numbers with the sign that JavaScript gives them.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::strip;

/// The typed arrays of numbers.
const ARRAYS: [&str; 9] = ["Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array", "Float32Array", "Float64Array"];

/// The name of the typed array that `t` is.
fn array(t: &ast::TsType) -> Option<&str> {
    let ast::TsType::TsTypeRef(r) = super::strip_ts(t) else { return None };
    r.type_name.as_ident().map(|i| &*i.sym).filter(|n| ARRAYS.contains(n))
}

/// Whether `t` is a typed array, or one of several.
fn arrays(t: &ast::TsType) -> bool {
    match super::strip_ts(t) {
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().all(|t| array(t).is_some()),
        t => array(t).is_some(),
    }
}

/// Puts another type for each reference to one of these.
struct Put(HashMap<String, ast::TsType>);

impl VisitMut for Put {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        match array(t).and_then(|n| self.0.get(n)) {
            Some(to) => *t = to.clone(),
            None => t.visit_mut_children_with(self),
        }
    }
}

#[derive(Default)]
struct Functions {
    declared: HashMap<String, ast::Function>,
    constants: HashMap<String, ast::Expr>,
}

impl Functions {
    /// The types to put for those of these parameters.
    fn put<'p>(params: impl Iterator<Item = &'p ast::Pat>, want: &[&ast::TsType]) -> Option<Put> {
        let mut all = HashMap::new();
        for (p, want) in params.zip(want) {
            let Some(own) = p.as_ident().and_then(|p| p.type_ann.as_ref()).and_then(|t| array(&t.type_ann)) else { continue };
            if arrays(want) && array(want) != Some(own) {
                if all.insert(own.to_string(), (*want).clone()).is_some() {
                    return None;
                }
            }
        }
        (!all.is_empty()).then_some(Put(all))
    }

    /// `e` for parameters of the types `want`; `None` if that is not known,
    /// or if it takes them as it is.
    fn copy(&self, e: &ast::Expr, want: &[&ast::TsType], depth: usize) -> Option<ast::Expr> {
        if depth > 5 {
            return None;
        }
        match strip(e) {
            ast::Expr::Ident(i) => match self.declared.get(&*i.sym) {
                Some(f) => self.copy(&ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(f.clone()) }), want, depth + 1),
                None => self.copy(self.constants.get(&*i.sym)?, want, depth + 1),
            },
            ast::Expr::Cond(c) => {
                let plain = match strip(&c.test) {
                    ast::Expr::Unary(u) => u.op == ast::UnaryOp::Bang && strip(&u.arg).is_ident(),
                    t => t.is_ident(),
                };
                if !plain {
                    return None;
                }
                let (cons, alt) = (self.copy(&c.cons, want, depth + 1)?, self.copy(&c.alt, want, depth + 1)?);
                Some(ast::Expr::Cond(ast::CondExpr { span: c.span, test: c.test.clone(), cons: Box::new(cons), alt: Box::new(alt) }))
            }
            ast::Expr::Arrow(a) => {
                let mut put = Self::put(a.params.iter(), want)?;
                let mut a = a.clone();
                a.visit_mut_children_with(&mut put);
                Some(ast::Expr::Arrow(a))
            }
            ast::Expr::Fn(f) => {
                let mut put = Self::put(f.function.params.iter().map(|p| &p.pat), want)?;
                let mut f = f.clone();
                f.visit_mut_children_with(&mut put);
                Some(ast::Expr::Fn(f))
            }
            _ => None,
        }
    }

    fn retyped(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::Expr::TsAs(outer) = strip(e) else { return None };
        let ast::Expr::TsAs(inner) = strip(&outer.expr) else { return None };
        let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t)) = &*outer.type_ann else { return None };
        let want: Vec<&ast::TsType> = t.params.iter().map(|p| p.as_ident().and_then(|p| p.type_ann.as_ref()).map(|t| &*t.type_ann)).collect::<Option<_>>()?;
        // Without a type of its own, it is one with the types that it was given.
        let expr = Box::new(self.copy(&inner.expr, &want, 0)?);
        Some(ast::Expr::TsAs(ast::TsAsExpr { span: outer.span, expr, type_ann: outer.type_ann.clone() }))
    }
}

pub(super) fn rewrite(body: &mut [ast::ModuleItem]) {
    let casts = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.iter().any(|d| matches!(d.init.as_deref().map(strip), Some(ast::Expr::TsAs(a)) if matches!(strip(&a.expr), ast::Expr::TsAs(_)) && matches!(&*a.type_ann, ast::TsType::TsFnOrConstructorType(_)))));
    if !body.iter().any(casts) {
        return;
    }
    let mut all = Functions::default();
    for i in body.iter() {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) if f.function.body.is_some() => _ = all.declared.insert(f.ident.sym.to_string(), (*f.function).clone()),
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.kind == ast::VarDeclKind::Const => {
                for d in &v.decls {
                    if let (ast::Pat::Ident(name), Some(init)) = (&d.name, &d.init) {
                        all.constants.insert(name.id.sym.to_string(), (**init).clone());
                    }
                }
            }
            _ => {}
        }
    }
    for i in body.iter_mut().filter(|i| casts(i)) {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for init in v.decls.iter_mut().filter_map(|d| d.init.as_mut()) {
            if let Some(new) = all.retyped(init) {
                **init = new;
            }
        }
    }
}
