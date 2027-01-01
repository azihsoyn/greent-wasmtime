//! Prototypes that JavaScript fills through a variable, in one long
//! expression, or with functions that are made elsewhere:
//! `var fn = P.prototype; fn.a = function () { ... }, fn.b = fn.c = make(1);`.
//! This writes them as statements that `prototypes.rs` understands.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{by_name::constant, nested, records::ident, strip};

/// What the names start with that this file makes.
const MADE: &str = "%proto";

fn member(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => Some((obj, &p.sym)),
        _ => None,
    }
}

/// `P` in `P.prototype`.
fn prototype(e: &ast::Expr) -> Option<&str> {
    let (of, name) = member(e)?;
    match strip(of) {
        ast::Expr::Ident(i) if name == "prototype" => Some(&i.sym),
        _ => None,
    }
}

/// `P` and `x` in `P.prototype.x`.
fn property(e: &ast::Expr) -> Option<(&str, &str)> {
    let (of, name) = member(e)?;
    Some((prototype(of)?, name))
}

/// `P` in `P.prototype[Symbol.x]` and `P.prototype[Symbol.for("x")]`.
fn symbol_of(e: &ast::Expr) -> Option<&str> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(k), .. }) = e else { return None };
    let is = |e: &ast::Expr| member(e).is_some_and(|(of, _)| matches!(of, ast::Expr::Ident(i) if &*i.sym == "Symbol"));
    let symbol = match strip(&k.expr) {
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) => is(f),
        e => is(e),
    };
    prototype(obj).filter(|_| symbol)
}

fn target(a: &ast::AssignExpr) -> Option<ast::Expr> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => Some(ast::Expr::Member(m.clone())),
        _ => None,
    }
}

pub(super) fn statement(e: ast::Expr) -> ast::Stmt {
    ast::Stmt::Expr(ast::ExprStmt { span: e.span(), expr: Box::new(e) })
}

/// Whether a variable is stored in, or used in a function that has a local
/// with the name `class`.
struct Unfit<'n> {
    var: &'n str,
    class: &'n str,
    hidden: bool,
    found: bool,
}

impl Unfit<'_> {
    fn within(&mut self, bound: HashSet<String>, visit: impl FnOnce(&mut Self)) {
        let old = self.hidden;
        self.hidden |= bound.contains(self.class);
        visit(self);
        self.hidden = old;
    }
}

impl Visit for Unfit<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= self.hidden && *i.sym == *self.var;
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        self.found |= matches!(t, ast::SimpleAssignTarget::Ident(i) if *i.id.sym == *self.var);
        t.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.within(nested::bound(f), |v| f.visit_children_with(v));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.within(nested::bound(f), |v| f.visit_children_with(v));
    }
    fn visit_constructor(&mut self, c: &ast::Constructor) {
        self.within(nested::bound(c), |v| c.visit_children_with(v));
    }
}

/// An expression in the place of a variable.
struct Put<'n>(&'n str, &'n ast::Expr);

impl VisitMut for Put<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0) {
            *e = self.1.clone();
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// The properties that are called (`x.f(1)`), and how often each is stored.
#[derive(Default)]
struct Reads {
    called: HashSet<String>,
    stored: HashMap<String, usize>,
}

impl Visit for Reads {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let ast::Expr::Member(m) = strip(f) {
                if let ast::MemberProp::Ident(p) = &m.prop {
                    self.called.insert(p.sym.to_string());
                }
                m.obj.visit_with(self);
                m.prop.visit_with(self);
            } else {
                f.visit_with(self);
            }
        }
        c.args.visit_with(self);
    }
    /// `super.m()`
    fn visit_super_prop_expr(&mut self, s: &ast::SuperPropExpr) {
        if let ast::SuperProp::Ident(p) = &s.prop {
            self.called.insert(p.sym.to_string());
        }
        s.visit_children_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            if let ast::MemberProp::Ident(p) = &m.prop {
                *self.stored.entry(p.sym.to_string()).or_default() += 1;
            }
            m.visit_children_with(self);
            return;
        }
        t.visit_children_with(self);
    }
}

#[derive(Default)]
pub(super) struct Spread {
    count: usize,
    /// How the file reads properties.
    whole: Reads,
    /// The parameters of the functions around.
    params: HashSet<String>,
}

/// `a, b, c` one by one.
pub(super) fn parts(e: ast::Expr, out: &mut Vec<ast::Expr>) {
    match e {
        ast::Expr::Paren(p) if matches!(strip(&p.expr), ast::Expr::Seq(_)) => parts(*p.expr, out),
        ast::Expr::Seq(s) => s.exprs.into_iter().for_each(|e| parts(*e, out)),
        // `typeof Symbol !== "undefined" && (f.x = 1)`, which `by_name.rs` has settled.
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd && constant(&b.left) == Some(true) => parts(strip(&b.right).clone(), out),
        e => out.push(e),
    }
}

