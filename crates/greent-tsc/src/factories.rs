//! Functions that make a class and are called once, but that name themselves
//! too, as in big.js:
//!
//! ```js
//! function make() { function Big(n) { if (n === undefined) return make(); ... } Big.prototype = P; return Big; }
//! Big = make();
//! ```
//!
//! Such a class uses variables of its function, and a class in a function
//! that runs again is another class. What the function does goes to where it
//! is called, and calling it again throws.

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{direct, Global};

/// What the names of a function's variables end with outside of it.
const OUT: &str = "$made";

/// How often `name` is used as a variable.
struct Count<'n>(&'n str, usize);

impl Visit for Count<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 += (*i.sym == *self.0) as usize;
    }
}

fn count(n: &impl for<'n> VisitWith<Count<'n>>, name: &str) -> usize {
    let mut c = Count(name, 0);
    n.visit_with(&mut c);
    c.1
}

/// The same for all names at once.
#[derive(Default)]
struct Counts(HashMap<String, usize>);

impl Visit for Counts {
    fn visit_ident(&mut self, i: &ast::Ident) {
        match self.0.get_mut(&*i.sym) {
            Some(n) => *n += 1,
            None => drop(self.0.insert(i.sym.to_string(), 1)),
        }
    }
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

fn is_name(e: &ast::Expr, name: &str) -> bool {
    matches!(super::strip(e), ast::Expr::Ident(i) if *i.sym == *name)
}

/// Whether `e` is a call `name(...)`.
fn is_call(e: &ast::Expr, name: &str) -> bool {
    matches!(super::strip(e), ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if args.iter().all(|a| a.spread.is_none()) && is_name(f, name))
}

/// Whether `called` finds something.
fn calls(s: &ast::Stmt, name: &str) -> bool {
    match s {
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && is_call(&a.right, name)),
        ast::Stmt::Decl(ast::Decl::Var(v)) => matches!(&v.decls[..], [ast::VarDeclarator { init: Some(e), .. }] if is_call(e, name)),
        _ => false,
    }
}

/// The place in statement `s` of a call `name(...)`, whose value it stores in a
/// variable.
fn called<'s>(s: &'s mut ast::Stmt, name: &str) -> Option<&'s mut Box<ast::Expr>> {
    let is = |e: &ast::Expr| is_call(e, name);
    match s {
        ast::Stmt::Expr(e) => match &mut *e.expr {
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && is(&a.right) => Some(&mut a.right),
            _ => None,
        },
        ast::Stmt::Decl(ast::Decl::Var(v)) => match &mut v.decls[..] {
            [ast::VarDeclarator { init: Some(e), .. }] if is(e) => Some(e),
            _ => None,
        },
        _ => None,
    }
}

/// `v.prototype.constructor = v;`
fn itself(s: &ast::Stmt, v: &str) -> bool {
    let ast::Stmt::Expr(e) = s else { return false };
    let ast::Expr::Assign(a) = &*e.expr else { return false };
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return false };
    let named = |m: &ast::MemberExpr, name: &str| matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == name);
    a.op == ast::AssignOp::Assign && is_name(&a.right, v) && named(m, "constructor") && matches!(&*m.obj, ast::Expr::Member(p) if named(p, "prototype") && is_name(&p.obj, v))
}

/// The `this` of a function that is called without an object in strict code.
struct NoThis;

impl VisitMut for NoThis {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => *e = ident("undefined", t.span),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

fn strict(stmts: &[ast::Stmt]) -> bool {
    stmts.iter().map_while(|s| s.as_expr()?.expr.as_lit()?.as_str()).any(|s| s.value == *"use strict")
}

/// Whether statements return, or use an `arguments` of their own, or a `this`
/// that is not `undefined`.
#[derive(Default)]
struct Own(bool, bool);

impl Visit for Own {
    fn visit_return_stmt(&mut self, _: &ast::ReturnStmt) {
        self.0 = true;
    }
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 |= !self.1;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// What function `f` does, and the function that it returns.
fn makes(f: &ast::FnDecl, strict: bool) -> Option<(&[ast::Stmt], &str)> {
    let g = &f.function;
    if g.is_async || g.is_generator || !g.params.iter().all(|p| p.pat.is_ident()) {
        return None;
    }
    let (last, body) = g.body.as_ref()?.stmts.split_last()?;
    let ast::Stmt::Return(ast::ReturnStmt { arg: Some(back), .. }) = last else { return None };
    let ast::Expr::Ident(back) = super::strip(back) else { return None };
    let has = body.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if f.ident.sym == back.sym));
    let mut own = Own(false, strict);
    body.iter().for_each(|s| s.visit_with(&mut own));
    (has && !own.0 && body.iter().any(|s| count(s, &f.ident.sym) > 0)).then_some((body, &*back.sym))
}

