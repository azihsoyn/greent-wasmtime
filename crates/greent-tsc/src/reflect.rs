//! Proxies, `Object.create`, `Object.defineProperty` and prototypes as values
//! in JavaScript. Their code is in `reflect.ts`. Only a program that uses one
//! gets it, with the lines of `library.ts` that start with `//%p `.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::{Compiler, Func, R, Ty};

/// Is in the library of a program with any of these.
const HERE: &str = "__proxyCalled";

/// `f` in `Object.f(...)`.
fn on_object(c: &ast::CallExpr) -> Option<&str> {
    static_of(c, "Object")
}

fn static_of<'a>(c: &'a ast::CallExpr, of: &str) -> Option<&'a str> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return None };
    matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == of).then_some(&*p.sym)
}

fn is_prototype(e: &ast::Expr) -> bool {
    matches!(super::strip(e), ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(_)))
}

fn call(f: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(f, span))), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

/// `C.isPrototypeOf(x)` of a class as `__isAbove(C, x)`.
struct Above {
    classes: std::collections::HashSet<String>,
    declared: std::collections::HashSet<String>,
    any: bool,
}

impl VisitMut for Above {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        let (ast::Callee::Expr(f), [x]) = (&c.callee, &c.args[..]) else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(f) else { return };
        let ast::Expr::Ident(of) = super::strip(obj) else { return };
        let class = self.classes.contains(&*of.sym) || super::globals::CLASSES.contains(&&*of.sym) && !self.declared.contains(&*of.sym);
        if &*p.sym == "isPrototypeOf" && x.spread.is_none() && class {
            self.any = true;
            *e = call("__isAbove", vec![ast::Expr::Ident(of.clone()), (*x.expr).clone()], c.span);
        }
    }
}

struct Uses {
    any: bool,
    creates: bool,
}

impl Visit for Uses {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.any |= a.op == ast::AssignOp::Assign && is_prototype(&a.right);
        a.visit_children_with(self);
    }
    // `Proxy` as a value.
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && u.arg.is_ident() => {}
            ast::Expr::Ident(i) => self.any |= &*i.sym == "Proxy",
            e => e.visit_children_with(self),
        }
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        self.any |= matches!(p, ast::Prop::Shorthand(i) if &*i.sym == "Proxy");
        p.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.any |= matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Proxy");
        n.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.any |= matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__asPrototype") || f.is_ident_ref_to("__prototype"));
        match on_object(c) {
            Some("create") => {
                let first = c.args.first().map(|a| super::strip(&a.expr));
                let made = !matches!(first, Some(ast::Expr::Lit(ast::Lit::Null(_)))) || c.args.len() > 1;
                self.creates |= made && !first.is_some_and(is_prototype);
            }
            Some("defineProperty" | "defineProperties" | "getOwnPropertyDescriptor" | "getOwnPropertyDescriptors" | "getPrototypeOf") => self.any = true,
            _ => self.any |= matches!(static_of(c, "Reflect"), Some("get" | "set" | "deleteProperty" | "defineProperty" | "getOwnPropertyDescriptor" | "getPrototypeOf")),
        }
        c.visit_children_with(self);
    }
}

/// `x === P.prototype` as `(x, false)`, in a program that has no prototypes as
/// values.
struct Never;

impl VisitMut for Never {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = e else { return };
        let equal = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => true,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => false,
            _ => return,
        };
        let x = match (is_prototype(&b.left), is_prototype(&b.right)) {
            (true, false) => &b.right,
            (false, true) => &b.left,
            _ => return,
        };
        let span = b.span;
        let known = Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: !equal })));
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![x.clone(), known] })) });
    }
}

struct Rewrite {
    creates: bool,
}

