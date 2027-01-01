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

/// The names that a function declares for all of its body.
fn own_names(params: HashSet<String>, body: &[ast::Stmt]) -> HashSet<String> {
    let mut vars = super::nested::Vars::default();
    body.visit_with(&mut vars);
    params.into_iter().chain(vars.0 .0).chain(super::nested::direct(body)).collect()
}

/// How often each name is declared, and the functions that a class extends. The
/// names of functions in these statements do not count: `Rewrite` leaves those
/// functions alone.
#[derive(Default)]
struct Names {
    /// In a function.
    inner: bool,
    times: HashMap<String, usize>,
    /// How often in `var f = function f() {}`, whose names are one function.
    same: HashMap<String, usize>,
    extended: HashSet<String>,
}

impl Visit for Names {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Fn(f))) = (&d.name, d.init.as_deref().map(super::strip)) {
            if f.ident.as_ref().is_some_and(|own| own.sym == i.id.sym) {
                *self.same.entry(i.id.sym.to_string()).or_default() += 1;
            }
        }
        d.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        if !self.inner {
            *self.times.entry(i.id.sym.to_string()).or_default() += 1;
        }
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        if !self.inner {
            *self.times.entry(p.key.id.sym.to_string()).or_default() += 1;
        }
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if !self.inner {
            *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
        }
        f.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let before = std::mem::replace(&mut self.inner, true);
        f.visit_children_with(self);
        self.inner = before;
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        let before = std::mem::replace(&mut self.inner, true);
        a.visit_children_with(self);
        self.inner = before;
    }
    // A name of only a part of a function.
    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        if self.inner {
            super::nested::direct(&b.stmts).into_iter().for_each(|n| *self.times.entry(n).or_default() += 1);
        }
        b.visit_children_with(self);
    }
    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        if self.inner {
            super::nested::heads(&c.param).into_iter().for_each(|n| *self.times.entry(n).or_default() += 1);
        }
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        if let Some(i) = &f.ident {
            *self.times.entry(i.sym.to_string()).or_default() += 1;
        }
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        if !self.inner {
            *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
        }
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

struct Rewrite(HashSet<String>);

impl Rewrite {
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

impl Rewrite {
    fn without(&mut self, names: HashSet<String>, visit: impl FnOnce(&mut Self)) {
        let hidden: Vec<String> = names.into_iter().filter(|n| self.0.remove(n)).collect();
        visit(self);
        self.0.extend(hidden);
    }
}

impl VisitMut for Rewrite {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let own = own_names(super::nested::heads(&f.params), f.body.as_ref().map_or(&[], |b| &b.stmts));
        self.without(own, |v| f.visit_mut_children_with(v));
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let body = match &*a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => &b.stmts[..],
            _ => &[],
        };
        let own = own_names(super::nested::heads(&a.params), body);
        self.without(own, |v| a.visit_mut_children_with(v));
    }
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
        if let ast::Expr::Call(c) = e {
            // `util.inherits(F, Q)`
            let inherits = ["util", "%util"].iter().any(|u| super::is_member(&c.callee, u, "inherits"));
            if let (true, [f, q]) = (inherits, &c.args[..]) {
                if self.is(&f.expr) {
                    let of = |of: &ast::Expr, name: &str| ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
                    let named = ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(of(&f.expr, "super_"))), right: q.expr.clone() };
                    let set = ast::Callee::Expr(Box::new(ast::Expr::Member(of(&super::records::ident("Object", span), "setPrototypeOf"))));
                    let args = [&f.expr, &q.expr].map(|x| super::records::arg(ast::Expr::Member(of(x, "prototype")))).to_vec();
                    let set = ast::Expr::Call(ast::CallExpr { span, callee: set, args, ..Default::default() });
                    *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(ast::Expr::Assign(named)), Box::new(set)] })) });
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
/// `more`: others that are open.
fn found(lists: &[&[ast::Stmt]], nested: bool, outside: &HashSet<String>, (more, not): (HashSet<String>, HashSet<String>)) -> HashSet<String> {
    let all = || lists.iter().flat_map(|l| l.iter());
    let mut find = Find { found: HashSet::new(), created: Vec::new(), outside, inner: false, nested };
    all().for_each(|s| s.visit_with(&mut find));
    let mut open = find.found;
    let has_more = !more.is_empty();
    open.extend(more);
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
    let can = |f: &str| functions.contains(f) && names.times.get(f) == Some(&(1 + if has_more { names.same.get(f).copied().unwrap_or(0) } else { 0 })) && !names.extended.contains(f) && !not.contains(f);
    open.retain(|f| can(f));
    // What extends one of them.
    loop {
        let mut more: Vec<String> = all().filter_map(parent_said).filter(|(p, q)| open.contains(q) && !open.contains(p) && can(p)).map(|(p, _)| p).collect();
        if has_more {
            // What they extend is called with their `this`.
            more.extend(all().filter_map(parent_said).filter(|(p, q)| open.contains(p) && !open.contains(q) && can(q)).map(|(_, q)| q));
        }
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
                let open = found(&[&b.stmts], true, &v.0, Default::default());
                if !open.is_empty() {
                    b.stmts.visit_mut_with(&mut Rewrite(open.clone()));
                }
                v.0.extend(literals(b.stmts.iter()));
                b.visit_mut_children_with(v);
            });
        }
    }
    // Not those of the file: `F.prototype = P` in a function of it gives every
    // `F` that the function makes the same object.
    module.visit_mut_with(&mut Bodies(HashSet::new()));
}

