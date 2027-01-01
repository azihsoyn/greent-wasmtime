//! Classes that a JavaScript file writes as functions, with their methods
//! stored in `P.prototype`: they become classes before anything else looks at
//! the file. What does not fit is left as it is, and is an error later.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The functions that are called with `new`, and `this` outside any function
/// in it.
#[derive(Default)]
struct Uses {
    made: HashSet<String>,
    /// Those that are called without it, also as `f.call(...)`.
    called: HashSet<String>,
    this: bool,
    /// Those that a property of an object other than the exports gets, with
    /// the name of the property, and the properties that are called with
    /// `new`.
    held: Vec<(String, String)>,
    made_of: HashSet<String>,
}

impl Uses {
    /// Whether `p` is a method that a function gives to objects:
    /// `x.write = WriteText`.
    fn is_method(&self, p: &str) -> bool {
        let mut held = self.held.iter().filter(|(of, _)| of == p).peekable();
        held.peek().is_some() && held.all(|(_, k)| k.starts_with(|c: char| c.is_ascii_lowercase()) && !matches!(&**k, "constructor" | "default" | "type") && !self.made_of.contains(k))
    }
    fn hold(&mut self, key: Option<String>, value: &ast::Expr) {
        self.held.extend(name(value).zip(key).map(|(p, k)| (p.to_string(), k)));
    }
}

/// Whether `e` is `exports`, `module.exports` or a part of these.
fn of_exports(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Ident(i) => &*i.sym == "exports" || &*i.sym == "module",
        ast::Expr::Member(m) => of_exports(&m.obj),
        _ => false,
    }
}

impl Visit for Uses {
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        if let ast::Expr::Ident(i) = &*n.callee {
            self.made.insert(i.sym.to_string());
        }
        self.made_of.extend(member(&n.callee).map(|(_, k)| k.to_string()));
        n.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            let to = ast::Expr::Member(m.clone());
            if of_exports(&to) {
                // `module.exports = { parser: Parser }`
                let before = self.held.len();
                a.visit_children_with(self);
                self.held.truncate(before);
                return;
            }
            self.hold(member(&to).map(|(_, k)| k.to_string()), &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        self.hold(super::objects::prop_name(&p.key), &p.value);
        p.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            let f = match member(f) {
                Some((of, "call" | "apply" | "bind")) => of,
                _ => f,
            };
            self.called.extend(name(f).map(str::to_string));
            // These call what they are given.
            if matches!(member(f), Some((_, "on" | "once" | "addListener" | "prependListener" | "addEventListener" | "forEach" | "map" | "filter" | "then"))) {
                self.called.extend(c.args.iter().filter_map(|a| name(&a.expr)).map(str::to_string));
            }
        }
        c.visit_children_with(self);
    }
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }
}

/// Whether `f` looks like a constructor that something elsewhere uses: it has
/// the name of one, and starts to store in `this`.
fn constructs(name: &str, f: &ast::Function) -> bool {
    let stores = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if matches!(&*m.obj, ast::Expr::This(_)))));
    name.starts_with(|c: char| c.is_ascii_uppercase()) && f.body.as_ref().is_some_and(|b| b.stmts.iter().any(stores))
}

/// `A.prototype.m.call(this, x)` as `super.m(x)` in the methods of a class
/// that extends `A`.
pub(super) struct Super<'p>(pub(super) &'p str);

impl VisitMut for Super<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let Some((f, args)) = on_this(c) else { return };
        let Some((_, name)) = member(&f).filter(|(of, _)| prototype(of) == Some(self.0)) else { return };
        let span = c.span;
        let prop = ast::SuperProp::Ident(ast::IdentName::new(name.into(), span));
        let obj = ast::Super { span };
        c.callee = ast::Callee::Expr(Box::new(ast::Expr::SuperProp(ast::SuperPropExpr { span, obj, prop })));
        c.args = args;
    }
}

/// `of.name`
fn member(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
    let ast::Expr::Member(m) = e else { return None };
    let ast::MemberProp::Ident(p) = &m.prop else { return None };
    Some((&m.obj, &p.sym))
}

fn name(e: &ast::Expr) -> Option<&str> {
    match e {
        ast::Expr::Ident(i) => Some(&i.sym),
        ast::Expr::Paren(p) => name(&p.expr),
        _ => None,
    }
}

/// `P` in `P.prototype`.
pub(super) fn prototype(e: &ast::Expr) -> Option<&str> {
    member(e).filter(|(_, p)| *p == "prototype").and_then(|(of, _)| name(of))
}

/// `f` and the arguments in `f.call(this, ...)` or `f.apply(this, args)`.
fn on_this(c: &ast::CallExpr) -> Option<(ast::Expr, Vec<ast::ExprOrSpread>)> {
    let ast::Callee::Expr(callee) = &c.callee else { return None };
    let (f, how) = member(callee)?;
    if !matches!(c.args.first(), Some(a) if a.spread.is_none() && matches!(&*a.expr, ast::Expr::This(_))) {
        return None;
    }
    let mut args = c.args[1..].to_vec();
    match how {
        "call" => {}
        "apply" if args.len() < 2 => args.iter_mut().for_each(|a| a.spread = Some(c.span)),
        _ => return None,
    }
    Some((f.clone(), args))
}

/// The class that `P` extends, given `Object.create(Q.prototype)` or, for
/// errors of the language, `new Q()`.
fn created(e: &ast::Expr) -> Option<&str> {
    if let ast::Expr::New(n) = e {
        return name(&n.callee).filter(|q| is_error(q) && n.args.as_ref().is_none_or(|a| a.is_empty()));
    }
    let ast::Expr::Call(c) = e else { return None };
    let fits = match &c.args[..] {
        [_] => true,
        [_, about] => matches!(&*about.expr, ast::Expr::Object(o) if matches!(&o.props[..], [ast::PropOrSpread::Prop(p)] if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("constructor")))),
        _ => false,
    };
    // `Q && Q.prototype`
    let of = match super::strip(&c.args.first()?.expr) {
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd && name(&b.left).is_some() && name(&b.left) == prototype(&b.right) => &b.right,
        e => e,
    };
    // Also `create(Q.prototype)` of a function that does the same.
    let own = matches!((&c.callee, &c.args[..]), (ast::Callee::Expr(f), [a]) if f.is_ident() && prototype(super::strip(&a.expr)).is_some());
    (fits && (own || super::is_member(&c.callee, "Object", "create"))).then(|| prototype(of))?
}

/// What a statement says of a class.
enum Says {
    Extends(String),
    Members(Vec<ast::ClassMember>),
    /// `P.f = ...`: a static member, whose value is stored later if it is not
    /// given here.
    Static(ast::ClassMember, bool),
    Nothing,
}

fn method(key: ast::PropName, function: Box<ast::Function>, kind: ast::MethodKind, is_static: bool, span: Span) -> ast::ClassMember {
    ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind, is_static, ..Default::default() })
}

fn key(name: &str, span: Span) -> ast::PropName {
    ast::PropName::Ident(ast::IdentName::new(name.into(), span))
}

/// A property of a prototype with a value, as a getter. `classes` checks that
/// nothing stores one of that name.
fn constant(prop: &str, value: &ast::Expr, span: Span) -> ast::ClassMember {
    let back = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value.clone())) });
    let body = ast::FunctionBody { span, stmts: vec![back], ..Default::default() };
    let function = ast::Function { span, body: Some(body), ..Default::default() };
    method(key(prop, span), Box::new(function), ast::MethodKind::Getter, false, span)
}

/// The member of a class whose prototype got another `constructor`.
pub(super) const CONSTRUCTOR: &str = "$$constructor";

/// `P` and `x` in `P.prototype.x = 1;`
pub(super) fn values(s: &ast::Stmt) -> Option<(&str, &str)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &*e.expr else { return None };
    let ast::MemberProp::Ident(x) = &m.prop else { return None };
    right.is_lit().then(|| prototype(&m.obj)).flatten().map(|p| (p, &*x.sym))
}

/// The names of the properties that are stored.
#[derive(Default)]
struct Stores(Vec<String>);

impl Visit for Stores {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = t {
            self.0.push(p.sym.to_string());
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let Some((_, p)) = member(&u.arg) {
            self.0.push(p.to_string());
        }
        u.visit_children_with(self);
    }
}

/// The `P.x` that are read when a statement runs, not in functions, with the
/// number of the first such statement.
#[derive(Default)]
struct ReadNow {
    at: usize,
    first: HashMap<(String, String), usize>,
}

impl Visit for ReadNow {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_simple_assign_target(&mut self, _: &ast::SimpleAssignTarget) {}
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let Some((p, x)) = member(e).and_then(|(of, x)| Some((name(of)?, x))) {
            self.first.entry((p.to_string(), x.to_string())).or_insert(self.at);
        }
        e.visit_children_with(self);
    }
}

/// `P.prototype.m` where a statement reads it as it runs, to be read under
/// another name.
struct Older<'n> {
    class: &'n str,
    from: &'n str,
    to: Option<&'n str>,
    found: bool,
}

impl VisitMut for Older<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_simple_assign_target(&mut self, _: &mut ast::SimpleAssignTarget) {}
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            if let (Some(p), ast::MemberProp::Ident(x)) = (prototype(&m.obj), &mut m.prop) {
                if p == self.class && *x.sym == *self.from {
                    self.found = true;
                    if let Some(to) = self.to {
                        x.sym = to.into();
                    }
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
    }
}