impl VisitMut for Rewrite {
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        f.visit_mut_children_with(self);
        if self.creates {
            let span = f.right.span();
            let x = std::mem::replace(&mut f.right, Box::new(ident("undefined", span)));
            f.right = Box::new(call("__inherited", vec![*x], span));
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            // The `constructor` of an object is that of its prototype.
            if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") {
                if let ast::Expr::Call(c) = &*m.obj {
                    if let (Some("getPrototypeOf"), [x]) = (on_object(c), &c.args[..]) {
                        m.obj = x.expr.clone();
                    }
                }
            }
        }
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::Call(c) if on_object(c).or(static_of(c, "Reflect")) == Some("getPrototypeOf") && matches!(&c.args[..], [a] if a.spread.is_none()) => {
                let (span, x) = (c.span, (*c.args[0].expr).clone());
                if !matches!(super::strip(&x), ast::Expr::Ident(_) | ast::Expr::This(_)) {
                    // Once, in a variable: `(x => ...)(e)`.
                    let name = ident("x$proto", span);
                    let mut inner = ast::Expr::Call(ast::CallExpr { args: vec![arg(name)], ..c.clone() });
                    self.visit_mut_expr(&mut inner);
                    let param = ast::Pat::Ident(ast::Ident::new_no_ctxt("x$proto".into(), span).into());
                    let f = ast::ArrowExpr { span, params: vec![param], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(inner))), ..Default::default() };
                    let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) });
                    *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![arg(x)], ..Default::default() });
                    return;
                }
                let prop = ast::MemberProp::Ident(ast::IdentName::new("constructor".into(), span));
                let of = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x.clone()), prop });
                *e = call("__protoOf", vec![x, of], span);
            }
            // `f.fn = P.prototype`
            ast::Expr::Assign(a) if is_prototype(&a.right) && a.op == ast::AssignOp::Assign => {
                if let ast::Expr::Member(m) = super::strip(&a.right).clone() {
                    a.right = Box::new(call("__prototype", vec![*m.obj], m.span));
                }
            }
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") && is_prototype(&m.obj) => {
                if let ast::Expr::Member(of) = super::strip(&m.obj) {
                    *e = (*of.obj).clone();
                }
            }
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq | ast::BinaryOp::EqEq | ast::BinaryOp::NotEq) => {
                for side in [&mut b.left, &mut b.right] {
                    if is_prototype(side) {
                        let ast::Expr::Member(m) = super::strip(side) else { continue };
                        **side = call("__prototype", vec![(*m.obj).clone()], m.span);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `{ a, get b() {}, [k]: c }` as `Object.assign(Object.defineProperty({ a },
/// "b", { get() {}, ... }), { [k]: c })`: an object whose names are not all
/// known is a table, and this is how a table has getters and setters.
struct Accessors {
    /// The names of the properties that are deleted.
    deleted: std::collections::HashSet<String>,
    /// What is stored in properties of variables.
    stored: super::this::Stored,
    /// The variable that gets the next expression.
    name: Option<String>,
    /// Whether the program asks for descriptors.
    described: bool,
    /// Whether objects can become the prototypes of others, whose `this` their
    /// accessors then get.
    inherited: bool,
    /// The variables whose objects get a prototype.
    given: std::collections::HashSet<String>,
}

/// `x` in `Object.setPrototypeOf(x, p)`.
#[derive(Default)]
struct Given(std::collections::HashSet<String>);

impl Visit for Given {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if on_object(c).or(static_of(c, "Reflect")) == Some("setPrototypeOf") {
            self.0.extend(c.args.first().and_then(|a| super::strip(&a.expr).as_ident()).map(|i| i.sym.to_string()));
        }
        c.visit_children_with(self);
    }
}

impl VisitMut for Accessors {
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let ast::Pat::Ident(i) = &d.name {
            self.name = Some(i.id.sym.to_string());
        }
        d.init.visit_mut_with(self);
        self.name = None;
        d.name.visit_mut_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let name = self.name.take();
        e.visit_mut_children_with(self);
        if let ast::Expr::Call(c) = e {
            if matches!(on_object(c), Some("defineProperty" | "defineProperties")) {
                if let Some(ast::ExprOrSpread { spread: None, expr }) = c.args.first_mut() {
                    in_table(expr);
                }
            }
        }
        let ast::Expr::Object(o) = e else { return };
        let mut open = name.as_ref().is_some_and(|n| self.given.contains(n));
        open |= super::this::grows(o, name.and_then(|n| self.stored.get(&n)));
        let mut has = false;
        for p in &o.props {
            let accessor = matches!(p, ast::PropOrSpread::Prop(p) if matches!(**p, ast::Prop::Getter(_) | ast::Prop::Setter(_)));
            let key = match p {
                ast::PropOrSpread::Spread(_) => {
                    open = true;
                    continue;
                }
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Getter(g) => {
                        has = true;
                        &g.key
                    }
                    ast::Prop::Setter(s) => {
                        has = true;
                        &s.key
                    }
                    ast::Prop::KeyValue(kv) => &kv.key,
                    ast::Prop::Method(m) => &m.key,
                    _ => continue,
                },
            };
            open |= matches!(key, ast::PropName::Ident(k) if self.deleted.contains(&*k.sym));
            // `get "a b"() {}` cannot be the name of an accessor of a class.
            open |= accessor && super::objects::prop_name(key).is_some_and(|n| !n.starts_with('@') && ast::Ident::verify_symbol(&n).is_err());
            // Its functions can become those of another object.
            open |= self.described && accessor;
            open |= self.inherited && matches!(p, ast::PropOrSpread::Prop(p) if match &**p {
                ast::Prop::Getter(g) => super::this::takes(&g.function),
                // A store to an object below it has to find it.
                ast::Prop::Setter(_) => true,
                _ => false,
            });
            open |= matches!(key, ast::PropName::Computed(c) if !matches!(super::strip(&c.expr), ast::Expr::Lit(_)));
        }
        if open && has {
            *e = in_steps(o);
        }
    }
}