/// What a function says of functions in it, also in its blocks, but not in
/// other functions.
struct Within<'g> {
    /// What only the running program knows: parameters, and variables with what
    /// something gives.
    given: &'g mut HashSet<String>,
    /// Functions, with whether they call one of those with their `this`.
    functions: HashMap<String, bool>,
    /// Those with a prototype that something looks at.
    asked: HashSet<String>,
    /// `F` of `F.prototype = Object.create(q.prototype)` for such a `q`.
    created: HashSet<String>,
}

impl Within<'_> {
    fn calls(&self, f: &ast::Function) -> bool {
        self.given.iter().any(|q| {
            let mut calls = CallsWithThis(q, false);
            f.body.visit_with(&mut calls);
            calls.1
        })
    }
}

impl Visit for Within<'_> {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        if let Some((i, f)) = function(s) {
            let calls = self.calls(f);
            self.functions.insert(i.sym.to_string(), calls);
        }
        s.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(e)) = (&d.name, d.init.as_deref()) {
            let known = match super::strip(e) {
                ast::Expr::Ident(from) => !self.given.contains(&*from.sym),
                ast::Expr::Call(c) => !matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()),
                _ => true,
            };
            if !known {
                self.given.insert(i.id.sym.to_string());
            }
        }
        d.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.asked.extend(prototype(&ast::Expr::Member(m.clone())).map(str::to_string));
        m.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            let to = ast::Expr::Member(m.clone());
            let from = match super::strip(&a.right) {
                ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") && c.args.len() == 1 => prototype(super::strip(&c.args[0].expr)),
                _ => None,
            };
            if let (Some(f), true) = (prototype(&to), from.is_some_and(|q| self.given.contains(q))) {
                self.created.insert(f.to_string());
            }
        }
        a.visit_children_with(self);
    }
}

/// Functions in functions whose parent only the running program knows:
/// `function make(P) { function F(x) { P.call(this, x); } F.prototype =
/// Object.create(P.prototype); .. return F; }`. Those that `factories.rs` and
/// `proto_helpers.rs` could copy to where they are called are gone by now.
pub(super) fn with_given_parents(module: &mut ast::Module) {
    struct Bodies(HashSet<String>);
    impl VisitMut for Bodies {
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            // `(function (P) { ... })(Base)` runs here, so `P` is `Base`.
            let ast::Callee::Expr(f) = &mut c.callee else { return c.visit_mut_children_with(self) };
            let mut f = &mut **f;
            while let ast::Expr::Paren(p) = f {
                f = &mut p.expr;
            }
            let ast::Expr::Fn(f) = f else { return c.visit_mut_children_with(self) };
            let before = self.0.clone();
            for (i, p) in f.function.params.iter().enumerate() {
                let given = matches!(c.args.get(i).map(|a| super::strip(&a.expr)), Some(ast::Expr::Ident(a)) if before.contains(&*a.sym));
                for n in super::nested::heads(&p.pat) {
                    if given {
                        self.0.insert(n);
                    } else {
                        self.0.remove(&n);
                    }
                }
            }
            f.function.visit_mut_children_with(self);
            self.0 = before;
            c.args.visit_mut_with(self);
        }
        fn visit_mut_function(&mut self, f: &mut ast::Function) {
            let before = self.0.clone();
            self.0.extend(super::nested::heads(&f.params));
            f.visit_mut_children_with(self);
            self.0 = before;
        }
        fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
            let before = self.0.clone();
            self.0.extend(super::nested::heads(&a.params));
            a.visit_mut_children_with(self);
            self.0 = before;
        }
        fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
            for n in super::nested::direct(b.stmts.iter()) {
                self.0.remove(&n);
            }
            let mut within = Within { given: &mut self.0, functions: HashMap::new(), asked: HashSet::new(), created: HashSet::new() };
            // Functions can come before the variables that they use.
            b.stmts.visit_with(&mut within);
            b.stmts.visit_with(&mut within);
            let Within { functions, asked, created, .. } = within;
            let mut open: HashSet<String> = functions.into_iter().filter(|(f, calls)| created.contains(f) || *calls && asked.contains(f)).map(|(f, _)| f).collect();
            if !open.is_empty() {
                let mut names = Names::default();
                b.stmts.visit_with(&mut names);
                open.retain(|f| names.times.get(f) == Some(&(1 + names.same.get(f).copied().unwrap_or(0))) && !names.extended.contains(f));
                b.stmts.visit_mut_with(&mut Rewrite(open.clone()));
            }
            b.visit_mut_children_with(self);
        }
    }
    module.visit_mut_with(&mut Bodies(HashSet::new()));
}