/// `const old = P.prototype.m; P.prototype.m = function () { ... old ... };`:
/// the older `m` stays in the class, with a name that no program can write.
fn keep_older(stmts: &mut [ast::Stmt], said: &mut [Option<(String, Says)>], made: &HashSet<String>) {
    let key_of = |m: &ast::ClassMember| match m {
        ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method => super::objects::prop_name(&m.key),
        _ => None,
    };
    for at in 0..said.len() {
        let Some((class, Says::Members(new))) = &said[at] else { continue };
        if !made.contains(class) {
            continue;
        }
        let (class, names): (String, Vec<String>) = (class.clone(), new.iter().filter_map(key_of).collect());
        for name in names {
            // The one that it takes the place of.
            let before = said[..at].iter().rposition(|s| matches!(s, Some((p, Says::Members(old))) if *p == class && old.iter().any(|m| key_of(m).as_ref() == Some(&name))));
            let from = before.map_or(0, |b| b + 1);
            let mut reads = Older { class: &class, from: &name, to: None, found: false };
            stmts[from..at].iter_mut().for_each(|s| s.visit_mut_with(&mut reads));
            if !reads.found {
                continue;
            }
            let older = format!("{name}%{at}");
            let named = |m: &mut ast::ClassMember| {
                if let ast::ClassMember::Method(m) = m {
                    m.key = key(&older, m.span);
                }
            };
            let body = |s: &ast::Stmt| matches!(s, ast::Stmt::Decl(ast::Decl::Class(c)) if *c.ident.sym == class);
            let old = match before {
                Some(b) => match &mut said[b] {
                    Some((_, Says::Members(old))) => old.iter_mut().find(|m| key_of(m).as_ref() == Some(&name)),
                    _ => None,
                },
                None => stmts.iter_mut().find(|s| body(s)).and_then(|s| match s {
                    ast::Stmt::Decl(ast::Decl::Class(c)) => c.class.body.iter_mut().find(|m| key_of(m).as_ref() == Some(&name)),
                    _ => None,
                }),
            };
            let Some(old) = old else { continue };
            named(old);
            let mut reads = Older { class: &class, from: &name, to: Some(&older), found: false };
            stmts[from..at].iter_mut().for_each(|s| s.visit_mut_with(&mut reads));
        }
    }
}

/// The members in `P.prototype = { ... }`.
fn members(o: &ast::ObjectLit) -> Option<Vec<ast::ClassMember>> {
    let mut all = Vec::new();
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let span = p.span();
        all.push(match &**p {
            ast::Prop::Method(m) => method(m.key.clone(), m.function.clone(), ast::MethodKind::Method, false, span),
            ast::Prop::Getter(g) => method(g.key.clone(), g.function.clone(), ast::MethodKind::Getter, false, span),
            ast::Prop::Setter(s) => method(s.key.clone(), s.function.clone(), ast::MethodKind::Setter, false, span),
            ast::Prop::KeyValue(kv) => match &*kv.value {
                ast::Expr::Fn(f) => method(kv.key.clone(), f.function.clone(), ast::MethodKind::Method, false, span),
                _ if super::objects::prop_name(&kv.key).as_deref() == Some("constructor") => super::shown::constructor(),
                _ => return None,
            },
            _ => return None,
        });
    }
    Some(all)
}

/// The getter and setter in `Object.defineProperty(P.prototype, "x", { ... })`,
/// or the function that is its value.
fn defined(name: &str, o: &ast::ObjectLit) -> Option<Vec<ast::ClassMember>> {
    let mut all = Vec::new();
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let (what, mut function) = match &**p {
            ast::Prop::Method(m) => (super::objects::prop_name(&m.key)?, m.function.clone()),
            ast::Prop::KeyValue(kv) => match (&*kv.value, super::objects::prop_name(&kv.key)?) {
                (ast::Expr::Fn(f), what) => (what, f.function.clone()),
                (_, what) if matches!(&*what, "enumerable" | "configurable" | "writable") => continue,
                _ => return None,
            },
            _ => return None,
        };
        let kind = match &*what {
            "get" => ast::MethodKind::Getter,
            "set" => ast::MethodKind::Setter,
            "value" => ast::MethodKind::Method,
            _ => return None,
        };
        // `set: function () {}`: a setter of a class has a parameter.
        if kind == ast::MethodKind::Setter && function.params.is_empty() {
            let at = function.span.lo + swc_common::BytePos(1);
            let unused = ast::Ident::new_no_ctxt("%v".into(), Span::new(at, at));
            function.params.push(ast::Param { span: function.span, decorators: Vec::new(), pat: ast::Pat::Ident(unused.into()) });
        }
        all.push(method(key(name, p.span()), function, kind, false, p.span()));
    }
    Some(all)
}

/// Whether `s` only says what a class has or extends. It does nothing else
/// that can be seen, so it can run before the rest of its file.
pub(super) fn of_class(s: &ast::Stmt) -> bool {
    matches!(says(s), Some((_, Says::Extends(_) | Says::Members(_) | Says::Nothing)))
}

/// The class that statement `s` is about, and what it says.
fn says(s: &ast::Stmt) -> Option<(String, Says)> {
    // `if (Q) P.__proto__ = Q;`
    if let ast::Stmt::If(ast::IfStmt { test, cons, alt: None, .. }) = s {
        let q = name(test)?;
        return says(cons).filter(|s| matches!(&s.1, Says::Extends(of) if of == q));
    }
    let ast::Stmt::Expr(e) = s else { return None };
    match &*e.expr {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
            let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
            let to = ast::Expr::Member(m.clone());
            let (span, value) = (a.span, &*a.right);
            if let Some(p) = prototype(&to) {
                let what = match value {
                    ast::Expr::Object(o) => Says::Members(members(o)?),
                    ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") && matches!(&c.args[..], [a] if a.expr.is_lit()) => Says::Members(Vec::new()),
                    // `P.prototype = Object.create(P.prototype)`
                    v if created(v)? == p => Says::Nothing,
                    v => Says::Extends(created(v)?.to_string()),
                };
                return Some((p.to_string(), what));
            }
            // `P.prototype[Symbol.iterator] = function* () { ... }`
            if let (ast::MemberProp::Computed(k), ast::Expr::Fn(f)) = (&m.prop, value) {
                if member(&k.expr).is_some_and(|(of, _)| name(of) == Some("Symbol")) {
                    let key = ast::PropName::Computed(k.clone());
                    return Some((prototype(&m.obj)?.to_string(), Says::Members(vec![method(key, f.function.clone(), ast::MethodKind::Method, false, span)])));
                }
            }
            let (of, prop) = member(&to)?;
            if let ("__proto__", Some(p), Some(q)) = (prop, name(of), name(value)) {
                return Some((p.to_string(), Says::Extends(q.to_string())));
            }
            if let Some(p) = prototype(of) {
                let what = match value {
                    ast::Expr::Fn(f) => Says::Members(vec![method(key(prop, span), f.function.clone(), ast::MethodKind::Method, false, span)]),
                    v if prop == "constructor" && name(v) == Some(p) => Says::Members(vec![super::shown::constructor()]),
                    // `P.prototype = new RangeError(); P.prototype.constructor = RangeError;`
                    ast::Expr::Ident(_) if prop == "constructor" => Says::Members(vec![super::shown::constructor(), constant(CONSTRUCTOR, value, span)]),
                    // `P.prototype.name = "P"`
                    ast::Expr::Lit(_) => Says::Members(vec![constant(prop, value, span)]),
                    _ => return None,
                };
                return Some((p.to_string(), what));
            }
            let p = name(of)?.to_string();
            if let ast::Expr::Fn(f) = value {
                return Some((p, Says::Static(method(key(prop, span), f.function.clone(), ast::MethodKind::Method, true, span), true)));
            }
            let literal = matches!(value, ast::Expr::Lit(_));
            let value = literal.then(|| a.right.clone());
            let field = ast::ClassProp { span, key: key(prop, span), value, is_static: true, ..Default::default() };
            Some((p, Says::Static(ast::ClassMember::ClassProp(field), literal)))
        }
        ast::Expr::Call(c) => {
            let args: Vec<&ast::Expr> = c.args.iter().map(|a| &*a.expr).collect();
            if super::is_member(&c.callee, "Object", "setPrototypeOf") {
                let [to, from] = args[..] else { return None };
                return match (prototype(to), prototype(from)) {
                    (Some(p), Some(q)) => Some((p.to_string(), Says::Extends(q.to_string()))),
                    (None, None) => Some((name(to)?.to_string(), Says::Extends(name(from)?.to_string()))),
                    _ => None,
                };
            }
            if super::is_member(&c.callee, "util", "inherits") || super::is_member(&c.callee, "%util", "inherits") || matches!(&c.callee, ast::Callee::Expr(f) if name(f) == Some("__extends")) {
                let [to, from] = args[..] else { return None };
                return Some((name(to)?.to_string(), Says::Extends(name(from)?.to_string())));
            }
            if super::is_member(&c.callee, "Object", "defineProperty") {
                if let [to, k @ (ast::Expr::Member(_) | ast::Expr::Call(_)), ast::Expr::Object(o)] = args[..] {
                    // `Object.defineProperty(P.prototype, Symbol.toStringTag, { get() { ... } })`
                    let named = super::symbols::key_of(k)?;
                    let mut members = defined("", o)?;
                    // The compiler iterates with methods only.
                    let getter = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Method(m) if m.kind != ast::MethodKind::Method);
                    if !named.starts_with("@@:") && members.iter().any(getter) {
                        return None;
                    }
                    for m in &mut members {
                        if let ast::ClassMember::Method(m) = m {
                            m.key = ast::PropName::Ident(ast::IdentName::new(named.as_str().into(), k.span()));
                        }
                    }
                    return Some((prototype(to)?.to_string(), Says::Members(members)));
                }
                let [to, ast::Expr::Lit(ast::Lit::Str(x)), ast::Expr::Object(o)] = args[..] else { return None };
                // `Object.defineProperty(P.prototype, "constructor", { value: P })`
                if let ("constructor", Some(p)) = (x.value.as_str()?, prototype(to)) {
                    let itself = |p: &ast::PropOrSpread, of: &str| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("value") && name(&kv.value) == Some(of)));
                    if o.props.iter().any(|v| itself(v, p)) {
                        return Some((p.to_string(), Says::Nothing));
                    }
                }
                let mut members = defined(x.value.as_str()?, o)?;
                if let Some(p) = prototype(to) {
                    return Some((p.to_string(), Says::Members(members)));
                }
                // `Object.defineProperty(P, "x", { get() { ... } })`
                let p = name(to)?.to_string();
                if members.len() > 1 {
                    for m in &mut members {
                        if let ast::ClassMember::Method(m) = m {
                            m.is_static = true;
                        }
                    }
                    return Some((p, Says::Members(members)));
                }
                let [ast::ClassMember::Method(m)] = &mut members[..] else { return None };
                m.is_static = true;
                return Some((p, Says::Static(members.remove(0), true)));
            }
            None
        }
        _ => None,
    }
}