/// An object literal with methods can have a type of its own. Where
/// properties are defined later, `Object.assign({}, literal)` makes a table.
fn in_table(e: &mut ast::Expr) {
    let ast::Expr::Object(o) = e else { return };
    let takes = |p: &ast::PropOrSpread| match p {
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::Method(_) => true,
            ast::Prop::KeyValue(kv) => matches!(super::strip(&kv.value), ast::Expr::Fn(f) if super::this::takes(&f.function)),
            _ => false,
        },
        _ => false,
    };
    if !o.props.iter().any(takes) {
        return;
    }
    let span = o.span;
    let prop = ast::MemberProp::Ident(ast::IdentName::new("assign".into(), span));
    let f = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("Object", span)), prop });
    // The inference knows them by where they start: this is the last brace.
    let end = Span::new(span.hi - swc_common::BytePos(1), span.hi);
    let empty = ast::Expr::Object(ast::ObjectLit { span: end, props: Vec::new() });
    let args = vec![arg(empty), arg(std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span })))];
    *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
}

fn in_steps(o: &ast::ObjectLit) -> ast::Expr {
    let on = |f: &str, args: Vec<ast::Expr>, span: Span| {
        let prop = ast::MemberProp::Ident(ast::IdentName::new(f.into(), span));
        let f = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("Object", span)), prop });
        ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: args.into_iter().map(arg).collect(), ..Default::default() })
    };
    let literal = |props: Vec<ast::PropOrSpread>, span: Span| ast::Expr::Object(ast::ObjectLit { span, props });
    let name = |n: &str, span: Span| ast::PropName::Ident(ast::IdentName::new(n.into(), span));
    let prop = |p: ast::Prop| ast::PropOrSpread::Prop(Box::new(p));
    let mut made: Option<ast::Expr> = None;
    let mut plain: Vec<ast::PropOrSpread> = Vec::new();
    let close = |made: &mut Option<ast::Expr>, plain: &mut Vec<ast::PropOrSpread>| {
        let props = std::mem::take(plain);
        *made = Some(match made.take() {
            None => {
                let mut first = literal(props, o.span);
                in_table(&mut first);
                first
            }
            Some(m) if props.is_empty() => m,
            Some(m) => {
                let span = props[0].span();
                on("assign", vec![m, literal(props, span)], o.span)
            }
        });
    };
    let accessor = |p: &ast::PropOrSpread| match p {
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::Getter(g) => Some(("get", g.key.clone(), g.function.clone())),
            ast::Prop::Setter(s) => Some(("set", s.key.clone(), s.function.clone())),
            _ => None,
        },
        _ => None,
    };
    let mut i = 0;
    while i < o.props.len() {
        let p = &o.props[i];
        i += 1;
        let Some((how, key, function)) = accessor(p) else {
            plain.push(p.clone());
            continue;
        };
        close(&mut made, &mut plain);
        let span = p.span();
        let mut about = vec![prop(ast::Prop::Method(ast::MethodProp { key: name(how, span), function }))];
        // The setter after its getter, or the other way round.
        if let Some((other, k, function)) = o.props.get(i).and_then(accessor) {
            if other != how && same_key(&k, &key) {
                about.push(prop(ast::Prop::Method(ast::MethodProp { key: name(other, span), function })));
                i += 1;
            }
        }
        for n in ["enumerable", "configurable"] {
            let value = Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true })));
            about.push(prop(ast::Prop::KeyValue(ast::KeyValueProp { key: name(n, span), value })));
        }
        let text = |s: swc_ecma_ast::Str| ast::Expr::Lit(ast::Lit::Str(s));
        let key = match key {
            ast::PropName::Ident(k) => text(ast::Str { span, value: k.sym.as_str().into(), raw: None }),
            ast::PropName::Str(s) => text(s),
            ast::PropName::Num(n) => ast::Expr::Lit(ast::Lit::Num(n)),
            ast::PropName::BigInt(n) => ast::Expr::Lit(ast::Lit::BigInt(n)),
            ast::PropName::Computed(c) => *c.expr,
        };
        made = made.map(|m| on("defineProperty", vec![m, key, literal(about, span)], o.span));
    }
    close(&mut made, &mut plain);
    let made = made.expect("it was closed");
    if steps(&made) > 5 { in_turn(made, o.span) } else { made }
}

