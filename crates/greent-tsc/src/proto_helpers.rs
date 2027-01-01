//! Functions that fill the prototypes of the classes they get, as JavaScript
//! calls them at the top of a file:
//!
//! ```js
//! function define(constructor, factory, prototype) {
//!   constructor.prototype = factory.prototype = prototype;
//!   prototype.constructor = constructor;
//! }
//! define(Rgb, rgb, extend(Color, { brighter(k) { ... } }));
//! ```
//!
//! Classes are known when a program is compiled, so what such a function does
//! goes to the place of the call, where `prototypes.rs` understands it.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;
use super::{nested, strip};

fn statement(e: ast::Expr) -> ast::Stmt {
    ast::Stmt::Expr(ast::ExprStmt { span: e.span(), expr: Box::new(e) })
}

fn is_word(s: &str) -> bool {
    s.chars().enumerate().all(|(i, c)| c.is_alphabetic() || c == '_' || c == '$' || i > 0 && c.is_numeric()) && !s.is_empty()
}

fn store(to: ast::Expr, value: ast::Expr, span: Span) -> ast::Stmt {
    let ast::Expr::Member(m) = to else { unreachable!("only members are stored in") };
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m));
    statement(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) }))
}

/// `P` in `P.prototype`.
fn prototype(e: &ast::Expr) -> Option<&str> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident().map(|i| &*i.sym),
        _ => None,
    }
}

/// `X.prototype` of what in a function, how often names are used, and what
/// keeps a function from being put elsewhere.
#[derive(Default)]
struct Body {
    prototypes: HashSet<String>,
    uses: HashMap<String, usize>,
    stored: HashSet<String>,
    bound: Vec<String>,
    unfit: bool,
    depth: usize,
}

impl Visit for Body {
    fn visit_ident(&mut self, i: &ast::Ident) {
        *self.uses.entry(i.sym.to_string()).or_default() += 1;
        self.unfit |= &*i.sym == "arguments";
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.bound.push(i.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.bound.push(p.key.sym.to_string());
        p.value.visit_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Ident(i) = t {
            self.stored.insert(i.id.sym.to_string());
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.stored.extend(u.arg.as_ident().map(|i| i.sym.to_string()));
        u.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.prototypes.extend(match &m.prop {
            ast::MemberProp::Ident(p) if &*p.sym == "prototype" => m.obj.as_ident().map(|i| i.sym.to_string()),
            _ => None,
        });
        m.visit_children_with(self);
    }
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.unfit |= self.depth == 0;
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.unfit |= self.depth == 0;
        r.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.depth += 1;
        f.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.depth += 1;
        f.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_decl(&mut self, d: &ast::Decl) {
        match d {
            ast::Decl::Fn(f) => self.bound.push(f.ident.sym.to_string()),
            ast::Decl::Class(c) => self.bound.push(c.ident.sym.to_string()),
            _ => {}
        }
        d.visit_children_with(self);
    }
}

#[derive(Clone)]
struct Helper {
    params: Vec<String>,
    stmts: Vec<ast::Stmt>,
    gives: Option<ast::Expr>,
    /// The parameters whose `prototype` it uses.
    classes: HashSet<String>,
    uses: HashMap<String, usize>,
    stored: HashSet<String>,
    bound: HashSet<String>,
}

fn helper(params: &[ast::Param], body: &ast::FunctionBody) -> Option<Helper> {
    let params: Vec<String> = params.iter().map(|p| p.pat.as_ident().map(|i| i.id.sym.to_string())).collect::<Option<_>>()?;
    let mut stmts = body.stmts.clone();
    stmts.retain(|s| !matches!(s, ast::Stmt::Empty(_)));
    let gives = match stmts.last() {
        Some(ast::Stmt::Return(r)) => {
            let e = r.arg.as_deref().cloned();
            stmts.pop();
            e
        }
        _ => None,
    };
    let mut found = Body::default();
    stmts.visit_with(&mut found);
    gives.iter().for_each(|e| e.visit_with(&mut found));
    // `function K() {} K.prototype = p.prototype; c.prototype = new K();` is
    // known as it is.
    let declares = stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_))));
    if found.unfit || declares || stmts.is_empty() || found.bound.iter().any(|b| params.contains(b)) {
        return None;
    }
    let classes = found.prototypes.iter().filter(|p| params.contains(p)).cloned().collect();
    Some(Helper { params, stmts, gives, classes, uses: found.uses, stored: found.stored, bound: found.bound.into_iter().collect() })
}