/// Whether statement `s` says something of a class.
pub(super) fn says_any(s: &ast::Stmt) -> bool {
    says(s).is_some()
}

/// `P` and `Q` if `s` says that `P` extends `Q`.
pub(super) fn parent_said(s: &ast::Stmt) -> Option<(String, String)> {
    match says(s)? {
        (p, Says::Extends(q)) => Some((p, q)),
        _ => None,
    }
}

/// `if (!(this instanceof P)) return new P(x)`
fn guard(s: &ast::Stmt, p: &str) -> bool {
    fn open(e: &ast::Expr) -> &ast::Expr {
        match e {
            ast::Expr::Paren(p) => open(&p.expr),
            e => e,
        }
    }
    let ast::Stmt::If(i) = s else { return false };
    let ast::Expr::Unary(u) = open(&i.test) else { return false };
    let ast::Expr::Bin(b) = open(&u.arg) else { return false };
    let back = match &*i.cons {
        ast::Stmt::Block(b) if b.stmts.len() == 1 => &b.stmts[0],
        s => s,
    };
    u.op == ast::UnaryOp::Bang
        && b.op == ast::BinaryOp::InstanceOf
        && matches!(&*b.left, ast::Expr::This(_))
        && name(&b.right) == Some(p)
        && i.alt.is_none()
        && matches!(back, ast::Stmt::Return(r) if matches!(r.arg.as_deref(), Some(ast::Expr::New(_))))
}

/// `if (x instanceof P) return x`
fn gives_back(s: &ast::Stmt, p: &str) -> bool {
    let ast::Stmt::If(i) = s else { return false };
    let ast::Expr::Bin(b) = &*i.test else { return false };
    let back = match &*i.cons {
        ast::Stmt::Block(b) if b.stmts.len() == 1 => &b.stmts[0],
        s => s,
    };
    let given = name(&b.left);
    b.op == ast::BinaryOp::InstanceOf && name(&b.right) == Some(p) && given.is_some() && i.alt.is_none() && matches!(back, ast::Stmt::Return(r) if r.arg.as_deref().and_then(name) == given)
}

/// Whether function `f` starts with `if (!(this instanceof P)) return new
/// P(a, b)`, with its own parameters: then `P(a, b)` is `new P(a, b)`.
fn without_new(f: &ast::Function, p: &str) -> bool {
    // `if (x instanceof P) return x;` can come first. It stays.
    let Some(s) = f.body.as_ref().and_then(|b| b.stmts.iter().find(|s| !gives_back(s, p))).filter(|s| guard(s, p)) else { return false };
    let ast::Stmt::If(i) = s else { return false };
    let back = match &*i.cons {
        ast::Stmt::Block(b) => &b.stmts[0],
        s => s,
    };
    let ast::Stmt::Return(ast::ReturnStmt { arg: Some(new), .. }) = back else { return false };
    let ast::Expr::New(n) = &**new else { return false };
    let args = n.args.as_deref().unwrap_or_default();
    name(&n.callee) == Some(p)
        && args.len() == f.params.len()
        && args.iter().zip(&f.params).all(|(a, p)| match &p.pat {
            ast::Pat::Ident(i) => a.spread.is_none() && name(&a.expr) == Some(&*i.id.sym),
            ast::Pat::Rest(r) => a.spread.is_some() && matches!(&*r.arg, ast::Pat::Ident(i) if name(&a.expr) == Some(&*i.id.sym)),
            _ => false,
        })
}

/// The names that parameters, variables and functions have.
struct Declared<'a>(&'a mut HashSet<String>);

impl Visit for Declared<'_> {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.insert(p.key.id.sym.to_string());
        p.visit_children_with(self);
    }
}

/// `P(x)` as `new P(x)`.
struct WithNew(HashSet<String>);

impl VisitMut for WithNew {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        if name(f).is_some_and(|n| self.0.contains(n)) {
            *e = ast::Expr::New(ast::NewExpr { span: c.span, callee: f.clone(), args: Some(c.args.clone()), ..Default::default() });
        }
    }
}

/// The functions that make an instance also without `new`.
#[derive(Default)]
pub(super) struct Bare(pub(super) HashSet<String>);

impl Visit for Bare {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if without_new(&f.function, &f.ident.sym) {
            self.0.insert(f.ident.sym.to_string());
        }
        f.visit_children_with(self);
    }
}

/// Puts the missing `new` in calls of `class`, unless something in `items`
/// has the same name.
pub(super) fn with_new(items: &mut Vec<ast::ModuleItem>, class: &str) {
    let mut others = HashSet::new();
    items.visit_with(&mut Declared(&mut others));
    if !others.contains(class) {
        items.visit_mut_with(&mut WithNew(HashSet::from([class.to_string()])));
    }
}

/// The function `P` that a statement declares.
pub(super) fn function(s: &ast::Stmt) -> Option<(&ast::Ident, &ast::Function)> {
    let found = declared_function(s);
    found.filter(|(_, f)| !super::open_functions::is_open(f))
}

fn declared_function(s: &ast::Stmt) -> Option<(&ast::Ident, &ast::Function)> {
    match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) if !f.function.is_async && !f.function.is_generator => Some((&f.ident, &f.function)),
        ast::Stmt::Decl(ast::Decl::Var(v)) => {
            let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { return None };
            match &**init {
                ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator => Some((&i.id, &f.function)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `var P = (function () { function P() {} ...; return P; })()` as what is in
/// it, if that is nothing but the class.
pub(super) fn unwrapped(s: &ast::Stmt) -> Option<ast::Stmt> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { return None };
    fn open(e: &ast::Expr) -> &ast::Expr {
        match e {
            ast::Expr::Paren(p) => open(&p.expr),
            e => e,
        }
    }
    let ast::Expr::Call(c) = open(init) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let body = match open(f) {
        ast::Expr::Fn(f) if f.function.params.is_empty() => &f.function.body.as_ref()?.stmts,
        ast::Expr::Arrow(a) if a.params.is_empty() => match &*a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => &b.stmts,
            _ => return None,
        },
        _ => return None,
    };
    let mut body = body.clone();
    classes(&mut body);
    body.retain(|s| !matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_)))));
    let [ast::Stmt::Decl(ast::Decl::Class(class)), ast::Stmt::Return(r)] = &body[..] else { return None };
    (c.args.is_empty() && class.ident.sym == i.id.sym && name(r.arg.as_deref()?) == Some(&*i.id.sym)).then(|| body[0].clone())
}

/// The call in `P.call(this, x) || this` and `P !== null && P.apply(this, arguments) || this`.
fn super_call<'e>(e: &'e ast::Expr, parent: &str) -> Option<&'e ast::CallExpr> {
    let ast::Expr::Bin(b) = e else { return None };
    if b.op != ast::BinaryOp::LogicalOr || !matches!(&*b.right, ast::Expr::This(_)) {
        return None;
    }
    let c = match &*b.left {
        ast::Expr::Bin(a) if a.op == ast::BinaryOp::LogicalAnd && matches!(&*a.left, ast::Expr::Bin(n) if name(&n.left) == Some(parent) && matches!(&*n.right, ast::Expr::Lit(ast::Lit::Null(_)))) => &a.right,
        e => e,
    };
    match c {
        ast::Expr::Call(c) if on_this(c).is_some_and(|(f, _)| name(&f) == Some(parent)) => Some(c),
        _ => None,
    }
}

/// A name as `this`, but not in functions that have one of their own.
struct AsThis<'n>(&'n str);

impl VisitMut for AsThis<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Ident(i) = e {
            if &*i.sym == self.0 {
                *e = ast::Expr::This(ast::ThisExpr { span: i.span });
            }
        }
    }
}