impl Spread {
    fn name(&mut self) -> String {
        self.count += 1;
        format!("{MADE}{}", self.count)
    }

    /// Variables with a function `P` of the same list, for whose prototype the
    /// program asks through them: `var B = P; B.prototype.m = ...`.
    fn other_names(&mut self, stmts: &mut Vec<ast::Stmt>) {
        #[derive(Default)]
        struct Asked(HashSet<String>);
        impl Visit for Asked {
            fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
                m.visit_children_with(self);
                self.0.extend(prototype(&ast::Expr::Member(m.clone())).map(str::to_string));
            }
        }
        fn is_function(s: &ast::Stmt, name: &str) -> bool {
            match s {
                ast::Stmt::Decl(ast::Decl::Fn(f)) => *f.ident.sym == *name,
                ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().any(|d| matches!((&d.name, d.init.as_deref().map(strip)), (ast::Pat::Ident(i), Some(ast::Expr::Fn(_))) if *i.id.sym == *name)),
                _ => false,
            }
        }
        let mut found = Vec::new();
        for (at, s) in stmts.iter().enumerate() {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { continue };
            let ast::Expr::Ident(class) = strip(init) else { continue };
            if class.sym != i.id.sym && stmts.iter().any(|s| is_function(s, &class.sym)) {
                found.push((at, i.id.sym.to_string(), class.sym.to_string()));
            }
        }
        if found.is_empty() {
            return;
        }
        let mut asked = Asked::default();
        stmts.iter().for_each(|s| s.visit_with(&mut asked));
        for (at, old, class) in found {
            if !asked.0.contains(&old) || nested::changes(stmts, &class) {
                continue;
            }
            // The declaration stays, for what is outside of the list.
            let own = std::mem::replace(&mut stmts[at], ast::Stmt::Empty(ast::EmptyStmt { span: Default::default() }));
            let new = self.name();
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut nested::Global::one(&old, &new)));
            let mut unfit = Unfit { var: &new, class: &class, hidden: false, found: false };
            stmts.iter().for_each(|s| s.visit_with(&mut unfit));
            let to = if unfit.found { &old } else { &class };
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut nested::Global::one(&new, to)));
            stmts[at] = own;
        }
    }

    /// Variables with `P.prototype` for a function `P` of the same list.
    fn aliases(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let own = nested::direct(stmts.iter());
        let mut found = Vec::new();
        for s in stmts.iter_mut() {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            for d in &mut v.decls {
                let (ast::Pat::Ident(i), Some(init)) = (&mut d.name, &d.init) else { continue };
                let Some(class) = prototype(init).filter(|c| own.contains(*c)) else { continue };
                found.push((i.id.sym.to_string(), self.name(), class.to_string(), (**init).clone()));
            }
        }
        for (old, new, class, value) in found {
            for s in stmts.iter_mut() {
                s.visit_mut_with(&mut nested::Global::one(&old, &new));
            }
            let mut unfit = Unfit { var: &new, class: &class, hidden: false, found: false };
            stmts.visit_with(&mut unfit);
            if unfit.found {
                continue;
            }
            for s in stmts.iter_mut() {
                if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                    v.decls.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == *new));
                    if v.decls.is_empty() {
                        *s = ast::Stmt::Empty(ast::EmptyStmt { span: v.span });
                        continue;
                    }
                }
                s.visit_mut_with(&mut Put(&new, &value));
            }
        }
    }

    /// `P.prototype.a = P.prototype.b = v` one by one, and what is not a
    /// function there as one that calls `v`, or as a getter.
    fn members(&mut self, stmts: Vec<ast::Stmt>) -> Vec<ast::Stmt> {
        let own = nested::direct(stmts.iter());
        let functions: HashSet<String> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f.ident.sym.to_string()) } else { None }).collect();
        // Those that take what their parameters say, and nothing else.
        let fixed: HashMap<String, usize> = stmts
            .iter()
            .filter_map(|s| {
                let ast::Stmt::Decl(ast::Decl::Fn(f)) = s else { return None };
                let mut free = nested::Free::default();
                f.function.visit_with(&mut free);
                let plain = f.function.params.iter().all(|p| p.pat.is_ident()) && !free.names.contains("arguments");
                plain.then(|| (f.ident.sym.to_string(), f.function.params.len()))
            })
            .collect();
        let constants = super::proto_values::constants(stmts.iter());
        // The functions that are there already.
        let mut known: HashMap<(String, String), ast::Expr> = HashMap::new();
        let mut out = Vec::new();
        let all: Vec<ast::Stmt> = stmts;
        for at in 0..all.len() {
            let s = &all[at];
            let ast::Stmt::Expr(e) = s else {
                out.push(s.clone());
                continue;
            };
            let (mut targets, mut value) = (Vec::new(), strip(&e.expr));
            while let ast::Expr::Assign(a) = value {
                let Some(t) = target(a).filter(|t| property(t).is_some_and(|(p, x)| own.contains(p) && x != "constructor")) else { break };
                targets.push(t);
                value = strip(&a.right);
            }
            if targets.is_empty() {
                let mut s = s.clone();
                // `P.prototype[Symbol.iterator] = P.prototype.m`
                if let ast::Stmt::Expr(e) = &mut s {
                    if let ast::Expr::Assign(a) = &mut *e.expr {
                        if target(a).is_some_and(|t| symbol_of(&t).is_some_and(|p| own.contains(p))) {
                            if let Some((p, x)) = property(&a.right) {
                                let from = known.get(&(p.to_string(), x.to_string())).cloned();
                                *a.right = from.unwrap_or_else(|| forward((*a.right).clone(), e.span));
                            }
                        }
                    }
                }
                out.push(s);
                continue;
            }
            if let Some(f) = property(value).and_then(|(p, x)| known.get(&(p.to_string(), x.to_string()))) {
                value = f;
            }
            let mut value = value.clone();
            if !matches!(value, ast::Expr::Fn(_) | ast::Expr::Lit(_)) {
                let name_of = |t: &ast::Expr| property(t).expect("it is one").1.to_string();
                let more = targets.iter().any(|t| self.whole.stored.get(&name_of(t)).copied().unwrap_or(0) > 1);
                let called = targets.iter().any(|t| self.whole.called.contains(&name_of(t)));
                let given = matches!(&value, ast::Expr::Ident(i) if self.params.contains(&*i.sym) && !functions.contains(&*i.sym));
                let is_value = matches!(value, ast::Expr::Object(_) | ast::Expr::Array(_) | ast::Expr::New(_) | ast::Expr::Tpl(_) | ast::Expr::Bin(_) | ast::Expr::Unary(_))
                    // What nothing here calls can be a value: a call from
                    // elsewhere calls what the getter gives.
                    || !more && (given || !called) && !matches!(&value, ast::Expr::Ident(i) if functions.contains(&*i.sym));
                let span = e.span;
                if more && (is_value || given && !called || matches!(&value, ast::Expr::Ident(i) if constants.contains(&*i.sym))) {
                    // Instances get their own; see `proto_values.rs`.
                    let new = self.name();
                    let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(new.as_str().into(), span).into());
                    let decls = vec![ast::VarDeclarator { span, name, init: Some(Box::new(value)), definite: false }];
                    out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls, ..Default::default() }))));
                    for t in targets.iter().rev() {
                        let ast::Expr::Member(to) = t.clone() else { unreachable!("it is one") };
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
                        out.push(statement(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ident(&new, span)) })));
                    }
                    continue;
                }
                let from = match &value {
                    ast::Expr::Ident(i) if functions.contains(&*i.sym) => value.clone(),
                    _ => {
                        let new = self.name();
                        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(new.as_str().into(), span).into());
                        let decls = vec![ast::VarDeclarator { span, name, init: Some(Box::new(value.clone())), definite: false }];
                        out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls, ..Default::default() }))));
                        ident(&new, span)
                    }
                };
                if is_value {
                    out.extend(targets.iter().map(|t| getter(t, from.clone(), span)));
                    continue;
                }
                let count = from.as_ident().and_then(|i| fixed.get(&*i.sym)).copied();
                value = count.map_or_else(|| forward(from.clone(), span), |n| forward_all(from.clone(), n, span));
            }
            for t in targets.iter().rev() {
                if let (ast::Expr::Fn(_), Some((p, x))) = (&value, property(t)) {
                    known.insert((p.to_string(), x.to_string()), value.clone());
                }
                let ast::Expr::Member(to) = t.clone() else { unreachable!("it is one") };
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
                out.push(statement(ast::Expr::Assign(ast::AssignExpr { span: e.span, op: ast::AssignOp::Assign, left, right: Box::new(value.clone()) })));
            }
        }
        out
    }

    fn list(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut out = Vec::new();
        for s in std::mem::take(stmts) {
            let mut all = Vec::new();
            match s {
                ast::Stmt::Expr(e) if matches!(strip(&e.expr), ast::Expr::Seq(_)) => {
                    parts(*e.expr, &mut all);
                    out.extend(all.into_iter().map(statement));
                }
                ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(e) }) if matches!(strip(&e), ast::Expr::Seq(_)) => {
                    parts(*e, &mut all);
                    let last = all.pop().expect("a sequence has parts");
                    out.extend(all.into_iter().map(statement));
                    out.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(last)) }));
                }
                s => out.push(s),
            }
        }
        let functions = nested::direct(out.iter().filter(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_)))));
        let own_this: HashSet<String> = out.iter().filter_map(|s| match s {
            ast::Stmt::Decl(ast::Decl::Fn(f)) if super::this::takes(&f.function) => Some(f.ident.sym.to_string()),
            _ => None,
        }).collect();
        let mut makers = Makers::default();
        out.visit_with(&mut makers);
        for s in &out {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                let mut fields = super::untyped::Stored(Vec::new());
                f.function.visit_children_with(&mut fields);
                if !fields.0.is_empty() {
                    makers.0.insert(f.ident.sym.to_string());
                }
            }
        }
        let out: Vec<ast::Stmt> = out.into_iter().flat_map(prototype_first).flat_map(|s| statics_first(s, &functions, &own_this, &makers.0)).collect();
        let mut out: Vec<ast::Stmt> = out.into_iter().flat_map(prototypes_apart).collect();
        self.other_names(&mut out);
        self.aliases(&mut out);
        let out = unrolled(plain_literals(out));
        *stmts = self.members(out);
    }
}

