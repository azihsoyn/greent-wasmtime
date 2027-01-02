//! What `Array.from(x, f)`, `Array.of(...)`, `Object.entries(x)` and
//! `Object.getOwnPropertyNames(x)` give in JavaScript, as an `any[]`: the
//! language makes arrays of strings, numbers or pairs, which as an `unknown`
//! would be copied where they are used as arrays, and lose what is stored.
//!
//! An array that no other part of the program can get stays what it is, such
//! as that of `Object.entries(x).map(f)` and `for (const e of
//! Object.entries(x))`.

use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_mut_type, VisitMut, VisitMutWith};

use super::{is_member, strip};

pub(super) struct Made {
    pub array: bool,
    pub object: bool,
}

impl Made {
    fn makes(&self, e: &ast::Expr) -> bool {
        let ast::Expr::Call(c) = strip(e) else { return false };
        let named = matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__ownNames"));
        self.array && (is_member(&c.callee, "Array", "of") || is_member(&c.callee, "Array", "from") && c.args.len() > 1)
            || self.object && (is_member(&c.callee, "Object", "entries") || named)
    }

    /// Visits `e`, which is only read there.
    fn read(&mut self, e: &mut ast::Expr) {
        if self.makes(e) {
            e.visit_mut_children_with(self);
        } else {
            e.visit_mut_with(self);
        }
    }

    fn read_args(&mut self, args: &mut [ast::ExprOrSpread]) {
        args.iter_mut().for_each(|a| self.read(&mut a.expr));
    }
}

impl VisitMut for Made {
    noop_visit_mut_type!();

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let makes = self.makes(e);
        e.visit_mut_children_with(self);
        if makes && !e.is_paren() {
            let span = swc_common::Spanned::span(e);
            let list = std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span }));
            *e = super::this::call("__looseList", vec![list], span);
        }
    }

    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        // These give the array itself, or a part of it.
        let gives = matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "sort" | "reverse" | "fill" | "copyWithin" | "filter" | "slice" | "concat" | "splice" | "toSorted" | "toReversed" | "toSpliced" | "with" | "at" | "pop" | "shift" | "find" | "findLast" | "flat"));
        if gives || m.prop.is_computed() {
            m.obj.visit_mut_with(self);
        } else {
            self.read(&mut m.obj);
        }
        m.prop.visit_mut_with(self);
    }

    fn visit_mut_expr_or_spread(&mut self, a: &mut ast::ExprOrSpread) {
        if a.spread.is_some() {
            self.read(&mut a.expr);
        } else {
            a.expr.visit_mut_with(self);
        }
    }

    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        f.left.visit_mut_with(self);
        self.read(&mut f.right);
        f.body.visit_mut_with(self);
    }

    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.callee.visit_mut_with(self);
        let reads = matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "Set"));
        match &mut n.args {
            Some(args) if reads => self.read_args(args),
            args => args.visit_mut_with(self),
        }
    }

    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.callee.visit_mut_with(self);
        if self.object && is_member(&c.callee, "Object", "fromEntries") {
            self.read_args(&mut c.args);
        } else {
            c.args.visit_mut_with(self);
        }
    }
}
