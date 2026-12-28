//! `const hs: Handler<any>[] = []; hs.push((e: Event<User>) => ...)`: an
//! `Event<any>` where an `Event<User>` is expected. The two are different
//! types here, so a function that is called with one gets a copy of the other
//! form. A store into a copy would be lost, so this is only for types whose
//! fields the program does not store into.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{Compiler, Ty};

/// The names of the fields that a program stores into, but for those of `this`
/// in its classes.
struct Stores<'l> {
    library: &'l dyn Fn(Span) -> bool,
    names: HashSet<String>,
    class: bool,
}

impl Stores<'_> {
    fn store(&mut self, e: &ast::Expr) {
        let ast::Expr::Member(m) = super::strip(e) else { return };
        if (self.library)(m.span) || self.class && matches!(&*m.obj, ast::Expr::This(_)) {
            return;
        }
        self.names.extend(super::objects::field_name(&m.prop));
    }
}

impl Visit for Stores<'_> {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            self.store(&ast::Expr::Member(m.clone()));
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.store(&u.arg);
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete {
            self.store(&u.arg);
        }
        u.visit_children_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        let before = std::mem::replace(&mut self.class, true);
        c.visit_children_with(self);
        self.class = before;
    }
}

pub(super) fn stored(m: &ast::Module, library: &dyn Fn(Span) -> bool) -> HashSet<String> {
    let mut s = Stores { library, names: HashSet::new(), class: false };
    m.visit_with(&mut s);
    s.names
}

impl Compiler<'_> {
    /// Whether an adapter copies a `from` to give a `to`: both are the same
    /// generic object type, and the first is one of `any`; or both are written
    /// as `{ .. }` with the same fields, and one of the first is an `any`.
    pub(super) fn copied_instance(&self, from: Ty, to: Ty) -> bool {
        let (Ty::Obj(a), Ty::Obj(b)) = (from, to) else { return false };
        let (f, t) = (&self.classes[a], &self.classes[b]);
        let shape = |c: &super::Class| matches!(c.object, Some(super::objects::Object::Shape(_))) && c.generic.is_none();
        if shape(f) && shape(t) {
            // `{ params: any; query: Query }` as `{ params: { id: string }; query: Query }`
            let same = |(n, w): &(String, Ty)| match self.field(a, n) {
                Some((_, g)) => g == *w || g.numeric() && w.numeric() || self.is_unknown(g) || self.copied_instance(g, *w),
                None => false,
            };
            return a != b
                && !self.is_tuple(a)
                && !self.is_tuple(b)
                && f.fields.len() == t.fields.len()
                && t.fields.iter().all(same)
                && !self.assignable(to, from)
                && !t.fields.iter().any(|(n, _)| self.stored_fields.contains(n) || n.starts_with("get.") || n.starts_with("set."));
        }
        let (Some((n, given)), Some((m, wanted))) = (&f.generic, &t.generic) else { return false };
        let plain = |c: usize| self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none();
        a != b
            && n == m
            && plain(a)
            && plain(b)
            && given.iter().zip(wanted).all(|(g, w)| g == w || self.is_unknown(*g))
            && !t.fields.iter().any(|(n, _)| self.stored_fields.contains(n) || n.starts_with("get.") || n.starts_with("set."))
    }

    /// Whether an object that only has functions of `any` can become a `to`,
    /// whose functions say more: a `Coder<any, any>` as a `{ encode(b:
    /// Uint8Array): string; ... }`. As nothing stores in them, a copy does.
    pub(super) fn copied_functions(&self, from: Ty, to: Ty) -> bool {
        let (Ty::Obj(a), Ty::Obj(b)) = (from, to) else { return false };
        let (f, t) = (&self.classes[a], &self.classes[b]);
        let plain = |c: usize| self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none();
        if a == b || !plain(a) || !plain(b) || t.fields.is_empty() || f.fields.len() != t.fields.len() || self.assignable(to, from) {
            return false;
        }
        let same = |(name, want): &(String, Ty)| {
            let (Ty::Fn(w), Some((_, Ty::Fn(g)))) = (*want, self.field(a, name)) else { return false };
            let (w, g) = (self.sig_of(w), self.sig_of(g));
            let fits = |g: Ty, w: Ty| g == w || self.is_unknown(g) || g.numeric() && w.numeric();
            let plain = |s: &super::Sig| !s.rest && !s.this && !s.infer;
            name != super::objects::CALL
                && !name.starts_with("get.")
                && !name.starts_with("set.")
                && !self.stored_fields.contains(name)
                && plain(&w)
                && plain(&g)
                && g.params.len() <= w.params.len()
                && g.params.iter().zip(&w.params).all(|(g, w)| fits(*g, *w))
                && (w.ret == Ty::Void || fits(g.ret, w.ret))
        };
        t.fields.iter().all(same)
    }
}