/// The function `P` and the object in `P.prototype = { ... }`.
fn whole(e: &ast::Expr) -> Option<(&ast::AssignExpr, &ast::ObjectLit)> {
    let a = to_prototype(e)?;
    Some((a, strip(&a.right).as_object()?))
}

fn to_prototype(e: &ast::Expr) -> Option<&ast::AssignExpr> {
    let ast::Expr::Assign(a) = strip(e) else { return None };
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
    prototype(&ast::Expr::Member(m.clone())).filter(|_| a.op == ast::AssignOp::Assign)?;
    Some(a)
}

/// `var P = F.prototype = { ... };` as `F.prototype = { ... }; var P =
/// F.prototype;`, and the same with `G.prototype` for the object.
fn prototype_first(s: ast::Stmt) -> Vec<ast::Stmt> {
    let whole = |e: &ast::Expr| to_prototype(e).filter(|a| strip(&a.right).is_object() || prototype(&a.right).is_some() || to_prototype(&a.right).is_some()).cloned();
    if let ast::Stmt::Expr(e) = &s {
        // `F.prototype = G.prototype = { ... };`: `G`'s first.
        let Some((a, b)) = to_prototype(&e.expr).and_then(|a| Some((a, to_prototype(&a.right)?))) else { return vec![s] };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &b.left else { unreachable!("it is one") };
        let mut out = prototype_first(statement(ast::Expr::Assign(b.clone())));
        out.push(statement(ast::Expr::Assign(ast::AssignExpr { right: Box::new(ast::Expr::Member(m.clone())), ..a.clone() })));
        return out;
    }
    let ast::Stmt::Decl(ast::Decl::Var(v)) = &s else { return vec![s] };
    if !v.decls.iter().any(|d| d.init.as_deref().is_some_and(|e| whole(e).is_some())) {
        return vec![s];
    }
    let mut out = Vec::new();
    for d in &v.decls {
        let mut d = d.clone();
        if let Some(a) = d.init.as_deref().and_then(whole) {
            let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { unreachable!("it is one") };
            let to = ast::Expr::Member(m.clone());
            out.extend(prototype_first(statement(ast::Expr::Assign(a))));
            d.init = Some(Box::new(to));
        }
        out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind: v.kind, decls: vec![d], ..Default::default() }))));
    }
    out
}