/// `var _this = P.call(this, x) || this; ...; return _this;` as `P.call(this,
/// x); var _this = this; ...`, with `this` for `_this`.
fn this_of_super(stmts: &mut Vec<ast::Stmt>, parent: &str) -> bool {
    if let [ast::Stmt::Return(r)] = &stmts[..] {
        if let Some(c) = r.arg.as_deref().and_then(|e| super_call(e, parent)).cloned() {
            stmts[0] = ast::Stmt::Expr(ast::ExprStmt { span: c.span, expr: Box::new(ast::Expr::Call(c)) });
            return true;
        }
        return false;
    }
    let found = stmts.iter().enumerate().find_map(|(at, s)| {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
        v.decls.iter().enumerate().find_map(|(n, d)| match &d.name {
            ast::Pat::Ident(i) => Some((at, n, i.id.sym.to_string(), super_call(d.init.as_deref()?, parent)?.clone())),
            _ => None,
        })
    });
    let Some((at, n, this, call)) = found else { return false };
    if !matches!(stmts.last(), Some(ast::Stmt::Return(r)) if r.arg.as_deref().and_then(name) == Some(&*this)) {
        return false;
    }
    stmts.pop();
    // What is given to the parent can use `_this` later.
    let mut early = super::nested::Used::default();
    call.args.visit_with(&mut early);
    let early = early.0.contains(&this);
    let ast::Stmt::Decl(ast::Decl::Var(v)) = stmts[at].clone() else { return false };
    let part = |decls: Vec<ast::VarDeclarator>| (!decls.is_empty()).then(|| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { decls, ..(*v).clone() }))));
    let span = call.span;
    stmts.visit_mut_with(&mut AsThis(&this));
    let mut own = v.decls[n].clone();
    own.init = Some(Box::new(ast::Expr::This(ast::ThisExpr { span })));
    let mut after = v.decls[n + 1..].to_vec();
    after.visit_mut_with(&mut AsThis(&this));
    let mut before = v.decls[..n].to_vec();
    let mut set = None;
    if early {
        let ast::Pat::Ident(i) = &own.name else { return false };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i.clone()));
        let e = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: own.init.take().expect("just set") });
        set = Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) }));
        before.push(own);
    } else {
        after.insert(0, own);
    }
    let new = [part(before), Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(call)) })), set, part(after)];
    stmts.splice(at..=at, new.into_iter().flatten());
    true
}

/// Whether `name` is one of the errors of the language.
pub(super) fn is_error(name: &str) -> bool {
    matches!(name, "Error" | "TypeError" | "RangeError" | "SyntaxError" | "ReferenceError" | "EvalError" | "URIError")
}

/// The class of function `f`, or nothing if it cannot be one.
/// `empty`: whether the constructor that it extends does nothing. `bare`: the
/// constructors that can be made to do nothing (`BARE`), and those that are.
fn class(p: &str, f: &ast::Function, extends: Option<&str>, empty: bool, bare: (&HashSet<String>, &mut HashSet<String>), span: Span) -> Option<ast::Class> {
    let mut body = f.body.clone()?;
    if let Some(at) = body.stmts.iter().position(|s| !gives_back(s, p)).filter(|&at| guard(&body.stmts[at], p)) {
        body.stmts.remove(at);
    }
    if let Some(parent) = extends {
        if let [ast::Stmt::Return(r)] = &body.stmts[..] {
            // `return _super !== null && _super.apply(this, arguments) || this;`
            if r.arg.as_deref().and_then(|e| super_call(e, parent)).is_some_and(|c| matches!(&c.args[..], [_, a] if name(&a.expr) == Some("arguments"))) {
                let parent = ast::Ident::new_no_ctxt(parent.into(), span);
                return Some(ast::Class { span, super_class: Some(Box::new(ast::Expr::Ident(parent))), ..Default::default() });
            }
        }
        let error = is_error(parent);
        let returned = this_of_super(&mut body.stmts, parent);
        let mut supers = 0;
        for s in &mut body.stmts {
            let ast::Stmt::Expr(e) = s else { continue };
            let ast::Expr::Call(c) = &mut *e.expr else { continue };
            let Some((_, args)) = on_this(c).filter(|(f, _)| name(f) == Some(parent)) else { continue };
            c.callee = ast::Callee::Super(ast::Super { span: c.span });
            // `Error.call(this, m)` makes another error and leaves `this`.
            c.args = if error && !returned { Vec::new() } else { args };
            supers += 1;
        }
        if supers == 0 && (error || empty) {
            let callee = ast::Callee::Super(ast::Super { span });
            let call = ast::Expr::Call(ast::CallExpr { span, callee, ..Default::default() });
            body.stmts.insert(0, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call) }));
            supers = 1;
        }
        if supers == 0 && bare.0.contains(parent) {
            bare.1.insert(parent.to_string());
            let callee = ast::Callee::Super(ast::Super { span });
            let call = ast::Expr::Call(ast::CallExpr { span, callee, ..Default::default() });
            body.stmts.insert(0, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call) }));
            body.stmts.insert(0, set_bare(true, span));
            supers = 1;
        }
        if supers != 1 {
            return None;
        }
    }
    body.visit_mut_with(&mut GivesThis);
    let params = f.params.iter().cloned().map(ast::ParamOrTsParamProp::Param).collect();
    let made = ast::Constructor { span, key: key("constructor", span), params, body: Some(body), ..Default::default() };
    let parent = extends.map(|q| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(q.into(), span))));
    Some(ast::Class { span, body: vec![ast::ClassMember::Constructor(made)], super_class: parent, ..Default::default() })
}

/// `return this;` in a constructor, which gives what it gives without.
struct GivesThis;

impl VisitMut for GivesThis {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        if matches!(r.arg.as_deref().map(super::strip), Some(ast::Expr::This(_))) {
            r.arg = None;
        }
    }
}

/// `function D() {} D.prototype = Object.create(C.prototype);`, where `D`
/// does not call `C`: a class has to call the constructor of its parent. This
/// variable tells that one to do nothing.
const BARE: &str = "%bare";

fn set_bare(to: bool, span: Span) -> ast::Stmt {
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(BARE.into(), span).into()));
    let right = Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: to })));
    ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right })) })
}

/// The constructors of these classes are `if (%bare) { %bare = false; } else
/// { ... }`.
fn make_bare(files: &mut [Vec<ast::Stmt>], classes: &HashSet<String>) {
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        if !classes.contains(&*c.ident.sym) {
            continue;
        }
        for m in &mut c.class.body {
            let ast::ClassMember::Constructor(ast::Constructor { span, body: Some(body), .. }) = m else { continue };
            let span = *span;
            // The call for a class of the language stays outside.
            let above = matches!(body.stmts.first(), Some(ast::Stmt::Expr(e)) if matches!(&*e.expr, ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Super(_), .. })));
            let above = above.then(|| body.stmts.remove(0));
            let block = |stmts| Box::new(ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() }));
            let (cons, alt) = (block(vec![set_bare(false, span)]), block(std::mem::take(&mut body.stmts)));
            let test = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(BARE.into(), span)));
            body.stmts.insert(0, ast::Stmt::If(ast::IfStmt { span, test, cons, alt: Some(alt) }));
            if let Some(s) = above {
                body.stmts.insert(0, s);
            }
        }
    }
    if let Some(first) = files.first_mut() {
        let span = Span::default();
        let init = Some(Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false }))));
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::Ident::new_no_ctxt(BARE.into(), span).into()), init, definite: false };
        first.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
    }
}

/// What one file has to know of the others.
#[derive(Default)]
struct Others {
    /// Constructors that extend nothing.
    first: HashSet<String>,
    /// The functions that something extends.
    extended: HashSet<String>,
    /// Those that do nothing.
    empty: HashSet<String>,
    /// All names of the program: another class is one of the language or of
    /// Node, which needs no arguments.
    all: Option<HashSet<String>>,
}

