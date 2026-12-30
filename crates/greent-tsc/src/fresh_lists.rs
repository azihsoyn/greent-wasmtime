//! `find(test, nodes) as Element[]`, where `find` gives an `any[]`. The two
//! arrays differ in how they hold their elements, so the caller gets a copy.
//! That is only right if nothing else has the array: each `return` of the
//! function gives one that it has just made and put nowhere else.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

/// The methods of an array that make another one.
pub(super) const MAKES: [&str; 9] = ["concat", "filter", "flat", "flatMap", "map", "slice", "toReversed", "toSorted", "toSpliced"];

/// Those with type parameters, and the others.
type Decls<'d, 'a> = [&'d HashMap<String, &'a ast::Function>; 2];

/// Whether a call of function `name` gives an array that nothing else has.
pub(super) fn call_gives_new(decls: Decls, name: &str) -> bool {
    named(decls, name, &mut HashSet::new())
}

/// The same for `f`.
pub(super) fn gives_new(decls: Decls, f: &ast::Function) -> bool {
    given(decls, f, &mut HashSet::new())
}

fn named(decls: Decls, name: &str, asked: &mut HashSet<String>) -> bool {
    // One that calls itself gives a new one if its other `return`s do.
    !asked.insert(name.into()) || decls.iter().find_map(|d| d.get(name)).is_some_and(|f| given(decls, f, asked))
}

fn given(decls: Decls, f: &ast::Function, asked: &mut HashSet<String>) -> bool {
    if f.is_async || f.is_generator {
        return false;
    }
    let Some(body) = &f.body else { return false };
    let mut returns = Returns(Vec::new());
    body.visit_with(&mut returns);
    !returns.0.is_empty()
        && returns.0.iter().all(|e| match e {
            Some(ast::Expr::Array(_)) => true,
            Some(ast::Expr::Call(c)) => match &c.callee {
                ast::Callee::Expr(f) => match strip(f) {
                    ast::Expr::Ident(i) => named(decls, &i.sym, asked),
                    ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => MAKES.contains(&&*p.sym),
                    _ => false,
                },
                _ => false,
            },
            Some(ast::Expr::Ident(i)) => {
                let mut uses = Uses { name: &i.sym, made: 0, all: 0, known: 0, inside: false };
                body.visit_with(&mut uses);
                uses.made == 1 && uses.all == uses.known + 1
            }
            _ => false,
        })
}

/// What the `return`s of a function give.
struct Returns(Vec<Option<ast::Expr>>);

impl Visit for Returns {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0.push(r.arg.as_deref().map(|e| strip(e).clone()));
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// How often a variable is mentioned, how often that only reads, fills or
/// returns it, and how often it is declared as a new array.
struct Uses<'n> {
    name: &'n str,
    made: usize,
    all: usize,
    known: usize,
    /// In a function inside, which returns it to something else.
    inside: bool,
}

/// Whether `e` makes an array: `[]`, `new Array(n)` or `new Array(n).fill(x)`.
fn is_new(e: &ast::Expr) -> bool {
    match super::desugar::uncast(e) {
        ast::Expr::Array(_) => true,
        ast::Expr::New(n) => matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Array"),
        ast::Expr::Call(c) => match &c.callee {
            ast::Callee::Expr(f) => matches!(strip(f), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "fill") && is_new(&m.obj)),
            _ => false,
        },
        _ => false,
    }
}

impl Uses<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Ident(i) if i.sym == *self.name)
    }
}

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.all += (i.sym == *self.name) as usize;
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        let named = matches!(&d.name, ast::Pat::Ident(b) if b.id.sym == *self.name);
        self.made += (named && d.init.as_deref().is_some_and(is_new)) as usize;
        d.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        let known = match &m.prop {
            ast::MemberProp::Ident(p) => matches!(&*p.sym, "length" | "push" | "pop" | "shift" | "unshift"),
            ast::MemberProp::Computed(_) => true,
            _ => false,
        };
        self.known += (known && self.is(&m.obj)) as usize;
        m.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let asks = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if super::fixed_stores::asks(&i.sym)));
        self.known += (asks && self.is(&c.args[0].expr)) as usize;
        c.visit_children_with(self);
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.known += (!self.inside && r.arg.as_deref().is_some_and(|e| self.is(e))) as usize;
        r.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let before = std::mem::replace(&mut self.inside, true);
        f.visit_children_with(self);
        self.inside = before;
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        let before = std::mem::replace(&mut self.inside, true);
        f.visit_children_with(self);
        self.inside = before;
    }
}
