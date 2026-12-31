//! `P.prototype = Object.create(Q.prototype, { m: { value: function () {} } })`
//! in JavaScript.
//!
//! It becomes one statement for the class that `P` extends and one
//! `Object.defineProperty(P.prototype, "m", { ... })` for each property, which
//! `prototypes.rs` knows. The prototype made from `Object.prototype` is `{}`.
//!
//! Also `self = Reflect.construct(Q, [x], new.target || P)` in the function
//! `P`, which is `Q.call(this, x); self = this`, as a function can extend a
//! class here.

use std::collections::HashMap;

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::prototypes::prototype;
use super::records::{arg, ident, text};

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut held = HashMap::new();
    let assigned = super::captures::assigned(m);
    for i in &m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in &v.decls {
            let (ast::Pat::Ident(x), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref()) else { continue };
            let names: Option<Vec<String>> = o.props.iter().map(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(kv) if kv.value.is_fn_expr() => super::objects::prop_name(&kv.key),
                    ast::Prop::Method(m) => super::objects::prop_name(&m.key),
                    _ => None,
                },
                ast::PropOrSpread::Spread(_) => None,
            }).collect();
            if let Some(names) = names.filter(|n| !n.is_empty() && n.iter().all(|n| matches!(&**n, "get" | "set")) && !assigned.contains(&*x.id.sym)) {
                held.insert(x.id.sym.to_string(), names);
            }
        }
    }
    m.visit_mut_with(&mut Split(held));
}

/// The variables that hold `{ get() { ... }, set(v) { ... } }`, with which of
/// both are there.
struct Split(HashMap<String, Vec<String>>);

/// `function () { return f.call(this); }` for a getter `f` that is no function
/// where it is described, and the like for a setter. Types are found by the
/// places of functions and parameters, so they get those of `at` and after.
fn calls(f: ast::Expr, name: &str, at: BytePos) -> ast::Expr {
    let place = |n: u32| Span::new(at + BytePos(n), at + BytePos(n));
    let span = f.span();
    let callee = ast::MemberExpr { span, obj: Box::new(f), prop: ast::MemberProp::Ident(ast::IdentName::new("call".into(), span)) };
    let v = ast::Ident::new_no_ctxt("v".into(), place(1));
    let this = arg(ast::Expr::This(ast::ThisExpr { span }));
    let (params, args) = if name == "set" {
        (vec![ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(v.clone().into()) }], vec![this, arg(ast::Expr::Ident(v))])
    } else {
        (Vec::new(), vec![this])
    };
    let call = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args, ..Default::default() }));
    let s = if name == "set" { ast::Stmt::Expr(ast::ExprStmt { span, expr: call }) } else { ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(call) }) };
    let function = ast::Function { params, span: place(0), body: Some(ast::FunctionBody { span, stmts: vec![s], ..Default::default() }), ..Default::default() };
    ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(function) })
}

/// What describes a property, with functions for its getter and setter.
fn about(held: &HashMap<String, Vec<String>>, key: Span, mut about: ast::Expr) -> ast::Expr {
    let prop = |name: &str, value: ast::Expr| ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new(name.into(), key)), value: Box::new(value) })));
    match &mut about {
        ast::Expr::Ident(x) => {
            let Some(names) = held.get(&*x.sym) else { return about };
            let of = |n: &str| ast::Expr::Member(ast::MemberExpr { span: x.span, obj: Box::new(ast::Expr::Ident(x.clone())), prop: ast::MemberProp::Ident(ast::IdentName::new(n.into(), x.span)) });
            let props = names.iter().zip([key.lo, x.span.lo]).map(|(n, at)| prop(n, calls(of(n), n, at))).collect();
            ast::Expr::Object(ast::ObjectLit { span: x.span, props })
        }
        ast::Expr::Object(o) => {
            for p in &mut o.props {
                let ast::PropOrSpread::Prop(p) = p else { continue };
                let ast::Prop::KeyValue(kv) = &mut **p else { continue };
                let Some(name) = super::objects::prop_name(&kv.key).filter(|n| matches!(&**n, "get" | "set")) else { continue };
                if matches!(&*kv.value, ast::Expr::Member(m) if m.obj.is_ident() && m.prop.is_ident()) {
                    *kv.value = calls((*kv.value).clone(), &name, kv.key.span().lo);
                }
            }
            about
        }
        _ => about,
    }
}