/// In a program with functions of `with_given_parents`: the functions with
/// prototypes that are values, as they can be such a parent, and those that
/// have to stay classes.
fn parents(files: &[Vec<ast::Stmt>]) -> (HashSet<String>, HashSet<String>) {
    /// Whether something creates the prototype of one of its functions.
    struct Given(bool);
    impl Visit for Given {
        fn visit_function(&mut self, f: &ast::Function) {
            struct Creates(bool);
            impl Visit for Creates {
                fn visit_call_expr(&mut self, c: &ast::CallExpr) {
                    self.0 |= matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__giveProto")) && matches!(c.args.get(1).map(|a| super::strip(&a.expr)), Some(ast::Expr::Call(c)) if super::is_member(&c.callee, "Object", "create") && c.args.first().is_some_and(|a| prototype(super::strip(&a.expr)).is_some()));
                    c.visit_children_with(self);
                }
            }
            let mut creates = Creates(false);
            f.body.visit_with(&mut creates);
            self.0 |= creates.0;
        }
    }
    #[derive(Default)]
    struct Values {
        found: HashSet<String>,
        /// Whether `Object.setPrototypeOf(c, p)` gives one the static members of
        /// another one.
        sets: bool,
        /// Two or more given to one call: `inherits(B, A)`. If that does so,
        /// they have to be classes.
        pairs: HashSet<String>,
    }
    impl Visit for Values {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            let names: Vec<String> = c.args.iter().filter_map(|a| super::strip(&a.expr).as_ident()).map(|i| i.sym.to_string()).collect();
            if super::is_member(&c.callee, "Object", "setPrototypeOf") {
                self.sets |= names.len() == 2;
            } else if names.len() > 1 {
                self.pairs.extend(names);
            }
            c.visit_children_with(self);
        }
        fn visit_expr(&mut self, e: &ast::Expr) {
            match e {
                ast::Expr::Ident(i) => _ = self.found.insert(i.sym.to_string()),
                ast::Expr::New(n) if n.callee.is_ident() => n.args.visit_with(self),
                ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.right.is_ident() => b.left.visit_with(self),
                ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) => c.args.visit_with(self),
                _ => e.visit_children_with(self),
            }
        }
        // `inherits(F, Q)`
        fn visit_stmt(&mut self, s: &ast::Stmt) {
            let set = matches!(s, ast::Stmt::Expr(e) if matches!(super::strip(&e.expr), ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "setPrototypeOf")));
            // Node's own `util.inherits` leaves static members alone.
            let calls = matches!(s, ast::Stmt::Expr(e) if matches!(super::strip(&e.expr), ast::Expr::Call(c) if !super::is_member(&c.callee, "%util", "inherits")));
            match parent_said(s) {
                Some(_) if set => {
                    let ast::Stmt::Expr(e) = s else { return };
                    let ast::Expr::Call(c) = super::strip(&e.expr) else { return };
                    self.sets |= c.args.iter().all(|a| super::strip(&a.expr).is_ident());
                }
                Some((f, q)) if calls => self.pairs.extend([f, q]),
                Some(_) => {}
                None => s.visit_children_with(self),
            }
        }
        // `F.prototype.constructor = F` and `F.prototype = { constructor: F }`
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            let to = matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") && prototype(super::strip(&m.obj)).is_some());
            a.left.visit_with(self);
            if !(to && super::strip(&a.right).is_ident()) {
                a.right.visit_with(self);
            }
        }
        fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
            if !(matches!(&p.key, ast::PropName::Ident(k) if &*k.sym == "constructor") && super::strip(&p.value).is_ident()) {
                p.visit_children_with(self);
            }
        }
        // Also where something is stored.
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            if m.obj.is_ident() {
                m.prop.visit_with(self);
            } else {
                m.visit_children_with(self);
            }
        }
        fn visit_prop(&mut self, p: &ast::Prop) {
            if let ast::Prop::Shorthand(i) = p {
                self.found.insert(i.sym.to_string());
            }
            p.visit_children_with(self);
        }
    }
    let mut given = Given(false);
    files.iter().for_each(|f| f.visit_with(&mut given));
    if !given.0 {
        return Default::default();
    }
    let mut values = Values::default();
    files.iter().for_each(|f| f.visit_with(&mut values));
    let mut asked = HashSet::new();
    let mut within = HashSet::new();
    let mut all = Within { given: &mut within, functions: HashMap::new(), asked: HashSet::new(), created: HashSet::new() };
    files.iter().for_each(|f| f.visit_with(&mut all));
    asked.extend(all.asked);
    let more = all.functions.into_keys().filter(|f| values.found.contains(f) && asked.contains(f)).collect();
    (more, if values.sets { values.pairs } else { HashSet::new() })
}