/// How many calls `f(g({ .. }, a), b)` are in each other.
fn steps(e: &ast::Expr) -> usize {
    match e {
        ast::Expr::Call(c) if c.span == e.span() && c.args.len() > 1 => 1 + steps(&c.args[0].expr),
        _ => 0,
    }
}

/// The calls of `in_steps` as `((o) => { g(o, a); f(o, b); return o; })({ .. })`:
/// the type of each call is looked for before it is compiled, so with many in
/// each other that takes too long.
fn in_turn(e: ast::Expr, span: Span) -> ast::Expr {
    struct Waits(bool);
    impl Visit for Waits {
        fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
            self.0 = true;
        }
        fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
            self.0 = true;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    }
    let mut waits = Waits(false);
    e.visit_with(&mut waits);
    if waits.0 {
        return e;
    }
    let own = Span::new(span.lo, span.lo + swc_common::BytePos(1));
    let made = ast::Ident::new("made%".into(), own, Default::default());
    let mut calls = Vec::new();
    let mut at = e;
    while steps(&at) > 0 {
        let ast::Expr::Call(mut c) = at else { unreachable!("it is a step") };
        // The first one makes the object.
        if matches!(&*c.args[0].expr, ast::Expr::Object(o) if o.props.is_empty()) {
            at = ast::Expr::Call(c);
            break;
        }
        at = std::mem::replace(&mut *c.args[0].expr, ast::Expr::Ident(made.clone()));
        calls.push(ast::Stmt::Expr(ast::ExprStmt { span: c.span, expr: Box::new(ast::Expr::Call(c)) }));
    }
    calls.reverse();
    calls.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Ident(made.clone()))) }));
    let body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts: calls, ..Default::default() });
    let f = ast::ArrowExpr { span, params: vec![ast::Pat::Ident(made.into())], body: Box::new(body), ..Default::default() };
    let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) })));
    ast::Expr::Call(ast::CallExpr { span, callee, args: vec![arg(at)], ..Default::default() })
}