/// `P.prototype = Q.prototype = { constructor: P, ... };` as `P.prototype =
/// { ... }; Q.prototype = P.prototype;`.
fn prototypes_apart(s: ast::Stmt) -> Vec<ast::Stmt> {
    let ast::Stmt::Expr(e) = &s else { return vec![s] };
    let (mut all, mut value) = (Vec::new(), strip(&e.expr));
    while let Some(a) = to_prototype(value) {
        all.push(a);
        value = strip(&a.right);
    }
    let (2.., Some(o)) = (all.len(), value.as_object()) else { return vec![s] };
    let says = o.props.iter().find_map(|p| match p {
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("constructor") => kv.value.as_ident(),
            _ => None,
        },
        _ => None,
    });
    let of = |a: &ast::AssignExpr| target(a).and_then(|t| prototype(&t).map(str::to_string)).expect("it is one");
    let at = all.iter().position(|a| says.is_some_and(|c| *c.sym == *of(a))).unwrap_or(all.len() - 1);
    let main = all.remove(at);
    let set = |a: &ast::AssignExpr, right: ast::Expr| statement(ast::Expr::Assign(ast::AssignExpr { right: Box::new(right), ..a.clone() }));
    let mut out = vec![set(main, value.clone())];
    out.extend(all.into_iter().map(|a| set(a, target(main).expect("it is one"))));
    out
}

