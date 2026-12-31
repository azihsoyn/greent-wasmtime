//! Forms of JavaScript that have an easier one with the same meaning:
//!
//! - `P.prototype.x;` as a statement, there for a comment above it, goes.
//! - `store.get === Map.prototype.get`: whether `store` is a `Map`. Whether a
//!   class that extends `Map` has a `get` of its own is not known here.
//! - `Object.defineProperty(P.prototype, "x", { value: 1 });` as
//!   `P.prototype.x = 1;`.
//! - `Q.prototype.maker = P;` with a constructor `P`, as a getter.
//! - `"resize" in ArrayBuffer.prototype`, which programs ask before they use
//!   it, and the prototype that all async iterators have.
//! - `typeof x.constructor`, `x["constructor"]`, and the `isBuffer` of a
//!   `constructor`.
//! - `{ ...o, __proto__: C.prototype }` as
//!   `Object.assign(Object.create(C.prototype), o)`.
//! - `Object.setPrototypeOf(x, C.prototype)` of a class `C`: an object cannot
//!   get another class here, so `x` has to be a `C` already.

use std::collections::HashSet;

use swc_common::{EqIgnoreSpan, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// The names of functions, which can be constructors, and those whose
/// `prototype` is used.
#[derive(Default)]
struct Functions(HashSet<String>, HashSet<String>);

impl Visit for Functions {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Fn(_))) = (&d.name, d.init.as_deref().map(strip)) {
            self.0.insert(i.id.sym.to_string());
        }
        d.visit_children_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.1.extend(prototype(e).map(|c| c.sym.to_string()));
        e.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.1.extend(prototype(&m.obj).map(|c| c.sym.to_string()));
        m.visit_children_with(self);
    }
}

/// The `C` and `m` of `C.prototype.m`.
fn method(e: &ast::Expr) -> Option<(&ast::Ident, &str)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(m), .. }) = strip(e) else { return None };
    Some((prototype(obj)?, &m.sym))
}

fn prototype(e: &ast::Expr) -> Option<&ast::Ident> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident(),
        _ => None,
    }
}

struct Easier<'c> {
    functions: &'c HashSet<String>,
    constructors: &'c HashSet<String>,
    own: &'c HashSet<String>,
}

impl Easier<'_> {
    /// `x.m === Map.prototype.m`
    fn same_method(&self, b: &ast::BinExpr) -> Option<ast::Expr> {
        let same = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => true,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => false,
            _ => return None,
        };
        let one = |of: &ast::Expr, x: &ast::Expr| {
            let (class, m) = method(of)?;
            let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(x) else { return None };
            let fits = matches!(&*class.sym, "Map" | "Set") && !self.own.contains(&*class.sym) && *p.sym == *m && super::untyped::plain(obj) && prototype(obj).is_none();
            fits.then(|| (class.clone(), obj.clone()))
        };
        let (class, x) = one(&b.right, &b.left).or_else(|| one(&b.left, &b.right))?;
        let name = super::records::text(&class.sym, b.span);
        let left = Box::new(ast::Expr::Bin(ast::BinExpr { span: b.span, op: ast::BinaryOp::InstanceOf, left: x.clone(), right: Box::new(ast::Expr::Ident(class)) }));
        let right = Box::new(super::this::call("__noHeir", vec![*x, name], b.span));
        let is = ast::Expr::Bin(ast::BinExpr { span: b.span, op: ast::BinaryOp::LogicalAnd, left, right });
        let is = ast::Expr::Paren(ast::ParenExpr { span: b.span, expr: Box::new(is) });
        Some(if same { is } else { ast::Expr::Unary(ast::UnaryExpr { span: b.span, op: ast::UnaryOp::Bang, arg: Box::new(is) }) })
    }

    /// `"resize" in ArrayBuffer.prototype`: buffers cannot be resized here.
    fn has_method(&self, b: &ast::BinExpr) -> Option<ast::Expr> {
        let (ast::Expr::Lit(ast::Lit::Str(x)), ast::BinaryOp::In) = (strip(&b.left), b.op) else { return None };
        prototype(&b.right).filter(|c| &*c.sym == "ArrayBuffer" && !self.own.contains(&*c.sym))?;
        let value = match x.value.as_str()? {
            "byteLength" | "slice" => true,
            "detached" | "maxByteLength" | "resizable" | "resize" | "transfer" | "transferToFixedLength" => false,
            _ => return None,
        };
        Some(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: b.span, value })))
    }

    /// `Object.setPrototypeOf(x, C.prototype)`
    fn set(&self, c: &ast::CallExpr) -> Option<ast::Expr> {
        let ([x, p], true) = (&c.args[..], super::is_member(&c.callee, "Object", "setPrototypeOf")) else { return None };
        let class = prototype(&p.expr).filter(|c| self.own.contains(&*c.sym) && !self.functions.contains(&*c.sym))?;
        if x.spread.is_some() || p.spread.is_some() || prototype(&x.expr).is_some() || !super::untyped::plain(&x.expr) || matches!(&*x.expr, ast::Expr::This(_)) {
            return None;
        }
        let test = Box::new(ast::Expr::Bin(ast::BinExpr { span: c.span, op: ast::BinaryOp::InstanceOf, left: x.expr.clone(), right: Box::new(ast::Expr::Ident(class.clone())) }));
        let no = super::this::call("__noClassGiven", vec![super::records::text(&class.sym, c.span)], c.span);
        let of = ast::Expr::Cond(ast::CondExpr { span: c.span, test, cons: x.expr.clone(), alt: Box::new(no) });
        Some(ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(of) }))
    }
}