fn on_object(name: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    let callee = ast::MemberExpr { span, obj: Box::new(ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

/// The names in `{ a: { ... }, b: about }`, with what describes each.
fn properties(held: &HashMap<String, Vec<String>>, all: &ast::Expr) -> Option<Vec<(String, ast::Expr)>> {
    let ast::Expr::Object(o) = super::strip(all) else { return None };
    let each = o.props.iter().map(|p| match p {
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::KeyValue(kv) => Some((super::objects::prop_name(&kv.key).filter(|n| !n.starts_with('@'))?, about(held, kv.key.span(), (*kv.value).clone()))),
            _ => None,
        },
        ast::PropOrSpread::Spread(_) => None,
    });
    each.collect()
}

/// `Object.defineProperty(to, name, about);` for each.
fn defines(to: &ast::Expr, all: Vec<(String, ast::Expr)>, span: Span) -> Vec<ast::Stmt> {
    let one = |(name, about): (String, ast::Expr)| on_object("defineProperty", vec![to.clone(), text(&name, span), about], span);
    all.into_iter().map(|p| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(one(p)) })).collect()
}

/// The statements in the place of `s`.
fn split(held: &HashMap<String, Vec<String>>, s: &ast::Stmt) -> Option<Vec<ast::Stmt>> {
    let ast::Stmt::Expr(e) = s else { return None };
    if let ast::Expr::Call(c) = &*e.expr {
        let ([to, all], true) = (&c.args[..], super::is_member(&c.callee, "Object", "defineProperties")) else { return None };
        prototype(&to.expr)?;
        return Some(defines(&to.expr, properties(held, &all.expr)?, c.span));
    }
    let ast::Expr::Assign(a) = &*e.expr else { return None };
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)) = &a.left else { return None };
    let to = ast::Expr::Member(to.clone());
    prototype(&to)?;
    let ast::Expr::Call(c) = super::strip(&a.right) else { return None };
    if a.op != ast::AssignOp::Assign || !super::is_member(&c.callee, "Object", "create") || c.args.iter().any(|a| a.spread.is_some()) {
        return None;
    }
    let of_object = prototype(super::strip(&c.args.first()?.expr)) == Some("Object");
    let described = match &c.args[..] {
        [_] if of_object => Vec::new(),
        [_, all] => properties(held, &all.expr)?,
        _ => return None,
    };
    // One with only `constructor` is known as it is.
    if !of_object && matches!(&described[..], [(name, _)] if name == "constructor") {
        return None;
    }
    let span = a.span;
    let from = if of_object {
        ast::Expr::Object(ast::ObjectLit { span, props: Vec::new() })
    } else {
        on_object("create", vec![(*c.args[0].expr).clone()], span)
    };
    let stmt = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
    let mut out = vec![stmt(ast::Expr::Assign(ast::AssignExpr { right: Box::new(from), ..a.clone() }))];
    out.extend(defines(&to, described, span));
    Some(out)
}

/// `self = Reflect.construct(Q, [x], new.target || P)` as two statements, also
/// in a `try` or an `if` that has another way for old engines.
fn constructs(s: &ast::Stmt, of: &str) -> Option<Vec<ast::Stmt>> {
    let only = |stmts: &[ast::Stmt]| if let [s] = stmts { constructs(s, of) } else { None };
    let c = match s {
        ast::Stmt::Block(b) => return only(&b.stmts),
        ast::Stmt::Try(t) if t.finalizer.is_none() => {
            let new = only(&t.block.stmts)?;
            // `class P extends Q extends R` that makes an `R` calls `Q` in the
            // other way, which a class here needs.
            let other = t.handler.as_ref().map(|h| h.body.stmts.clone()).filter(|other| {
                let (Some(q), Some(r)) = (other.first().and_then(on_this), on_this(&new[0])) else { return false };
                q != r && other.len() == 2
            });
            return Some(other.unwrap_or(new));
        }
        ast::Stmt::If(i) if asks(&i.test) => return constructs(&i.cons, of),
        ast::Stmt::Expr(e) => &*e.expr,
        _ => return None,
    };
    let ast::Expr::Assign(a) = c else { return None };
    let (ast::AssignOp::Assign, Some(_), ast::Expr::Call(c)) = (a.op, a.left.as_ident(), super::strip(&a.right)) else { return None };
    let ([from, args, target], true) = (&c.args[..], super::is_member(&c.callee, "Reflect", "construct")) else { return None };
    let (ast::Expr::Ident(from), ast::Expr::Array(args)) = (super::strip(&from.expr), super::strip(&args.expr)) else { return None };
    let is_new = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::MetaProp(m) if m.kind == ast::MetaPropKind::NewTarget);
    let fits = match super::strip(&target.expr) {
        ast::Expr::Bin(b) => matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) && is_new(&b.left) && matches!(super::strip(&b.right), ast::Expr::Ident(p) if &*p.sym == of),
        e => is_new(e),
    };
    if !fits || args.elems.iter().any(|a| a.is_none()) {
        return None;
    }
    let span = a.span;
    let this = || ast::Expr::This(ast::ThisExpr { span });
    let callee = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(from.clone())), prop: ast::MemberProp::Ident(ast::IdentName::new("call".into(), span)) };
    let args = std::iter::once(arg(this())).chain(args.elems.iter().flatten().cloned()).collect();
    let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args, ..Default::default() });
    let stmt = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
    Some(vec![stmt(call), stmt(ast::Expr::Assign(ast::AssignExpr { right: Box::new(this()), ..a.clone() }))])
}