/// The functions that seem to make instances: `new F`, `F.prototype` and
/// `x instanceof F`.
#[derive(Default)]
struct Makers(HashSet<String>);

impl Visit for Makers {
    fn visit_expr(&mut self, e: &ast::Expr) {
        let of = match e {
            ast::Expr::New(n) => Some(&*n.callee),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf => Some(&*b.right),
            _ => None,
        };
        if let Some(ast::Expr::Ident(i)) = of.map(strip) {
            self.0.insert(i.sym.to_string());
        }
        self.0.extend(prototype(e).map(str::to_string));
        e.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.0.extend(prototype(&ast::Expr::Member(m.clone())).map(str::to_string));
        m.visit_children_with(self);
    }
}

/// `F.a = F.b = function () {}` as `F.b = function () {}; F.a = F.b;`, for a
/// function `F` of the same list.
fn statics_first(s: ast::Stmt, functions: &HashSet<String>, own_this: &HashSet<String>, makers: &HashSet<String>) -> Vec<ast::Stmt> {
    let ast::Stmt::Expr(e) = &s else { return vec![s] };
    let (mut targets, mut value) = (Vec::new(), strip(&e.expr));
    while let ast::Expr::Assign(a) = value {
        let own = |t: &ast::Expr| member(t).is_some_and(|(of, x)| x != "prototype" && matches!(of, ast::Expr::Ident(i) if functions.contains(&*i.sym)));
        let Some(t) = target(a).filter(own) else { return vec![s] };
        targets.push(t);
        value = strip(&a.right);
    }
    // `F.a = g`, where `g` is a function that uses its `this`: a method that
    // calls `g`, if `F` makes instances.
    let on_class = |t: &ast::Expr| member(t).is_some_and(|(of, _)| matches!(of, ast::Expr::Ident(i) if own_this.contains(&*i.sym)));
    let called = matches!(value, ast::Expr::Ident(g) if own_this.contains(&*g.sym) && !makers.contains(&*g.sym)) && !targets.is_empty() && targets.iter().all(on_class);
    if !called && (targets.len() < 2 || !matches!(value, ast::Expr::Fn(_))) {
        return vec![s];
    }
    let value = if called { forward(value.clone(), e.span) } else { value.clone() };
    let set = |t: &ast::Expr, right: ast::Expr| {
        let ast::Expr::Member(m) = t.clone() else { unreachable!("it is one") };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m));
        statement(ast::Expr::Assign(ast::AssignExpr { span: e.span, op: ast::AssignOp::Assign, left, right: Box::new(right) }))
    };
    let first = targets.pop().expect("there are two");
    let mut out = vec![set(&first, value)];
    out.extend(targets.iter().rev().map(|t| set(t, first.clone())));
    out
}

/// `P.prototype = { m() {}, x: 1 }` as `P.prototype = { m() {} };
/// P.prototype.x = 1;`. A `null` whose name gets something later goes.
fn plain_literals(stmts: Vec<ast::Stmt>) -> Vec<ast::Stmt> {
    let of = |s: &ast::Stmt| if let ast::Stmt::Expr(e) = s { whole(&e.expr).map(|(a, o)| (a.clone(), o.clone())) } else { None };
    if !stmts.iter().any(|s| of(s).is_some()) {
        return stmts;
    }
    let mut stored = HashSet::new();
    for s in &stmts {
        if let ast::Stmt::Expr(e) = s {
            let mut e = strip(&e.expr);
            while let ast::Expr::Assign(a) = e {
                stored.extend(target(a).as_ref().and_then(property).map(|(p, x)| (p.to_string(), x.to_string())));
                e = strip(&a.right);
            }
        }
    }
    let mut out = Vec::new();
    for s in stmts {
        let Some((mut a, mut o)) = of(&s) else {
            out.push(s);
            continue;
        };
        let to = target(&a).expect("it is one");
        let class = prototype(&to).expect("it is one").to_string();
        let mut more = Vec::new();
        o.props.retain(|p| {
            let ast::PropOrSpread::Prop(p) = p else { return true };
            let ast::Prop::KeyValue(kv) = &**p else { return true };
            let ast::PropName::Ident(k) = &kv.key else { return true };
            if &*k.sym == "constructor" || matches!(&*kv.value, ast::Expr::Fn(_)) {
                return true;
            }
            if !matches!(&*kv.value, ast::Expr::Lit(ast::Lit::Null(_))) || !stored.contains(&(class.clone(), k.sym.to_string())) {
                let m = ast::MemberExpr { span: k.span, obj: Box::new(to.clone()), prop: ast::MemberProp::Ident(k.clone()) };
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m));
                more.push(statement(ast::Expr::Assign(ast::AssignExpr { span: k.span, op: ast::AssignOp::Assign, left, right: kv.value.clone() })));
            }
            false
        });
        a.right = Box::new(ast::Expr::Object(o));
        out.push(statement(ast::Expr::Assign(a)));
        out.append(&mut more);
    }
    out
}