/// Those that files declare.
pub(super) fn in_files(files: &mut [Vec<ast::Stmt>]) {
    let more = parents(files);
    let open = found(&files.iter().map(|f| &f[..]).collect::<Vec<_>>(), false, &HashSet::new(), more);
    if !open.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Rewrite(open.clone())));
    }
}

/// Whether the files have such a function already.
pub(super) fn marked(files: &[Vec<ast::Stmt>]) -> bool {
    struct Marked(bool);
    impl Visit for Marked {
        fn visit_str(&mut self, s: &ast::Str) {
            self.0 |= &*s.value.to_string_lossy() == OPEN;
        }
    }
    let mut found = Marked(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// Whether a program has such functions, or changes the prototype of a function
/// that it is given: `function def(f, m) { for (k in m) f.prototype[k] = m[k]; }`.
pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    struct Asks {
        any: bool,
        /// The parameters of the functions around.
        given: HashSet<String>,
        /// Variables with the prototype of one of these.
        held: HashSet<String>,
        /// Variables with what a function gives that is given another one.
        made: HashSet<String>,
    }
    impl Asks {
        fn prototype(&self, e: &ast::Expr) -> bool {
            let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(e) else { return false };
            // `this.rs` can have given `this` a name.
            &*p.sym == "prototype" && (obj.is_this() || matches!(super::strip(obj), ast::Expr::Ident(i) if self.given.contains(&*i.sym) || i.sym.contains("%this")) || matches!(super::strip(obj), ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__takeThis"))))
        }
        fn with(&mut self, params: Vec<String>, visit: impl FnOnce(&mut Self)) {
            let before = self.given.clone();
            self.given.extend(params);
            visit(self);
            self.given = before;
        }
    }
    impl Visit for Asks {
        fn visit_str(&mut self, s: &ast::Str) {
            self.any |= &*s.value.to_string_lossy() == OPEN;
        }
        fn visit_function(&mut self, f: &ast::Function) {
            self.with(super::nested::heads(&f.params).into_iter().collect(), |v| f.visit_children_with(v));
        }
        fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
            self.with(super::nested::heads(&a.params).into_iter().collect(), |v| a.visit_children_with(v));
        }
        fn visit_class(&mut self, _: &ast::Class) {}
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(p), Some(e)) = (&d.name, d.init.as_deref()) {
                if self.prototype(e) {
                    self.held.insert(p.id.sym.to_string());
                }
                // `const F = def(function () { ... })`
                if matches!(super::strip(e), ast::Expr::Call(c) if c.args.iter().any(|a| matches!(super::strip(&a.expr), ast::Expr::Fn(_)))) {
                    self.given.insert(p.id.sym.to_string());
                    self.made.insert(p.id.sym.to_string());
                }
            }
            d.visit_children_with(self);
        }
        fn visit_new_expr(&mut self, n: &ast::NewExpr) {
            self.any |= matches!(super::strip(&n.callee), ast::Expr::Ident(i) if self.made.contains(&*i.sym));
            n.visit_children_with(self);
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                // `p.prototype = q.prototype` only gives a class another name.
                self.any |= a.op == ast::AssignOp::Assign && self.prototype(&ast::Expr::Member(m.clone())) && prototype(super::strip(&a.right)).is_none();
                self.any |= self.prototype(&m.obj) || matches!(super::strip(&m.obj), ast::Expr::Ident(i) if self.held.contains(&*i.sym));
            }
            a.visit_children_with(self);
        }
    }
    let mut a = Asks { any: false, given: HashSet::new(), held: HashSet::new(), made: HashSet::new() };
    files.iter().for_each(|f| f.visit_with(&mut a));
    a.any
}