fn same_key(a: &ast::PropName, b: &ast::PropName) -> bool {
    let of = |k: &ast::PropName| match k {
        ast::PropName::Ident(k) => Some(k.sym.to_string()),
        ast::PropName::Str(s) => Some(s.value.to_string_lossy().into_owned()),
        ast::PropName::Computed(c) => match &*c.expr {
            ast::Expr::Ident(i) => Some(format!("[{}]", i.sym)),
            _ => None,
        },
        _ => None,
    };
    of(a).is_some() && of(a) == of(b)
}

/// `k in A.prototype` for a class `A`, whose methods are known.
fn in_prototypes(files: &mut [Vec<ast::Stmt>]) {
    #[derive(Default)]
    struct Classes(HashMap<String, (Option<String>, Vec<String>)>);
    impl Visit for Classes {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            let names = c.class.body.iter().filter_map(|m| match m {
                ast::ClassMember::Method(m) if !m.is_static => super::objects::prop_name(&m.key),
                _ => None,
            });
            let parent = c.class.super_class.as_deref().and_then(|e| super::strip(e).as_ident()).map(|i| i.sym.to_string());
            self.0.insert(c.ident.sym.to_string(), (parent, names.collect()));
            c.class.visit_with(self);
        }
    }
    struct In(HashMap<String, (Option<String>, Vec<String>)>);
    impl VisitMut for In {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Bin(b) = &*e else { return };
            if b.op != ast::BinaryOp::In || !is_prototype(&b.right) {
                return;
            }
            let ast::Expr::Member(m) = super::strip(&b.right) else { return };
            let mut names: Vec<String> = ["constructor", "hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"].map(String::from).into();
            let (mut at, mut far) = (m.obj.as_ident().map(|i| i.sym.to_string()), 0);
            while let Some(c) = at {
                // One of the language, or whose parent is computed.
                let Some((parent, own)) = self.0.get(&c).filter(|_| far < 100) else { return };
                names.extend(own.iter().cloned());
                (at, far) = (parent.clone(), far + 1);
            }
            let span = b.span;
            let list = super::records::text(&format!("\n{}\n", names.join("\n")), span);
            let includes = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(list), prop: ast::MemberProp::Ident(ast::IdentName::new("includes".into(), span)) });
            let line = || Box::new(super::records::text("\n", span));
            let add = |left, right| Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::Add, left, right }));
            let key = *add(add(line(), b.left.clone()), line());
            *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(includes)), args: vec![arg(key)], ..Default::default() });
        }
    }
    let mut classes = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut classes));
    let mut rewrite = In(classes.0);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut rewrite));
}

/// Whether the program asks for descriptors, which have the getters.
fn describes(files: &[Vec<ast::Stmt>]) -> bool {
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= matches!(on_object(c), Some("getOwnPropertyDescriptor" | "getOwnPropertyDescriptors"));
            c.visit_children_with(self);
        }
    }
    let mut asks = Asks(false);
    files.iter().for_each(|f| f.visit_with(&mut asks));
    asks.0
}

/// Whether the program needs the code of `reflect.ts`. Its prototypes become
/// calls.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], sets: bool) -> bool {
    in_prototypes(files);
    let mut above = Above { classes: Default::default(), declared: super::undeclared::declared(files), any: false };
    above.classes.extend(files.iter().flatten().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c.ident.sym.to_string()) } else { None }));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut above));
    let mut uses = Uses { any: sets, creates: sets };
    files.iter().for_each(|f| f.visit_with(&mut uses));
    let inherited = uses.creates;
    let mut given = Given::default();
    files.iter().for_each(|f| f.visit_with(&mut given));
    let mut accessors = Accessors { given: given.0, inherited, deleted: super::untyped::deleted(files), stored: super::this::stored(files), name: None, described: describes(files) };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut accessors));
    let mut uses = Uses { any: sets || above.any, creates: sets };
    files.iter().for_each(|f| f.visit_with(&mut uses));
    if !uses.any && !uses.creates {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Never));
        return false;
    }
    let mut r = Rewrite { creates: uses.creates };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut r));
    true
}