/// `function P(a) { return a ? new Q(a) : new R(a); }` of a `P` that has a
/// prototype: `new P(a)` makes one of another class. It becomes a function of
/// its own, which `new P(a)` calls.
fn makers(files: &mut [Vec<ast::Stmt>]) {
    /// What a function returns, without the functions in it.
    #[derive(Default)]
    struct Returned(Vec<ast::Expr>);
    impl Visit for Returned {
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            self.0.extend(r.arg.as_deref().cloned());
        }
    }
    fn makes(e: &ast::Expr, p: &str) -> bool {
        match super::strip(e) {
            ast::Expr::Cond(c) => makes(&c.cons, p) && makes(&c.alt, p),
            ast::Expr::New(n) => name(&n.callee).is_some_and(|q| q != p),
            _ => false,
        }
    }
    let about: HashSet<String> = files.iter().flatten().filter_map(says).filter(|(_, s)| !matches!(s, Says::Static(..))).flat_map(|(p, s)| match s {
        Says::Extends(q) => vec![p, q],
        _ => vec![p],
    }).collect();
    let maker = |s: &ast::Stmt| {
        let (i, f) = function(s).filter(|(i, _)| about.contains(&*i.sym))?;
        let (mut uses, mut returned) = (Uses::default(), Returned::default());
        let body = f.body.as_ref()?;
        body.visit_with(&mut uses);
        body.visit_with(&mut returned);
        let last = matches!(body.stmts.last(), Some(ast::Stmt::Return(_)));
        (last && !uses.this && !returned.0.is_empty() && returned.0.iter().all(|e| makes(e, &i.sym))).then(|| i.sym.to_string())
    };
    let mut found: HashSet<String> = files.iter().flatten().filter_map(maker).collect();
    if found.is_empty() {
        return;
    }
    let mut others = HashSet::new();
    for s in files.iter().flatten() {
        match function(s).filter(|(i, _)| found.contains(&*i.sym)) {
            Some((_, f)) => f.visit_with(&mut Declared(&mut others)),
            None => s.visit_with(&mut Declared(&mut others)),
        }
    }
    found.retain(|p| !others.contains(p));
    for f in files.iter_mut() {
        f.visit_mut_with(&mut Makers(&found));
        let mut at = 0;
        while at < f.len() {
            if let Some((i, function)) = function(&f[at]).filter(|(i, _)| found.contains(&*i.sym)) {
                let (i, mut function) = (i.clone(), function.clone());
                let span = function.span;
                let ident = ast::Ident::new_no_ctxt(format!("{}$new", i.sym).into(), span);
                let made = ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident, declare: false, function: Box::new(function.clone()) }));
                let message = super::records::text("a constructor that returns another object is only supported where it is called by its name", span);
                let error = ast::Expr::Ident(ast::Ident::new_no_ctxt("TypeError".into(), span));
                let error = ast::Expr::New(ast::NewExpr { span, callee: Box::new(error), args: Some(vec![ast::ExprOrSpread { spread: None, expr: Box::new(message) }]), ..Default::default() });
                let throw = ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(error) });
                function.body.as_mut().expect("it returns").stmts = vec![throw];
                f[at] = ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: i, declare: false, function: Box::new(function) }));
                f.insert(at, made);
                at += 1;
            }
            at += 1;
        }
    }
}

/// `new P(x)` and `P(x)` as `P$new(x)`.
struct Makers<'n>(&'n HashSet<String>);

impl VisitMut for Makers<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let (span, p, args) = match e {
            ast::Expr::New(n) => (n.span, name(&n.callee), n.args.clone().unwrap_or_default()),
            ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(f), args, .. }) => (*span, name(f), args.clone()),
            _ => return,
        };
        let Some(p) = p.filter(|p| self.0.contains(*p)) else { return };
        let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(format!("{p}$new").into(), span))));
        *e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
    }
}

/// The methods of arrays that work on any object with a `length`.
const OF_ARRAYS: [&str; 26] = [
    "at", "concat", "every", "fill", "filter", "find", "findIndex", "findLast", "findLastIndex", "forEach", "includes", "indexOf",
    "join", "lastIndexOf", "map", "pop", "push", "reduce", "reduceRight", "reverse", "shift", "slice", "some", "sort", "splice", "unshift",
];

/// `L.prototype = Object.create(Array.prototype);` of a function `L` that does
/// not call `Array`: its objects are no arrays, whose `length` follows what is
/// stored, but have their methods, of which it gets those that the program
/// names.
pub(super) fn like_arrays(files: &mut [Vec<ast::Stmt>]) {
    let extends = |s: &ast::Stmt| match says(s) {
        Some((p, Says::Extends(q))) if q == "Array" && whole_prototype(s) => Some(p),
        _ => None,
    };
    let mut found: HashSet<String> = files.iter().flatten().filter_map(extends).collect();
    if found.is_empty() || super::undeclared::declared(files).contains("Array") {
        return;
    }
    struct Calls(bool);
    impl Visit for Calls {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= on_this(c).is_some_and(|(f, _)| name(&f) == Some("Array"));
            c.visit_children_with(self);
        }
    }
    let plain = |s: &ast::Stmt| {
        let (i, f) = function(s)?;
        let mut calls = Calls(false);
        f.body.visit_with(&mut calls);
        (!calls.0).then(|| i.sym.to_string())
    };
    let functions: HashSet<String> = files.iter().flatten().filter_map(plain).collect();
    found.retain(|p| functions.contains(p));
    #[derive(Default)]
    struct Members(BTreeSet<&'static str>);
    impl Visit for Members {
        fn visit_member_prop(&mut self, p: &ast::MemberProp) {
            if let ast::MemberProp::Ident(p) = p {
                self.0.extend(OF_ARRAYS.iter().find(|n| ***n == *p.sym));
            }
            p.visit_children_with(self);
        }
    }
    let mut members = Members::default();
    files.iter().for_each(|f| f.visit_with(&mut members));
    for f in files.iter_mut() {
        let mut out = Vec::with_capacity(f.len());
        for s in std::mem::take(f) {
            let Some(p) = extends(&s).filter(|p| found.contains(p)) else {
                out.push(s);
                continue;
            };
            let span = s.span();
            let methods = members.0.iter().map(|m| (format!(".{m}"), match *m {
                "concat" => "function (...a) { const all = [this]; return all.concat(...a); }".to_string(),
                m if on_object(m).is_some() => on_object(m).unwrap_or_default(),
                m => format!("function (...a) {{ return Array.prototype.{m}.apply(this, a); }}"),
            }));
            let walk = "function* () { for (let i = 0; i < this.length; i++) yield this[i]; }".to_string();
            for (k, (m, f)) in methods.chain([(".iterate".to_string(), walk)]).enumerate() {
                // Functions are known by their places.
                let span = Span::new(span.lo + swc_common::BytePos(k as u32), span.hi);
                let mut e = super::typed_proxies::parsed(&format!("{p}.prototype{m} = {f}"), span);
                if let (".iterate", ast::Expr::Assign(ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), .. })) = (&*m, &mut e) {
                    to.prop = ast::MemberProp::Ident(ast::IdentName::new("@iterator".into(), span));
                }
                out.push(super::protos::statement(e));
            }
        }
        *f = out;
    }
    /// `x instanceof Array`, which `by_name::instances` changed.
    struct Asks<'n>(&'n HashSet<String>);
    impl VisitMut for Asks<'_> {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Call(c) = &*e else { return };
            let [ast::ExprOrSpread { expr: x, spread: None }] = &c.args[..] else { return };
            let twice = matches!(&**x, ast::Expr::Paren(p) if p.expr.is_paren());
            if !twice || !super::is_member(&c.callee, "Array", "isArray") || !matches!(super::strip(x), ast::Expr::Ident(_) | ast::Expr::This(_)) {
                return;
            }
            let (x, span) = (x.clone(), c.span);
            for p in self.0 {
                let class = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(p.as_str().into(), span)));
                let right = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: x.clone(), right: class }));
                let either = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: Box::new(e.clone()), right });
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(either) });
            }
        }
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Asks(&found)));
}

/// `classes` for all files, whose names differ.
pub(super) fn classes_of_all(files: &mut [Vec<ast::Stmt>]) {
    super::open_functions::in_files(files);
    super::set_protos::of_functions(files);
    super::set_protos::counted(files);
    let extended = files.iter().flatten().filter_map(says).filter_map(|(_, s)| match s {
        Says::Extends(q) => Some(q),
        _ => None,
    }).collect();
    super::proto_values::constructors(files, &extended);
    makers(files);
    super::proto_values::rewrite(files);
    let mut others = Others::default();
    let shared: HashMap<String, String> = files.iter().flatten().filter_map(shared).collect();
    if !shared.is_empty() {
        // Those that make objects of their own, with the same prototype.
        let makes = |s: &ast::Stmt| function(s).filter(|(i, f)| shared.contains_key(&*i.sym) && fills(f)).map(|(i, _)| i.sym.to_string());
        let own: HashSet<String> = files.iter().flatten().filter_map(makes).collect();
        // Where one is a value, too, `x instanceof f` asks as the program runs.
        let mut values = Values::default();
        files.iter().for_each(|f| f.visit_with(&mut values));
        for f in files.iter_mut() {
            f.retain(|s| self::shared(s).is_none_or(|(p, _)| values.0.contains(&p) || own.contains(&p)) && !matches!(own_constructor(s), Some(p) if shared.contains_key(p)));
        }
        others.extended.extend(shared.values().cloned());
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Shared(&shared, &own)));
        // They extend it: all that is stored in the prototype is there.
        for s in files.iter_mut().flatten().filter(|s| self::shared(s).is_some_and(|(p, _)| own.contains(&p))) {
            let ast::Stmt::Expr(e) = s else { continue };
            let ast::Expr::Assign(a) = &mut *e.expr else { continue };
            let args = vec![ast::ExprOrSpread { spread: None, expr: a.right.clone() }];
            let create = ast::MemberExpr { span: a.span, obj: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("Object".into(), a.span))), prop: ast::MemberProp::Ident(ast::IdentName::new("create".into(), a.span)) };
            *a.right = ast::Expr::Call(ast::CallExpr { span: a.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(create))), args, ..Default::default() });
        }
    }
    for s in files.iter().flatten() {
        if let Some((_, Says::Extends(q))) = says(s) {
            others.extended.insert(q);
        }
        others.empty.extend(nothing(s));
        others.first.extend(function(s).map(|(i, _)| i.sym.to_string()));
    }
    let declared = super::undeclared::declared(files);
    for s in files.iter().flatten() {
        if let Some((p, Says::Extends(q))) = says(s) {
            // `Array` and the like do nothing for them.
            if declared.contains(&q) || is_error(&q) {
                others.first.remove(&p);
            }
        }
    }
    others.all = Some(declared);
    borrowed(files);
    let mut bare = HashSet::new();
    let called = Called::of(files);
    files.iter_mut().for_each(|f| classes_with(f, &others, &mut bare));
    called.put(files);
    if !bare.is_empty() {
        make_bare(files, &bare);
    }
}