/// Leaves a statement that `any` finds, before others change what it looks at.
pub(super) fn mark(files: &mut [Vec<ast::Stmt>]) {
    if any(files) {
        let span = swc_common::DUMMY_SP;
        files[0].insert(0, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(text(OPEN, span)) }));
    }
}

/// `Object.create(p.prototype)` for a parameter `p` in such a program: the
/// prototype is one that the function has when this runs.
pub(super) fn creates(files: &mut [Vec<ast::Stmt>]) {
    struct Given(HashSet<String>);
    impl Given {
        fn with(&mut self, params: Vec<String>, visit: impl FnOnce(&mut Self)) {
            let before = self.0.clone();
            self.0.extend(params);
            visit(self);
            self.0 = before;
        }
    }
    impl VisitMut for Given {
        fn visit_mut_function(&mut self, f: &mut ast::Function) {
            self.with(super::nested::heads(&f.params).into_iter().collect(), |v| f.visit_mut_children_with(v));
        }
        fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
            self.with(super::nested::heads(&a.params).into_iter().collect(), |v| a.visit_mut_children_with(v));
        }
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            c.visit_mut_children_with(self);
            if !super::is_member(&c.callee, "Object", "create") {
                return;
            }
            let Some(a) = c.args.first_mut() else { return };
            if let Some(p) = prototype(super::strip(&a.expr)).filter(|p| self.0.contains(*p)) {
                let span = a.expr.span();
                a.expr = Box::new(call("__givenPrototype", vec![super::records::ident(p, span)], span));
            }
        }
    }
    if any(files) {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Given(HashSet::new())));
    }
}

/// `var B = make(); B.prototype = Object.create(B.prototype);`, where `make`
/// gives a function that it made: what `B` holds gets another prototype.
pub(super) fn of_values(module: &mut ast::Module) {
    #[derive(Default)]
    struct Found {
        times: HashMap<String, usize>,
        called: HashSet<String>,
        given: HashSet<String>,
    }
    impl Visit for Found {
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(i), Some(ast::Expr::Call(_))) = (&d.name, d.init.as_deref().map(super::strip)) {
                self.called.insert(i.id.sym.to_string());
            }
            d.visit_children_with(self);
        }
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            *self.times.entry(i.id.sym.to_string()).or_default() += 1;
        }
        fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
            *self.times.entry(p.key.id.sym.to_string()).or_default() += 1;
            p.visit_children_with(self);
        }
        fn visit_decl(&mut self, d: &ast::Decl) {
            let name = match d {
                ast::Decl::Fn(f) => Some(&f.ident),
                ast::Decl::Class(c) => Some(&c.ident),
                _ => None,
            };
            name.into_iter().for_each(|i| *self.times.entry(i.sym.to_string()).or_default() += 1);
            d.visit_children_with(self);
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => {
                    self.given.extend(prototype(&ast::Expr::Member(m.clone())).map(str::to_string));
                }
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => *self.times.entry(i.id.sym.to_string()).or_default() += 1,
                _ => {}
            }
            a.visit_children_with(self);
        }
    }
    struct Given(HashSet<String>);
    impl Given {
        fn of(&self, e: &ast::Expr) -> Option<ast::Expr> {
            let ast::Expr::Member(m) = super::strip(e) else { return None };
            prototype(super::strip(e)).filter(|n| self.0.contains(*n)).map(|_| (*m.obj).clone())
        }
    }
    impl VisitMut for Given {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let span = e.span();
            match e {
                ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
                    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return };
                    let Some(f) = self.of(&ast::Expr::Member(m.clone())) else { return };
                    *e = call("__giveProtoTo", vec![f, (*a.right).clone()], span);
                }
                // `Object.create(B.prototype)`
                ast::Expr::Call(c) => {
                    for a in &mut c.args {
                        if let Some(f) = self.of(&a.expr) {
                            a.expr = Box::new(call("__protoIn", vec![f], span));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fn within(n: &mut (impl VisitWith<Found> + VisitMutWith<Given>)) {
        let mut found = Found::default();
        n.visit_with(&mut found);
        let Found { times, called, given } = found;
        let values: HashSet<String> = given.into_iter().filter(|n| called.contains(n) && times.get(n) == Some(&1)).collect();
        if !values.is_empty() {
            n.visit_mut_with(&mut Given(values));
        }
    }
    struct Bodies;
    impl VisitMut for Bodies {
        fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
            b.visit_mut_children_with(self);
            within(b);
        }
    }
    module.visit_mut_with(&mut Bodies);
    within(module);
}