pub(super) fn library(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16384);
    for line in text.lines() {
        out.push_str(line.trim_start().strip_prefix("//%p ").unwrap_or(line));
        out.push('\n');
    }
    out + include_str!("reflect.ts")
}

impl Compiler<'_> {
    pub(super) fn has_proxies(&self) -> bool {
        self.decls.contains_key(HERE)
    }

    /// `Object.create(P.prototype)`: an instance whose constructor does not run.
    pub(super) fn bare_instance(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return Ok(None) };
        if on_object(c) != Some("create") || !is_prototype(expr) || func.binding("Object").is_some() {
            return Ok(None);
        }
        let ast::Expr::Member(m) = super::strip(expr) else { return Ok(None) };
        let ast::Expr::Ident(of) = &*m.obj else { return Ok(None) };
        let Some(&id) = self.class_ids.get(&*of.sym) else { return Ok(None) };
        if self.classes[id].decl.is_abstract || self.classes[id].object.is_some() {
            return Ok(None);
        }
        if self.loose_arrays(func) && super::prototypes::is_error(&of.sym) {
            // It inherits its name and an empty message.
            return self.expr(func, &ast::Expr::New(ast::NewExpr { span: c.span, callee: m.obj.clone(), args: Some(Vec::new()), ..Default::default() })).map(Some);
        }
        self.bare.insert(id);
        func.emit(&format!("call $bare_{}", self.classes[id].name));
        Ok(Some(Ty::Obj(id)))
    }

    /// `Object.create(P.prototype) as P<T>` for a generic class `P`.
    pub(super) fn bare_as(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> bool {
        let (Ty::Obj(id), ast::Expr::Call(c)) = (want, super::strip(e)) else { return false };
        let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return false };
        let generic = |name: &str| self.classes[id].generic.as_ref().is_some_and(|g| g.0 == name);
        let of = matches!(super::strip(expr), ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(i) if generic(&i.sym)));
        if !of || on_object(c) != Some("create") || !is_prototype(expr) || func.binding("Object").is_some() || self.classes[id].decl.is_abstract || self.classes[id].object.is_some() {
            return false;
        }
        self.bare.insert(id);
        func.emit(&format!("call $bare_{}", self.classes[id].name));
        true
    }

    /// `Object.create(x)` and the others; `None` for anything else.
    pub(super) fn reflect(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        if !self.has_proxies() || !self.loose_arrays(func) || func.binding("Object").is_some() || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let on_reflect = static_of(c, "Reflect").filter(|_| func.binding("Reflect").is_none());
        let name = match (on_object(c), c.args.len()) {
            (None, 3) if on_reflect == Some("get") => "__getFor",
            (None, 3 | 4) if on_reflect == Some("set") => "__setOf",
            (None, 2) if on_reflect == Some("deleteProperty") => "__deleteOf",
            (None, 3) if on_reflect == Some("defineProperty") => "__defineOf",
            (None, 2) if on_reflect == Some("getOwnPropertyDescriptor") => "__describe",
            (Some("create"), 1 | 2) if !is_prototype(&c.args[0].expr) => "__create",
            (Some("defineProperty"), 3) => "__define",
            (Some("defineProperties"), 2) => "__defineAll",
            (Some("getOwnPropertyDescriptor"), 2) => "__describe",
            (Some("getOwnPropertyDescriptors"), 1) => "__describeAll",
            _ => return Ok(None),
        };
        // `{ constructor: C }`, which the types leave as it is.
        let bare = name.starts_with("__define") && matches!(super::strip(&c.args[0].expr), ast::Expr::Object(_));
        let first = if bare { super::untyped::as_dictionary((*c.args[0].expr).clone(), c.span) } else { (*c.args[0].expr).clone() };
        if name.starts_with("__define") {
            let ty = self.aside(func, &first)?.0;
            let ty = self.non_nullish(ty);
            if matches!(ty, Ty::Obj(c) if self.field(c, super::grown::MORE).is_none()) && self.record_value(ty).is_none() && !self.is_unknown(ty) {
                return self.err(c.span, "properties can only be defined on object literals yet");
            }
        }
        let mut args: Vec<ast::Expr> = std::iter::once(first).chain(c.args[1..].iter().map(|a| (*a.expr).clone())).collect();
        if name == "__setOf" {
            // Without the object that a setter has as `this`.
            args.truncate(3);
        }
        if name == "__create" && args.len() == 1 {
            args.push(ident("undefined", c.span));
        }
        let ast::Expr::Call(made) = call(name, args, c.span) else { unreachable!() };
        self.call(func, &made).map(Some)
    }

    /// `new Proxy(target, handler)`.
    pub(super) fn new_proxy(&mut self, func: &mut Func, n: &ast::NewExpr) -> R<Option<Ty>> {
        let (true, Some([t, h])) = (self.has_proxies() && self.loose_arrays(func), n.args.as_deref()) else { return Ok(None) };
        let ast::Expr::Call(made) = call("__proxy", vec![(*t.expr).clone(), (*h.expr).clone()], n.span) else { unreachable!() };
        self.call(func, &made).map(Some)
    }

    /// Before `$p_x.name` for the same: that of a function that is a proxy.
    pub(super) fn proxy_read(&mut self, func: &mut Func, name: &str) -> R<()> {
        let span = Span::default();
        func.emit("local.get $p_x\ncall $is_fn\nif");
        let ast::Expr::Call(c) = call("__proxyRead", vec![ident("%x", span), super::records::text(name, span)], span) else { unreachable!() };
        self.call(func, &c)?;
        func.emit("if");
        self.expr(func, &ident("__proxyResult", span))?;
        func.emit("return\nend\nend");
        Ok(())
    }

    /// The same for an instance of one of the library's classes that has a
    /// prototype of the program with `name`.
    pub(super) fn given_proto(&mut self, func: &mut Func, name: &str) -> R<()> {
        let span = Span::default();
        let run = |s: &mut Self, func: &mut Func, f: &str, args: Vec<ast::Expr>| match call(f, args, span) {
            ast::Expr::Call(c) => s.call(func, &c),
            _ => unreachable!(),
        };
        let key = super::records::text(name.strip_prefix("get.").unwrap_or(name), span);
        run(self, func, "__overHere", vec![ident("%x", span), key.clone()])?;
        func.emit("if");
        if name.starts_with("get.") {
            run(self, func, "__overRead", vec![ident("%x", span), key])?;
        } else {
            run(self, func, "__overCall", vec![ident("%x", span), key, ident("%a", span)])?;
        }
        func.emit("return\nend");
        Ok(())
    }

    /// Before `$p_x.name(...)` for the `$p_x` of any type of a function that
    /// `dynamic.rs` makes, with the arguments in `%a`: a proxy's own methods.
    pub(super) fn proxy_method(&mut self, func: &mut Func, name: &str) -> R<()> {
        let span = Span::default();
        let run = |s: &mut Self, func: &mut Func, f: &str, args: Vec<ast::Expr>| match call(f, args, span) {
            ast::Expr::Call(c) => s.call(func, &c),
            _ => unreachable!(),
        };
        run(self, func, "__isProxy", vec![ident("%x", span)])?;
        func.emit("if");
        let name = super::records::text(name, span);
        run(self, func, HERE, vec![ident("%x", span), name, ident("%a", span)])?;
        func.emit("if");
        self.expr(func, &ident("__proxyResult", span))?;
        func.emit("return\nend");
        self.expr(func, &ident("__proxyResult", span))?;
        func.emit("local.set $p_x\nend");
        Ok(())
    }
}