/// `C.call(this, x)` in the constructor function of a class that does not
/// extend `C`: what `C` does happens to this object, as in a copy of `C` that
/// is an arrow.
struct Borrows<'n> {
    functions: &'n HashMap<String, ast::Function>,
    /// The class that this one extends, and those whose copies this is in.
    parent: Option<&'n str>,
    around: Vec<String>,
    copies: &'n mut u32,
}

impl VisitMut for Borrows<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let Some((f, args)) = on_this(c) else { return };
        let Some(of) = name(&f).filter(|n| Some(*n) != self.parent && !self.around.iter().any(|a| a == n)) else { return };
        let Some(function) = self.functions.get(of) else { return };
        let Some(mut places) = super::modules::Copied::new(*self.copies + 1) else { return };
        *self.copies += 1;
        let mut function = function.clone();
        function.visit_mut_with(&mut places);
        let Some(body) = function.body.take() else { return };
        let params = function.params.into_iter().map(|p| p.pat).collect();
        let mut body = ast::ArrowFunctionBody::FunctionBody(body);
        self.around.push(of.to_string());
        body.visit_mut_with(self);
        self.around.pop();
        let arrow = ast::Expr::Arrow(ast::ArrowExpr { span: function.span, params, body: Box::new(body), ..Default::default() });
        c.callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(arrow) })));
        c.args = args;
    }
}

fn borrowed(files: &mut [Vec<ast::Stmt>]) {
    let mut uses = Uses::default();
    files.iter().for_each(|f| f.visit_with(&mut uses));
    let functions: HashMap<String, ast::Function> = files.iter().flatten().filter_map(function).filter(|(i, f)| uses.called.contains(&*i.sym) && !super::desugar::uses(&f.body, "arguments")).map(|(i, f)| (i.sym.to_string(), f.clone())).collect();
    if functions.is_empty() {
        return;
    }
    let parents: HashMap<String, String> = files.iter().flatten().filter_map(says).filter_map(|(p, s)| match s {
        Says::Extends(q) => Some((p, q)),
        _ => None,
    }).collect();
    let mut copies = 0;
    for s in files.iter_mut().flatten() {
        let Some(of) = function(s).map(|(i, _)| i.sym.to_string()) else { continue };
        if !uses.made.contains(&of) && !parents.contains_key(&of) {
            continue;
        }
        let mut change = Borrows { functions: &functions, parent: parents.get(&of).map(String::as_str), around: vec![of.clone()], copies: &mut copies };
        let f = match s {
            ast::Stmt::Decl(ast::Decl::Fn(f)) => &mut f.function,
            ast::Stmt::Decl(ast::Decl::Var(v)) => match v.decls[0].init.as_deref_mut() {
                Some(ast::Expr::Fn(f)) => &mut f.function,
                _ => continue,
            },
            _ => continue,
        };
        f.body.visit_mut_with(&mut change);
    }
}

/// Functions that are called without `new`, also where they are classes for
/// what is made with it: `P(x)` of those runs the function as it was, with
/// `undefined` for its `this`.
struct Called(HashMap<String, (ast::Ident, ast::Function)>);

/// What the name of that function ends with.
const PLAINLY: &str = "$plainly";

/// The names that are called.
#[derive(Default)]
struct Plainly(HashSet<String>);

impl Visit for Plainly {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            self.0.extend(name(f).map(str::to_string));
        }
        c.visit_children_with(self);
    }
}

/// `P(x)` as that of the function.
struct CallPlainly<'n>(&'n HashSet<String>);

impl VisitMut for CallPlainly<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        if let Some(n) = name(f).filter(|n| self.0.contains(*n)) {
            *f = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(format!("{n}{PLAINLY}").into(), f.span())));
        }
    }
}

/// `undefined` for the `this` of a function.
struct NoThis;

impl VisitMut for NoThis {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Assign(a) = e {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                if let (ast::Expr::This(_), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    a.right.visit_mut_with(self);
                    *e = super::this::call("__noThis", vec![super::records::text(&p.sym, m.span), (*a.right).clone()], a.span);
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
        if let ast::Expr::This(t) = e {
            *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), t.span));
        }
    }
}

impl Called {
    fn of(files: &[Vec<ast::Stmt>]) -> Called {
        let mut names = Plainly::default();
        files.iter().for_each(|f| f.visit_with(&mut names));
        let of = |s: &ast::Stmt| function(s).filter(|(i, _)| names.0.contains(&*i.sym)).map(|(i, f)| (i.sym.to_string(), (i.clone(), f.clone())));
        Called(files.iter().flatten().filter_map(of).collect())
    }

    /// Adds the functions of those that are classes now.
    fn put(mut self, files: &mut [Vec<ast::Stmt>]) {
        let mut names = Plainly::default();
        let mut hidden = HashSet::new();
        for f in files.iter() {
            f.visit_with(&mut names);
            f.visit_with(&mut Declared(&mut hidden));
        }
        let mut done = HashSet::new();
        for file in files.iter_mut() {
            let mut at = 0;
            while at < file.len() {
                at += 1;
                let ast::Stmt::Decl(ast::Decl::Class(c)) = &file[at - 1] else { continue };
                let class = c.ident.sym.to_string();
                if !names.0.contains(&class) || hidden.contains(&class) {
                    continue;
                }
                let Some((mut ident, mut function)) = self.0.remove(&class) else { continue };
                ident.sym = format!("{class}{PLAINLY}").into();
                function.body.visit_mut_with(&mut NoThis);
                let mut new = ast::FnDecl { ident, declare: false, function: Box::new(function) };
                let Some(mut places) = super::modules::Copied::new(0) else { continue };
                new.visit_mut_with(&mut places);
                file.insert(at, ast::Stmt::Decl(ast::Decl::Fn(new)));
                done.insert(class);
            }
        }
        if !done.is_empty() {
            files.iter_mut().for_each(|f| f.visit_mut_with(&mut CallPlainly(&done)));
        }
    }
}

/// `P` and `Q` in `P.prototype = Q.prototype;`: what is an instance of one is
/// one of the other, so `P` is only a function that makes some.
fn shared(s: &ast::Stmt) -> Option<(String, String)> {
    let (to, value) = stored(s)?;
    let (p, q) = (prototype(&to)?, prototype(value)?);
    (p != q).then(|| (p.to_string(), q.to_string()))
}

/// `P.prototype = ...;`
fn whole_prototype(s: &ast::Stmt) -> bool {
    matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) if prototype(&ast::Expr::Member(m.clone())).is_some()))
}

/// `P` in `P.prototype.constructor = P;`
fn own_constructor(s: &ast::Stmt) -> Option<&str> {
    let (to, value) = stored(s)?;
    let p = name(value)?;
    let (of, what) = member(&to)?;
    (what == "constructor" && prototype(of) == Some(p)).then_some(p)
}

fn stored(s: &ast::Stmt) -> Option<(ast::Expr, &ast::Expr)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(a) = &*e.expr else { return None };
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => Some((ast::Expr::Member(m.clone()), &a.right)),
        _ => None,
    }
}

/// `P.prototype` and `x instanceof P` as those of `Q`, and `new P(x)`, which
/// gives what `P` returns, as a call, but for those that make their own.
struct Shared<'n>(&'n HashMap<String, String>, &'n HashSet<String>);

/// Whether a function stores something in its `this`.
fn fills(f: &ast::Function) -> bool {
    struct Fills(bool);
    impl Visit for Fills {
        fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
            self.0 |= matches!(t, ast::SimpleAssignTarget::Member(m) if m.obj.is_this());
            t.visit_children_with(self);
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let mut fills = Fills(false);
    f.body.visit_with(&mut fills);
    fills.0
}

/// The names that are used as values: not only called, made, asked for with
/// `instanceof` or for their `prototype`.
#[derive(Default)]
struct Values(HashSet<String>);

impl Visit for Values {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                self.0.insert(i.sym.to_string());
            }
            ast::Expr::Member(m) if prototype(e).is_some() => m.prop.visit_with(self),
            ast::Expr::New(n) if n.callee.is_ident() => n.args.visit_with(self),
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) => c.args.visit_with(self),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.right.is_ident() => b.left.visit_with(self),
            e => e.visit_children_with(self),
        }
    }
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        if own_constructor(s).is_none() {
            s.visit_children_with(self);
        }
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
}

impl VisitMut for Shared<'_> {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        if shared(s).is_none() {
            s.visit_mut_children_with(self);
        }
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        if let Some(q) = prototype(&ast::Expr::Member(m.clone())).and_then(|p| self.0.get(p)) {
            m.obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(q.as_str().into(), m.obj.span())));
            return;
        }
        m.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf => {
                if let Some(q) = name(&b.right).and_then(|p| self.0.get(p)) {
                    b.right = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(q.as_str().into(), b.right.span())));
                }
            }
            ast::Expr::New(n) if name(&n.callee).is_some_and(|p| self.0.contains_key(p) && !self.1.contains(p)) => {
                *e = ast::Expr::Call(ast::CallExpr { span: n.span, callee: ast::Callee::Expr(n.callee.clone()), args: n.args.take().unwrap_or_default(), ..Default::default() });
            }
            _ => {}
        }
    }
}

