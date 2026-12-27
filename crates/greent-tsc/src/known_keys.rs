//! `k === "amount" ? money(e[k]) : e[k]`: where `k` is known, `e[k]` is
//! `e["amount"]`, which has the type of that field.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// The variables that something is stored in after they are declared.
#[derive(Default)]
struct Stored(HashSet<String>);

impl Visit for Stored {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        struct Names<'n>(&'n mut HashSet<String>);
        impl Visit for Names<'_> {
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.0.insert(i.sym.to_string());
            }
        }
        a.left.visit_with(&mut Names(&mut self.0));
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Ident(i) = strip(&u.arg) {
            self.0.insert(i.sym.to_string());
        }
        u.visit_children_with(self);
    }
}

/// Puts the text for the variable in `e[k]`.
struct Put<'p> {
    name: &'p str,
    text: &'p ast::Str,
}

impl VisitMut for Put<'_> {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if let ast::MemberProp::Computed(c) = &mut m.prop {
            if matches!(strip(&c.expr), ast::Expr::Ident(i) if *i.sym == *self.name) {
                *c.expr = ast::Expr::Lit(ast::Lit::Str(self.text.clone()));
            }
        }
    }
    // Another variable may have the name there.
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        if !a.params.iter().any(|p| names(p, self.name)) {
            a.visit_mut_children_with(self);
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        if !f.params.iter().any(|p| names(&p.pat, self.name)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        let declares = |s: &ast::Stmt| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(|d| names(&d.name, self.name)));
        if !b.stmts.iter().any(declares) {
            b.visit_mut_children_with(self);
        }
    }
}

fn names(p: &ast::Pat, name: &str) -> bool {
    struct Names<'n>(&'n str, bool);
    impl Visit for Names<'_> {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            self.1 |= *i.id.sym == *self.0;
        }
        fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
            self.1 |= *p.key.id.sym == *self.0;
        }
        fn visit_expr(&mut self, _: &ast::Expr) {}
    }
    let mut n = Names(name, false);
    p.visit_with(&mut n);
    n.1
}

struct Known {
    stored: HashSet<String>,
}

impl Known {
    /// The variables that are a known text where `test` is `yes`.
    fn known(&self, test: &ast::Expr, yes: bool, out: &mut Vec<(String, ast::Str)>) {
        use ast::BinaryOp as B;
        let ast::Expr::Bin(b) = strip(test) else { return };
        match (b.op, yes) {
            (B::LogicalAnd, true) | (B::LogicalOr, false) => {
                self.known(&b.left, yes, out);
                self.known(&b.right, yes, out);
            }
            (B::EqEqEq, true) | (B::NotEqEq, false) => {
                let (ast::Expr::Ident(i), ast::Expr::Lit(ast::Lit::Str(s))) = (strip(&b.left), strip(&b.right)) else { return };
                if !self.stored.contains(&*i.sym) {
                    out.push((i.sym.to_string(), s.clone()));
                }
            }
            _ => {}
        }
    }

    fn put<N: for<'p> VisitMutWith<Put<'p>>>(&self, test: &ast::Expr, yes: bool, n: &mut N) {
        let mut all = Vec::new();
        self.known(test, yes, &mut all);
        for (name, text) in &all {
            n.visit_mut_with(&mut Put { name, text });
        }
    }
}

impl VisitMut for Known {
    fn visit_mut_cond_expr(&mut self, c: &mut ast::CondExpr) {
        c.visit_mut_children_with(self);
        self.put(&c.test, true, &mut c.cons);
        self.put(&c.test, false, &mut c.alt);
    }
    fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
        i.visit_mut_children_with(self);
        self.put(&i.test, true, &mut i.cons);
        self.put(&i.test, false, &mut i.alt);
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        b.visit_mut_children_with(self);
        match b.op {
            ast::BinaryOp::LogicalAnd => self.put(&b.left, true, &mut b.right),
            ast::BinaryOp::LogicalOr => self.put(&b.left, false, &mut b.right),
            _ => {}
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut stored = Stored::default();
    m.visit_with(&mut stored);
    m.visit_mut_with(&mut Known { stored: stored.0 });
}