/// `P` in `F.prototype = P;`
fn shared<'s>(s: &'s ast::Stmt, f: &str) -> Option<&'s str> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(a) = &*e.expr else { return None };
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
    let ast::Expr::Ident(p) = &*a.right else { return None };
    (a.op == ast::AssignOp::Assign && is_name(&m.obj, f) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")).then_some(&*p.sym)
}

/// `P` as `F.prototype`.
struct Prototype<'n> {
    p: &'n str,
    class: &'n str,
}

impl VisitMut for Prototype<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if *i.sym == *self.p {
                let span = i.span;
                *e = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(self.class, span)), prop: ast::MemberProp::Ident(ast::IdentName::new("prototype".into(), span)) });
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.p {
                let mut value = ast::Expr::Ident(i.clone());
                self.visit_mut_expr(&mut value);
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span)), value: Box::new(value) });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
}

/// The object in `var name = { ... }` of `stmts`, which goes. Its values are
/// names or literals, so that it does not matter when they are read.
fn take_object(stmts: &mut [ast::Stmt], name: &str) -> Option<ast::ObjectLit> {
    for s in stmts {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
        let plain = |p: &ast::PropOrSpread| {
            let ast::PropOrSpread::Prop(p) = p else { return false };
            matches!(&**p, ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(_), value }) if value.is_ident() || value.is_lit())
        };
        let is = |d: &ast::VarDeclarator| matches!((&d.name, d.init.as_deref()), (ast::Pat::Ident(i), Some(ast::Expr::Object(o))) if *i.id.sym == *name && o.props.iter().all(plain));
        if let Some(at) = v.decls.iter().position(is) {
            let found = v.decls.remove(at).init.and_then(|e| e.object());
            if v.decls.is_empty() {
                *s = ast::Stmt::Empty(ast::EmptyStmt { span: v.span });
            }
            return found;
        }
    }
    None
}

/// `class.prototype.k = v` for what is in an object.
fn stores(o: ast::ObjectLit, class: &str) -> Vec<ast::Stmt> {
    let member = |obj, name: ast::IdentName| ast::MemberExpr { span: name.span, obj: Box::new(obj), prop: ast::MemberProp::Ident(name) };
    let one = |p: ast::PropOrSpread| {
        let ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(key), value }) = *p.prop()? else { return None };
        let span = key.span;
        let prototype = member(ident(class, span), ast::IdentName::new("prototype".into(), span));
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member(ast::Expr::Member(prototype), key)));
        let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value }));
        Some(ast::Stmt::Expr(ast::ExprStmt { span, expr }))
    };
    o.props.into_iter().filter_map(one).collect()
}

#[derive(Default)]
struct Factories {
    /// The new names of functions, with those that they had.
    names: Vec<(String, String)>,
    strict: bool,
}