/// An expression in the place of a variable, also as `{ x }`.
struct Put<'n>(&'n str, &'n ast::Expr);

impl VisitMut for Put<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if e.is_ident_ref_to(self.0) {
            *e = self.1.clone();
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.0 {
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(i.clone().into()), value: Box::new(self.1.clone()) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

/// `"on" + "abort"` and `` `on${"abort"}` `` as one text.
struct Texts;

impl VisitMut for Texts {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let text = |e: &ast::Expr| match strip(e) {
            ast::Expr::Lit(ast::Lit::Str(s)) => s.value.as_str().map(str::to_string),
            _ => None,
        };
        let all = match &*e {
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add => text(&b.left).zip(text(&b.right)).map(|(a, b)| a + &b),
            ast::Expr::Tpl(t) if !t.exprs.is_empty() => {
                let parts: Option<Vec<String>> = t.quasis.iter().map(|q| q.cooked.as_ref().and_then(|c| c.as_str().map(str::to_string))).collect();
                let given: Option<Vec<String>> = t.exprs.iter().map(|e| text(e)).collect();
                parts.zip(given).map(|(p, g)| p.into_iter().zip(g.into_iter().chain([String::new()])).map(|(p, g)| p + &g).collect())
            }
            _ => None,
        };
        if let Some(all) = all {
            *e = super::records::text(&all, e.span());
        }
    }
}

/// The properties of an object literal, if they can be stored one by one.
fn properties(o: &ast::ObjectLit) -> Option<Vec<(ast::PropName, ast::Expr)>> {
    o.props
        .iter()
        .map(|p| {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            Some(match &**p {
                ast::Prop::Shorthand(i) => (ast::PropName::Ident(i.clone().into()), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (kv.key.clone(), (*kv.value).clone()),
                ast::Prop::Method(m) => (m.key.clone(), ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                _ => return None,
            })
        })
        .collect()
}

fn stores(to: &ast::Expr, o: &ast::ObjectLit, span: Span) -> Option<Vec<ast::Stmt>> {
    let all = properties(o)?;
    Some(
        all.into_iter()
            .map(|(key, value)| {
                let prop = match key {
                    ast::PropName::Ident(i) => ast::MemberProp::Ident(i),
                    ast::PropName::Str(s) => match s.value.as_str().filter(|s| is_word(s)) {
                        Some(n) => ast::MemberProp::Ident(ast::IdentName::new(n.into(), s.span)),
                        None => ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Lit(ast::Lit::Str(s))) }),
                    },
                    ast::PropName::Num(n) => ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Lit(ast::Lit::Num(n))) }),
                    ast::PropName::Computed(c) => ast::MemberProp::Computed(c),
                    ast::PropName::BigInt(b) => ast::MemberProp::Ident(ast::IdentName::new(b.value.to_string().into(), span)),
                };
                store(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(to.clone()), prop }), value, span)
            })
            .collect(),
    )
}

/// `for (var k in o) to[k] = o[k];`, for a literal `o`, as what it stores.
fn copied(s: &ast::Stmt, name: &str, o: &ast::ObjectLit) -> Option<Vec<ast::Stmt>> {
    let ast::Stmt::ForIn(f) = s else { return None };
    let (ast::ForHead::VarDecl(v), true) = (&f.left, strip(&f.right).is_ident_ref_to(name)) else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(k), .. }] = &v.decls[..] else { return None };
    let mut body = &*f.body;
    loop {
        body = match body {
            ast::Stmt::Block(b) if b.stmts.len() == 1 => &b.stmts[0],
            // `if (o.hasOwnProperty(k))`
            ast::Stmt::If(i) if i.alt.is_none() => {
                let ast::Expr::Call(c) = strip(&i.test) else { return None };
                let own = match &c.callee {
                    ast::Callee::Expr(e) => matches!(strip(e), ast::Expr::Member(m) if strip(&m.obj).is_ident_ref_to(name) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "hasOwnProperty")),
                    _ => false,
                };
                if !own {
                    return None;
                }
                &i.cons
            }
            b => break body = b,
        };
    }
    let ast::Stmt::Expr(e) = body else { return None };
    let ast::Expr::Assign(a) = strip(&e.expr) else { return None };
    let at = |m: &ast::MemberExpr| matches!(&m.prop, ast::MemberProp::Computed(c) if strip(&c.expr).is_ident_ref_to(&*k.id.sym));
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)) = &a.left else { return None };
    let ast::Expr::Member(from) = strip(&a.right) else { return None };
    (a.op == ast::AssignOp::Assign && at(to) && at(from) && strip(&from.obj).is_ident_ref_to(name)).then(|| stores(&to.obj, o, e.span))?
}

