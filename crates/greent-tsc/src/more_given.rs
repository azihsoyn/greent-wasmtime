//! Object literals that the function they are given to stores more in, itself or
//! by passing them on:
//!
//! function define(name, config) { config.abbr = name; }
//! define("en", { ordinal: f });
//!
//! On the common base (`base.rs`) such a literal is a table from the start.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

/// A function, by its name, and the number of a parameter.
type Param = (String, usize);

#[derive(Default)]
struct Given {
    /// The names of the parameters of the functions around, with what they are
    /// of the ones that have a name.
    around: Vec<HashMap<String, Option<Param>>>,
    stores: HashSet<Param>,
    passed: Vec<(Param, Param)>,
    /// Where literals begin that are arguments.
    literals: Vec<(Param, u32)>,
}

impl Given {
    fn param(&self, e: &ast::Expr) -> Option<&Param> {
        let ast::Expr::Ident(i) = strip(e) else { return None };
        self.around.iter().rev().find_map(|a| a.get(&*i.sym))?.as_ref()
    }

    fn store(&mut self, m: &ast::MemberExpr) {
        if let Some(p) = self.param(&m.obj).cloned() {
            self.stores.insert(p);
        }
    }

    fn function<'p>(&mut self, name: Option<&str>, params: impl Iterator<Item = &'p ast::Pat>, body: &dyn Fn(&mut Self)) {
        let mut names = HashMap::new();
        for (i, p) in params.enumerate() {
            let p = if let ast::Pat::Assign(a) = p { &*a.left } else { p };
            if let ast::Pat::Ident(p) = p {
                names.insert(p.id.sym.to_string(), name.map(|n| (n.to_string(), i)));
            }
        }
        self.around.push(names);
        body(self);
        self.around.pop();
    }

    fn value(&mut self, name: Option<&str>, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Fn(f) => self.function(name, f.function.params.iter().map(|p| &p.pat), &|me| f.function.visit_children_with(me)),
            ast::Expr::Arrow(a) => self.function(name, a.params.iter(), &|me| a.visit_children_with(me)),
            e => e.visit_children_with(self),
        }
    }
}

impl Visit for Given {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(Some(&f.ident.sym), f.function.params.iter().map(|p| &p.pat), &|me| f.function.visit_children_with(me));
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.function(None, f.params.iter().map(|p| &p.pat), &|me| f.visit_children_with(me));
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.function(None, a.params.iter(), &|me| a.visit_children_with(me));
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        match (&d.name, &d.init) {
            (ast::Pat::Ident(n), Some(init)) => self.value(Some(&n.id.sym), init),
            _ => d.visit_children_with(self),
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.store(m);
        }
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let ast::Expr::Ident(f) = strip(f) {
                for (i, a) in c.args.iter().enumerate().take_while(|(_, a)| a.spread.is_none()) {
                    let to = (f.sym.to_string(), i);
                    if let ast::Expr::Object(o) = strip(&a.expr) {
                        self.literals.push((to, o.span.lo.0));
                    } else if let Some(p) = self.param(&a.expr).cloned() {
                        self.passed.push((p, to));
                    }
                }
            }
        }
        c.visit_children_with(self);
    }
}

/// Where such literals begin.
pub(super) fn literals(module: &ast::Module) -> HashSet<u32> {
    let mut given = Given::default();
    module.visit_with(&mut given);
    loop {
        let before = given.stores.len();
        for (from, to) in &given.passed {
            if given.stores.contains(to) {
                given.stores.insert(from.clone());
            }
        }
        if given.stores.len() == before {
            break;
        }
    }
    given.literals.iter().filter(|(to, _)| given.stores.contains(to)).map(|l| l.1).collect()
}