/// The name of a function that does nothing.
fn nothing(s: &ast::Stmt) -> Option<String> {
    function(s).filter(|(_, f)| f.body.as_ref().is_some_and(|b| b.stmts.is_empty())).map(|(i, _)| i.sym.to_string())
}

/// Whether `new f()` is the object that `new` made.
fn gives_nothing(f: &ast::Function) -> bool {
    !f.is_async && !f.is_generator && f.body.as_ref().is_some_and(|b| !super::desugar::returns_value(&b.stmts))
}

pub(super) fn classes(stmts: &mut Vec<ast::Stmt>) {
    let mut all = [std::mem::take(stmts)];
    borrowed(&mut all);
    let [mut own] = all;
    classes_with(&mut own, &Others::default(), &mut HashSet::new());
    *stmts = own;
}

/// Makes classes of the functions of `stmts` that are used as such.
fn classes_with(stmts: &mut Vec<ast::Stmt>, others: &Others, bare: &mut HashSet<String>) {
    for s in stmts.iter_mut() {
        if let Some(new) = unwrapped(s) {
            *s = new;
        }
    }
    let mut uses = Uses::default();
    stmts.visit_with(&mut uses);
    // `const K = o.kind; new K()` can make one of any of them.
    let known: HashSet<&str> = stmts.iter().filter_map(function).map(|(i, _)| &*i.sym).collect();
    let unknown = |n: &String| !known.contains(&**n) && super::known::kind(n).is_none() && !stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Class(c)) if *c.ident.sym == **n));
    if uses.made.iter().any(unknown) {
        uses.held.clear();
    }
    let mut said: Vec<Option<(String, Says)>> = stmts.iter().map(says).collect();
    let mut stored = None;
    for (at, s) in stmts.iter().enumerate() {
        let ast::Stmt::Expr(e) = s else { continue };
        let ast::Expr::Assign(a) = &*e.expr else { continue };
        let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), ast::Expr::Lit(_)) = (&a.left, &*a.right) else { continue };
        let to = ast::Expr::Member(m.clone());
        let Some((_, prop)) = member(&to).filter(|(of, _)| prototype(of).is_some()) else { continue };
        // That of an error becomes a field.
        let of = said[at].as_ref().map(|s| &s.0);
        if prop == "name" && said.iter().flatten().any(|(p, what)| Some(p) == of && matches!(what, Says::Extends(_))) {
            continue;
        }
        // The assignment itself is one store.
        let names = stored.get_or_insert_with(|| {
            let mut names = Stores::default();
            stmts.visit_with(&mut names);
            names.0
        });
        // Those on other prototypes, too, are no stores in an instance.
        let same = stmts.iter().filter_map(self::stored).filter(|(to, v)| v.is_lit() && member(to).is_some_and(|(of, x)| x == prop && prototype(of).is_some())).count();
        if names.iter().filter(|n| *n == prop).count() > same {
            said[at] = None;
        }
    }
    let mut is_class: HashSet<&str> = others.extended.iter().map(|q| &**q).collect();
    for (p, what) in said.iter().flatten() {
        match what {
            Says::Static(..) => {}
            Says::Extends(q) => is_class.extend([&**p, &**q]),
            _ => {
                is_class.insert(p);
            }
        }
    }
    let empty: HashSet<String> = stmts.iter().filter_map(nothing).chain(others.empty.iter().cloned()).collect();
    let mut made: HashSet<String> = HashSet::new();
    let mut called = HashSet::new();
    for s in stmts.iter_mut() {
        let (p, new) = match s {
            ast::Stmt::Decl(ast::Decl::Class(c)) => (c.ident.sym.to_string(), None),
            _ => {
                let Some((i, f)) = function(s) else { continue };
                let p = i.sym.to_string();
                let mut own = Uses::default();
                f.body.visit_with(&mut own);
                if !is_class.contains(&*p) && !(uses.made.contains(&p) && (own.this || !uses.called.contains(&p) && gives_nothing(f))) && !(constructs(&p, f) && !uses.called.contains(&p) && !uses.is_method(&p)) {
                    continue;
                }
                let extends = said.iter().flatten().find_map(|(q, what)| match what {
                    Says::Extends(parent) if *q == p => Some(&**parent),
                    _ => None,
                });
                let Some(class) = class(&p, f, extends, extends.is_some_and(|q| empty.contains(q) || others.all.as_ref().is_some_and(|all| !all.contains(q))), (&others.first, &mut *bare), s.span()) else { continue };
                if without_new(f, &p) {
                    called.insert(p.clone());
                }
                let ident = i.clone();
                (p, Some(ast::ClassDecl { ident, declare: false, class: Box::new(class) }))
            }
        };
        if let Some(new) = new {
            *s = ast::Stmt::Decl(ast::Decl::Class(new));
        }
        made.insert(p);
    }
    keep_older(stmts, &mut said, &made);
    let mut members: Vec<(String, ast::ClassMember)> = Vec::new();
    // One that can have the member from another class gets its own later.
    let extends = |s: &ast::Stmt| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some((c.ident.sym.to_string(), name(c.class.super_class.as_deref()?)?.to_string())),
        _ => None,
    };
    let extends: HashMap<String, String> = stmts.iter().filter_map(extends).collect();
    // The static members that the classes have themselves come first.
    let mut statics: HashSet<(String, String)> = HashSet::new();
    for s in stmts.iter() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        for m in &c.class.body {
            let name = match m {
                ast::ClassMember::Method(m) if m.is_static => super::objects::prop_name(&m.key),
                ast::ClassMember::ClassProp(f) if f.is_static => super::objects::prop_name(&f.key),
                _ => None,
            };
            statics.extend(name.map(|n| (c.ident.sym.to_string(), n)));
        }
    }
    let mut said = said.into_iter();
    let mut read = ReadNow::default();
    // Those whose prototype is another object than the one they had, whose
    // `constructor` was not enumerable.
    let mut replaced = HashSet::new();
    stmts.retain(|s| {
        read.at += 1;
        s.visit_with(&mut read);
        let Some((p, what)) = said.next().flatten().filter(|(p, _)| made.contains(p)) else { return true };
        match what {
            Says::Members(mut all) => {
                if whole_prototype(s) {
                    replaced.insert(p.clone());
                }
                if !replaced.contains(&p) {
                    all.retain(|m| !matches!(m, ast::ClassMember::Empty(_)));
                }
                // Those of a class are not enumerable, but those that are
                // stored are.
                if matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(_)) || matches!(&*e.expr, ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "assign"))) {
                    all.iter_mut().for_each(|m| if let ast::ClassMember::Method(m) = m { m.is_override = true });
                }
                members.extend(all.into_iter().map(|m| (p.clone(), m)));
            }
            Says::Static(m, whole) => {
                let name = match &m {
                    ast::ClassMember::Method(m) => super::objects::prop_name(&m.key),
                    ast::ClassMember::ClassProp(f) => super::objects::prop_name(&f.key),
                    _ => None,
                };
                let name = name.unwrap_or_default();
                let (mut at, mut far) = (&p, 0);
                while let Some(q) = extends.get(at).filter(|_| far < 100) {
                    // A function that nothing reads before is there from the start.
                    let first = whole && matches!(m, ast::ClassMember::Method(_)) && read.first.get(&(p.clone(), name.clone())).is_none_or(|&at| at == read.at);
                    if !first && statics.contains(&(q.clone(), name.clone())) {
                        return true;
                    }
                    (at, far) = (q, far + 1);
                }
                // Stored again: only the first makes the member.
                if !statics.insert((p.clone(), name)) {
                    return true;
                }
                members.push((p, m));
                return !whole;
            }
            Says::Extends(_) | Says::Nothing => {
                if whole_prototype(s) {
                    replaced.insert(p);
                }
            }
        }
        false
    });
    for s in stmts.iter_mut() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let has = |m: &ast::ClassMember| match m {
            ast::ClassMember::Method(m) => super::objects::prop_name(&m.key).map(|k| (k, m.is_static, m.kind == ast::MethodKind::Setter)),
            ast::ClassMember::ClassProp(f) => super::objects::prop_name(&f.key).map(|k| (k, f.is_static, false)),
            _ => None,
        };
        let extends = c.class.super_class.is_some();
        for (_, m) in members.iter().filter(|(p, _)| *p == *c.ident.sym) {
            // `E.prototype.name = "E"` of an error is the field that errors have.
            let field = match m {
                ast::ClassMember::Method(m) if extends && m.kind == ast::MethodKind::Getter && super::objects::prop_name(&m.key).as_deref() == Some("name") => match &m.function.body.as_ref().map(|b| &b.stmts[..]) {
                    Some([ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })]) if e.is_lit() => Some(ast::ClassMember::ClassProp(ast::ClassProp { span: m.span, key: m.key.clone(), value: Some(e.clone()), ..Default::default() })),
                    _ => None,
                },
                _ => None,
            };
            let m = field.as_ref().unwrap_or(m);
            // The last one written is the one there is.
            c.class.body.retain(|old| has(old).is_none() || has(old) != has(m));
            c.class.body.push(m.clone());
        }
        super::compiled::error_fields(&mut c.class, &HashSet::new());
        if let Some(parent) = c.class.super_class.as_deref().and_then(name).map(str::to_string) {
            for m in &mut c.class.body {
                if let ast::ClassMember::Method(m) = m {
                    m.function.body.visit_mut_with(&mut Super(&parent));
                }
            }
        }
    }
    if !called.is_empty() {
        let mut others = HashSet::new();
        stmts.visit_with(&mut Declared(&mut others));
        called.retain(|p| !others.contains(p));
        stmts.visit_mut_with(&mut WithNew(called));
    }
}