/// The text of `e`, given those of variables.
fn text_of(e: &ast::Expr, texts: &HashMap<String, String>) -> Option<String> {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        ast::Expr::Ident(i) => texts.get(&*i.sym).cloned(),
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add => Some(text_of(&b.left, texts)? + &text_of(&b.right, texts)?),
        ast::Expr::Tpl(t) => {
            let mut out = String::new();
            for (i, q) in t.quasis.iter().enumerate() {
                out += &q.cooked.as_ref()?.to_string_lossy();
                if let Some(e) = t.exprs.get(i) {
                    out += &text_of(e, texts)?;
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// `P.prototype[...] = value` in a loop.
fn computed(s: &ast::Stmt) -> bool {
    let ast::Stmt::Expr(e) = s else { return false };
    let ast::Expr::Assign(a) = strip(&e.expr) else { return false };
    matches!(target(a), Some(ast::Expr::Member(m)) if matches!(m.prop, ast::MemberProp::Computed(_)) && prototype(&m.obj).is_some())
}

/// The list, the variable and the statements of `[...].forEach(function (x) {
/// ... })` and `for (const x of [...]) { ... }`.
fn each(s: &ast::Stmt) -> Option<(&ast::ArrayLit, &str, Vec<ast::Stmt>)> {
    match s {
        ast::Stmt::ForOf(f) if !f.is_await => {
            let ast::ForHead::VarDecl(v) = &f.left else { return None };
            let [ast::VarDeclarator { name: ast::Pat::Ident(x), .. }] = &v.decls[..] else { return None };
            let body = match &*f.body {
                ast::Stmt::Block(b) => b.stmts.clone(),
                s => vec![s.clone()],
            };
            Some((strip(&f.right).as_array()?, &x.id.sym, body))
        }
        ast::Stmt::Expr(e) => {
            let ast::Expr::Call(c) = strip(&e.expr) else { return None };
            let ast::Callee::Expr(f) = &c.callee else { return None };
            let (of, name) = member(f)?;
            let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return None };
            let (params, body): (Vec<&ast::Pat>, _) = match strip(expr) {
                ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator => (f.function.params.iter().map(|p| &p.pat).collect(), f.function.body.as_ref()?.stmts.clone()),
                ast::Expr::Arrow(a) if !a.is_async => {
                    let body = match &*a.body {
                        ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.clone(),
                        ast::ArrowFunctionBody::Expr(e) => vec![statement((**e).clone())],
                    };
                    (a.params.iter().collect(), body)
                }
                _ => return None,
            };
            let [ast::Pat::Ident(x)] = params[..] else { return None };
            (name == "forEach").then_some((strip(of).as_array()?, &*x.id.sym, body))
        }
        _ => None,
    }
}

/// `x[n]` and `x` as what they are for one element of the list.
struct Element<'e> {
    x: &'e str,
    all: &'e ast::Expr,
}

impl VisitMut for Element<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let (ast::Expr::Member(m), ast::Expr::Array(a)) = (&*e, self.all) {
            if let (ast::Expr::Ident(i), ast::MemberProp::Computed(k)) = (&*m.obj, &m.prop) {
                if let (true, ast::Expr::Lit(ast::Lit::Num(n))) = (*i.sym == *self.x, strip(&k.expr)) {
                    if let Some(Some(v)) = a.elems.get(n.value as usize) {
                        *e = (*v.expr).clone();
                        return;
                    }
                }
            }
        }
        if matches!(e, ast::Expr::Ident(i) if *i.sym == *self.x) {
            *e = self.all.clone();
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// Loops over a list of texts that give a prototype methods, as the
/// statements for each: `["a", "b"].forEach(function (k) { P.prototype[k] =
/// function () { return k; }; })`.
fn unrolled(stmts: Vec<ast::Stmt>) -> Vec<ast::Stmt> {
    if !stmts.iter().any(|s| computed(s) || each(s).is_some_and(|(_, _, b)| b.iter().any(computed))) {
        return stmts;
    }
    let mut texts = HashMap::new();
    for s in &stmts {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
        for d in &v.decls {
            if let (ast::Pat::Ident(i), Some(t)) = (&d.name, d.init.as_deref().and_then(|e| text_of(e, &texts))) {
                if !nested::changes(&stmts, &i.id.sym) {
                    texts.insert(i.id.sym.to_string(), t);
                }
            }
        }
    }
    let named = |s: &mut ast::Stmt| {
        let ast::Stmt::Expr(e) = s else { return };
        let ast::Expr::Assign(a) = &mut *e.expr else { return };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left else { return };
        let ast::MemberProp::Computed(k) = &m.prop else { return };
        if let Some(t) = text_of(&k.expr, &texts).filter(|_| prototype(&m.obj).is_some()) {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new(t.into(), k.span));
        }
    };
    let mut out = Vec::new();
    for mut s in stmts {
        let Some((list, x, body)) = each(&s).filter(|(_, x, b)| b.iter().any(computed) && nested::direct(b.iter()).is_empty() && !super::captures::assigned(b).contains(*x)) else {
            named(&mut s);
            out.push(s);
            continue;
        };
        // Only values that mean the same in any function.
        let known = |e: &ast::Expr| match strip(e) {
            ast::Expr::Lit(l) => Some(ast::Expr::Lit(l.clone())),
            e => text_of(e, &texts).map(|t| super::records::text(&t, e.span())),
        };
        let one = |e: &ast::Expr| match strip(e) {
            ast::Expr::Array(a) => {
                let elems: Option<Vec<_>> = a.elems.iter().map(|e| Some(Some(super::records::arg(known(&e.as_ref().filter(|e| e.spread.is_none())?.expr)?)))).collect();
                Some(ast::Expr::Array(ast::ArrayLit { span: a.span, elems: elems? }))
            }
            e => known(e),
        };
        let all: Option<Vec<ast::Expr>> = list.elems.iter().map(|e| one(&e.as_ref().filter(|e| e.spread.is_none())?.expr)).collect();
        let Some(all) = all.filter(|a| a.len() <= 64) else {
            out.push(s);
            continue;
        };
        for e in &all {
            let mut body = body.clone();
            body.visit_mut_with(&mut Element { x, all: e });
            body.iter_mut().for_each(&named);
            out.append(&mut body);
        }
    }
    out
}

/// `function (...a) { return f.apply(this, a); }`
fn forward(f: ast::Expr, span: Span) -> ast::Expr {
    let on = |of: ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
    let args = [ast::Expr::This(ast::ThisExpr { span }), ident("a", span)].into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
    let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(on(f, "apply"))), args, ..Default::default() };
    let a = ast::Pat::Ident(ast::Ident::new_no_ctxt("a".into(), span).into());
    let rest = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(a), type_ann: None });
    function(vec![ast::Param { span, decorators: Vec::new(), pat: rest }], ast::Expr::Call(call), span)
}