impl Factories {
    fn open(&mut self, stmts: &mut Vec<ast::Stmt>) -> Option<()> {
        // Made only for a function that may be one.
        let mut counts: Option<Counts> = None;
        let (at, to) = stmts.iter().enumerate().find_map(|(at, s)| {
            let ast::Stmt::Decl(ast::Decl::Fn(f)) = s else { return None };
            let (body, _) = makes(f, self.strict)?;
            // `new` makes plain objects with these, as often as they are made.
            if body.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if super::open_functions::is_open(&f.function))) {
                return None;
            }
            let to = stmts.iter().position(|s| calls(s, &f.ident.sym))?;
            let counts = counts.get_or_insert_with(|| {
                let mut c = Counts::default();
                stmts.visit_with(&mut c);
                c
            });
            let all = counts.0.get(&*f.ident.sym).copied().unwrap_or(0);
            (all == count(s, &f.ident.sym) + 1).then_some((at, to))
        })?;
        let declared = direct(stmts.iter());
        let ast::Stmt::Decl(ast::Decl::Fn(f)) = &stmts[at] else { return None };
        let f = f.clone();
        let (body, back) = makes(&f, self.strict)?;
        let mut body: Vec<ast::Stmt> = body.iter().filter(|s| !matches!(s, ast::Stmt::Expr(e) if e.expr.is_lit())).cloned().collect();
        body.visit_mut_with(&mut NoThis);
        let span = f.function.span;
        let mut own: HashSet<String> = direct(body.iter());
        let args = match called(&mut stmts[to].clone(), &f.ident.sym).map(|e| super::strip(e).clone()) {
            Some(ast::Expr::Call(c)) => c.args,
            _ => return None,
        };
        if args.len() > f.function.params.len() || args.iter().any(|a| !a.expr.is_ident() && !a.expr.is_lit()) {
            return None;
        }
        let mut given = Vec::new();
        for (at, p) in f.function.params.iter().enumerate().rev() {
            let ast::Pat::Ident(i) = &p.pat else { return None };
            if own.insert(i.id.sym.to_string()) {
                let mut name = i.clone();
                name.id.sym = format!("{}{OUT}", i.id.sym).into();
                let d = ast::VarDeclarator { span: i.id.span, name: ast::Pat::Ident(name), init: args.get(at).map(|a| a.expr.clone()), definite: false };
                given.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: i.id.span, kind: ast::VarDeclKind::Var, decls: vec![d], ..Default::default() }))));
            }
        }
        let own_names: Vec<(String, String)> = own.iter().map(|name| (format!("{name}{OUT}"), name.clone())).collect();
        if own_names.iter().any(|(new, _)| declared.contains(new)) {
            return None;
        }
        let mut renames = Global::all(own_names.iter().map(|(new, name)| (&**name, &**new)));
        body.iter_mut().for_each(|s| s.visit_mut_with(&mut renames));
        self.names.extend(own_names);
        body.splice(0..0, given);
        let class = format!("{back}{OUT}");
        let mut all = std::mem::take(stmts);
        *called(&mut all[to], &f.ident.sym).expect("it was there") = Box::new(ident(&class, span));
        // `V.prototype.constructor = V` for the variable that holds the class,
        // which is so already.
        let holder = match &all[to] {
            ast::Stmt::Expr(e) => e.expr.as_assign().and_then(|a| Some(a.left.as_simple()?.as_ident()?.id.sym.to_string())),
            _ => None,
        };
        if let Some(name) = holder {
            for s in &mut all[to + 1..] {
                if itself(s, &name) {
                    *s = ast::Stmt::Empty(ast::EmptyStmt { span });
                }
            }
        }
        // Calling it again would make another class.
        let ast::Stmt::Decl(ast::Decl::Fn(again)) = &mut all[at] else { unreachable!("it is one") };
        let text = super::records::text(&f.ident.sym, span);
        let fails = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(super::this::call("__noOtherClass", vec![text], span))) });
        again.function.params.clear();
        again.function.body.as_mut()?.stmts = vec![fails];
        // A prototype that is an object outside.
        let p = body.iter().enumerate().find_map(|(i, s)| Some((i, shared(s, &class)?.to_string())));
        if let Some((i, p)) = p.filter(|(_, p)| !super::nested::changes(&all, p) && !own.contains(p)) {
            if let Some(o) = take_object(&mut all, &p) {
                body.splice(i..=i, stores(o, &class));
                let mut named = Prototype { p: &p, class: &class };
                all.iter_mut().chain(&mut body).for_each(|s| s.visit_mut_with(&mut named));
            }
        }
        let rest = all.split_off(to);
        stmts.extend(all);
        stmts.extend(body);
        stmts.extend(rest);
        Some(())
    }
}

impl VisitMut for Factories {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let around = self.strict;
        self.strict |= strict(stmts);
        stmts.visit_mut_children_with(self);
        while self.open(stmts).is_some() {}
        self.strict = around;
    }
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        let first: Vec<ast::Stmt> = m.body.iter().map_while(|i| i.as_stmt().filter(|s| s.is_expr()).cloned()).collect();
        self.strict = strict(&first);
        m.visit_mut_children_with(self);
        if m.body.iter().all(|i| i.is_stmt()) {
            let mut stmts: Vec<ast::Stmt> = std::mem::take(&mut m.body).into_iter().map(ast::ModuleItem::expect_stmt).collect();
            while self.open(&mut stmts).is_some() {}
            m.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
        }
    }
}

/// Classes in functions that extend what a variable of the function holds:
/// `function defaults(m) { return class extends m.Matcher { ... }; }`. It is
/// only known when the program runs, so what makes the class throws.
#[derive(Default)]
struct Unknown {
    /// The variables of the functions around.
    locals: Vec<HashSet<String>>,
}

impl Unknown {
    fn within(&mut self, params: HashSet<String>, body: &mut impl VisitMutWith<Self>) {
        self.locals.push(params);
        body.visit_mut_children_with(self);
        self.locals.pop();
    }
}

impl VisitMut for Unknown {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(super::nested::heads(&f.params), f);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        self.within(super::nested::heads(&f.params), f);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let own = direct(stmts.iter());
        if let Some(l) = self.locals.last_mut() {
            l.extend(own);
        }
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Class(c) = e else { return };
        let Some(ast::Expr::Member(m)) = c.class.super_class.as_deref().map(super::strip) else { return };
        if !matches!(&*m.obj, ast::Expr::Ident(i) if self.locals.iter().any(|l| l.contains(&*i.sym))) {
            return;
        }
        let of = match (&*m.obj, &m.prop) {
            (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) => format!("a class that extends `{}.{}`", o.sym, p.sym),
            _ => "this function".to_string(),
        };
        let name = c.ident.as_ref().map_or(of, |i| i.sym.to_string());
        *e = super::this::call("__noOtherClass", vec![super::records::text(&name, c.class.span)], c.class.span);
    }
}

/// Gives the new names of functions, with those that they had.
pub(super) fn rewrite(m: &mut ast::Module) -> Vec<(String, String)> {
    let mut all = Factories::default();
    m.visit_mut_with(&mut all);
    m.visit_mut_with(&mut Unknown::default());
    all.names
}