/// `Object.defineProperty(this, "x", { value: v })` in a class as
/// `(this.x = v, this)`. If the property is not enumerable, the class gets a
/// field with marks that no program can write together (`abstract x!`), which
/// `records.rs` hides.
#[derive(Default)]
pub(super) struct OnThis {
    in_class: bool,
    hides: BTreeSet<String>,
}

pub(super) fn is_marked(p: &ast::ClassProp) -> bool {
    p.is_abstract && p.definite && !p.is_static
}

/// Whether a class has such a field.
pub(super) fn any_marked(files: &[Vec<ast::Stmt>]) -> bool {
    struct Marked(bool);
    impl Visit for Marked {
        fn visit_class_prop(&mut self, p: &ast::ClassProp) {
            self.0 |= is_marked(p);
            p.visit_children_with(self);
        }
    }
    let mut found = Marked(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// The value of a descriptor with only a value, and whether it is enumerable.
pub(super) fn plain_value(o: &ast::Expr) -> Option<(ast::Expr, bool)> {
    let ast::Expr::Object(o) = o else { return None };
    let (mut value, mut shown) = (None, false);
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let (what, v) = match &**p {
            ast::Prop::KeyValue(kv) => (super::objects::prop_name(&kv.key)?, (*kv.value).clone()),
            ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i.clone())),
            _ => return None,
        };
        match (&*what, &v) {
            ("value", _) => value = Some(v),
            ("enumerable", ast::Expr::Lit(ast::Lit::Bool(b))) => shown = b.value,
            ("writable" | "configurable", ast::Expr::Lit(ast::Lit::Bool(_))) => {}
            _ => return None,
        }
    }
    Some((value?, shown))
}

impl VisitMut for OnThis {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let old = std::mem::replace(self, OnThis { in_class: true, hides: BTreeSet::new() });
        c.body.visit_mut_with(self);
        let found = std::mem::replace(self, old);
        let known: HashSet<String> = (c.body.iter())
            .filter_map(|m| match m {
                ast::ClassMember::ClassProp(p) if !p.is_static => super::objects::prop_name(&p.key),
                ast::ClassMember::Method(m) if !m.is_static => super::objects::prop_name(&m.key),
                _ => None,
            })
            .collect();
        for m in &mut c.body {
            if let ast::ClassMember::ClassProp(p) = m {
                if !p.is_static && super::objects::prop_name(&p.key).is_some_and(|n| found.hides.contains(&n)) {
                    (p.is_abstract, p.definite) = (true, true);
                }
            }
        }
        let new = found.hides.into_iter().filter(|n| !known.contains(n));
        let new = new.map(|n| ast::ClassMember::ClassProp(ast::ClassProp { span: c.span, key: key(&n, c.span), is_abstract: true, definite: true, ..Default::default() }));
        c.body.splice(0..0, new.collect::<Vec<_>>());
        c.super_class.visit_mut_with(self);
    }
    fn visit_mut_class_member(&mut self, m: &mut ast::ClassMember) {
        // `this` is the class itself there.
        let is_static = match m {
            ast::ClassMember::Method(m) => m.is_static,
            ast::ClassMember::PrivateMethod(m) => m.is_static,
            ast::ClassMember::ClassProp(p) => p.is_static,
            ast::ClassMember::PrivateProp(p) => p.is_static,
            ast::ClassMember::StaticBlock(_) => true,
            _ => false,
        };
        let old = std::mem::replace(&mut self.in_class, !is_static);
        match m {
            ast::ClassMember::Method(m) => m.function.visit_mut_children_with(self),
            ast::ClassMember::PrivateMethod(m) => m.function.visit_mut_children_with(self),
            _ => m.visit_mut_children_with(self),
        }
        self.in_class = old;
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let old = std::mem::replace(&mut self.in_class, false);
        f.visit_mut_children_with(self);
        self.in_class = old;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &*e else { return };
        if !self.in_class || !super::is_member(&c.callee, "Object", "defineProperty") {
            return;
        }
        let [of, name, about] = &c.args[..] else { return };
        let (ast::Expr::This(this), ast::Expr::Lit(ast::Lit::Str(k))) = (&*of.expr, &*name.expr) else { return };
        let Some((value, shown)) = plain_value(&about.expr) else { return };
        let (k, span) = (k.value.to_string_lossy().into_owned(), c.span);
        let left = ast::MemberExpr { span, obj: of.expr.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new(k.as_str().into(), span)) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
        let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) });
        let all = ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(set), Box::new(ast::Expr::This(*this))] });
        if !shown {
            self.hides.insert(k);
        }
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(all) });
    }
}

/// The names of methods that are no identifiers, as in `"a/b"() { ... }`.
#[derive(Default)]
struct Quoted(HashSet<String>);

impl Quoted {
    fn add(&mut self, name: &str) {
        // Those that a name in the text format of WebAssembly can have.
        let fits = |c: char| c.is_ascii_alphanumeric() || "_$@/:-+*~!?=<>&|^#".contains(c);
        if name.chars().all(fits) && name.starts_with(|c: char| !c.is_ascii_digit()) {
            self.0.insert(name.to_string());
        }
    }
}

impl Visit for Quoted {
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        match &m.key {
            ast::PropName::Str(s) => self.add(&s.value.to_string_lossy()),
            // It was one before (`quoted.rs`).
            ast::PropName::Ident(i) if i.sym.contains(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '$' | '%')) => _ = self.0.insert(i.sym.to_string()),
            _ => {}
        }
        m.visit_children_with(self);
    }
    // `P.prototype["a/b"] = ...`
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            if let (Some(_), ast::MemberProp::Computed(c)) = (prototype(&m.obj), &m.prop) {
                if let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(&c.expr) {
                    self.add(&s.value.to_string_lossy());
                }
            }
        }
        t.visit_children_with(self);
    }
}

impl VisitMut for Quoted {
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        p.visit_mut_children_with(self);
        let ast::MemberProp::Computed(c) = p else { return };
        let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(&c.expr) else { return };
        let name = s.value.to_string_lossy();
        if self.0.contains(&*name) {
            *p = ast::MemberProp::Ident(ast::IdentName::new((&*name).into(), c.span));
        }
    }
    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        p.visit_mut_children_with(self);
        let ast::PropName::Str(s) = p else { return };
        let name = s.value.to_string_lossy();
        if self.0.contains(&*name) {
            *p = ast::PropName::Ident(ast::IdentName::new((&*name).into(), s.span));
        }
    }
}

/// `Symbol["for"]` as `Symbol.for`, which compilers write for old engines.
struct Symbols;

impl VisitMut for Symbols {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        let ast::MemberProp::Computed(c) = &m.prop else { return };
        if let (Some("Symbol"), ast::Expr::Lit(ast::Lit::Str(s))) = (name(&m.obj), super::strip(&c.expr)) {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new((&*s.value.to_string_lossy()).into(), c.span));
        }
    }
}

/// `{ "": x }` as ``{ [``]: x }``: no field has that name.
struct Unnamed;

impl VisitMut for Unnamed {
    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        o.visit_mut_children_with(self);
        for p in &mut o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let ast::Prop::KeyValue(kv) = &mut **p else { continue };
            if let ast::PropName::Str(s) = &kv.key {
                if s.value.is_empty() {
                    let span = s.span;
                    kv.key = ast::PropName::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Tpl(ast::Tpl { span, exprs: Vec::new(), quasis: vec![ast::TplElement { span, tail: true, cooked: Some("".into()), raw: "".into() }] })) });
                }
            }
        }
    }
}

pub(super) fn quoted_in(module: &mut ast::Module) {
    module.visit_mut_with(&mut Symbols);
    module.visit_mut_with(&mut Unnamed);
    let mut names = Quoted::default();
    module.visit_with(&mut names);
    if !names.0.is_empty() {
        module.visit_mut_with(&mut names);
    }
}

/// Methods with such names as those with any other.
pub(super) fn quoted(files: &mut [Vec<ast::Stmt>]) {
    let mut names = Quoted::default();
    files.iter().for_each(|f| f.visit_with(&mut names));
    if !names.0.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut names));
    }
}

/// A method of lists that changes its `this`, for one that is no list.
pub(super) fn on_object(m: &str) -> Option<String> {
    Some(match m {
        m @ ("sort" | "reverse" | "fill") => format!("function ({0}) {{ const all = Array.from(this); all.{m}({0}); for (let i = 0; i < all.length; i++) this[i] = all[i]; return this; }}", match m { "sort" => "f", "fill" => "x, from, to", _ => "" }),
        "splice" => "function (...a) { const all = Array.from(this), was = all.length; let at = a.length > 0 ? Math.trunc(Number(a[0])) || 0 : 0; at = at < 0 ? Math.max(was + at, 0) : Math.min(at, was); const n = a.length < 2 ? (a.length > 0 ? was - at : 0) : Math.min(Math.max(Math.trunc(Number(a[1])) || 0, 0), was - at); const next = all.slice(0, at).concat(a.slice(2), all.slice(at + n)); for (let i = 0; i < next.length; i++) this[i] = next[i]; for (let i = next.length; i < was; i++) delete this[i]; this.length = next.length; return all.slice(at, at + n); }".to_string(),
        _ => return None,
    })
}
