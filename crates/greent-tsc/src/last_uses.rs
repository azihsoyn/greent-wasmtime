//! `return { values: values as Record<string, V> }`, where `values` is a
//! `Record<string, unknown>` that this function made: nothing sees it
//! afterwards, so a cast can make another record of it.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

/// How a function uses the variables that it makes with `{}`.
#[derive(Default)]
struct Uses {
    /// Those, and whether something else may have the object too.
    made: HashMap<String, bool>,
    /// The casts in `return`s, by the names of the variables.
    casts: Vec<(String, u32)>,
    /// Whether this is in a `return`, and in a function in the function.
    returns: bool,
    inside: bool,
}

impl Uses {
    fn shared(&mut self, name: &str) {
        if let Some(s) = self.made.get_mut(name) {
            *s = true;
        }
    }

    /// `e` where only its fields are looked at.
    fn fields(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Ident(_) if !self.inside => {}
            e => e.visit_with(self),
        }
    }

    fn nested(&mut self, visit: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.inside, true);
        visit(self);
        self.inside = before;
    }
}

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.shared(&i.sym);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.fields(&m.obj);
        m.prop.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if b.op == ast::BinaryOp::In { self.fields(&b.right) } else { b.right.visit_with(self) }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(b), Some(ast::Expr::Object(o)), false) = (&d.name, d.init.as_deref().map(strip), self.inside) {
            // Two variables of one name are too many.
            let again = self.made.contains_key(&*b.id.sym);
            self.made.insert(b.id.sym.to_string(), again);
            o.visit_with(self);
            return;
        }
        d.visit_children_with(self);
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        let before = std::mem::replace(&mut self.returns, !self.inside);
        r.visit_children_with(self);
        self.returns = before;
    }
    fn visit_ts_as_expr(&mut self, a: &ast::TsAsExpr) {
        match strip(&a.expr) {
            ast::Expr::Ident(i) if self.returns && !self.inside => self.casts.push((i.sym.to_string(), a.span.lo.0)),
            _ => a.visit_children_with(self),
        }
    }
    // What runs after a `return`.
    fn visit_try_stmt(&mut self, t: &ast::TryStmt) {
        t.block.visit_with(self);
        t.handler.visit_with(self);
        if let Some(f) = &t.finalizer {
            self.nested(|u| f.visit_with(u));
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.nested(|u| f.visit_children_with(u));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.nested(|u| f.visit_children_with(u));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.nested(|u| c.visit_children_with(u));
    }
}

/// Every function body of a program.
#[derive(Default)]
struct Bodies(HashSet<u32>);

impl Visit for Bodies {
    fn visit_function_body(&mut self, b: &ast::FunctionBody) {
        let mut uses = Uses::default();
        b.visit_children_with(&mut uses);
        for (name, at) in &uses.casts {
            // One object cannot become two.
            let once = uses.casts.iter().filter(|(n, _)| n == name).count() == 1;
            if once && uses.made.get(name) == Some(&false) {
                self.0.insert(*at);
            }
        }
        b.visit_children_with(self);
    }
}

/// Where such casts are.
pub(super) fn last_casts(m: &ast::Module) -> HashSet<u32> {
    let mut b = Bodies::default();
    m.visit_with(&mut b);
    b.0
}