/// `Object.getPrototypeOf(Object.getPrototypeOf(async function* () {}).prototype)`,
/// which has nothing but `[Symbol.asyncIterator]() { return this; }`.
fn async_iterator_prototype(c: &ast::CallExpr) -> Option<ast::Expr> {
    let of = |c: &ast::CallExpr| match &c.args[..] {
        [x] if super::is_member(&c.callee, "Object", "getPrototypeOf") && x.spread.is_none() => Some(strip(&x.expr).clone()),
        _ => None,
    };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = of(c)? else { return None };
    let ast::Expr::Call(inner) = strip(&obj) else { return None };
    let ast::Expr::Fn(f) = of(inner)? else { return None };
    if &*p.sym != "prototype" || !f.function.is_async || !f.function.is_generator {
        return None;
    }
    let span = c.span;
    let symbol = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("Symbol".into(), span)));
    let key = ast::MemberExpr { span, obj: symbol, prop: ast::MemberProp::Ident(ast::IdentName::new("asyncIterator".into(), span)) };
    let key = ast::PropName::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Member(key)) });
    let back = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::This(ast::ThisExpr { span }))) });
    let body = ast::FunctionBody { span, stmts: vec![back], ..Default::default() };
    let method = ast::MethodProp { key, function: Box::new(ast::Function { span, body: Some(body), ..Default::default() }) };
    let made = ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::Method(method)))] };
    Some(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Object(made)) }))
}

/// The `x` of `x.constructor`.
fn constructor_of(e: &ast::Expr) -> Option<&ast::Expr> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "constructor" => Some(obj),
        _ => None,
    }
}

/// `typeof x.constructor`, and `typeof x.constructor.isBuffer`, which only a
/// `Buffer` has.
fn type_of(u: &ast::UnaryExpr) -> Option<ast::Expr> {
    if u.op != ast::UnaryOp::TypeOf {
        return None;
    }
    if let Some(x) = constructor_of(&u.arg) {
        return Some(super::this::call("__typeofConstructor", vec![x.clone()], u.span));
    }
    let x = of_buffer(strip(&u.arg))?;
    let word = |w: &str| Box::new(super::records::text(w, u.span));
    let of = ast::CondExpr { span: u.span, test: Box::new(is_buffer(x, u.span)), cons: word("function"), alt: word("undefined") };
    Some(ast::Expr::Paren(ast::ParenExpr { span: u.span, expr: Box::new(ast::Expr::Cond(of)) }))
}

/// The `x` of `x.constructor.isBuffer`.
fn of_buffer(e: &ast::Expr) -> Option<&ast::Expr> {
    match e {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "isBuffer" => constructor_of(obj),
        _ => None,
    }
}