/// `function (a, b) { return f.call(this, a, b); }`
fn forward_all(f: ast::Expr, count: usize, span: Span) -> ast::Expr {
    let names: Vec<String> = (0..count).map(|i| format!("%a{i}")).collect();
    let params = names.iter().map(|n| ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::Ident::new_no_ctxt(n.as_str().into(), span).into()) }).collect();
    let args = std::iter::once(ast::Expr::This(ast::ThisExpr { span })).chain(names.iter().map(|n| ident(n, span)));
    let args = args.map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
    let call = ast::MemberExpr { span, obj: Box::new(f), prop: ast::MemberProp::Ident(ast::IdentName::new("call".into(), span)) };
    function(params, ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(call))), args, ..Default::default() }), span)
}

fn function(params: Vec<ast::Param>, value: ast::Expr, span: Span) -> ast::Expr {
    let back = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) });
    let body = Some(ast::FunctionBody { span, stmts: vec![back], ..Default::default() });
    ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(ast::Function { span, params, body, ..Default::default() }) })
}

/// `Object.defineProperty(P.prototype, "x", { get: function () { return v; } })`
pub(super) fn getter(t: &ast::Expr, v: ast::Expr, span: Span) -> ast::Stmt {
    let (of, name) = member(t).expect("it is one");
    let get = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new("get".into(), span)), value: Box::new(function(Vec::new(), v, span)) });
    let about = ast::Expr::Object(ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(get))] });
    let define = ast::MemberExpr { span, obj: Box::new(ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("defineProperty".into(), span)) };
    let args = [of.clone(), super::records::text(name, span), about].into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
    statement(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(define))), args, ..Default::default() }))
}

/// `P.prototype === P.prototype`, where a variable stood for one of them.
struct Equal;

impl VisitMut for Equal {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = e else { return };
        let value = match b.op {
            ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => true,
            ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => false,
            _ => return,
        };
        if prototype(&b.left).is_some_and(|p| prototype(&b.right) == Some(p)) {
            *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: b.span, value }));
        }
    }
}

