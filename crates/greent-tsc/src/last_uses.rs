//! `return { values: values as Record<string, V> }`, where `values` is a
//! `Record<string, unknown>` that this function made: nothing sees it
//! afterwards, so a cast can make another record of it. The same goes for
//! `return from(args as T[])` of a rest parameter `args: (T | Scheduler)[]`.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

/// How a function uses the variables that it makes with `{}`.
#[derive(Default)]
struct Uses<'l> {
    /// The functions that only look into an array (`Lookers`).
    lookers: Option<&'l Lookers>,
    /// Those, and whether something else may have the object too.
    made: HashMap<String, bool>,
    /// The casts in `return`s, by the names of the variables.
    casts: Vec<(String, u32)>,
    /// Whether this is in a `return`, and in a function in the function.
    returns: bool,
    inside: bool,
}

impl Uses<'_> {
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

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.shared(&i.sym);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        // `xs.sort()` gives the array itself.
        if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "copyWithin" | "fill" | "reverse" | "sort" | "valueOf")) {
            m.obj.visit_with(self);
        }
        self.fields(&m.obj);
        m.prop.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if b.op == ast::BinaryOp::In { self.fields(&b.right) } else { b.right.visit_with(self) }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.callee.visit_with(self);
        for (i, a) in c.args.iter().enumerate() {
            match strip(&a.expr) {
                ast::Expr::Ident(_) if !self.inside && self.lookers.is_some_and(|l| l.only_looks(c, i)) => {}
                _ => a.visit_with(self),
            }
        }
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

/// The functions at the top of a program that keep nothing of an array that
/// they are given for a parameter: `last(xs)` and `xs.pop()` in it only take
/// elements. By name, whether each parameter is such a one.
#[derive(Default)]
struct Lookers(HashMap<String, Vec<bool>>);

impl Lookers {
    fn only_looks(&self, c: &ast::CallExpr, i: usize) -> bool {
        let ast::Callee::Expr(f) = &c.callee else { return false };
        let ast::Expr::Ident(f) = strip(f) else { return false };
        c.args.iter().all(|a| a.spread.is_none()) && self.0.get(&*f.sym).and_then(|p| p.get(i)).is_some_and(|l| *l)
    }

    fn of(m: &ast::Module) -> Self {
        let mut all = Self::default();
        let mut functions = Vec::new();
        for i in &m.body {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i {
                functions.push(f);
            }
        }
        // One that calls another is known in the next round.
        for _ in 0..3 {
            for f in &functions {
                let Some(body) = &f.function.body else { continue };
                let looks = f.function.params.iter().map(|p| {
                    let ast::Pat::Ident(name) = &p.pat else { return false };
                    let mut uses = Uses { lookers: Some(&all), ..Uses::default() };
                    uses.made.insert(name.id.sym.to_string(), false);
                    body.visit_children_with(&mut uses);
                    uses.casts.is_empty() && !uses.made[&*name.id.sym]
                });
                let looks = looks.collect();
                all.0.insert(f.ident.sym.to_string(), looks);
            }
        }
        all
    }
}

/// The casts of `body`, where `rest` is the array of a rest parameter.
fn casts(body: &ast::FunctionBody, rest: Option<&ast::Pat>, lookers: &Lookers, found: &mut HashSet<u32>) {
    let mut uses = Uses { lookers: Some(lookers), ..Uses::default() };
    if let Some(ast::Pat::Rest(r)) = rest {
        if let ast::Pat::Ident(name) = &*r.arg {
            uses.made.insert(name.id.sym.to_string(), false);
        }
    }
    body.visit_children_with(&mut uses);
    for (name, at) in &uses.casts {
        // One object cannot become two.
        let once = uses.casts.iter().filter(|(n, _)| n == name).count() == 1;
        if once && uses.made.get(name) == Some(&false) {
            found.insert(*at);
        }
    }
}

/// Every function body of a program.
struct Bodies<'l>(HashSet<u32>, &'l Lookers);

impl Visit for Bodies<'_> {
    fn visit_function(&mut self, f: &ast::Function) {
        if let Some(b) = &f.body {
            casts(b, f.params.last().map(|p| &p.pat), self.1, &mut self.0);
        }
        f.visit_children_with(self);
    }
    fn visit_function_body(&mut self, b: &ast::FunctionBody) {
        casts(b, None, self.1, &mut self.0);
        b.visit_children_with(self);
    }
}

/// Where such casts are.
pub(super) fn last_casts(m: &ast::Module) -> HashSet<u32> {
    let lookers = Lookers::of(m);
    let mut b = Bodies(HashSet::new(), &lookers);
    m.visit_with(&mut b);
    b.0
}