/// The `x` of `x?.constructor?.isBuffer?.(x)`.
fn optional_buffer(o: &ast::OptChainExpr) -> Option<&ast::Expr> {
    fn on<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::Expr> {
        let m = match strip(e) {
            ast::Expr::Member(m) => m,
            ast::Expr::OptChain(o) => match &*o.base {
                ast::OptChainBase::Member(m) => m,
                _ => return None,
            },
            _ => return None,
        };
        matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *name).then_some(&*m.obj)
    }
    let ast::OptChainBase::Call(c) = &*o.base else { return None };
    let ([ast::ExprOrSpread { spread: None, expr }], x) = (&c.args[..], strip(on(on(&c.callee, "isBuffer")?, "constructor")?)) else { return None };
    (x.is_ident() && strip(expr).eq_ignore_span(x)).then_some(x)
}

fn is_buffer(x: &ast::Expr, span: swc_common::Span) -> ast::Expr {
    let buffer = ast::Expr::Ident(ast::Ident::new_no_ctxt("Buffer".into(), span));
    let f = ast::MemberExpr { span, obj: Box::new(buffer), prop: ast::MemberProp::Ident(ast::IdentName::new("isBuffer".into(), span)) };
    let args = vec![ast::ExprOrSpread { spread: None, expr: Box::new(x.clone()) }];
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args, ..Default::default() })
}

/// `x["constructor"]` as `x.constructor`, for what every object has.
fn dotted(m: &ast::MemberExpr) -> Option<ast::Expr> {
    let ast::MemberProp::Computed(c) = &m.prop else { return None };
    let ast::Expr::Lit(ast::Lit::Str(s)) = strip(&c.expr) else { return None };
    let name = s.value.as_str().filter(|n| matches!(*n, "constructor" | "toString" | "valueOf" | "hasOwnProperty"))?;
    Some(ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), c.span)), ..m.clone() }))
}

/// Where `{ a: 1, __proto__: p }` has its prototype.
fn proto(o: &ast::ObjectLit) -> Option<(usize, &ast::KeyValueProp)> {
    o.props.iter().enumerate().find_map(|(i, p)| match p {
        ast::PropOrSpread::Prop(p) => p.as_key_value().filter(|kv| super::objects::prop_name(&kv.key).as_deref() == Some("__proto__")).map(|kv| (i, kv)),
        _ => None,
    })
}

/// Whether the text of an object starts with that, as `bare` leaves it.
pub(super) fn begins_with_proto(text: &str) -> bool {
    text.trim_start_matches(['"', '\'']).starts_with("__proto__")
}

/// `{ a: 1, __proto__: null }` as `{ a: 1 }`, whose place is then that of the
/// name: this says that it has no prototype.
pub(super) fn bare(o: &mut ast::ObjectLit) -> bool {
    let Some((i, kv)) = proto(o).filter(|(_, kv)| matches!(strip(&kv.value), ast::Expr::Lit(ast::Lit::Null(_)))) else { return false };
    o.span.lo = kv.key.span().lo;
    o.props.remove(i);
    true
}

/// `{ ...o, __proto__: C.prototype }`, and `{ a: 1, __proto__: p }` as
/// `Object.setPrototypeOf({ a: 1 }, p)`.
fn with_prototype(o: &ast::ObjectLit) -> Option<ast::Expr> {
    let (at, kv) = proto(o)?;
    if matches!(strip(&kv.value), ast::Expr::Lit(ast::Lit::Null(_))) {
        return None;
    }
    let mut others = o.props.clone();
    others.remove(at);
    let accessors = others.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::Getter(_) | ast::Prop::Setter(_))));
    let span = o.span;
    let on_object = |name: &str, args: Vec<ast::Expr>| {
        let object = ast::Expr::Ident(ast::Ident::new_no_ctxt("Object".into(), span));
        let f = ast::MemberExpr { span, obj: Box::new(object), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
        let args = args.into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
        ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args, ..Default::default() })
    };
    if prototype(&kv.value).is_none() || accessors {
        let rest = ast::Expr::Object(ast::ObjectLit { span, props: others });
        // What is no object is not a prototype.
        return Some(if matches!(strip(&kv.value), ast::Expr::Lit(_)) { rest } else { on_object("setPrototypeOf", vec![rest, (*kv.value).clone()]) });
    }
    let made = on_object("create", vec![(*kv.value).clone()]);
    let rest = match &others[..] {
        [ast::PropOrSpread::Spread(s)] => (*s.expr).clone(),
        _ => ast::Expr::Object(ast::ObjectLit { span, props: others.to_vec() }),
    };
    Some(on_object("assign", vec![made, rest]))
}