impl VisitMut for Spread {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        m.visit_with(&mut self.whole);
        m.visit_mut_children_with(self);
        // An `import` or `export` ends a list.
        let mut out = Vec::new();
        let mut stmts = Vec::new();
        for i in std::mem::take(&mut m.body) {
            match i {
                ast::ModuleItem::Stmt(s) => stmts.push(s),
                i => {
                    self.list(&mut stmts);
                    out.extend(stmts.drain(..).map(ast::ModuleItem::Stmt));
                    out.push(i);
                }
            }
        }
        self.list(&mut stmts);
        out.extend(stmts.into_iter().map(ast::ModuleItem::Stmt));
        m.body = out;
        m.visit_mut_with(&mut Equal);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = self.params.clone();
        self.params.extend(f.params.iter().filter_map(|p| p.pat.as_ident()).map(|i| i.id.sym.to_string()));
        f.visit_mut_children_with(self);
        self.params = before;
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        self.list(&mut b.stmts);
    }
}

/// The fields that classes get from functions that `forward` made methods, as
/// in `function clear() { this.size = 0; } A.prototype.clear = clear;`, if
/// the class itself does not store them.
pub(super) fn forwarded(files: &[Vec<ast::Stmt>]) -> std::collections::BTreeSet<(String, String)> {
    /// The functions that something calls with its own `this`.
    #[derive(Default)]
    struct OnThis(Vec<String>);
    impl Visit for OnThis {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let ast::Callee::Expr(f) = &c.callee {
                let on_this = matches!(c.args.first(), Some(a) if a.spread.is_none() && matches!(&*a.expr, ast::Expr::This(_)));
                if let (Some((ast::Expr::Ident(of), "call" | "apply")), true) = (member(f), on_this) {
                    self.0.push(of.sym.to_string());
                }
            }
            c.visit_children_with(self);
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    /// What a function stores in its `this`, and whom it gives it to.
    fn of(f: &ast::Function) -> (Vec<String>, Vec<String>) {
        let (mut stored, mut calls) = (super::untyped::Stored(Vec::new()), OnThis::default());
        f.visit_children_with(&mut stored);
        f.visit_children_with(&mut calls);
        (stored.0, calls.0)
    }
    #[derive(Default)]
    struct All {
        functions: HashMap<String, (Vec<String>, Vec<String>)>,
        classes: HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>,
        /// Variables with a function that has a name.
        others: HashMap<String, String>,
    }
    impl Visit for All {
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(i), Some(init)) = (&d.name, d.init.as_deref().map(strip)) {
                match init {
                    ast::Expr::Ident(f) => _ = self.others.insert(i.id.sym.to_string(), f.sym.to_string()),
                    ast::Expr::Fn(f) => _ = self.functions.insert(i.id.sym.to_string(), of(&f.function)),
                    _ => {}
                }
            }
            d.visit_children_with(self);
        }
        fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
            self.functions.insert(f.ident.sym.to_string(), of(&f.function));
            f.visit_children_with(self);
        }
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            let mut stored = super::untyped::Stored(Vec::new());
            c.class.body.visit_with(&mut stored);
            let mut calls = Vec::new();
            for m in &c.class.body {
                if let ast::ClassMember::Method(m) = m {
                    if !m.is_static {
                        calls.append(&mut of(&m.function).1);
                    }
                }
            }
            let parent = c.class.super_class.as_deref().and_then(|e| strip(e).as_ident()).map(|i| i.sym.to_string());
            self.classes.insert(c.ident.sym.to_string(), (parent, stored.0.into_iter().collect(), calls));
            c.visit_children_with(self);
        }
    }
    let mut all = All::default();
    files.iter().for_each(|f| f.visit_with(&mut all));
    let mut out = std::collections::BTreeSet::new();
    for (class, (_, _, calls)) in &all.classes {
        let (mut seen, mut todo) = (HashSet::new(), calls.clone());
        while let Some(f) = todo.pop() {
            if !seen.insert(f.clone()) {
                continue;
            }
            todo.extend(all.others.get(&f).cloned());
            let Some((stored, calls)) = all.functions.get(&f) else { continue };
            todo.extend(calls.iter().cloned());
            for x in stored {
                let (mut at, mut has, mut far) = (Some(class), false, 0);
                while let Some((parent, own, _)) = at.and_then(|c| all.classes.get(c)).filter(|_| far < 100) {
                    has |= own.contains(x);
                    (at, far) = (parent.as_ref(), far + 1);
                }
                if !has {
                    out.insert((class.clone(), x.clone()));
                }
            }
        }
    }
    out
}
