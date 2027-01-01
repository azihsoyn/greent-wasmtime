//! Classes that are functions which call themselves by their own name, and
//! which only an object holds, in JavaScript:
//!
//! ```js
//! exports.Queue = function Queue(n) {
//!   if (!(this instanceof Queue)) return new Queue(n);
//!   this.n = n;
//! };
//! ```
//!
//! The function becomes a declaration before the statement, as the passes that
//! make classes of functions look for those.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::class_values::KNOWN;

/// How often each name is used or bound.
#[derive(Default)]
struct Count(HashMap<String, usize>);

impl Visit for Count {
    fn visit_ident(&mut self, i: &ast::Ident) {
        *self.0.entry(i.sym.to_string()).or_default() += 1;
    }
}

/// Whether a function asks for `this instanceof Name` of itself, and whether
/// something in it binds the name again.
struct Asks<'n> {
    name: &'n str,
    found: bool,
    bound: bool,
}

impl Visit for Asks<'_> {
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        self.found |= b.op == ast::BinaryOp::InstanceOf && super::strip(&b.left).is_this() && b.right.is_ident_ref_to(self.name);
        b.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.bound |= *i.id.sym == *self.name;
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.bound |= *f.ident.sym == *self.name;
        f.function.visit_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.bound |= *c.ident.sym == *self.name;
        c.class.visit_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.bound |= f.ident.as_ref().is_some_and(|i| *i.sym == *self.name);
        f.function.visit_with(self);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.bound |= *p.key.id.sym == *self.name;
        p.visit_children_with(self);
    }
    // `Queue = x` does nothing to the name of a function expression.
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.bound |= matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if *i.id.sym == *self.name);
        a.visit_children_with(self);
    }
}

struct Rename<'n>(&'n str, &'n str);

impl VisitMut for Rename<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if *i.sym == *self.0 {
            i.sym = self.1.into();
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.0 {
                let value = Box::new(ast::Expr::Ident(ast::Ident { sym: self.1.into(), ..i.clone() }));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(i.clone().into()), value });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
}

/// `o.Queue.prototype` as `Queue.prototype`, where `o.Queue` is that function.
struct Prototypes<'e>(&'e ast::MemberExpr, &'e ast::Ident);

impl VisitMut for Prototypes<'_> {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && m.obj.as_member().is_some_and(|o| same(o, self.0)) {
            *m.obj = ast::Expr::Ident(self.1.clone());
        }
    }
}

/// Whether both are `o.name` of the same `o`.
fn same(a: &ast::MemberExpr, b: &ast::MemberExpr) -> bool {
    matches!((&*a.obj, &a.prop, &*b.obj, &b.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p), ast::Expr::Ident(q), ast::MemberProp::Ident(r)) if o.sym == q.sym && p.sym == r.sym)
}

/// The member and the class that `o.Queue = Queue;` is about, if `o` is a
/// parameter or variable: `exports` is known elsewhere.
fn held(s: &ast::Stmt) -> Option<(ast::MemberExpr, ast::Ident)> {
    let a = s.as_expr()?.expr.as_assign()?;
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
    let plain = matches!(&*m.obj, ast::Expr::Ident(o) if !matches!(&*o.sym, "exports" | "module"));
    plain.then(|| Some((m.clone(), a.right.as_ident()?.clone())))?
}

struct Lift {
    count: HashMap<String, usize>,
    given: HashSet<String>,
}

impl Lift {
    /// The declaration for the function at the end of `a = b = function () {}`.
    fn of(&mut self, s: &mut ast::Stmt) -> Option<ast::Stmt> {
        let ast::Stmt::Expr(e) = s else { return None };
        let mut a = e.expr.as_mut_assign()?;
        loop {
            if a.op != ast::AssignOp::Assign || !matches!(a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(_))) {
                return None;
            }
            match &*a.right {
                ast::Expr::Assign(_) => a = a.right.as_mut_assign()?,
                ast::Expr::Fn(_) => break,
                _ => return None,
            }
        }
        let f = a.right.as_fn_expr()?;
        let (name, span) = (f.ident.as_ref()?.sym.to_string(), f.function.span);
        let mut asks = Asks { name: &name, found: false, bound: false };
        f.function.visit_with(&mut asks);
        if !asks.found || asks.bound || f.function.is_async || f.function.is_generator {
            return None;
        }
        let mut inside = Count::default();
        f.visit_with(&mut inside);
        let mut ident = f.ident.clone()?;
        let mut function = f.function.clone();
        if KNOWN.contains(&&*name) || self.count.get(&name) != inside.0.get(&name) || self.given.contains(&name) {
            let free = (1..).map(|n| format!("{name}$f{n}")).find(|n| !self.count.contains_key(n) && !self.given.contains(n)).expect("some name is free");
            function.visit_mut_with(&mut Rename(&name, &free));
            ident.sym = free.into();
        }
        self.given.insert(ident.sym.to_string());
        *a.right = ast::Expr::Ident(ast::Ident { span, ..ident.clone() });
        Some(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident, declare: false, function })))
    }
}

impl VisitMut for Lift {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        let mut out: Vec<ast::Stmt> = Vec::with_capacity(all.len());
        let mut names: Vec<(ast::MemberExpr, ast::Ident)> = Vec::new();
        for mut s in all.drain(..) {
            names.iter().for_each(|(m, i)| s.visit_mut_with(&mut Prototypes(m, i)));
            if let Some(f) = self.of(&mut s) {
                out.push(f);
                names.extend(held(&s));
            } else if let Some(a) = s.as_expr().and_then(|e| e.expr.as_assign()) {
                // It holds something else from here on.
                names.retain(|n| !matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if same(m, &n.0)));
            }
            out.push(s);
        }
        *all = out;
    }
    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        all.visit_mut_children_with(self);
        let mut out = Vec::with_capacity(all.len());
        for mut i in all.drain(..) {
            if let ast::ModuleItem::Stmt(s) = &mut i {
                out.extend(self.of(s).map(ast::ModuleItem::Stmt));
            }
            out.push(i);
        }
        *all = out;
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut count = Count::default();
    m.visit_with(&mut count);
    m.visit_mut_with(&mut Lift { count: count.0, given: HashSet::new() });
}