/// `Q.prototype.maker = P;`
fn maker(s: &ast::Stmt, constructors: &HashSet<String>) -> Option<ast::Stmt> {
    let ast::Stmt::Expr(ast::ExprStmt { span, expr }) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), right, .. }) = &**expr else { return None };
    let (ast::MemberProp::Ident(k), ast::Expr::Ident(p)) = (&to.prop, strip(right)) else { return None };
    prototype(&to.obj)?;
    if &*k.sym == "constructor" || !constructors.contains(&*p.sym) {
        return None;
    }
    let span = *span;
    let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(right.clone()) })], ..Default::default() };
    let function = Box::new(ast::Function { span, body: Some(body), ..Default::default() });
    let word = |n: &str| ast::IdentName::new(n.into(), span);
    let get = ast::KeyValueProp { key: ast::PropName::Ident(word("get")), value: Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function })) };
    let about = ast::Expr::Object(ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(get)))] });
    let object = ast::Expr::Ident(ast::Ident::new_no_ctxt("Object".into(), span));
    let define = ast::MemberExpr { span, obj: Box::new(object), prop: ast::MemberProp::Ident(word("defineProperty")) };
    let args = [(*to.obj).clone(), super::records::text(&k.sym, span), about].map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).to_vec();
    let c = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(define))), args, ..Default::default() };
    Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(c)) }))
}

fn nothing(s: &ast::Stmt) -> bool {
    matches!(s, ast::Stmt::Expr(e) if method(&e.expr).is_some())
}

/// `Object.defineProperty(P.prototype, "x", { value: 1 });`
fn value(s: &ast::Stmt) -> Option<ast::Stmt> {
    let ast::Stmt::Expr(ast::ExprStmt { span, expr }) = s else { return None };
    let ast::Expr::Call(c) = strip(expr) else { return None };
    let ([of, k, about], true) = (&c.args[..], super::is_member(&c.callee, "Object", "defineProperty")) else { return None };
    prototype(&of.expr)?;
    let (ast::Expr::Lit(ast::Lit::Str(k)), ast::Expr::Object(about)) = (strip(&k.expr), strip(&about.expr)) else { return None };
    let k = k.value.as_str().filter(|k| ast::Ident::verify_symbol(k).is_ok())?;
    let [ast::PropOrSpread::Prop(p)] = &about.props[..] else { return None };
    let ast::Prop::KeyValue(kv) = &**p else { return None };
    if super::objects::prop_name(&kv.key).as_deref() != Some("value") || !matches!(&*kv.value, ast::Expr::Lit(_)) {
        return None;
    }
    let to = ast::MemberExpr { span: *span, obj: of.expr.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new(k.into(), *span)) };
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
    let set = ast::Expr::Assign(ast::AssignExpr { span: *span, op: ast::AssignOp::Assign, left, right: kv.value.clone() });
    Some(ast::Stmt::Expr(ast::ExprStmt { span: *span, expr: Box::new(set) }))
}

impl VisitMut for Easier<'_> {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if nothing(s) {
            *s = ast::Stmt::Empty(ast::EmptyStmt { span: s.span() });
        } else if let Some(new) = value(s).or_else(|| maker(s, self.constructors)) {
            *s = new;
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let new = match &*e {
            ast::Expr::Bin(b) => self.same_method(b).or_else(|| self.has_method(b)),
            // `x.constructor.isBuffer(x)` of what is one.
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, span, .. }) if of_buffer(strip(f)).is_some() => match &args[..] {
                [x] if x.spread.is_none() => Some(is_buffer(&x.expr, *span)),
                _ => None,
            },
            ast::Expr::Call(c) => self.set(c).or_else(|| async_iterator_prototype(c)),
            ast::Expr::OptChain(o) => optional_buffer(o).map(|x| {
                let span = o.span;
                let undefined = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span));
                let yes = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }));
                let c = ast::CondExpr { span, test: Box::new(is_buffer(x, span)), cons: Box::new(yes), alt: Box::new(undefined) };
                ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Cond(c)) })
            }),
            ast::Expr::Object(o) => with_prototype(o),
            ast::Expr::Unary(u) => type_of(u),
            ast::Expr::Member(m) => dotted(m),
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    let mut functions = Functions::default();
    module.visit_with(&mut functions);
    let constructors = functions.1.intersection(&functions.0).cloned().collect();
    let own = super::undeclared::declared_in(module);
    module.visit_mut_with(&mut Easier { functions: &functions.0, constructors: &constructors, own: &own });
}
