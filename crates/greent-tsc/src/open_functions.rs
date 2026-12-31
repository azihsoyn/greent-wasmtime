//! Functions of JavaScript that `new` is called for and that are no classes,
//! because what their `prototype` is, or has, is only known as the program
//! runs: `F.prototype = given;`, or `install(F.prototype)` in a function.
//! `new F(x)` makes a plain object whose prototype is that object
//! (`set_protos.rs`) and calls `F` with it as `this`. The library's part are
//! the lines that start with `//%5 `.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{prototypes::{function, parent_said, prototype, says_any}, records::text, this::call};

/// What such a function starts with, so that nothing makes a class of it.
pub(super) const OPEN: &str = "%open";

pub(super) fn is_open(f: &ast::Function) -> bool {
    f.body.as_ref().and_then(|b| b.stmts.first()).is_some_and(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(s)) if &*s.value.to_string_lossy() == OPEN)))
}

/// How often each name is declared, and the functions that a class extends.
#[derive(Default)]
struct Names {
    times: HashMap<String, usize>,
    extended: HashSet<String>,
}

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.times.entry(i.id.sym.to_string()).or_default() += 1;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        *self.times.entry(p.key.id.sym.to_string()).or_default() += 1;
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
        f.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        if let Some(i) = &f.ident {
            *self.times.entry(i.sym.to_string()).or_default() += 1;
        }
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
        c.visit_children_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.extended.extend(c.super_class.as_deref().and_then(|e| super::strip(e).as_ident()).map(|i| i.sym.to_string()));
        c.visit_children_with(self);
    }
}

/// The functions whose prototypes are given or used in such ways.
struct Find<'o> {
    found: HashSet<String>,
    /// `F` and `Q` of `F.prototype = Object.create(Q.prototype)`.
    created: Vec<(String, String)>,
    /// Variables around with an object literal, which `prototypes.rs` and
    /// `factories.rs` know as a prototype.
    outside: &'o HashSet<String>,
    /// In the functions of a function: any use of the prototype as a value.
    inner: bool,
    /// The statements are those of a function.
    nested: bool,
}

impl Find<'_> {
    fn value(&mut self, e: &ast::Expr) {
        self.found.extend(prototype(super::strip(e)).map(str::to_string));
    }
    fn inside(&mut self, visit: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.inner, self.nested);
        visit(self);
        self.inner = before;
    }
}

impl Visit for Find<'_> {
    fn visit_function(&mut self, f: &ast::Function) {
        self.inside(|v| f.visit_children_with(v));
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.inside(|v| a.visit_children_with(v));
    }
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        if !says_any(s) {
            s.visit_children_with(self);
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            // `P.prototype = Q.prototype` only gives the class another name.
            let given = super::strip(&a.right);
            let of = match given {
                ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") && c.args.len() == 1 => prototype(super::strip(&c.args[0].expr)),
                _ => None,
            };
            let to = ast::Expr::Member(m.clone());
            let f = prototype(&to);
            if let (Some(f), Some(q)) = (f, of) {
                self.created.push((f.to_string(), q.to_string()));
            } else if prototype(given).is_none() && !matches!(given, ast::Expr::Ident(i) if self.outside.contains(&*i.sym)) {
                self.value(&ast::Expr::Member(m.clone()));
            }
        }
        a.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let Some(e) = d.init.as_deref().filter(|_| self.inner) {
            self.value(e);
        }
        d.visit_children_with(self);
    }
    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        if self.inner {
            self.value(&f.right);
        }
        f.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let known = |names: &[&str]| names.iter().any(|n| super::is_member(&c.callee, "Object", n));
        let literal = |n: usize| c.args.get(n).is_some_and(|a| matches!(super::strip(&a.expr), ast::Expr::Lit(_) | ast::Expr::Object(_)));
        let of_object = matches!(&c.callee, ast::Callee::Expr(f) if matches!(super::strip(f), ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Object" | "Reflect"))));
        let open = match () {
            () if known(&["defineProperty"]) => !(literal(1) && literal(2)),
            () if of_object => false,
            // `f(P.prototype)` with a function of the program.
            () => matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()),
        };
        if open && self.nested {
            c.args.iter().take(1).for_each(|a| self.value(&a.expr));
        }
        c.visit_children_with(self);
    }
}

struct Rewrite<'n>(&'n HashSet<String>);

impl Rewrite<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if self.0.contains(&*i.sym))
    }
    fn mark(&self, f: &mut ast::Function) {
        if let Some(b) = f.body.as_mut() {
            let span = b.span;
            b.stmts.insert(0, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(text(OPEN, span)) }));
        }
    }
}

impl VisitMut for Rewrite<'_> {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.visit_mut_children_with(self);
        if self.0.contains(&*f.ident.sym) {
            self.mark(&mut f.function);
        }
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let (ast::Pat::Ident(i), Some(ast::Expr::Fn(f))) = (&d.name, d.init.as_deref_mut()) {
            if self.0.contains(&*i.id.sym) {
                self.mark(&mut f.function);
            }
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if let ast::Expr::Assign(a) = e {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                let given = a.op == ast::AssignOp::Assign && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && self.is(&m.obj);
                if given {
                    let f = (*m.obj).clone();
                    a.right.visit_mut_with(self);
                    *e = call("__giveProto", vec![f, (*a.right).clone()], span);
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::New(n) if self.is(&n.callee) => {
                let elems = n.args.take().unwrap_or_default().into_iter().map(Some).collect();
                *e = call("__construct", vec![(*n.callee).clone(), ast::Expr::Array(ast::ArrayLit { span, elems })], span);
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && self.is(&b.right) => {
                *e = call("__isInstance", vec![(*b.left).clone(), (*b.right).clone()], span);
            }
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && self.is(&m.obj) => {
                *e = call("__ownProto", vec![(*m.obj).clone()], span);
            }
            _ => {}
        }
    }
}

/// Whether `f` ends with `return made;` after `const made = this;`, which a
/// method has no reason for: `new` is called for what `f` is given to.
fn gives_this(f: &ast::Function) -> bool {
    fn is_this(e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::This(_) => true,
            ast::Expr::Cond(c) => is_this(&c.cons) || is_this(&c.alt),
            _ => false,
        }
    }
    let Some(b) = &f.body else { return false };
    let Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(last), .. })) = b.stmts.last() else { return false };
    let ast::Expr::Ident(made) = super::strip(last) else { return false };
    b.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(|d| matches!(&d.name, ast::Pat::Ident(i) if i.id.sym == made.sym) && d.init.as_deref().is_some_and(is_this))))
}