#[derive(Default)]
struct Puts {
    helpers: HashMap<String, Helper>,
    /// Functions and classes of the list.
    classes: HashSet<String>,
    count: usize,
    done: bool,
}

/// Names that something uses, and does not only declare.
#[derive(Default)]
struct Used(HashSet<String>);

impl Visit for Used {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
    fn visit_binding_ident(&mut self, _: &ast::BindingIdent) {}
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        f.function.visit_with(self);
    }
}

impl Puts {
    /// Whether `s` is a helper that nothing uses any more.
    fn over(&self, s: &ast::Stmt, used: &Used) -> bool {
        let name = match s {
            ast::Stmt::Decl(ast::Decl::Fn(f)) => &f.ident.sym,
            ast::Stmt::Decl(ast::Decl::Var(v)) => match &v.decls[..] {
                [ast::VarDeclarator { name: ast::Pat::Ident(i), .. }] => &i.id.sym,
                _ => return false,
            },
            _ => return false,
        };
        self.done && self.helpers.contains_key(&**name) && !used.0.contains(&**name)
    }

    fn helper_of<'a>(&'a self, e: &'a ast::Expr) -> Option<(&'a Helper, &'a ast::CallExpr)> {
        let ast::Expr::Call(c) = strip(e) else { return None };
        let ast::Callee::Expr(f) = &c.callee else { return None };
        let h = self.helpers.get(&*strip(f).as_ident()?.sym)?;
        if c.args.iter().any(|a| a.spread.is_some()) || c.args.len() > h.params.len() {
            return None;
        }
        // It gets a class of which it uses the prototype, or a prototype.
        let is = |i: usize| match c.args.get(i).map(|a| strip(&a.expr)) {
            Some(ast::Expr::Ident(n)) => h.classes.contains(&h.params[i]) && self.classes.contains(&*n.sym),
            Some(e) => prototype(e).is_some_and(|p| self.classes.contains(p)),
            None => false,
        };
        (0..h.params.len()).any(is).then_some((h, c))
    }

    fn name(&mut self, of: &str) -> String {
        self.count += 1;
        format!("%help{}_{of}", self.count)
    }

    /// The statements of the call `e`, and what it gives.
    fn put(&mut self, e: &ast::Expr) -> Option<(Vec<ast::Stmt>, Option<ast::Expr>)> {
        let (h, c) = self.helper_of(e)?;
        let (mut h, args, span) = (h.clone(), c.args.clone(), c.span);
        self.done = true;
        let mut out = Vec::new();
        for b in h.bound.clone() {
            let new = self.name(&b);
            let mut g = nested::Global::one(&b, &new);
            h.stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut g));
            h.gives.iter_mut().for_each(|e| e.visit_mut_with(&mut g));
        }
        for (i, p) in h.params.clone().iter().enumerate() {
            let mut value = args.get(i).map_or_else(|| ident("undefined", span), |a| strip(&a.expr).clone());
            if self.helper_of(&value).is_some() {
                let (stmts, gives) = self.put(&value)?;
                out.extend(stmts);
                value = gives?;
            }
            if matches!(&value, ast::Expr::Ident(i) if h.bound.contains(&*i.sym)) {
                return None;
            }
            let uses = h.uses.get(p).copied().unwrap_or(0);
            if let ast::Expr::Object(o) = &value {
                let at = h.stmts.iter().position(|s| copied(s, p, o).is_some());
                // Its head, and what it reads.
                if let Some(at) = at.filter(|_| uses <= 3) {
                    let all = copied(&h.stmts[at], p, o)?;
                    h.stmts.splice(at..=at, all);
                    let mut left = Body::default();
                    h.stmts.visit_with(&mut left);
                    if left.uses.contains_key(p) {
                        return None;
                    }
                    continue;
                }
            }
            let same = match &value {
                ast::Expr::Lit(l) => !matches!(l, ast::Lit::Regex(_)),
                ast::Expr::Ident(i) => self.classes.contains(&*i.sym) || &*i.sym == "undefined" || i.sym.starts_with("%help"),
                e => prototype(e).is_some() || uses <= 1 && matches!(e, ast::Expr::Fn(_) | ast::Expr::Arrow(_)),
            };
            let value = if same && !h.stored.contains(p) {
                value
            } else {
                let new = self.name(p);
                out.push(super::captures::constant(&new, value, span));
                ident(&new, span)
            };
            let mut put = Put(p, &value);
            h.stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut put));
            h.gives.iter_mut().for_each(|e| e.visit_mut_with(&mut put));
        }
        h.stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Texts));
        out.extend(h.stmts);
        Some((out, h.gives))
    }

    fn stmt(&mut self, s: ast::Stmt) -> Vec<ast::Stmt> {
        match &s {
            ast::Stmt::Expr(e) => {
                if let Some((all, gives)) = self.put(&e.expr) {
                    let mut all = first(all);
                    all.extend(gives.filter(|g| !g.is_ident() && prototype(g).is_none()).map(statement));
                    return all;
                }
                if let Some(all) = assigned(&e.expr, &self.classes) {
                    return all;
                }
            }
            ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.len() == 1 => {
                if let Some((all, Some(gives))) = v.decls[0].init.as_ref().and_then(|e| self.put(e)) {
                    let mut all = first(all);
                    let mut v = v.clone();
                    v.decls[0].init = Some(Box::new(gives));
                    all.push(ast::Stmt::Decl(ast::Decl::Var(v)));
                    return all;
                }
            }
            _ => {}
        }
        vec![s]
    }

    fn list<'a>(&mut self, all: impl Iterator<Item = &'a ast::Stmt> + Clone) {
        let mut found = Body::default();
        all.clone().for_each(|s| s.visit_with(&mut found));
        for s in all {
            match s {
                ast::Stmt::Decl(ast::Decl::Class(c)) => {
                    self.classes.insert(c.ident.sym.to_string());
                }
                ast::Stmt::Decl(ast::Decl::Fn(f)) => {
                    let name = f.ident.sym.to_string();
                    let (g, once) = (&f.function, found.bound.iter().filter(|b| **b == name).count() == 1 && !found.stored.contains(&name));
                    if let (Some(b), true, false, false) = (&g.body, once, g.is_async, g.is_generator) {
                        if let Some(h) = helper(&g.params, b) {
                            self.helpers.insert(name.clone(), h);
                        }
                    }
                    self.classes.insert(name);
                }
                ast::Stmt::Decl(ast::Decl::Var(v)) => {
                    for d in &v.decls {
                        let (ast::Pat::Ident(i), Some(e)) = (&d.name, &d.init) else { continue };
                        let name = i.id.sym.to_string();
                        if found.stored.contains(&name) || found.bound.iter().filter(|b| **b == name).count() != 1 {
                            continue;
                        }
                        match strip(e) {
                            ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator && f.ident.is_none() => {
                                if let Some(h) = f.function.body.as_ref().and_then(|b| helper(&f.function.params, b)) {
                                    self.helpers.insert(name.clone(), h);
                                }
                                self.classes.insert(name);
                            }
                            ast::Expr::Arrow(f) if !f.is_async => {
                                let params: Vec<ast::Param> = f.params.iter().map(|p| ast::Param { span: f.span, decorators: Vec::new(), pat: p.clone() }).collect();
                                if let ast::ArrowFunctionBody::FunctionBody(b) = &*f.body {
                                    if let Some(h) = helper(&params, b) {
                                        self.helpers.insert(name, h);
                                    }
                                }
                            }
                            ast::Expr::Class(_) => {
                                self.classes.insert(name);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// `Object.assign(P.prototype, { ... })` as what it stores.
fn assigned(e: &ast::Expr, classes: &HashSet<String>) -> Option<Vec<ast::Stmt>> {
    let ast::Expr::Call(c) = strip(e) else { return None };
    let (true, [to, from @ ..]) = (super::is_member(&c.callee, "Object", "assign"), &c.args[..]) else { return None };
    if to.spread.is_some() || !prototype(&to.expr).is_some_and(|p| classes.contains(p)) {
        return None;
    }
    let all: Option<Vec<_>> = from.iter().map(|a| match strip(&a.expr) {
        ast::Expr::Object(o) if a.spread.is_none() => stores(strip(&to.expr), o, c.span),
        _ => None,
    }).collect();
    all.map(|a| a.into_iter().flatten().collect())
}

/// `var v = Object.create(A.prototype); v.x = 1; B.prototype = C.prototype =
/// v;` as `B.prototype = Object.create(A.prototype); C.prototype =
/// B.prototype; B.prototype.x = 1;`.
fn first(mut all: Vec<ast::Stmt>) -> Vec<ast::Stmt> {
    let mut at = 0;
    while at < all.len() {
        let made = match &all[at] {
            ast::Stmt::Decl(ast::Decl::Var(v)) => match &v.decls[..] {
                [ast::VarDeclarator { name: ast::Pat::Ident(n), init: Some(e), .. }] => {
                    let new = match strip(e) {
                        ast::Expr::Object(_) => true,
                        ast::Expr::Call(c) => super::is_member(&c.callee, "Object", "create"),
                        ast::Expr::New(_) => true,
                        _ => false,
                    };
                    (new && n.id.sym.starts_with("%help")).then(|| (n.id.sym.to_string(), (**e).clone(), v.span))
                }
                _ => None,
            },
            _ => None,
        };
        at += 1;
        let Some((name, value, span)) = made else { continue };
        let to = all[at..].iter().enumerate().find_map(|(i, s)| {
            let ast::Stmt::Expr(e) = s else { return None };
            let (mut to, mut e) = (Vec::new(), strip(&e.expr));
            while let ast::Expr::Assign(a) = e {
                let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
                let m = ast::Expr::Member(m.clone());
                prototype(&m)?;
                to.push(m);
                e = strip(&a.right);
            }
            (e.is_ident_ref_to(&*name) && !to.is_empty()).then_some((at + i, to))
        });
        let Some((i, to)) = to else { continue };
        all.remove(i);
        let mut put = Put(&name, &to[0]);
        all.iter_mut().for_each(|s| s.visit_mut_with(&mut put));
        let stores = std::iter::once(store(to[0].clone(), value, span)).chain(to[1..].iter().map(|t| store(t.clone(), to[0].clone(), span)));
        all.splice(at - 1..at, stores);
    }
    all
}

/// The functions of a list of statements, and their calls in it.
struct Lists;

impl VisitMut for Lists {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        m.visit_mut_children_with(self);
        let mut puts = Puts::default();
        puts.list(m.body.iter().filter_map(|i| match i {
            ast::ModuleItem::Stmt(s) => Some(s),
            _ => None,
        }));
        puts.exported(m);
        m.body = std::mem::take(&mut m.body)
            .into_iter()
            .flat_map(|i| match i {
                ast::ModuleItem::Stmt(s) => puts.stmt(s).into_iter().map(ast::ModuleItem::Stmt).collect(),
                i => vec![i],
            })
            .collect();
        if puts.done {
            let mut used = Used::default();
            m.body.visit_with(&mut used);
            m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(s) if puts.over(s, &used)));
        }
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        let mut puts = Puts::default();
        puts.list(b.stmts.iter());
        b.stmts = std::mem::take(&mut b.stmts).into_iter().flat_map(|s| puts.stmt(s)).collect();
        if puts.done {
            let mut used = Used::default();
            b.stmts.visit_with(&mut used);
            b.stmts.retain(|s| !puts.over(s, &used));
        }
    }
}

impl Puts {
    /// The functions and classes that `export` declares.
    fn exported(&mut self, m: &ast::Module) {
        for i in &m.body {
            let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(d)) = i else { continue };
            self.classes.extend(match &d.decl {
                ast::Decl::Fn(f) => Some(f.ident.sym.to_string()),
                ast::Decl::Class(c) => Some(c.ident.sym.to_string()),
                _ => None,
            });
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Lists);
}
