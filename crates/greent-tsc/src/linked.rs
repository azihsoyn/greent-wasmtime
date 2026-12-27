//! `const { value, done } = await jobs.recv(); if (done) break;`: the two are
//! of one object, whose type is a union, so what `done` is says what `value`
//! is. A test of `done` is also read as one of `x.done`, with the type that
//! `x` had when they were taken from it.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::{strip, Compiler, Func, Ty};

/// A variable that is a field of an object, and is not assigned again.
#[derive(Clone)]
pub(super) struct Link {
    name: String,
    /// Where the variable is, as `Compiler::var_key` says.
    key: String,
    /// The object's variable, where that is, and its type then.
    of: (String, String, Ty),
    field: String,
}

struct AsFields<'l> {
    links: &'l [Link],
    found: bool,
}

impl VisitMut for AsFields<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if let Some(l) = self.links.iter().find(|l| *l.name == *i.sym) {
                self.found = true;
                let prop = ast::MemberProp::Ident(ast::IdentName::new(l.field.as_str().into(), i.span));
                *e = ast::Expr::Member(ast::MemberExpr { span: i.span, obj: Box::new(super::records::ident(&l.of.0, i.span)), prop });
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

impl Compiler<'_> {
    /// Notes `const done = x.done`, where `x` is one of several objects.
    pub(super) fn note_link(&self, func: &mut Func, name: &str, kind: ast::VarDeclKind, d: &ast::VarDeclarator) {
        func.links.retain(|l| l.name != name && l.of.0 != name);
        if self.in_javascript || kind == ast::VarDeclKind::Var {
            return;
        }
        let Some(ast::Expr::Member(m)) = d.init.as_deref().map(strip) else { return };
        let (ast::Expr::Ident(of), ast::MemberProp::Ident(field)) = (strip(&m.obj), &m.prop) else { return };
        let (Some((key, _)), Some((of_key, of_ty))) = (self.var_key(func, name), self.var_key(func, &of.sym)) else { return };
        let ty = func.narrowed(&of_key).unwrap_or(of_ty);
        let Ty::Union(u) = ty else { return };
        if self.members(u).iter().all(|t| matches!(t, Ty::Obj(_))) {
            func.links.push(Link { name: name.into(), key, of: (of.sym.to_string(), of_key, ty), field: field.sym.to_string() });
        }
    }

    /// What `test` says of the constants beside those that it is about.
    pub(super) fn linked_narrowings(&self, func: &Func, test: &ast::Expr, negate: bool, all: &mut Vec<(String, Ty)>) {
        let there = |l: &&Link| self.var_key(func, &l.name).is_some_and(|k| k.0 == l.key) && !self.spec.assigned.contains(&(func.name.clone(), l.key.clone()));
        let links: Vec<Link> = func.links.iter().filter(there).cloned().collect();
        if links.len() < 2 {
            return;
        }
        let (mut test, mut fields) = (test.clone(), AsFields { links: &links, found: false });
        test.visit_mut_with(&mut fields);
        if !fields.found {
            return;
        }
        let so_far: Vec<(String, Ty)> = links.iter().map(|l| (l.of.1.clone(), l.of.2)).collect();
        let found = self.narrow_more(func, &test, negate, &so_far);
        for l in &links {
            let Some((_, Ty::Union(_) | Ty::Obj(_))) = found.iter().rev().find(|f| f.0 == l.of.1) else { continue };
            let now = found.iter().rev().find(|f| f.0 == l.of.1).expect("just found").1;
            if now == l.of.2 {
                continue;
            }
            let of = match now {
                Ty::Union(u) => self.members(u),
                t => vec![t],
            };
            let types = of.iter().map(|t| match t {
                Ty::Obj(c) => match self.field(*c, &l.field).map(|f| f.1) {
                    Some(Ty::Int) => Ty::Num,
                    Some(t) => t,
                    None => Ty::Undef,
                },
                _ => Ty::Undef,
            });
            let ty = self.union_of(types.collect());
            let Some((_, declared)) = self.var_key(func, &l.name) else { continue };
            let known = all.iter().rev().find(|a| a.0 == l.key).map(|a| a.1).or(func.narrowed(&l.key)).unwrap_or(declared);
            if ty != known && matches!(known, Ty::Union(_) | Ty::Opt) && self.assignable(known, ty) {
                all.retain(|a| a.0 != l.key);
                all.push((l.key.clone(), ty));
            }
        }
    }
}