/// Whether there is `.0.call(this, ...)`.
struct CallsWithThis<'q>(&'q str, bool);

impl Visit for CallsWithThis<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.1 |= ["call", "apply"].iter().any(|m| super::is_member(&c.callee, self.0, m)) && c.args.first().is_some_and(|a| a.expr.is_this());
        c.visit_children_with(self);
    }
}

/// The open functions among those that `lists` declare. `nested`: these are
/// the statements of a function.
fn found(lists: &[&[ast::Stmt]], nested: bool, outside: &HashSet<String>) -> HashSet<String> {
    let all = || lists.iter().flat_map(|l| l.iter());
    let mut find = Find { found: HashSet::new(), created: Vec::new(), outside, inner: false, nested };
    all().for_each(|s| s.visit_with(&mut find));
    let mut open = find.found;
    // One that also calls `Q.call(this)` is a class that extends `Q`.
    for (f, q) in find.created {
        let extends = all().filter_map(function).any(|(i, g)| {
            let mut calls = CallsWithThis(&q, false);
            g.visit_children_with(&mut calls);
            *i.sym == *f && calls.1
        });
        if !extends {
            open.insert(f);
        }
    }
    if nested {
        // `return F;` of such a function.
        let returned = |f: &ast::Ident| all().any(|s| matches!(s, ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. }) if matches!(super::strip(e), ast::Expr::Ident(i) if i.sym == f.sym)));
        open.extend(all().filter_map(function).filter(|(i, f)| gives_this(f) && returned(i)).map(|(i, _)| i.sym.to_string()));
    }
    if open.is_empty() {
        return open;
    }
    let mut names = Names::default();
    all().for_each(|s| s.visit_with(&mut names));
    let functions: HashSet<&str> = all().filter_map(function).map(|(i, _)| &*i.sym).collect();
    let can = |f: &str| functions.contains(f) && names.times.get(f) == Some(&1) && !names.extended.contains(f);
    open.retain(|f| can(f));
    // What extends one of them.
    loop {
        let more: Vec<String> = all().filter_map(parent_said).filter(|(p, q)| open.contains(q) && !open.contains(p) && can(p)).map(|(p, _)| p).collect();
        if more.is_empty() {
            return open;
        }
        open.extend(more);
    }
}

/// Those that functions declare in one file.
pub(super) fn in_functions(module: &mut ast::Module) {
    /// The variables around that hold object literals.
    struct Bodies(HashSet<String>);
    impl Bodies {
        fn without(&mut self, names: impl IntoIterator<Item = String>, visit: impl FnOnce(&mut Self)) {
            let before = self.0.clone();
            names.into_iter().for_each(|n| _ = self.0.remove(&n));
            visit(self);
            self.0 = before;
        }
    }
    fn literals<'s>(stmts: impl Iterator<Item = &'s ast::Stmt>) -> Vec<String> {
        let of = |s: &ast::Stmt| match s {
            ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().filter(|d| matches!(d.init.as_deref().map(super::strip), Some(ast::Expr::Object(_)))).filter_map(|d| Some(d.name.as_ident()?.id.sym.to_string())).collect(),
            _ => Vec::new(),
        };
        stmts.flat_map(of).collect()
    }
    impl VisitMut for Bodies {
        fn visit_mut_function(&mut self, f: &mut ast::Function) {
            self.without(super::nested::heads(&f.params), |v| f.visit_mut_children_with(v));
        }
        fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
            self.without(super::nested::heads(&a.params), |v| a.visit_mut_children_with(v));
        }
        fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
            let mut vars = super::nested::Vars::default();
            b.stmts.visit_with(&mut vars);
            let own: Vec<String> = vars.0 .0.into_iter().chain(super::nested::direct(b.stmts.iter())).collect();
            self.without(own, |v| {
                let open = found(&[&b.stmts], true, &v.0);
                if !open.is_empty() {
                    b.stmts.visit_mut_with(&mut Rewrite(&open));
                }
                v.0.extend(literals(b.stmts.iter()));
                b.visit_mut_children_with(v);
            });
        }
    }
    let top = literals(module.body.iter().filter_map(|i| i.as_stmt()));
    module.visit_mut_with(&mut Bodies(top.into_iter().collect()));
}

/// Those that files declare.
pub(super) fn in_files(files: &mut [Vec<ast::Stmt>]) {
    let open = found(&files.iter().map(|f| &f[..]).collect::<Vec<_>>(), false, &HashSet::new());
    if !open.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Rewrite(&open)));
    }
}

/// Whether a program has such functions.
pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_str(&mut self, s: &ast::Str) {
            self.0 |= &*s.value.to_string_lossy() == OPEN;
        }
    }
    let mut a = Asks(false);
    files.iter().for_each(|f| f.visit_with(&mut a));
    a.0
}