/// `Q` in `Q.call(this, x);`
fn on_this(s: &ast::Stmt) -> Option<&str> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = &*e.expr else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(m) = &**f else { return None };
    let fits = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "call") && c.args.first().is_some_and(|a| a.expr.is_this());
    m.obj.as_ident().filter(|_| fits).map(|q| &*q.sym)
}

/// Whether `e` only asks for `Reflect.construct`.
fn asks(e: &ast::Expr) -> bool {
    match super::strip(e) {
        // What `known.rs` made of it.
        ast::Expr::Lit(ast::Lit::Bool(b)) => b.value,
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => asks(&b.left) && asks(&b.right),
        ast::Expr::Bin(b) => {
            let of_reflect = matches!(super::strip(&b.left), ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && matches!(super::strip(&u.arg), ast::Expr::Ident(i) if &*i.sym == "Reflect"));
            matches!(b.op, ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq) && of_reflect && matches!(super::strip(&b.right), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str() == Some("undefined"))
        }
        ast::Expr::Member(m) => matches!((&*m.obj, &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Reflect" && &*p.sym == "construct"),
        _ => false,
    }
}

/// `P.prototype[Symbol.toStringTag] = "x"` for `Object.defineProperty(
/// P.prototype, Symbol.toStringTag, { value: "x" })`.
fn tag(s: &ast::Stmt) -> Option<ast::Stmt> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = &*e.expr else { return None };
    let [to, key, about] = &c.args[..] else { return None };
    if !super::is_member(&c.callee, "Object", "defineProperty") {
        return None;
    }
    prototype(&to.expr)?;
    let ast::Expr::Member(k) = &*key.expr else { return None };
    if !k.obj.is_ident_ref_to("Symbol") || !matches!(&k.prop, ast::MemberProp::Ident(p) if &*p.sym == "toStringTag") {
        return None;
    }
    let ast::Expr::Object(o) = &*about.expr else { return None };
    let mut value = None;
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(kv) = &**p else { return None };
        match &*super::objects::prop_name(&kv.key)? {
            "value" if matches!(&*kv.value, ast::Expr::Lit(ast::Lit::Str(_))) => value = Some(kv.value.clone()),
            "enumerable" | "configurable" | "writable" => {}
            _ => return None,
        }
    }
    let span = c.span;
    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: key.expr.clone() });
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { span, obj: to.expr.clone(), prop }));
    let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value? }));
    Some(ast::Stmt::Expr(ast::ExprStmt { span, expr }))
}

impl VisitMut for Split {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if let Some(t) = tag(s) {
            *s = t;
        }
    }
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.visit_mut_children_with(self);
        let Some(body) = &mut f.function.body else { return };
        let of = &*f.ident.sym;
        body.stmts = std::mem::take(&mut body.stmts).into_iter().flat_map(|s| constructs(&s, of).unwrap_or_else(|| vec![s])).collect();
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        *stmts = std::mem::take(stmts).into_iter().flat_map(|s| split(&self.0, &s).unwrap_or_else(|| vec![s])).collect();
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        items.visit_mut_children_with(self);
        *items = (std::mem::take(items).into_iter())
            .flat_map(|i| match i {
                ast::ModuleItem::Stmt(s) => split(&self.0, &s).unwrap_or_else(|| vec![s]).into_iter().map(ast::ModuleItem::Stmt).collect(),
                i => vec![i],
            })
            .collect();
    }
}
