//! Rewrites syntax into simpler syntax, so the compiler meets less of it.
//!
//! In each file, before files are joined: destructuring, defaults of
//! parameters, `constructor(private x: T)`, functions declared in functions,
//! and types that an initializer shows. In the joined program, where every
//! top-level name is unique: static members, which become top-level
//! variables and functions, and enums, whose members become literals.
//! `%` starts the names of the compiler's own variables.

use std::collections::{HashMap, HashSet};

use swc_common::{EqIgnoreSpan, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

fn name(n: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(n.into(), span)
}

fn ident(n: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(name(n, span))
}

fn string(s: &str, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: s.into(), raw: None }))
}

fn undefined(span: Span) -> ast::Expr {
    ident("undefined", span)
}

fn number(value: f64, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None }))
}

/// The variables of `{ a, b: c } = x as { a: A; b: B }`, one by one.
fn cast_fields(d: &ast::VarDeclarator) -> Option<Vec<ast::VarDeclarator>> {
    let (ast::Pat::Object(o), Some(ast::Expr::TsAs(a))) = (&d.name, d.init.as_deref()) else { return None };
    if o.type_ann.is_some() || o.props.is_empty() || !a.expr.is_ident() || !a.type_ann.is_ts_type_lit() {
        return None;
    }
    let one = |p: &ast::ObjectPatProp| {
        let (name, key) = match p {
            ast::ObjectPatProp::Assign(p) if p.value.is_none() => (ast::Pat::Ident(p.key.clone()), ast::IdentName::from(p.key.id.clone())),
            ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key: ast::PropName::Ident(k), value }) if value.is_ident() => ((**value).clone(), k.clone()),
            _ => return None,
        };
        let read = ast::MemberExpr { span: key.span, obj: d.init.clone().expect("just matched"), prop: ast::MemberProp::Ident(key) };
        Some(ast::VarDeclarator { span: name.span(), name, init: Some(Box::new(ast::Expr::Member(read))), definite: false })
    };
    o.props.iter().map(one).collect()
}

fn member(obj: ast::Expr, prop: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(prop.into(), span)) })
}

fn call(callee: ast::Expr, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    let args = args.into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() })
}

/// Whether `e` has an `await` or `yield` of this function.
fn suspends(e: &ast::Expr) -> bool {
    struct Found(bool);
    impl Visit for Found {
        fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
            self.0 = true;
        }
        fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
            self.0 = true;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    }
    let mut found = Found(false);
    e.visit_with(&mut found);
    found.0
}

fn stmt(e: ast::Expr) -> ast::Stmt {
    ast::Stmt::Expr(ast::ExprStmt { span: e.span(), expr: Box::new(e) })
}

fn ann(t: ast::TsType) -> Box<ast::TsTypeAnn> {
    Box::new(ast::TsTypeAnn { span: t.span(), type_ann: Box::new(t) })
}

fn keyword(kind: ast::TsKeywordTypeKind, span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })
}

fn var(kind: ast::VarDeclKind, id: ast::Ident, t: Option<Box<ast::TsTypeAnn>>, init: Option<ast::Expr>) -> ast::Stmt {
    let span = id.span;
    let pat = ast::Pat::Ident(ast::BindingIdent { id, type_ann: t });
    let d = ast::VarDeclarator { span, name: pat, init: init.map(Box::new), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind, decls: vec![d], ..Default::default() })))
}

fn assign(to: ast::Expr, value: ast::Expr) -> Option<ast::Expr> {
    let span = to.span();
    let left = match to {
        ast::Expr::Ident(i) => ast::SimpleAssignTarget::Ident(i.into()),
        ast::Expr::Member(m) => ast::SimpleAssignTarget::Member(m),
        ast::Expr::Paren(p) => return assign(*p.expr, value),
        _ => return None,
    };
    Some(ast::Expr::Assign(ast::AssignExpr {
        span,
        op: ast::AssignOp::Assign,
        left: ast::AssignTarget::Simple(left),
        right: Box::new(value),
    }))
}

/// `value === undefined ? default : value`; `value` has no effects.
fn or_default(value: ast::Expr, default: Option<ast::Expr>, span: Span) -> ast::Expr {
    let Some(default) = default else { return value };
    let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(value.clone()), right: Box::new(undefined(span)) };
    ast::Expr::Cond(ast::CondExpr { span, test: Box::new(ast::Expr::Bin(test)), cons: Box::new(default), alt: Box::new(value) })
}

/// `console.log` and the like.
pub(super) fn is_console(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == "console") && matches!(m.prop, ast::MemberProp::Ident(_)))
}

pub(super) const CONSOLE: &str = "%console";

/// `(a, b) => log(a, b)` for `console.log`, with `n` parameters.
pub(super) fn console_value(log: &ast::Expr, n: usize, span: Span) -> ast::Expr {
    let names: Vec<String> = (0..n).map(|i| format!("{CONSOLE}{i}")).collect();
    let unknown = || Some(ann(keyword(ast::TsKeywordTypeKind::TsUnknownKeyword, span)));
    let params = names.iter().map(|p| ast::Pat::Ident(ast::BindingIdent { id: name(p, span), type_ann: unknown() })).collect();
    let body = call(log.clone(), names.iter().map(|p| ident(p, span)).collect(), span);
    ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() })
}

/// `(...a) => log(...a)` for `console.log`.
pub(super) fn console_rest(log: &ast::Expr, span: Span) -> ast::Expr {
    let all = name(&format!("{CONSOLE}s"), span);
    let elem_type = Box::new(keyword(ast::TsKeywordTypeKind::TsUnknownKeyword, span));
    let list = ann(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type }));
    let arg = Box::new(ast::Pat::Ident(ast::BindingIdent { id: all.clone(), type_ann: None }));
    let params = vec![ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg, type_ann: Some(list) })];
    let args = vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(all)) }];
    let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(log.clone())), args, ..Default::default() };
    ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(call)))), ..Default::default() })
}

/// The methods of `console` that its object has where it is a value.
pub(super) const LOGS: [&str; 5] = ["log", "info", "debug", "warn", "error"];

/// `{ log: console.log }` for `console`, with those of `names`.
pub(super) fn console_object(span: Span, names: &[&str]) -> ast::ObjectLit {
    let one = |n: &&str| {
        let key = ast::IdentName::new((*n).into(), span);
        let log = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("console", span)), prop: ast::MemberProp::Ident(key.clone()) });
        ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(key), value: Box::new(console_value(&log, 1, span)) })))
    };
    ast::ObjectLit { span, props: names.iter().map(one).collect() }
}

/// `__loop.ticking = false`
pub(super) fn ticks_later() -> ast::Stmt {
    let span = Span::default();
    let to = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("__loop", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("ticking".into(), span)) });
    stmt(assign(to, ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false }))).expect("a member"))
}

/// `Reflect.has(x, k)` is `k in x`, and so on.
pub(super) fn reflect(e: &mut ast::Expr) {
    let ast::Expr::Call(c) = e else { return };
    let ast::Callee::Expr(f) = &c.callee else { return };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
    if !matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Reflect") || c.args.iter().any(|a| a.spread.is_some()) {
        return;
    }
    let span = c.span;
    let mut args: Vec<ast::Expr> = c.args.iter().map(|a| (*a.expr).clone()).collect();
    // `new.target ? new.target : C` for the class `C`: what is made is a `C`
    // where nothing extends the function around it, which is an error.
    let same = |t: &ast::Expr, c: &ast::Expr| match (super::strip(t), c) {
        (ast::Expr::Ident(a), ast::Expr::Ident(b)) => a.sym == b.sym,
        (ast::Expr::Cond(t), ast::Expr::Ident(b)) => matches!(super::strip(&t.cons), ast::Expr::MetaProp(_)) && matches!(super::strip(&t.alt), ast::Expr::Ident(a) if a.sym == b.sym),
        _ => false,
    };
    if &*p.sym == "construct" && args.len() == 3 && same(&args[2], &args[0]) {
        args.pop();
    }
    let at = |x: &ast::Expr, k: &ast::Expr| ast::MemberExpr { span, obj: Box::new(x.clone()), prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(k.clone()) }) };
    let of = |x: &ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span: p.span, obj: Box::new(x.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), p.span)) });
    *e = match (&*p.sym, &args[..]) {
        ("ownKeys", [x]) => call(ident("__ownKeys", span), vec![x.clone()], span),
        ("has", [x, k]) => ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::In, left: Box::new(k.clone()), right: Box::new(x.clone()) }),
        ("get", [x, k]) => ast::Expr::Member(at(x, k)),
        ("isExtensible", [x]) => call(of(&ident("Object", span), "isExtensible"), vec![x.clone()], span),
        ("preventExtensions", [x]) => {
            let does = call(of(&ident("Object", span), "preventExtensions"), vec![x.clone()], span);
            let done = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }));
            ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(does), Box::new(done)] })) })
        }
        ("setPrototypeOf", [x, p]) => {
            let does = call(of(&ident("Object", span), "setPrototypeOf"), vec![x.clone(), p.clone()], span);
            let done = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }));
            ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(does), Box::new(done)] })) })
        }
        ("apply", [f, this, list]) => call(of(f, "apply"), vec![this.clone(), list.clone()], span),
        ("construct", [k, list]) => {
            let args = match list {
                ast::Expr::Array(a) if a.elems.iter().all(Option::is_some) => a.elems.iter().flatten().cloned().collect(),
                list => vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(list.clone()) }],
            };
            ast::Expr::New(ast::NewExpr { span, callee: Box::new(k.clone()), args: Some(args), ..Default::default() })
        }
        _ => return,
    };
}

/// The type that an initializer shows by itself.
fn shown_binary(b: &ast::BinExpr) -> Option<ast::TsType> {
    use ast::{BinaryOp as B, TsKeywordTypeKind as K};
    let is = |e: &ast::Expr, kind: K| matches!(shown_type(e), Some(ast::TsType::TsKeywordType(k)) if k.kind == kind);
    let (l, r) = (&*b.left, &*b.right);
    let kind = match b.op {
        B::Lt | B::LtEq | B::Gt | B::GtEq | B::EqEq | B::EqEqEq | B::NotEq | B::NotEqEq | B::In | B::InstanceOf => K::TsBooleanKeyword,
        B::Add if is(l, K::TsStringKeyword) || is(r, K::TsStringKeyword) => K::TsStringKeyword,
        B::Add if is(l, K::TsNumberKeyword) && is(r, K::TsNumberKeyword) => K::TsNumberKeyword,
        // The other is no bigint then.
        B::Sub | B::Mul | B::Div | B::Mod | B::Exp | B::BitAnd | B::BitOr | B::BitXor | B::LShift | B::RShift | B::ZeroFillRShift
            if is(l, K::TsNumberKeyword) || is(r, K::TsNumberKeyword) =>
        {
            K::TsNumberKeyword
        }
        B::LogicalOr | B::LogicalAnd | B::NullishCoalescing => return shown_type(l).filter(|t| shown_type(r).is_some_and(|u| u.eq_ignore_span(t))),
        _ => return None,
    };
    Some(keyword(kind, b.span))
}

/// `x` of `x as A as B`.
pub(super) fn uncast(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => uncast(super::tdz::asked(p).unwrap_or(&p.expr)),
        ast::Expr::TsAs(a) => uncast(&a.expr),
        ast::Expr::TsNonNull(n) => uncast(&n.expr),
        e => e,
    }
}

/// `(x) => f(x)`
pub(super) fn passing(f: &ast::Expr) -> ast::Expr {
    let (span, x) = (f.span(), "%x");
    let params = vec![ast::Pat::Ident(name(x, span).into())];
    let body = call(f.clone(), vec![ident(x, span)], span);
    let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(body)));
    ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() })
}

/// `(x0, x1) => f(x0, x1)`
pub(super) fn passing_all(f: &ast::Expr, count: usize) -> ast::Expr {
    let (span, names) = (f.span(), (0..count).map(|i| format!("%x{i}")).collect::<Vec<_>>());
    let params = names.iter().map(|x| ast::Pat::Ident(name(x, span).into())).collect();
    let body = call(f.clone(), names.iter().map(|x| ident(x, span)).collect(), span);
    let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(body)));
    ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() })
}

/// What the global function `name` takes and gives, where it is a value.
fn global_function(name: &str) -> Option<(&'static [ast::TsKeywordTypeKind], ast::TsKeywordTypeKind)> {
    use ast::TsKeywordTypeKind::{TsBooleanKeyword as B, TsNumberKeyword as N, TsStringKeyword as S, TsUnknownKeyword as U};
    Some(match name {
        "Number" => (&[U], N),
        "String" => (&[U], S),
        "Boolean" => (&[U], B),
        "parseInt" => (&[S, N], N),
        "parseFloat" => (&[S], N),
        "isNaN" | "isFinite" => (&[N], B),
        "encodeURIComponent" | "decodeURIComponent" | "encodeURI" | "decodeURI" | "escape" | "unescape" | "atob" | "btoa" => (&[S], S),
        _ => return None,
    })
}

/// How many arguments the global function `name` takes, if it can be a value.
pub(super) fn global_takes(name: &str) -> Option<usize> {
    global_function(name).map(|(takes, _)| takes.len())
}

/// `(x0: string, x1?: number): number => parseInt(x0, x1)`
pub(super) fn global_value(i: &ast::Ident) -> Option<ast::Expr> {
    let (takes, gives) = global_function(&i.sym)?;
    let typed = |kind| Box::new(ast::TsTypeAnn { span: i.span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: i.span, kind })) });
    let ast::Expr::Arrow(mut a) = passing_all(&ast::Expr::Ident(i.clone()), takes.len()) else { return None };
    for (at, (p, kind)) in a.params.iter_mut().zip(takes).enumerate() {
        let ast::Pat::Ident(p) = p else { return None };
        p.type_ann = Some(typed(*kind));
        p.id.optional = at > 0;
    }
    a.return_type = Some(typed(gives));
    Some(ast::Expr::Arrow(a))
}

/// Whether `m` is one of the functions of `built_in`.
pub(super) fn names_built_in(m: &ast::MemberExpr) -> bool {
    matches!((&*m.obj, &m.prop), (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) if built_in(&of.sym, &p.sym).is_some())
}

/// How many arguments a function of the language takes that can be a value
/// where the type of a function is expected.
pub(super) fn built_in(of: &str, name: &str) -> Option<usize> {
    Some(match (of, name) {
        ("Math", "max" | "min" | "hypot") => usize::MAX,
        ("Object", "is") | ("Math", "atan2" | "pow" | "imul") | ("Number", "parseInt") => 2,
        ("Object", "keys" | "values" | "entries") | ("Array", "isArray") | ("JSON", "parse" | "stringify") => 1,
        ("Number", "isInteger" | "isSafeInteger" | "isNaN" | "isFinite" | "parseFloat") => 1,
        ("Date", "now") | ("Math", "random") => 0,
        ("Math", "abs" | "acos" | "asin" | "atan" | "cbrt" | "ceil" | "cos" | "exp" | "floor" | "fround" | "log" | "log10" | "log2" | "round" | "sign" | "sin" | "sqrt" | "tan" | "tanh" | "trunc") => 1,
        _ => return None,
    })
}

/// The type of what a call of a function of the language gives, by its name.
fn shown_call(c: &ast::CallExpr) -> Option<ast::TsKeywordTypeKind> {
    use ast::TsKeywordTypeKind as K;
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match &**f {
        ast::Expr::Ident(i) => match &*i.sym {
            "Number" | "parseInt" | "parseFloat" => Some(K::TsNumberKeyword),
            "String" => Some(K::TsStringKeyword),
            "Boolean" => Some(K::TsBooleanKeyword),
            "BigInt" => Some(K::TsBigIntKeyword),
            _ => None,
        },
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => match (&**obj, &*p.sym) {
            (ast::Expr::Ident(o), _) if &*o.sym == "Math" => Some(K::TsNumberKeyword),
            (ast::Expr::Ident(o), "now") if matches!(&*o.sym, "Date" | "performance") => Some(K::TsNumberKeyword),
            (_, "toUpperCase" | "toLowerCase" | "toFixed") => Some(K::TsStringKeyword),
            // `reduce(f, 0)`
            (_, "reduce" | "reduceRight") if c.type_args.is_none() && c.args.len() == 2 => match shown_type(&c.args[1].expr) {
                Some(ast::TsType::TsKeywordType(k)) => Some(k.kind),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn shown_type(e: &ast::Expr) -> Option<ast::TsType> {
    use ast::TsKeywordTypeKind as K;
    let span = e.span();
    match e {
        ast::Expr::Lit(ast::Lit::Num(_)) => Some(keyword(K::TsNumberKeyword, span)),
        ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_) => Some(keyword(K::TsStringKeyword, span)),
        ast::Expr::Lit(ast::Lit::Bool(_)) => Some(keyword(K::TsBooleanKeyword, span)),
        ast::Expr::Lit(ast::Lit::BigInt(_)) => Some(keyword(K::TsBigIntKeyword, span)),
        ast::Expr::Unary(u) => match u.op {
            ast::UnaryOp::Minus | ast::UnaryOp::Plus | ast::UnaryOp::Tilde => Some(keyword(K::TsNumberKeyword, span)),
            ast::UnaryOp::Bang => Some(keyword(K::TsBooleanKeyword, span)),
            _ => None,
        },
        ast::Expr::Ident(i) if matches!(&*i.sym, "Infinity" | "NaN") => Some(keyword(K::TsNumberKeyword, span)),
        ast::Expr::Paren(p) => shown_type(&p.expr),
        ast::Expr::Bin(b) => shown_binary(b),
        ast::Expr::Cond(c) => shown_type(&c.cons).filter(|t| shown_type(&c.alt).is_some_and(|u| u.eq_ignore_span(t))),
        ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length") => Some(keyword(K::TsNumberKeyword, span)),
        ast::Expr::Call(c) if shown_call(c).is_some() => shown_call(c).map(|k| keyword(k, span)),
        // `NodeJS.Timeout`.
        ast::Expr::Call(c) => {
            let ast::Callee::Expr(f) = &c.callee else { return None };
            if !matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, "setTimeout" | "setInterval" | "setImmediate")) {
                return None;
            }
            let q = ast::TsQualifiedName { span, left: ast::TsEntityName::Ident(name("NodeJS", span)), right: ast::IdentName::new("Timeout".into(), span) };
            let type_name = ast::TsEntityName::TsQualifiedName(Box::new(q));
            Some(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: None }))
        }
        // `undefined as T`, for what gets its value later.
        ast::Expr::TsAs(a) if matches!(&*a.expr, ast::Expr::Ident(i) if &*i.sym == "undefined") => {
            let types = vec![a.type_ann.clone(), Box::new(keyword(K::TsUndefinedKeyword, span))];
            Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types })))
        }
        ast::Expr::TsAs(a) => Some((*a.type_ann).clone()),
        ast::Expr::New(n) => {
            let ast::Expr::Ident(c) = &*n.callee else { return None };
            Some(ast::TsType::TsTypeRef(ast::TsTypeRef {
                span,
                type_name: ast::TsEntityName::Ident(c.clone()),
                type_params: n.type_args.clone(),
            }))
        }
        ast::Expr::Arrow(a) => match (&a.return_type, &*a.body) {
            (Some(ret), _) => with_type_params(fn_type(a.params.iter(), &ret.type_ann, span), &a.type_params),
            (None, ast::ArrowFunctionBody::FunctionBody(b)) if !a.is_async && !a.is_generator && !returns_value(&b.stmts) => {
                with_type_params(fn_type(a.params.iter(), &keyword(K::TsVoidKeyword, span), span), &a.type_params)
            }
            _ => None,
        },
        _ => None,
    }
}

/// The type of `function (a: A): R { .. }`.
fn shown_function(e: &ast::Expr) -> Option<ast::TsType> {
    let ast::Expr::Fn(f) = e else { return None };
    let ret = f.function.return_type.as_ref()?;
    with_type_params(fn_type(f.function.params.iter().map(|p| &p.pat), &ret.type_ann, f.function.span), &f.function.type_params)
}

/// `<T>(a: A) => R` for `(a: A) => R` and the `<T>` of a function.
fn with_type_params(t: Option<ast::TsType>, params: &Option<Box<ast::TsTypeParamDecl>>) -> Option<ast::TsType> {
    let mut t = t?;
    if let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) = &mut t {
        f.type_params = params.clone();
    }
    Some(t)
}

/// The type of a value that a function in it can use by its own name.
pub(super) fn shown_itself(e: &ast::Expr) -> Option<ast::TsType> {
    match e {
        ast::Expr::Paren(p) => shown_itself(&p.expr),
        ast::Expr::Fn(f) if f.function.type_params.is_none() => shown_function(e),
        ast::Expr::Arrow(a) if a.type_params.is_none() => shown_type(e),
        ast::Expr::TsAs(_) => shown_type(e),
        _ => None,
    }
}

/// The type of a parameter that only its default value tells. It has no place
/// in the source, by which `closure_with` knows it: what is expected of the
/// function says more.
pub(super) fn guessed(t: ast::TsType) -> Box<ast::TsTypeAnn> {
    Box::new(ast::TsTypeAnn { span: swc_common::DUMMY_SP, type_ann: Box::new(t) })
}

/// `(a: A) => R`, if every parameter has a type.
pub(super) fn fn_type<'p>(params: impl Iterator<Item = &'p ast::Pat>, ret: &ast::TsType, span: Span) -> Option<ast::TsType> {
    // `{ v, kids }: Tree` is one parameter, whose name says nothing.
    let whole = |p: &ast::Pat, i: usize| {
        let type_ann = match p {
            ast::Pat::Object(o) => o.type_ann.clone(),
            ast::Pat::Array(a) => a.type_ann.clone(),
            _ => None,
        };
        type_ann.map(|t| ast::BindingIdent { id: name(&format!("%p{i}"), span), type_ann: Some(t) })
    };
    let params: Option<Vec<ast::TsFnParam>> = params
        .enumerate()
        .map(|(i, p)| match p {
            ast::Pat::Object(_) | ast::Pat::Array(_) => whole(p, i).map(ast::TsFnParam::Ident),
            ast::Pat::Ident(b) if b.type_ann.is_some() => Some(ast::TsFnParam::Ident(b.clone())),
            ast::Pat::Rest(r) if r.type_ann.is_some() => Some(ast::TsFnParam::Rest(r.clone())),
            // One with a default can be left out.
            ast::Pat::Assign(a) => match &*a.left {
                ast::Pat::Ident(b) => {
                    let mut b = b.clone();
                    b.type_ann = b.type_ann.or_else(|| shown_type(&a.right).map(ann));
                    b.id.optional = true;
                    b.type_ann.is_some().then_some(ast::TsFnParam::Ident(b))
                }
                p => whole(p, i).map(|mut b| {
                    b.id.optional = true;
                    ast::TsFnParam::Ident(b)
                }),
            },
            _ => None,
        })
        .collect();
    Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ast::TsFnType {
        span,
        params: params?,
        type_params: None,
        type_ann: ann(ret.clone()),
    })))
}

/// `interface D { [k: string]: V }` is a record, as with `type`.
fn indexed(i: &ast::TsInterfaceDecl) -> Option<ast::Decl> {
    super::records::index_and_others(&i.body.body)?;
    super::heirs::as_type(i).map(|t| ast::Decl::TsTypeAlias(Box::new(t)))
}

/// Whether some `return` of the function itself has a value.
pub(super) fn returns_value(stmts: &[ast::Stmt]) -> bool {
    #[derive(Default)]
    struct Returns(bool);
    impl Visit for Returns {
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            self.0 |= r.arg.is_some();
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let mut r = Returns::default();
    stmts.iter().for_each(|s| s.visit_with(&mut r));
    r.0
}

/// Whether `n` uses the variable `name`.
pub(super) fn uses<N: VisitWith<Uses>>(n: &N, name: &str) -> bool {
    let mut u = Uses(name.to_string(), false);
    n.visit_with(&mut u);
    u.1
}

pub(super) struct Uses(String, bool);

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 |= *i.sym == *self.0;
    }
}

/// The same, without the blocks, loops and functions that declare another
/// variable of that name.
fn uses_outer(s: &ast::Stmt, name: &str) -> bool {
    struct Outer<'n>(&'n str, bool);
    impl Outer<'_> {
        fn is(&self, p: &ast::Pat) -> bool {
            matches!(p, ast::Pat::Ident(b) if *b.id.sym == *self.0)
        }
        fn declares(&self, d: &ast::Decl) -> bool {
            match d {
                ast::Decl::Var(v) => v.kind != ast::VarDeclKind::Var && v.decls.iter().any(|d| self.is(&d.name)),
                ast::Decl::Class(c) => *c.ident.sym == *self.0,
                ast::Decl::Fn(f) => *f.ident.sym == *self.0,
                _ => false,
            }
        }
        fn head(&self, h: &ast::ForHead) -> bool {
            matches!(h, ast::ForHead::VarDecl(v) if v.kind != ast::VarDeclKind::Var && v.decls.iter().any(|d| self.is(&d.name)))
        }
    }
    impl Visit for Outer<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= *i.sym == *self.0;
        }
        fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
            if !b.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(d) if self.declares(d))) {
                b.visit_children_with(self);
            }
        }
        fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
            if !self.head(&f.left) {
                f.visit_children_with(self);
            }
        }
        fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
            if !self.head(&f.left) {
                f.visit_children_with(self);
            }
        }
        fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
            let own = matches!(&f.init, Some(ast::VarDeclOrExpr::VarDecl(v)) if v.kind != ast::VarDeclKind::Var && v.decls.iter().any(|d| self.is(&d.name)));
            if !own {
                f.visit_children_with(self);
            }
        }
        fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
            if !a.params.iter().any(|p| self.is(p)) {
                a.visit_children_with(self);
            }
        }
        fn visit_function(&mut self, f: &ast::Function) {
            if !f.params.iter().any(|p| self.is(&p.pat)) {
                f.visit_children_with(self);
            }
        }
    }
    let mut u = Outer(name, false);
    s.visit_with(&mut u);
    u.1
}

/// Rewrites one file.
#[derive(Default)]
pub(super) struct File {
    never: Never,
    temps: usize,
    /// The first pattern that cannot be rewritten, and why.
    pub(super) error: Option<(Span, String)>,
    /// Whether this is TypeScript, where a variable without a type can get
    /// one from what is stored in it (`Compiler::evolving_type`).
    pub(super) typed: bool,
    /// The classes of the file with type parameters.
    generic: HashSet<String>,
}

struct Generic<'s>(&'s mut HashSet<String>);

impl Visit for Generic<'_> {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        if c.class.type_params.is_some() {
            self.0.insert(c.ident.sym.to_string());
        }
        c.visit_children_with(self);
    }
}

impl File {
    /// The pass over the files of JavaScript, after the names of all files
    /// are settled: its names must differ from those of any other pass.
    pub(super) fn last() -> Self {
        Self { temps: 1_000_000, ..Self::default() }
    }

    fn temp(&mut self) -> String {
        self.temps += 1;
        format!("%d{}", self.temps)
    }

    fn fail(&mut self, span: Span, why: &str) {
        self.error.get_or_insert((span, why.to_string()));
    }

    /// The parts of `pat` as they are in `from`, a variable: each a target
    /// (a name, or an expression in an assignment), its type and its value.
    fn parts(&mut self, pat: ast::Pat, from: ast::Expr, out: &mut Vec<(ast::Expr, Option<Box<ast::TsTypeAnn>>, ast::Expr)>) {
        let span = pat.span();
        match pat {
            ast::Pat::Ident(b) => out.push((ast::Expr::Ident(b.id), b.type_ann, from)),
            ast::Pat::Expr(e) => out.push((*e, None, from)),
            ast::Pat::Assign(a) => {
                let value = or_default(from, Some(*a.right), span);
                match *a.left {
                    p @ (ast::Pat::Ident(_) | ast::Pat::Expr(_)) => self.parts(p, value, out),
                    p => {
                        let t = self.temp();
                        out.push((ident(&t, span), None, value));
                        self.parts(p, ident(&t, span), out);
                    }
                }
            }
            ast::Pat::Array(a) => {
                let rest = matches!(a.elems.last(), Some(Some(ast::Pat::Rest(_))));
                let from = match from {
                    from @ ast::Expr::Array(_) => from,
                    // Of something else that can be iterated, an array of
                    // what the pattern takes (`Compiler::firsts`).
                    from => call(ident("__firsts", span), vec![from, number(if rest { -1.0 } else { a.elems.len() as f64 }, span)], span),
                };
                let from = self.simple(from, span, out);
                for (i, p) in a.elems.into_iter().enumerate() {
                    let Some(p) = p else { continue };
                    let i = number(i as f64, span);
                    match p {
                        ast::Pat::Rest(r) => {
                            let rest = call(member(from.clone(), "slice", span), vec![i], span);
                            self.parts(*r.arg, rest, out);
                        }
                        // With a default, the element may not be there.
                        ast::Pat::Assign(_) => {
                            let t = self.temp();
                            out.push((ident(&t, span), None, call(ident("__element", span), vec![from.clone(), i], span)));
                            self.parts(p, ident(&t, span), out);
                        }
                        p => {
                            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(i) });
                            self.parts(p, ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(from.clone()), prop }), out);
                        }
                    }
                }
            }
            ast::Pat::Object(o) => {
                let literal = matches!(from, ast::Expr::Object(_));
                let from = self.simple(from, span, out);
                // Nothing else would read a property of `null`.
                if !literal && matches!(o.props.first(), None | Some(ast::ObjectPatProp::Rest(_))) {
                    let t = self.temp();
                    out.push((ident(&t, span), None, call(ident("__present", span), vec![from.clone()], span)));
                }
                let mut taken = Vec::new();
                for p in o.props {
                    match p {
                        ast::ObjectPatProp::Assign(a) => {
                            taken.push(string(&a.key.id.sym, a.span));
                            let value = if !self.typed && &*a.key.id.sym == "constructor" {
                                call(ident("__constructorOf", a.span), vec![from.clone()], a.span)
                            } else {
                                member(from.clone(), &a.key.id.sym, a.span)
                            };
                            out.push((ast::Expr::Ident(a.key.id), None, or_default(value, a.value.map(|v| *v), a.span)));
                        }
                        ast::ObjectPatProp::KeyValue(kv) => {
                            let key = match &kv.key {
                                ast::PropName::Ident(k) => string(&k.sym, k.span),
                                ast::PropName::Str(s) => ast::Expr::Lit(ast::Lit::Str(s.clone())),
                                ast::PropName::Num(n) => ast::Expr::Lit(ast::Lit::Num(n.clone())),
                                ast::PropName::Computed(c) => self.simple((*c.expr).clone(), c.span, out),
                                ast::PropName::BigInt(k) => {
                                    self.fail(k.span, "this key is not supported yet");
                                    continue;
                                }
                            };
                            taken.push(key.clone());
                            let value = match &kv.key {
                                ast::PropName::Ident(k) if !self.typed && &*k.sym == "constructor" => call(ident("__constructorOf", k.span), vec![from.clone()], k.span),
                                ast::PropName::Ident(k) => member(from.clone(), &k.sym, k.span),
                                _ => {
                                    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(key) });
                                    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(from.clone()), prop })
                                }
                            };
                            self.parts(*kv.value, value, out);
                        }
                        ast::ObjectPatProp::Rest(r) => {
                            let mut args = vec![from.clone()];
                            args.append(&mut taken);
                            self.parts(*r.arg, call(ident("__rest", span), args, span), out);
                        }
                    }
                }
            }
            p => self.fail(p.span(), "this pattern is not supported yet"),
        }
    }

    /// `e`, or a variable that holds it.
    fn simple(&mut self, e: ast::Expr, span: Span, out: &mut Vec<(ast::Expr, Option<Box<ast::TsTypeAnn>>, ast::Expr)>) -> ast::Expr {
        if matches!(e, ast::Expr::Ident(_)) {
            return e;
        }
        let t = self.temp();
        out.push((ident(&t, span), None, e));
        ident(&t, span)
    }

    /// Makes a parameter a plain name with a type, and gives the statement
    /// that takes it apart or gives it its default.
    fn param(&mut self, p: &mut ast::Pat) -> Option<ast::Stmt> {
        let span = p.span();
        // `...[a, b = 2]: [number, number?]`
        if let ast::Pat::Rest(r) = p {
            if r.type_ann.is_none() || !matches!(&*r.arg, ast::Pat::Array(_) | ast::Pat::Object(_)) {
                return None;
            }
            let temp = self.temp();
            let pat = std::mem::replace(&mut *r.arg, ast::Pat::Ident(name(&temp, span).into()));
            let d = ast::VarDeclarator { span, name: pat, init: Some(Box::new(ident(&temp, span))), definite: false };
            return Some(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
        }
        let (pat, default) = match p {
            ast::Pat::Assign(a) => ((*a.left).clone(), Some((*a.right).clone())),
            ast::Pat::Array(_) | ast::Pat::Object(_) => (p.clone(), None),
            _ => return None,
        };
        let mut pat = pat;
        let slot = match &mut pat {
            ast::Pat::Ident(b) => &mut b.type_ann,
            ast::Pat::Array(a) => &mut a.type_ann,
            ast::Pat::Object(o) => &mut o.type_ann,
            _ => return None,
        };
        let t = slot.take().or_else(|| default.as_ref().and_then(shown_type).map(guessed));
        // A function as the default gets the types of its parameters from it.
        let function = |e: &ast::Expr| match e {
            ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
            ast::Expr::Member(m) => names_built_in(m),
            ast::Expr::Ident(i) => matches!(&*i.sym, "String" | "Number" | "Boolean"),
            _ => false,
        };
        // `f: (x: A) => B = same`, where `same` can be a generic function.
        let named = self.typed && matches!(default, Some(ast::Expr::Ident(_))) && matches!(t.as_ref().map(|t| super::strip_ts(&t.type_ann)), Some(ast::TsType::TsFnOrConstructorType(_)));
        if let (true, ast::Pat::Ident(b)) = (named || default.as_ref().is_some_and(function), &mut pat) {
            b.type_ann = t.clone();
        }
        let temp = self.temp();
        let mut id = name(&temp, span);
        id.optional = default.is_some();
        *p = ast::Pat::Ident(ast::BindingIdent { id, type_ann: t });
        let init = or_default(ident(&temp, span), default, span);
        let d = ast::VarDeclarator { span, name: pat, init: Some(Box::new(init)), definite: false };
        Some(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))))
    }

    /// Whether the call can fill in this parameter's default (`Compiler::call`).
    fn call_fills(p: &mut ast::Pat) -> bool {
        let ast::Pat::Assign(a) = p else { return false };
        let ast::Pat::Ident(b) = &mut *a.left else { return false };
        #[derive(Default)]
        struct Names(bool);
        impl Visit for Names {
            fn visit_ident(&mut self, _: &ast::Ident) {
                self.0 = true;
            }
            fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
                self.0 = true;
            }
        }
        if b.type_ann.is_none() {
            b.type_ann = shown_type(&a.right).map(guessed);
        }
        let mut names = Names::default();
        a.right.visit_with(&mut names);
        !names.0
    }

    /// Functions declared in a block are variables. Each is set right before
    /// the first statement that uses it, itself or through another of the
    /// functions, so that it can use what the statements before declare.
    fn functions(&mut self, stmts: &mut Vec<ast::Stmt>) {
        if !stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_)))) {
            return;
        }
        let (mut fns, mut rest) = (Vec::new(), Vec::new());
        for s in stmts.drain(..) {
            match s {
                ast::Stmt::Decl(ast::Decl::Fn(mut f)) => {
                    // Its parameters become plain names with types.
                    self.function(&mut f.function, false);
                    fns.push(f);
                }
                s => rest.push(s),
            }
        }
        let first = |f: &ast::FnDecl| rest.iter().position(|s| uses(s, &f.ident.sym)).unwrap_or(rest.len());
        let mut at: Vec<usize> = fns.iter().map(first).collect();
        loop {
            let before = at.clone();
            for (i, f) in fns.iter().enumerate() {
                for (k, g) in fns.iter().enumerate() {
                    if at[k] < at[i] && uses(&*g.function, &f.ident.sym) {
                        at[i] = at[k];
                    }
                }
            }
            if at == before {
                break;
            }
        }
        let mut sets: Vec<Vec<ast::Stmt>> = vec![Vec::new(); rest.len() + 1];
        for (mut f, at) in fns.into_iter().zip(at) {
            let span = f.ident.span;
            // One of JavaScript that calls itself, where nothing told all of its type.
            if !self.typed && uses(&*f.function, &f.ident.sym) {
                let any = || Some(ann(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })));
                f.function.return_type = f.function.return_type.take().or_else(any);
                for p in &mut f.function.params {
                    match &mut p.pat {
                        ast::Pat::Ident(b) => b.type_ann = b.type_ann.take().or_else(any),
                        ast::Pat::Rest(r) if r.type_ann.is_none() => {
                            let elem_type = any().expect("it is one").type_ann;
                            r.type_ann = Some(ann(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type })));
                        }
                        _ => {}
                    }
                }
            }
            let ret = f.function.return_type.as_ref();
            let t = ret.and_then(|r| with_type_params(fn_type(f.function.params.iter().map(|p| &p.pat), &r.type_ann, span), &f.function.type_params));
            let value = ast::Expr::Fn(ast::FnExpr { ident: None, function: f.function });
            match t {
                Some(t) => {
                    stmts.push(var(ast::VarDeclKind::Let, f.ident.clone(), Some(ann(t)), None));
                    sets[at].extend(assign(ast::Expr::Ident(f.ident), value).map(stmt));
                }
                None => sets[at].push(var(ast::VarDeclKind::Const, f.ident, None, Some(value))),
            }
        }
        let last = sets.pop().expect("one more than the statements");
        for (set, s) in sets.into_iter().zip(rest) {
            stmts.extend(set);
            stmts.push(s);
        }
        stmts.extend(last);
    }

    /// `const f = (x: A): R => ... f(x) ...` names itself: the variable is
    /// declared first.
    fn recursive(&self, stmts: &mut Vec<ast::Stmt>) {
        let names_itself = |s: &ast::Stmt| {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return false };
            let [d] = v.decls.as_slice() else { return false };
            let (ast::Pat::Ident(b), Some(init)) = (&d.name, &d.init) else { return false };
            let kind = match &**init {
                ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Call(_) | ast::Expr::TsAs(_) => true,
                // `const sub = new Sub<T>({ next: () => sub.stop() })`
                ast::Expr::New(n) if b.type_ann.is_none() => {
                    let class = n.callee.as_ident().map(|c| &*c.sym);
                    let any = |c: &str| matches!(c, "Map" | "Set" | "WeakMap" | "WeakSet" | "Array" | "Promise") || self.generic.contains(c);
                    self.typed && class.is_some_and(|c| n.type_args.is_some() || !any(c))
                }
                // `const sub: Sub = { run() { ... sub ... } }`
                ast::Expr::Object(_) | ast::Expr::Array(_) | ast::Expr::New(_) | ast::Expr::Cond(_) => b.type_ann.is_some(),
                _ => false,
            };
            kind && uses(init, &b.id.sym)
        };
        let mut i = 0;
        while i < stmts.len() {
            if names_itself(&stmts[i]) {
                let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut stmts[i] else { unreachable!() };
                let ast::Pat::Ident(b) = v.decls[0].name.clone() else { unreachable!() };
                let init = *v.decls[0].init.clone().expect("checked above");
                let shown = shown_function(&init).or_else(|| shown_type(&init));
                if let Some(t) = b.type_ann.clone().or_else(|| shown.map(ann)) {
                    let id = b.id.clone();
                    let set = assign(ast::Expr::Ident(b.id), init).map(stmt).expect("a name");
                    stmts.splice(i..=i, [var(ast::VarDeclKind::Let, id, Some(t), None), set]);
                    i += 1;
                }
            }
            i += 1;
        }
    }

    /// Variables that functions made before their declaration use are
    /// declared there, and get their value where they were declared.
    fn early(&self, stmts: &mut Vec<ast::Stmt>) {
        let mut i = 1;
        while i < stmts.len() {
            let found = match &stmts[i] {
                ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind != ast::VarDeclKind::Var => match v.decls.as_slice() {
                    [ast::VarDeclarator { name: ast::Pat::Ident(b), init, .. }] => {
                        let first = stmts[..i].iter().position(|s| uses_outer(s, &b.id.sym));
                        // `new Map([["a", 1]])` does not show its type.
                        let made = matches!(init.as_deref().map(super::strip), Some(ast::Expr::New(n)) if n.type_args.is_none() && n.args.as_ref().is_some_and(|a| !a.is_empty())
                            && matches!(&*n.callee, ast::Expr::Ident(c) if matches!(&*c.sym, "Map" | "Set" | "WeakMap" | "WeakSet" | "Array" | "Promise") || self.generic.contains(&*c.sym)));
                        let t = b.type_ann.clone().or_else(|| shown_type(init.as_deref()?).filter(|_| !made).map(ann));
                        let empty = init.as_deref().is_none_or(|e| matches!(super::strip(e), ast::Expr::Array(a) if a.elems.is_empty()));
                        let found = || stmts[..i].iter().position(|s| uses_outer(s, &b.id.sym) && super::own_name::used_inside(s, &b.id.sym));
                        match t {
                            None if self.typed && !empty => found().map(|at| (at, None, b.id.clone(), init.as_deref().cloned())),
                            // In JavaScript it can be anything.
                            None if !self.typed && init.is_some() => found().map(|at| (at, Some(ann(keyword(ast::TsKeywordTypeKind::TsAnyKeyword, b.id.span))), b.id.clone(), init.as_deref().cloned())),
                            t => first.zip(t).map(|(at, t)| (at, Some(t), b.id.clone(), init.as_deref().cloned())),
                        }
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some((at, t, id, init)) = found {
                stmts[i] = match init {
                    Some(init) => assign(ast::Expr::Ident(id.clone()), init).map(stmt).expect("a name"),
                    None => ast::Stmt::Empty(ast::EmptyStmt { span: id.span }),
                };
                let definite = t.is_none();
                let mut first = var(ast::VarDeclKind::Let, id, t, None);
                if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut first {
                    v.decls[0].definite = definite;
                }
                stmts.insert(at, first);
                i += 1;
            }
            i += 1;
        }
    }

    fn prologue(&mut self, params: &mut [ast::Pat], filled: bool) -> Vec<ast::Stmt> {
        let mut out = Vec::new();
        for p in params {
            if !(filled && Self::call_fills(p)) {
                out.extend(self.param(p));
            }
        }
        out
    }

    fn function(&mut self, f: &mut ast::Function, filled: bool) {
        let mut pats: Vec<ast::Pat> = f.params.iter().map(|p| p.pat.clone()).collect();
        let first = self.prologue(&mut pats, filled);
        for (p, pat) in f.params.iter_mut().zip(pats) {
            p.pat = pat;
        }
        if let Some(b) = &mut f.body {
            if f.return_type.is_none() && !f.is_async && !f.is_generator && !returns_value(&b.stmts) {
                f.return_type = Some(ann(keyword(ast::TsKeywordTypeKind::TsVoidKeyword, f.span)));
            }
            let mut first = first;
            if f.is_generator && !first.is_empty() {
                first.push(stmt(string(super::resume::BEGINS, f.span)));
            }
            super::this::put_first(&mut b.stmts, first);
        }
    }
}

/// `NEVER(f())` is a call that does not return, where a value is needed.
pub(super) const NEVER: &str = "__never";

/// The call in `NEVER(call)`.
pub(super) fn never(e: &ast::Expr) -> Option<&ast::Expr> {
    match super::strip(e) {
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == NEVER) => Some(&args[0].expr),
        _ => None,
    }
}

/// The functions whose result type is `never`, and with `this.`, the methods.
#[derive(Default)]
struct Never(HashSet<String>);

impl Never {
    fn is(t: &Option<Box<ast::TsTypeAnn>>) -> bool {
        matches!(t, Some(t) if matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword))
    }

    fn unreached(e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::TsSatisfies(s) if matches!(&*s.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword))
    }

    fn declares(f: &ast::Function) -> bool {
        Self::is(&f.return_type)
    }

    /// Whether `f` is a function without a return type that only throws: what
    /// it gives is `never`. That of a declared function is `void`.
    fn throws(f: &ast::Expr) -> bool {
        struct Returns(bool);
        impl Visit for Returns {
            fn visit_return_stmt(&mut self, _: &ast::ReturnStmt) {
                self.0 = true;
            }
            fn visit_function(&mut self, _: &ast::Function) {}
            fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
            fn visit_class(&mut self, _: &ast::Class) {}
        }
        let body = match f {
            ast::Expr::Arrow(a) if !a.is_async && a.return_type.is_none() => match &*a.body {
                ast::ArrowFunctionBody::FunctionBody(b) => b,
                _ => return false,
            },
            ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator && f.function.return_type.is_none() => match &f.function.body {
                Some(b) => b,
                None => return false,
            },
            _ => return false,
        };
        let mut returns = Returns(false);
        body.stmts.visit_with(&mut returns);
        !returns.0 && super::returns::ends(&body.stmts)
    }

    /// Whether `e` is a call that never returns, or `x satisfies never`, which
    /// the program does not reach.
    fn called(&self, e: &ast::Expr) -> bool {
        if Self::unreached(e) {
            return true;
        }
        let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) = super::strip(e) else { return false };
        match super::strip(f) {
            ast::Expr::Ident(i) => self.0.contains(&*i.sym),
            // `x ?? (() => { throw new Error("no x"); })()`
            f @ (ast::Expr::Arrow(_) | ast::Expr::Fn(_)) => Self::throws(f),
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => match &**obj {
                ast::Expr::This(_) => self.0.contains(&format!("this.{}", p.sym)),
                ast::Expr::Ident(o) => &*o.sym == "process" && &*p.sym == "exit",
                _ => false,
            },
            _ => false,
        }
    }
}

impl Never {
    /// Forgets the names that something else has, too: `f` can be a parameter
    /// of another function.
    fn only_these(&mut self, m: &ast::Module) {
        struct Others<'n>(&'n Never, HashSet<String>, Vec<Span>);
        impl Visit for Others<'_> {
            fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
                let never = match (&d.name, d.init.as_deref().map(super::strip)) {
                    (ast::Pat::Ident(_), Some(f @ (ast::Expr::Arrow(_) | ast::Expr::Fn(_)))) => {
                        Never::throws(f)
                            || match f {
                                ast::Expr::Arrow(a) => Never::is(&a.return_type),
                                ast::Expr::Fn(f) => Never::declares(&f.function),
                                _ => false,
                            }
                    }
                    _ => false,
                };
                if never {
                    self.2.push(d.name.span());
                }
                d.visit_children_with(self);
            }
            fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
                if self.0 .0.contains(&*i.id.sym) && !self.2.contains(&i.span()) {
                    self.1.insert(i.id.sym.to_string());
                }
            }
            fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
                self.1.insert(p.key.id.sym.to_string());
                p.visit_children_with(self);
            }
            // `f = x` declares nothing, and a type has no variables.
            fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
                if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
                    t.visit_children_with(self);
                }
            }
            fn visit_ts_type(&mut self, _: &ast::TsType) {}
            fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
                if f.function.body.is_some() && !Never::declares(&f.function) {
                    self.1.insert(f.ident.sym.to_string());
                }
                f.visit_children_with(self);
            }
        }
        if self.0.is_empty() {
            return;
        }
        let mut others = Others(self, HashSet::new(), Vec::new());
        m.visit_with(&mut others);
        let others = others.1;
        self.0.retain(|n| !others.contains(n));
    }
}

impl Visit for Never {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if Self::declares(&f.function) {
            self.0.insert(f.ident.sym.to_string());
        }
        f.visit_children_with(self);
    }

    // `const fail = (m: string): never => { ... }`.
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (ast::Pat::Ident(b), Some(init)) = (&d.name, &d.init) else { continue };
            let never = match super::strip(init) {
                ast::Expr::Arrow(a) => !a.is_async && Self::is(&a.return_type),
                ast::Expr::Fn(f) => !f.function.is_async && Self::declares(&f.function),
                _ => false,
            } || Self::throws(super::strip(init));
            if never {
                self.0.insert(b.id.sym.to_string());
            }
        }
        v.visit_children_with(self);
    }

    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        if let (true, ast::PropName::Ident(p)) = (Self::declares(&m.function), &m.key) {
            self.0.insert(format!("this.{}", p.sym));
        }
        m.visit_children_with(self);
    }
}

/// `const a = 1, f = (x: A) => x` as two declarations, if one is a function.
fn one_each(v: &ast::VarDecl) -> Option<Vec<ast::VarDecl>> {
    let function = |d: &ast::VarDeclarator| matches!(d.init.as_deref(), Some(ast::Expr::Arrow(_)));
    if v.kind != ast::VarDeclKind::Const || v.decls.len() < 2 || !v.decls.iter().any(function) {
        return None;
    }
    Some(v.decls.iter().map(|d| ast::VarDecl { decls: vec![d.clone()], ..v.clone() }).collect())
}

impl VisitMut for File {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        for item in std::mem::take(&mut m.body) {
            let all = match &item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => one_each(v),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => one_each(v),
                _ => None,
            };
            let Some(all) = all else {
                m.body.push(item);
                continue;
            };
            for v in all {
                let decl = ast::Decl::Var(Box::new(v));
                m.body.push(match &item {
                    ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { span: e.span, decl })),
                    _ => ast::ModuleItem::Stmt(ast::Stmt::Decl(decl)),
                });
            }
        }
        super::same_types::rewrite(m);
        super::aliases::records(m);
        let mut queries = super::queries::Queries::new(m);
        m.visit_mut_with(&mut queries);
        queries.annotate(m);
        super::cycles::rewrite(m);
        m.visit_mut_with(&mut super::private::Private::default());
        m.visit_with(&mut self.never);
        self.never.only_these(m);
        m.visit_with(&mut Generic(&mut self.generic));
        // `const f = (x: A): R => ...` at the top is a function like others.
        for item in &mut m.body {
            let v = match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => v,
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => v,
                _ => continue,
            };
            let ([d], ast::VarDeclKind::Const) = (v.decls.as_slice(), v.kind) else { continue };
            let (ast::Pat::Ident(b), Some(init)) = (&d.name, &d.init) else { continue };
            // `const f = function <T>(x: T): T { ... f(x) ... }`
            if let ast::Expr::Fn(f @ ast::FnExpr { ident: None, .. }) = &**init {
                if b.type_ann.is_none() && f.function.type_params.is_some() && !uses_this(&f.function) {
                    let f = ast::Decl::Fn(ast::FnDecl { ident: b.id.clone(), declare: false, function: f.function.clone() });
                    match item {
                        ast::ModuleItem::Stmt(s) => *s = ast::Stmt::Decl(f),
                        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => e.decl = f,
                        _ => unreachable!(),
                    }
                }
                continue;
            }
            let ast::Expr::Arrow(a) = &**init else { continue };
            let typed = a.params.iter().all(|p| match p {
                ast::Pat::Ident(b) => b.type_ann.is_some(),
                ast::Pat::Rest(r) => r.type_ann.is_some(),
                _ => true,
            });
            if b.type_ann.is_some() || !typed || (a.is_async && a.type_params.is_none()) {
                continue;
            }
            let body = match &*a.body {
                ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
                ast::ArrowFunctionBody::Expr(e) => {
                    let mut body = ast::FunctionBody::default();
                    body.span = e.span();
                    body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: e.span(), arg: Some(e.clone()) }));
                    body
                }
            };
            let params = a.params.iter().map(|p| ast::Param { span: p.span(), decorators: Vec::new(), pat: p.clone() }).collect();
            let function = ast::Function {
                span: a.span,
                params,
                body: Some(body),
                type_params: a.type_params.clone(),
                return_type: a.return_type.clone(),
                is_async: a.is_async,
                ..Default::default()
            };
            let f = ast::Decl::Fn(ast::FnDecl { ident: b.id.clone(), declare: false, function: Box::new(function) });
            match item {
                ast::ModuleItem::Stmt(s) => *s = ast::Stmt::Decl(f),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => e.decl = f,
                _ => unreachable!(),
            }
        }
        for item in &mut m.body {
            match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) => self.top_function(&mut f.function),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Fn(f), .. })) => self.top_function(&mut f.function),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDefaultDecl(ast::ExportDefaultDecl { decl: ast::DefaultDecl::Fn(f), .. })) => {
                    self.top_function(&mut f.function)
                }
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => {
                    if let ast::Decl::TsInterface(i) = &mut e.decl {
                        if let Some(t) = indexed(i) {
                            e.decl = t;
                        }
                    }
                    e.visit_mut_with(self);
                }
                item => item.visit_mut_with(self),
            }
        }
    }

    // `(x: T | undefined = d)` as `(x: T = d)`: the default stands for the
    // `undefined`.
    fn visit_mut_assign_pat(&mut self, a: &mut ast::AssignPat) {
        a.visit_mut_children_with(self);
        let undefined = |t: &ast::TsType| matches!(t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsUndefinedKeyword);
        let given = !matches!(super::strip(&a.right), ast::Expr::Ident(i) if &*i.sym == "undefined");
        if let (ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }), true) = (&mut *a.left, given) {
            if let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) = &mut *t.type_ann {
                if u.types.iter().any(|t| !undefined(t)) {
                    u.types.retain(|t| !undefined(t));
                }
                if let [_] = u.types[..] {
                    let one = u.types.pop().expect("there is one");
                    t.type_ann = one;
                }
            }
        }
    }

    // `x as never` goes where nothing is expected any more.
    fn visit_mut_ts_as_expr(&mut self, a: &mut ast::TsAsExpr) {
        if let ast::TsType::TsKeywordType(k) = &mut *a.type_ann {
            if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword {
                k.kind = ast::TsKeywordTypeKind::TsUnknownKeyword;
            }
        }
        a.visit_mut_children_with(self);
    }

    // `(...a: never[]) => f(...a)` can be given anything by a cast.
    fn visit_mut_rest_pat(&mut self, r: &mut ast::RestPat) {
        if let Some(ast::TsType::TsArrayType(a)) = r.type_ann.as_deref_mut().map(|t| &mut *t.type_ann) {
            if let ast::TsType::TsKeywordType(k) = &mut *a.elem_type {
                if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword {
                    k.kind = ast::TsKeywordTypeKind::TsUnknownKeyword;
                }
            }
        }
        r.visit_mut_children_with(self);
    }

    // `const rest: never = x` holds what no type is left for, if anything.
    fn visit_mut_binding_ident(&mut self, b: &mut ast::BindingIdent) {
        if let Some(ast::TsType::TsKeywordType(k)) = b.type_ann.as_deref_mut().map(|t| &mut *t.type_ann) {
            if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword {
                k.kind = ast::TsKeywordTypeKind::TsUnknownKeyword;
            }
        }
        b.visit_mut_children_with(self);
    }

    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.functions(stmts);
        self.recursive(stmts);
        self.early(stmts);
        stmts.visit_mut_children_with(self);
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        // Nothing runs after `process.exit(1)`: a `throw` says so.
        let last = match s {
            ast::Stmt::Expr(ast::ExprStmt { expr, .. }) => Some(expr).filter(|e| !Never::unreached(e)),
            ast::Stmt::Return(ast::ReturnStmt { arg, .. }) => arg.as_mut(),
            _ => None,
        };
        if let Some(e) = last.filter(|e| self.never.called(e)) {
            let span = e.span();
            let call = ast::Stmt::Expr(ast::ExprStmt { span, expr: e.clone() });
            let null = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
            let end = ast::Stmt::Throw(ast::ThrowStmt { span, arg: null });
            let mut b = ast::BlockStmt { span, stmts: vec![call, end], ..Default::default() };
            b.stmts[0].visit_mut_children_with(self);
            *s = ast::Stmt::Block(b);
            return;
        }
        if let ast::Stmt::ForIn(f) = s {
            // `for (k in o)`, as `for (k of Object.keys(o))`.
            let keys = member(ident("Object", f.span), "keys", f.span);
            *s = ast::Stmt::ForOf(ast::ForOfStmt {
                span: f.span,
                is_await: false,
                left: f.left.clone(),
                right: Box::new(call(keys, vec![(*f.right).clone()], f.span)),
                body: f.body.clone(),
            });
        }
        if let ast::Stmt::ForOf(f) = s {
            if matches!(f.left, ast::ForHead::Pat(_)) {
                let t = self.temp();
                if let Err((span, why)) = stored_each(&mut f.left, &mut f.body, &t) {
                    return self.fail(span, why);
                }
            }
        }
        if let ast::Stmt::Decl(ast::Decl::TsInterface(i)) = s {
            if let Some(t) = indexed(i) {
                *s = ast::Stmt::Decl(t);
            }
        }
        if let Some(b) = all_null(s) {
            *s = b;
        }
        if let ast::Stmt::Expr(e) = s {
            // `x = 1, [a, b] = [b, a];`
            let is_pattern = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Assign(a) if matches!(a.left, ast::AssignTarget::Pat(_)));
            if let ast::Expr::Seq(all) = super::strip(&e.expr) {
                if all.exprs.iter().any(|e| is_pattern(e)) {
                    let stmts = all.exprs.iter().map(|e| stmt((**e).clone())).collect();
                    *s = ast::Stmt::Block(ast::BlockStmt { span: e.span, stmts, ..Default::default() });
                    s.visit_mut_children_with(self);
                    return;
                }
            }
            // `[a, b] = [b, a];`
            let e = match &*e.expr {
                ast::Expr::Paren(p) => &p.expr,
                _ => &e.expr,
            };
            if let ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Pat(p), right }) = &**e {
                let pat: ast::Pat = match p.clone() {
                    ast::AssignTargetPat::Array(a) => a.into(),
                    ast::AssignTargetPat::Object(o) => o.into(),
                    p => return self.fail(p.span(), "this pattern is not supported yet"),
                };
                let mut out = Vec::new();
                match (pat, &**right) {
                    (ast::Pat::Array(a), ast::Expr::Array(r))
                        if a.elems.len() == r.elems.len()
                            && a.elems.iter().all(|p| p.as_ref().is_some_and(|p| !matches!(p, ast::Pat::Rest(_) | ast::Pat::Assign(_))))
                            && r.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) =>
                    {
                        // Every value is computed first; no array is needed.
                        let temps: Vec<String> = r.elems.iter().map(|_| self.temp()).collect();
                        for (t, e) in temps.iter().zip(r.elems.iter().flatten()) {
                            out.push((ident(t, *span), None, (*e.expr).clone()));
                        }
                        for (t, p) in temps.iter().zip(a.elems.into_iter().flatten()) {
                            self.parts(p, ident(t, *span), &mut out);
                        }
                    }
                    (pat, right) => {
                        // Even a variable: the pattern may assign it.
                        let t = self.temp();
                        out.push((ident(&t, *span), None, right.clone()));
                        self.parts(pat, ident(&t, *span), &mut out);
                    }
                }
                let mut stmts = Vec::new();
                for (to, _, value) in out {
                    match to {
                        ast::Expr::Ident(i) if i.sym.starts_with("%d") => stmts.push(var(ast::VarDeclKind::Const, i, None, Some(value))),
                        to => match assign(to, value) {
                            Some(a) => stmts.push(stmt(a)),
                            None => return self.fail(*span, "this pattern is not supported yet"),
                        },
                    }
                }
                *s = ast::Stmt::Block(ast::BlockStmt { span: *span, stmts, ..Default::default() });
            }
        }
        s.visit_mut_children_with(self);
    }

    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        // `let x = undefined;` as `let x;`.
        for d in &mut v.decls {
            let bare = v.kind == ast::VarDeclKind::Let && matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
            if bare && matches!(d.init.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "undefined") {
                d.init = None;
            }
        }
        // The type of the value is not what `never` says, so it is anything.
        for d in &mut v.decls {
            if let (ast::Pat::Ident(b), Some(init)) = (&d.name, &mut d.init) {
                if matches!(&b.type_ann, Some(t) if matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword)) {
                    let span = init.span();
                    let expr = std::mem::replace(init, Box::new(undefined(span)));
                    let any = Box::new(keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span));
                    **init = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann: any });
                }
            }
        }
        // `const { a } = x as { a?: string }`: only the `a` of `x` is taken as
        // something else.
        if v.decls.iter().any(|d| cast_fields(d).is_some()) {
            v.decls = std::mem::take(&mut v.decls).into_iter().flat_map(|d| cast_fields(&d).unwrap_or_else(|| vec![d])).collect();
        }
        v.visit_mut_children_with(self);
        if v.decls.iter().all(|d| matches!(d.name, ast::Pat::Ident(_))) {
            return;
        }
        let mut decls = Vec::new();
        for mut d in v.decls.drain(..) {
            let (span, init) = (d.span, d.init.take());
            let slot = match &mut d.name {
                ast::Pat::Array(a) => a.type_ann.take(),
                ast::Pat::Object(o) => o.type_ann.take(),
                _ => {
                    d.init = init;
                    decls.push(d);
                    continue;
                }
            };
            let Some(init) = init else {
                // The variable of `for...of`.
                decls.push(d);
                continue;
            };
            let mut out = Vec::new();
            let from = match (*init, slot) {
                (e @ ast::Expr::Ident(_), None) if v.kind != ast::VarDeclKind::Var => e,
                (e, t) => {
                    let temp = self.temp();
                    out.push((ident(&temp, span), t, e));
                    ident(&temp, span)
                }
            };
            self.parts(d.name, from, &mut out);
            for (to, t, value) in out {
                let ast::Expr::Ident(id) = to else { continue };
                let name = ast::Pat::Ident(ast::BindingIdent { id, type_ann: t });
                decls.push(ast::VarDeclarator { span, name, init: Some(Box::new(value)), definite: false });
            }
        }
        v.decls = decls;
    }

    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        if let ast::ForHead::VarDecl(v) = &mut f.left {
            if let [d] = v.decls.as_mut_slice() {
                if matches!(d.name, ast::Pat::Array(_) | ast::Pat::Object(_)) {
                    let span = d.span;
                    let t = self.temp();
                    let pat = std::mem::replace(&mut d.name, ast::Pat::Ident(name(&t, span).into()));
                    let part = ast::VarDeclarator { span, name: pat, init: Some(Box::new(ident(&t, span))), definite: false };
                    let first = ast::VarDecl { span, kind: v.kind, decls: vec![part], ..Default::default() };
                    let body = std::mem::replace(&mut *f.body, ast::Stmt::Empty(ast::EmptyStmt { span }));
                    let stmts = vec![ast::Stmt::Decl(ast::Decl::Var(Box::new(first))), body];
                    *f.body = ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() });
                }
            }
        }
        f.visit_mut_children_with(self);
    }

    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.function(f, false);
        f.visit_mut_children_with(self);
    }

    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let first = self.prologue(&mut a.params, false);
        if !first.is_empty() {
            let mut body = match &*a.body {
                ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
                ast::ArrowFunctionBody::Expr(e) => {
                    let mut body = ast::FunctionBody::default();
                    body.span = e.span();
                    body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: e.span(), arg: Some(e.clone()) }));
                    body
                }
            };
            super::this::put_first(&mut body.stmts, first);
            *a.body = ast::ArrowFunctionBody::FunctionBody(body);
        }
        a.visit_mut_children_with(self);
    }

    /// `get x() {}` and `set x(v) {}` of an object literal are methods with
    /// names of their own, as those of classes are.
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        // `["c"]: 1` is `c: 1`.
        let key = match p {
            ast::Prop::KeyValue(kv) => Some(&mut kv.key),
            ast::Prop::Method(m) => Some(&mut m.key),
            ast::Prop::Getter(g) => Some(&mut g.key),
            ast::Prop::Setter(s) => Some(&mut s.key),
            _ => None,
        };
        if let Some(key) = key {
            if let ast::PropName::Computed(c) = &*key {
                if let ast::Expr::Lit(ast::Lit::Str(t)) = super::strip(&c.expr) {
                    let name = t.value.to_string_lossy().to_string();
                    let plain = |(i, c): (usize, char)| c == '_' || c == '$' || c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit();
                    if !name.is_empty() && name != "__proto__" && name.chars().enumerate().all(plain) {
                        *key = ast::PropName::Ident(ast::IdentName::new(name.into(), c.span));
                    }
                }
            }
        }
        let named = |key: &ast::PropName, of: &str| match key {
            ast::PropName::Ident(k) => Some(ast::PropName::Ident(ast::IdentName::new(format!("{of}{}", k.sym).into(), k.span))),
            _ => None,
        };
        let new = match p {
            ast::Prop::Getter(g) => named(&g.key, "get.").map(|key| ast::MethodProp { key, function: g.function.clone() }),
            ast::Prop::Setter(s) => named(&s.key, "set.").map(|key| {
                let mut function = s.function.clone();
                function.return_type = Some(ann(keyword(ast::TsKeywordTypeKind::TsVoidKeyword, s.span)));
                ast::MethodProp { key, function }
            }),
            _ => None,
        };
        if let Some(m) = new {
            *p = ast::Prop::Method(m);
        }
        p.visit_mut_children_with(self);
    }

    /// `const log = console.log`, which takes any number of arguments.
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        let bare = matches!(&d.name, ast::Pat::Ident(i) if i.type_ann.is_none());
        if let (true, Some(init)) = (bare, d.init.as_deref_mut().filter(|e| is_console(e))) {
            *init = console_rest(init, init.span());
        }
        d.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // `c && ([a, b] = [b, a])`: a statement of a function of its own.
        if let ast::Expr::Assign(a) = e {
            if a.op == ast::AssignOp::Assign && matches!(a.left, ast::AssignTarget::Pat(_)) && !suspends(&a.right) {
                let (span, t) = (a.span, self.temp());
                let value = std::mem::replace(&mut a.right, Box::new(ident(&t, span)));
                let stmts = vec![
                    var(ast::VarDeclKind::Const, ast::Ident::new_no_ctxt(t.as_str().into(), span), None, Some(*value)),
                    stmt(ast::Expr::Assign(a.clone())),
                    ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(&t, span))) }),
                ];
                let body = Box::new(ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() }));
                let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(ast::ArrowExpr { span, body, ..Default::default() })) });
                *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), ..Default::default() });
            }
        }
        // `console.table?.(rows)`
        if let ast::Expr::OptChain(o) = e {
            if let ast::OptChainBase::Call(c) = &*o.base {
                if is_console(&c.callee) || matches!(&*c.callee, ast::Expr::OptChain(o) if matches!(&*o.base, ast::OptChainBase::Member(m) if is_console(&ast::Expr::Member(m.clone())))) {
                    *e = ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(match &*c.callee {
                        ast::Expr::OptChain(o) if o.base.is_member() => Box::new(ast::Expr::Member(o.base.as_member().expect("just checked").clone())),
                        f => Box::new(f.clone()),
                    }), args: c.args.clone(), ..Default::default() });
                }
            }
        }
        // The methods of `console` that are functions of the library.
        if let ast::Expr::Call(c) = e {
            if let ast::Callee::Expr(f) = &mut c.callee {
                if let (true, ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })) = (is_console(f), &**f) {
                    let method = match &*p.sym {
                        "groupCollapsed" => "group",
                        m => m,
                    };
                    if matches!(method, "group" | "groupEnd" | "time" | "timeEnd" | "timeLog" | "count" | "countReset" | "assert" | "table" | "dir" | "trace") {
                        **f = ident(&format!("__console_{method}"), p.span);
                    }
                }
            }
        }
        // String.raw`...`
        if let ast::Expr::TaggedTpl(t) = e {
            if matches!(&*t.tag, ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "String" && &*p.sym == "raw")) {
                let mut tpl = (*t.tpl).clone();
                for q in &mut tpl.quasis {
                    q.cooked = Some((&*q.raw).into());
                }
                *e = ast::Expr::Tpl(tpl);
            } else {
                // tag`a${x}b` is `tag(["a", "b"], x)`.
                let text = |q: &ast::TplElement| {
                    let value = q.cooked.clone().unwrap_or_else(|| (&*q.raw).into());
                    Some(ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: q.span, value, raw: None }))) })
                };
                let texts = ast::ArrayLit { span: t.tpl.span, elems: t.tpl.quasis.iter().map(text).collect() };
                let mut args = vec![ast::Expr::Array(texts)];
                args.extend(t.tpl.exprs.iter().map(|x| (**x).clone()));
                let mut c = call((*t.tag).clone(), args, t.span);
                if let ast::Expr::Call(c) = &mut c {
                    c.type_args = t.type_params.take();
                }
                *e = c;
            }
        }
        reflect(e);
        // `globalThis.x`
        if let ast::Expr::Member(m) = e {
            if let (ast::Expr::Ident(g), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                if &*g.sym == "globalThis" {
                    *e = ident(&p.sym, m.span);
                    if let ast::Expr::Ident(i) = e {
                        // It is `undefined` if there is no such name.
                        i.optional = true;
                    }
                    return;
                }
            }
        }
        // `x ?? fail()`, where `fail` never returns.
        let ends: &mut [&mut Box<ast::Expr>] = match e {
            ast::Expr::Cond(c) => &mut [&mut c.cons, &mut c.alt],
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => &mut [&mut b.right],
            _ => &mut [],
        };
        for x in ends {
            if self.never.called(x) {
                let span = x.span();
                ***x = call(ident(NEVER, span), vec![std::mem::replace(&mut ***x, ast::Expr::Invalid(ast::Invalid { span }))], span);
            }
        }
        // `function f() { ... f() ... }` as a value.
        if let ast::Expr::Fn(ast::FnExpr { ident: id @ Some(_), function }) = e {
            let (id, span) = (id.take().expect("matched above"), function.span);
            if uses(&**function, &id.sym) {
                let f = ast::FnDecl { ident: id.clone(), declare: false, function: function.clone() };
                let mut body = ast::FunctionBody::default();
                body.span = span;
                body.stmts = vec![
                    ast::Stmt::Decl(ast::Decl::Fn(f)),
                    ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Ident(id))) }),
                ];
                let make = ast::ArrowExpr { span, body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), ..Default::default() };
                *e = call(ast::Expr::Arrow(make), Vec::new(), span);
            }
        }
        // `xs.map(Number)`: a function that calls it.
        if let ast::Expr::Call(c) = e {
            for a in &mut c.args {
                let known = match &*a.expr {
                    ast::Expr::Ident(i) => matches!(&*i.sym, "Number" | "String" | "Boolean" | "parseFloat" | "isNaN" | "isFinite"),
                    // `Math.max` takes all that it is given, but these one.
                    ast::Expr::Member(m) => match (&*m.obj, &m.prop) {
                        (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Math" => {
                            matches!(&*p.sym, "abs" | "ceil" | "cos" | "exp" | "floor" | "log" | "log10" | "log2" | "round" | "sign" | "sin" | "sqrt" | "tan" | "trunc")
                        }
                        _ => false,
                    },
                    _ => false,
                };
                if a.spread.is_none() && known {
                    *a.expr = passing(&a.expr);
                }
            }
        }
        if let ast::Expr::Lit(ast::Lit::Regex(r)) = e {
            let text = |s: &str| ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Lit(ast::Lit::Str(s.into()))) };
            let args = Some(vec![text(&r.exp), text(&r.flags)]);
            *e = ast::Expr::New(ast::NewExpr { span: r.span, callee: Box::new(ident("RegExp", r.span)), args, ..Default::default() });
            return;
        }
        // `console.log` as a value, and not called. It prints all that it is
        // called with (`Compiler::console_value`).
        if let ast::Expr::Call(c) = e {
            if let ast::Callee::Expr(f) = &c.callee {
                if is_console(f) {
                    c.args.visit_mut_with(self);
                    return;
                }
            }
        }
        if is_console(e) {
            let span = e.span();
            *e = console_value(e, 1, span);
            return;
        }
        e.visit_mut_children_with(self);
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let mut fields = Vec::new();
        for m in &mut c.body {
            match m {
                // Methods with names of their own (`Compiler::member`).
                ast::ClassMember::Method(m) if m.kind != ast::MethodKind::Method && !m.is_static => {
                    if let ast::PropName::Ident(k) = &mut m.key {
                        let get = m.kind == ast::MethodKind::Getter;
                        k.sym = format!("{}{}", if get { "get." } else { "set." }, k.sym).into();
                        m.kind = ast::MethodKind::Method;
                    }
                }
                ast::ClassMember::ClassProp(p) if p.type_ann.is_none() => {
                    p.type_ann = p.value.as_deref().and_then(shown_type).map(ann);
                }
                ast::ClassMember::Constructor(k) => {
                    // `constructor(private x: T)` declares and sets a field.
                    let mut sets = Vec::new();
                    for p in &mut k.params {
                        let ast::ParamOrTsParamProp::TsParamProp(t) = p else { continue };
                        let (id, pat) = match &t.param {
                            ast::TsParamPropParam::Ident(b) => (b.clone(), ast::Pat::Ident(b.clone())),
                            ast::TsParamPropParam::Assign(a) => match &*a.left {
                                ast::Pat::Ident(b) => {
                                    let mut b = b.clone();
                                    b.type_ann = b.type_ann.or_else(|| shown_type(&a.right).map(ann));
                                    (b, ast::Pat::Assign(a.clone()))
                                }
                                _ => continue,
                            },
                        };
                        let span = t.span;
                        let mut plain = id.id.clone();
                        plain.optional = false;
                        fields.push(ast::ClassMember::ClassProp(ast::ClassProp {
                            span,
                            key: ast::PropName::Ident(ast::IdentName::new(plain.sym.clone(), span)),
                            type_ann: id.type_ann.clone(),
                            is_optional: id.id.optional,
                            ..Default::default()
                        }));
                        let this = ast::Expr::This(ast::ThisExpr { span });
                        sets.extend(assign(member(this, &plain.sym, span), ast::Expr::Ident(plain)).map(stmt));
                        *p = ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat });
                    }
                    let mut first = Vec::new();
                    for p in &mut k.params {
                        if let ast::ParamOrTsParamProp::Param(p) = p {
                            first.extend(self.param(&mut p.pat));
                        }
                    }
                    if let Some(b) = &mut k.body {
                        // Fields are set right after `super(...)`.
                        let is_super = |s: &ast::Stmt| {
                            matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_))))
                        };
                        let at = b.stmts.iter().position(is_super).map_or(0, |i| i + 1);
                        b.stmts.splice(at..at, sets);
                        b.stmts.splice(0..0, first);
                    }
                }
                _ => {}
            }
        }
        c.body.splice(0..0, fields);
        c.visit_mut_children_with(self);
    }
}

impl File {
    fn top_function(&mut self, f: &mut ast::Function) {
        self.function(f, true);
        f.visit_mut_children_with(self);
    }
}

/// Rewrites the joined program: static members, enums and patterns.
#[derive(Default)]
pub(super) struct Program {
    /// Classes with static members, and those members.
    statics: HashMap<String, HashSet<String>>,
    /// Those that are variables.
    static_vars: HashSet<String>,
    /// What the classes extend.
    parents: HashMap<String, String>,
    /// Those that are getters or setters, by the names of `static_name`.
    accessors: HashSet<String>,
    /// Enums' members and their values.
    enums: HashMap<String, Vec<(String, ast::Expr)>>,
    /// The enums that are used as objects.
    enum_objects: HashSet<String>,
    /// The top-level constants that are text, whose names nothing else has.
    texts: HashMap<String, ast::Str>,
    /// The class whose static members are being visited.
    this: Option<String>,
    /// How many patterns there are.
    patterns: usize,
    pub(super) error: Option<(Span, String)>,
}

/// The name of the top-level variable or function for a static member.
fn static_name(class: &str, member: &str) -> String {
    format!("{class}.{member}")
}

impl Program {
    /// The variable for `Kid.x`, where `x` is a static field of a class that
    /// `Kid` extends.
    fn inherited(&self, class: &str, member: &str) -> Option<String> {
        self.above(class, member).filter(|n| self.static_vars.contains(n))
    }

    /// The variable or function for `Kid.x`, where `x` is a static member of
    /// a class that `Kid` extends. Methods with a `this` have been copied to
    /// `Kid` (`static_this.rs`).
    fn above(&self, class: &str, member: &str) -> Option<String> {
        let own = |c: &str| self.statics.get(c).is_some_and(|s| s.contains(member));
        let mut at = class;
        for _ in 0..self.parents.len() {
            if own(at) {
                break;
            }
            at = self.parents.get(at)?;
        }
        Some(static_name(at, member)).filter(|_| at != class && own(at))
    }

    /// `Kid.count = 1` gives `Kid` a variable of its own.
    fn stored(&mut self, m: &ast::MemberExpr) {
        let ast::MemberProp::Ident(p) = &m.prop else { return };
        let class = match (&*m.obj, &self.this) {
            (ast::Expr::Ident(i), _) => Some(i.sym.to_string()),
            (ast::Expr::This(_), Some(c)) => Some(c.clone()),
            _ => None,
        };
        if class.is_some_and(|c| self.inherited(&c, &p.sym).is_some()) {
            self.fail(m.span, "a static field of the class above cannot be changed through this class yet");
        }
    }

    /// The constants of `texts`.
    fn find_texts(&mut self, m: &ast::Module) {
        #[derive(Default)]
        struct Names(HashMap<String, usize>);
        impl Visit for Names {
            fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
                *self.0.entry(b.id.sym.to_string()).or_default() += 1;
            }
        }
        for item in &m.body {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = item else { continue };
            for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
                let value = match d.init.as_deref().map(super::strip) {
                    Some(ast::Expr::TsConstAssertion(a)) => Some(super::strip(&a.expr)),
                    e => e,
                };
                let text = match value {
                    Some(ast::Expr::Lit(ast::Lit::Str(s))) => Some(s.clone()).filter(|s| !s.value.is_empty()),
                    // `export default key`
                    Some(ast::Expr::Ident(i)) => self.texts.get(&*i.sym).cloned(),
                    _ => None,
                };
                if let (ast::Pat::Ident(n), Some(s)) = (&d.name, text) {
                    self.texts.insert(n.id.sym.to_string(), s);
                }
            }
        }
        if !self.texts.is_empty() {
            let mut names = Names::default();
            m.visit_with(&mut names);
            self.texts.retain(|n, _| names.0.get(n) == Some(&1));
        }
    }

    pub(super) fn run(&mut self, m: &mut ast::Module) {
        self.find_texts(m);
        for item in &m.body {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = item else { continue };
            match d {
                ast::Decl::Class(c) => {
                    let names: HashSet<String> = c.class.body.iter().filter_map(static_member).collect();
                    if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
                        self.parents.insert(c.ident.sym.to_string(), p.sym.to_string());
                    }
                    for m in &c.class.body {
                        if let (Some(n), ast::ClassMember::ClassProp(_)) = (static_member(m), m) {
                            self.static_vars.insert(static_name(&c.ident.sym, &n));
                        }
                        if let (Some(n), ast::ClassMember::Method(f)) = (static_member(m), m) {
                            if f.kind != ast::MethodKind::Method {
                                self.accessors.insert(static_name(&c.ident.sym, &n));
                            }
                        }
                    }
                    if !names.is_empty() {
                        self.statics.insert(c.ident.sym.to_string(), names);
                    }
                }
                ast::Decl::TsEnum(e) => {
                    let values = self.enum_values(e);
                    self.enums.insert(e.id.sym.to_string(), values);
                }
                _ => {}
            }
        }
        let blocks = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) if c.class.body.iter().any(|m| matches!(m, ast::ClassMember::StaticBlock(_))));
        if self.statics.is_empty() && self.enums.is_empty() && !m.body.iter().any(blocks) {
            return m.visit_mut_children_with(self);
        }
        let mut hidden = Hidden { names: self.statics.keys().chain(self.enums.keys()).cloned().collect(), found: None };
        m.visit_with(&mut hidden);
        if let Some((span, n)) = hidden.found {
            self.error = Some((span, format!("a variable cannot have the name of `{n}`, which has static members or is an enum, yet")));
            return;
        }
        let mut body = Vec::new();
        for item in m.body.drain(..) {
            match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(mut c))) => {
                    let class = c.ident.sym.to_string();
                    let mut out = Vec::new();
                    c.class.body.retain(|m| match self.static_decl(&class, m) {
                        Some(s) => {
                            out.extend(s);
                            false
                        }
                        None => static_member(m).is_none(),
                    });
                    body.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))));
                    for mut s in out {
                        self.this = Some(class.clone());
                        s.visit_mut_with(self);
                        self.this = None;
                        body.push(ast::ModuleItem::Stmt(s));
                    }
                }
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsEnum(e))) => {
                    let span = e.span;
                    let types: Vec<Box<ast::TsType>> = self.enums[&*e.id.sym].iter().map(|(_, v)| Box::new(literal_type(v))).collect();
                    let union = ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types });
                    body.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl {
                        span,
                        declare: false,
                        id: e.id.clone(),
                        type_params: None,
                        type_ann: Box::new(ast::TsType::TsUnionOrIntersectionType(union)),
                    })))));
                }
                item => body.push(item),
            }
        }
        m.body = body;
        m.visit_mut_children_with(self);
        let mut used: Vec<String> = self.enum_objects.drain().collect();
        used.sort();
        let objects: Vec<ast::ModuleItem> = used.iter().map(|n| ast::ModuleItem::Stmt(self.enum_object(n))).collect();
        // These are records, whose first names are in variables of the library.
        let found = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.iter().any(|d| matches!(&d.name, ast::Pat::Ident(n) if &*n.id.sym == "__found")));
        let at = m.body.iter().position(found).map_or_else(|| m.body.iter().take_while(|i| i.is_module_decl()).count(), |i| i + 1);
        m.body.splice(at..at, objects);
    }

    /// `const E%enum: Record<string, ...> = { A: 0, "0": "A", ... }`
    fn enum_object(&self, name: &str) -> ast::Stmt {
        use ast::TsKeywordTypeKind as K;
        let (span, members) = (swc_common::DUMMY_SP, &self.enums[name]);
        let keyword = |kind| Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind }));
        let refer = |n: &str, params: Vec<Box<ast::TsType>>| {
            let type_params = (!params.is_empty()).then(|| Box::new(ast::TsTypeParamInstantiation { span, params }));
            Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(n.into(), span)), type_params }))
        };
        let str = |s: &str| ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: s.into(), raw: None }));
        let mut props: Vec<(String, ast::Expr)> = Vec::new();
        for (n, v) in members {
            props.push((n.clone(), v.clone()));
            if let ast::Expr::Lit(ast::Lit::Num(x)) = v {
                let key = x.value.to_string();
                props.retain(|(k, _)| *k != key);
                props.push((key, str(n)));
            }
        }
        let numbers = props.len() > members.len();
        // Those that are an index come first, in order.
        let index = |k: &str| k.parse::<u32>().ok().filter(|n| n.to_string() == k);
        props.sort_by_key(|(k, _)| index(k).map_or((1, 0), |n| (0, n)));
        let value = if numbers {
            let types = vec![keyword(K::TsStringKeyword), keyword(K::TsNumberKeyword)];
            Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types })))
        } else {
            refer(name, Vec::new())
        };
        let type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: refer("Record", vec![keyword(K::TsStringKeyword), value]) }));
        let props = props.into_iter().map(|(k, v)| {
            let key = ast::PropName::Str(ast::Str { span, value: k.into(), raw: None });
            ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(v) })))
        });
        let init = Some(Box::new(ast::Expr::Object(ast::ObjectLit { span, props: props.collect() })));
        let id = ast::Ident::new_no_ctxt(format!("{name}%enum").into(), span);
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::BindingIdent { id, type_ann }), init, definite: false };
        ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })))
    }

    fn fail(&mut self, span: Span, why: &str) {
        self.error.get_or_insert((span, why.to_string()));
    }

    /// A static member as statements; `None` for the others.
    fn static_decl(&mut self, class: &str, m: &ast::ClassMember) -> Option<Vec<ast::Stmt>> {
        if let ast::ClassMember::StaticBlock(b) = m {
            let mut vars = Vars(false);
            b.body.visit_with(&mut vars);
            if !vars.0 {
                return Some(vec![ast::Stmt::Block(b.body.clone())]);
            }
            // A `var` in it is its own.
            let mut body = ast::FunctionBody::default();
            body.span = b.span;
            body.stmts = b.body.stmts.clone();
            let f = ast::ArrowExpr { span: b.span, body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), ..Default::default() };
            return Some(vec![stmt(call(ast::Expr::Arrow(f), Vec::new(), b.span))]);
        }
        let new = static_name(class, &static_member(m)?);
        match m {
            ast::ClassMember::ClassProp(p) => {
                // A type that was only taken from `new Map([["a", 1]])` lacks
                // the type arguments, where `Map` is the same text.
                let made = matches!((p.value.as_deref().map(super::strip), p.type_ann.as_ref().map(|t| &*t.type_ann)), (Some(ast::Expr::New(n)), Some(ast::TsType::TsTypeRef(r)))
                    if n.type_args.is_none() && n.args.as_ref().is_some_and(|a| !a.is_empty()) && r.type_params.is_none()
                        && matches!((&*n.callee, &r.type_name), (ast::Expr::Ident(c), ast::TsEntityName::Ident(t)) if t.span == c.span));
                let t = p.type_ann.clone().filter(|_| !made);
                Some(vec![var(ast::VarDeclKind::Let, name(&new, p.span), t, p.value.as_deref().cloned())])
            }
            ast::ClassMember::Method(f) => {
                let decl = |n: &str, function| ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: name(n, f.span), declare: false, function }));
                if f.kind != ast::MethodKind::Setter {
                    return Some(vec![decl(&new, f.function.clone())]);
                }
                // `C.x = v` is a call of `C.x=`, which gives `v`.
                let (span, set, does) = (f.span, format!("{new}="), format!("{new}=%"));
                let ty = f.function.params.first().and_then(|p| match &p.pat {
                    ast::Pat::Ident(b) => b.type_ann.clone(),
                    _ => None,
                });
                let v = ast::Pat::Ident(ast::BindingIdent { id: name("v", span), type_ann: ty.clone() });
                let mut body = ast::FunctionBody::default();
                body.span = span;
                body.stmts = vec![
                    stmt(call(ident(&does, span), vec![ident("v", span)], span)),
                    ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident("v", span))) }),
                ];
                let params = vec![ast::Param { span, decorators: Vec::new(), pat: v }];
                let gives = ast::Function { span, params, body: Some(body), return_type: ty, ..Default::default() };
                Some(vec![decl(&does, f.function.clone()), decl(&set, Box::new(gives))])
            }
            _ => None,
        }
    }

    /// The accessor that `m` names, if it is a static one.
    fn accessor(&self, m: &ast::MemberExpr) -> Option<String> {
        let class = match (&*m.obj, &self.this) {
            (ast::Expr::Ident(i), _) => &*i.sym,
            (ast::Expr::This(_), Some(c)) => c,
            _ => return None,
        };
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        let own = static_name(class, &p.sym);
        if self.accessors.contains(&own) { Some(own) } else { self.above(class, &p.sym).filter(|n| self.accessors.contains(n)) }
    }

    /// `C.x = v`, `C.x += v` and `C.x++`, where `x` is a static accessor.
    fn set_accessor(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let bin = |op, l, r, span| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(l), right: Box::new(r) });
        match e {
            ast::Expr::Assign(a) => {
                let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
                let (n, span) = (self.accessor(m)?, a.span);
                let (set, get) = (|v| call(ident(&format!("{n}="), span), vec![v], span), || call(ident(&n, span), Vec::new(), span));
                let right = (*a.right).clone();
                Some(match a.op {
                    ast::AssignOp::Assign => set(right),
                    ast::AssignOp::AndAssign | ast::AssignOp::OrAssign | ast::AssignOp::NullishAssign => bin(a.op.to_update()?, get(), set(right), span),
                    op => set(bin(op.to_update()?, get(), right, span)),
                })
            }
            ast::Expr::Update(u) => {
                let ast::Expr::Member(m) = super::strip(&u.arg) else { return None };
                let (n, span) = (self.accessor(m)?, u.span);
                let up = if u.op == ast::UpdateOp::PlusPlus { ast::BinaryOp::Add } else { ast::BinaryOp::Sub };
                let set = |old| call(ident(&format!("{n}="), span), vec![bin(up, old, number(1.0, span), span)], span);
                let get = call(ident(&n, span), Vec::new(), span);
                if u.prefix {
                    return Some(set(get));
                }
                // `((old: number) => (set(old + 1), old))(+get())`
                let old = ident("%old", span);
                let both = ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(set(old.clone())), Box::new(old)] });
                let number = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsNumberKeyword });
                let ann = ast::TsTypeAnn { span, type_ann: Box::new(number) };
                let p = ast::BindingIdent { id: ast::Ident::new_no_ctxt("%old".into(), span), type_ann: Some(Box::new(ann)) };
                let f = ast::ArrowExpr { span, params: vec![ast::Pat::Ident(p)], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(both))), ..Default::default() };
                let get = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Plus, arg: Box::new(get) });
                Some(call(ast::Expr::Arrow(f), vec![get], span))
            }
            _ => None,
        }
    }

    fn enum_values(&mut self, e: &ast::TsEnumDecl) -> Vec<(String, ast::Expr)> {
        let mut out: Vec<(String, ast::Expr)> = Vec::new();
        let mut next = Some(0.0);
        for m in &e.members {
            let id = match &m.id {
                ast::TsEnumMemberId::Ident(i) => i.sym.to_string(),
                ast::TsEnumMemberId::Str(s) => s.value.to_string_lossy().into_owned(),
            };
            let value = match &m.init {
                None => next.map(|n| number(n, m.span)),
                Some(init) => match &**init {
                    s @ ast::Expr::Lit(ast::Lit::Str(_)) => Some(s.clone()),
                    e => constant(e, &out).map(|v| number(v, m.span)),
                },
            };
            let Some(value) = value else {
                self.fail(m.span, "the value of an enum's member must be a constant");
                continue;
            };
            next = match &value {
                ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value + 1.0),
                _ => None,
            };
            out.push((id, value));
        }
        out
    }
}

/// Whether there is a `var` outside any function.
struct Vars(bool);

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        self.0 |= v.kind == ast::VarDeclKind::Var;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn static_member(m: &ast::ClassMember) -> Option<String> {
    let (key, is_static) = match m {
        ast::ClassMember::ClassProp(p) => (&p.key, p.is_static),
        ast::ClassMember::Method(m) => (&m.key, m.is_static),
        _ => return None,
    };
    match key {
        ast::PropName::Ident(k) if is_static => Some(k.sym.to_string()),
        _ => None,
    }
}

fn literal_type(e: &ast::Expr) -> ast::TsType {
    let span = e.span();
    let lit = match e {
        ast::Expr::Lit(ast::Lit::Str(s)) => ast::TsLit::Str(s.clone()),
        ast::Expr::Lit(ast::Lit::Num(n)) => ast::TsLit::Number(n.clone()),
        _ => unreachable!("an enum's value"),
    };
    ast::TsType::TsLitType(ast::TsLitType { span, lit })
}

impl Program {
    /// `E.A` as a type: the value of the member.
    fn member_type(&self, t: &ast::TsType) -> Option<ast::TsType> {
        let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::TsQualifiedName(q), type_params: None, .. }) = t else { return None };
        let ast::TsEntityName::Ident(e) = &q.left else { return None };
        self.enums.get(&*e.sym)?.iter().find(|(n, _)| *n == *q.right.sym).map(|(_, v)| literal_type(v))
    }
}

/// The value of a constant in an enum, which may name members before it.
fn constant(e: &ast::Expr, before: &[(String, ast::Expr)]) -> Option<f64> {
    use ast::BinaryOp as B;
    let int = |v: f64| v as i64 as i32;
    match e {
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value),
        ast::Expr::Paren(p) => constant(&p.expr, before),
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Minus => Some(-constant(&u.arg, before)?),
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde => Some(!int(constant(&u.arg, before)?) as f64),
        ast::Expr::Ident(i) => match before.iter().find(|(n, _)| *n == *i.sym)? {
            (_, ast::Expr::Lit(ast::Lit::Num(n))) => Some(n.value),
            _ => None,
        },
        ast::Expr::Bin(b) => {
            let (l, r) = (constant(&b.left, before)?, constant(&b.right, before)?);
            Some(match b.op {
                B::Add => l + r,
                B::Sub => l - r,
                B::Mul => l * r,
                B::BitOr => (int(l) | int(r)) as f64,
                B::BitAnd => (int(l) & int(r)) as f64,
                B::LShift => int(l).wrapping_shl(int(r) as u32) as f64,
                _ => return None,
            })
        }
        _ => None,
    }
}

/// A variable or parameter with one of the names.
/// The names that patterns and parameters declare.
#[derive(Default)]
pub(super) struct Bound(pub(super) HashSet<String>);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.insert(b.id.sym.to_string());
        b.type_ann.visit_with(self);
    }
}

/// The name of a class with static members, or of an enum.
pub(super) fn with_statics(i: &ast::ModuleItem) -> Option<String> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) if c.class.body.iter().any(|m| static_member(m).is_some()) => Some(c.ident.sym.to_string()),
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsEnum(e))) => Some(e.id.sym.to_string()),
        _ => None,
    }
}

struct Hidden {
    names: HashSet<String>,
    found: Option<(Span, String)>,
}

impl Visit for Hidden {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        if self.names.contains(&*b.id.sym) {
            self.found.get_or_insert((b.id.span, b.id.sym.to_string()));
        }
    }
}

impl Program {
    /// Gives a pattern that is written out its number, so that it is compiled
    /// once.
    fn pattern(&mut self, e: &mut ast::Expr, shared: bool) {
        let ast::Expr::New(ast::NewExpr { span, callee, args: Some(args), .. }) = e else { return };
        let plain = |a: &ast::ExprOrSpread| matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Str(_)));
        if !matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "RegExp") || !matches!(args.len(), 1 | 2) || !args.iter().all(plain) {
            return;
        }
        let mut all: Vec<ast::Expr> = args.iter().map(|a| (*a.expr).clone()).collect();
        if all.len() == 1 {
            all.push(ast::Expr::Lit(ast::Lit::Str("".into())));
        }
        all.push(number(self.patterns as f64, *span));
        self.patterns += 1;
        *e = call(ident(if shared { super::patterns::SHARED } else { super::patterns::LITERAL }, *span), all, *span);
    }
}

impl VisitMut for Program {
    /// `{ [E.A]: 1 }`
    fn visit_mut_prop_name(&mut self, k: &mut ast::PropName) {
        k.visit_mut_children_with(self);
        if let ast::PropName::Computed(c) = k {
            match super::strip(&c.expr) {
                // `const key = "a"; ... { [key]: 1 }`, also of another file.
                ast::Expr::Ident(i) if self.texts.contains_key(&*i.sym) => *k = ast::PropName::Str(self.texts[&*i.sym].clone()),
                ast::Expr::Lit(ast::Lit::Str(s)) if !s.value.is_empty() => *k = ast::PropName::Str(s.clone()),
                ast::Expr::Lit(ast::Lit::Num(n)) if n.value >= 0.0 && n.value.fract() == 0.0 => *k = ast::PropName::Num(n.clone()),
                _ => {}
            }
        }
    }

    /// `[E.A]: number` in a type.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        p.visit_mut_children_with(self);
        if let (true, ast::Expr::Lit(l)) = (p.computed, &*p.key) {
            let name = match l {
                ast::Lit::Str(s) => s.value.to_string_lossy().into_owned(),
                ast::Lit::Num(n) => n.value.to_string(),
                _ => return,
            };
            *p.key = ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), p.key.span()));
            p.computed = false;
        }
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        match self.member_type(t) {
            Some(value) => *t = value,
            None => t.visit_mut_children_with(self),
        }
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let this = self.this.take();
        c.visit_mut_children_with(self);
        self.this = this;
    }

    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        if let ast::Expr::Member(m) = super::strip(&u.arg) {
            self.stored(m);
        }
        u.visit_mut_children_with(self);
    }

    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            self.stored(m);
            let mut e = ast::Expr::Member(m.clone());
            self.visit_mut_expr(&mut e);
            *t = match e {
                ast::Expr::Ident(i) => ast::SimpleAssignTarget::Ident(i.into()),
                ast::Expr::Member(m) => ast::SimpleAssignTarget::Member(m),
                _ => return self.fail(t.span(), "an enum's member cannot be assigned"),
            };
            return;
        }
        t.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // In `/a/.test(s)` and `s.replace(/a/, t)` nothing else sees the
        // pattern, so all calls share one.
        if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = e {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &mut **f {
                match (&*p.sym, args.first_mut()) {
                    ("test" | "exec", _) => self.pattern(obj, true),
                    ("match" | "matchAll" | "replace" | "replaceAll" | "search" | "split", Some(a)) => self.pattern(&mut a.expr, true),
                    _ => {}
                }
            }
        }
        self.pattern(e, false);
        if let Some(call) = self.set_accessor(e) {
            *e = call;
        }
        if let ast::Expr::Member(m) = e {
            // `x.constructor.name`
            if let (ast::Expr::Member(c), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                if &*p.sym == "name" && matches!(&c.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") {
                    let (x, span) = ((*c.obj).clone(), m.span);
                    *e = call(ident("__className", span), vec![x], span);
                    return e.visit_mut_children_with(self);
                }
            }
            if let Some(n) = self.accessor(m) {
                *e = call(ident(&n, m.span), Vec::new(), m.span);
                return;
            }
            let class = match (&*m.obj, &self.this) {
                (ast::Expr::Ident(i), _) => Some(i.sym.to_string()),
                (ast::Expr::This(_), Some(c)) => Some(c.clone()),
                _ => None,
            };
            if let Some(class) = class {
                match &m.prop {
                    ast::MemberProp::Ident(p) => {
                        if self.statics.get(&class).is_some_and(|s| s.contains(&*p.sym)) {
                            *e = ident(&static_name(&class, &p.sym), m.span);
                            return;
                        }
                        if let Some(n) = self.above(&class, &p.sym).filter(|n| !self.accessors.contains(n)) {
                            *e = ident(&n, m.span);
                            return;
                        }
                        // `this.name` in a static member
                        if &*p.sym == "name" && m.obj.is_this() {
                            m.obj = Box::new(ident(&class, m.span));
                            return;
                        }
                        if let Some((_, v)) = self.enums.get(&class).and_then(|v| v.iter().find(|(n, _)| *n == *p.sym)) {
                            *e = v.clone();
                            return;
                        }
                    }
                    ast::MemberProp::Computed(c) => {
                        // `E[value]`: the member's name. One without numbers
                        // has only its members.
                        let numbers = |v: &&Vec<(String, ast::Expr)>| v.iter().any(|(_, v)| matches!(v, ast::Expr::Lit(ast::Lit::Num(_))));
                        if let Some(v) = self.enums.get(&class).filter(numbers).cloned() {
                            let span = m.span;
                            let str = |s: &str| ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: s.into(), raw: None }));
                            let mut value = (*c.expr).clone();
                            self.visit_mut_expr(&mut value);
                            let elems = v.iter().filter(|(_, v)| matches!(v, ast::Expr::Lit(ast::Lit::Num(_))));
                            let (names, values): (Vec<_>, Vec<_>) = elems.map(|(n, v)| (str(n), v.clone())).unzip();
                            let list = |all: Vec<ast::Expr>| {
                                let elems = all.into_iter().map(|e| Some(ast::ExprOrSpread { spread: None, expr: Box::new(e) })).collect();
                                ast::Expr::Array(ast::ArrayLit { span, elems })
                            };
                            *e = call(ident("__enum_name", span), vec![list(values), list(names), value], span);
                            return;
                        }
                    }
                    _ => {}
                }
            }
        }
        // `E` itself: an object of its members.
        if let ast::Expr::Ident(i) = e {
            if self.enums.contains_key(&*i.sym) {
                self.enum_objects.insert(i.sym.to_string());
                *e = ident(&format!("{}%enum", i.sym), i.span);
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// `for (x of xs) ...` as `for (const t of xs) { x = t; ... }`, also with `in`.
pub(super) fn stored_each(head: &mut ast::ForHead, body: &mut ast::Stmt, t: &str) -> Result<(), (Span, &'static str)> {
    let ast::ForHead::Pat(p) = &*head else { return Ok(()) };
    let span = p.span();
    let left = match (**p).clone() {
        ast::Pat::Ident(i) => ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)),
        ast::Pat::Array(a) => ast::AssignTarget::Pat(ast::AssignTargetPat::Array(a)),
        ast::Pat::Object(o) => ast::AssignTarget::Pat(ast::AssignTargetPat::Object(o)),
        ast::Pat::Expr(e) if e.is_member() => ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(e.expect_member())),
        _ => return Err((span, "this loop variable is not supported yet")),
    };
    let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ident(t, span)) };
    let set = ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) });
    let decls = vec![ast::VarDeclarator { span, name: ast::Pat::Ident(name(t, span).into()), init: None, definite: false }];
    *head = ast::ForHead::VarDecl(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls, ..Default::default() }));
    let rest = std::mem::replace(body, ast::Stmt::Empty(ast::EmptyStmt { span }));
    *body = ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![set, rest], ..Default::default() });
    Ok(())
}

/// Whether a function has a `this` of its own that it uses.
fn uses_this(f: &ast::Function) -> bool {
    struct This(bool);
    impl Visit for This {
        fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
            self.0 = true;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let mut found = This(false);
    f.visit_children_with(&mut found);
    found.0
}

/// `this.work = this.state = null!;` as `{ this.state = null!; this.work =
/// null!; }`: the first is of any type for each of them.
fn all_null(s: &ast::Stmt) -> Option<ast::Stmt> {
    let ast::Stmt::Expr(ast::ExprStmt { span, expr }) = s else { return None };
    let mut to = Vec::new();
    let mut e = super::strip(expr);
    while let ast::Expr::Assign(a) = e {
        let ast::AssignTarget::Simple(t) = &a.left else { return None };
        let plain = match t {
            ast::SimpleAssignTarget::Ident(_) => true,
            ast::SimpleAssignTarget::Member(m) => m.prop.is_ident() && matches!(&*m.obj, ast::Expr::This(_) | ast::Expr::Ident(_)),
            _ => false,
        };
        if !plain || a.op != ast::AssignOp::Assign {
            return None;
        }
        to.push(a);
        e = super::strip(&a.right);
    }
    let ast::Expr::TsNonNull(n) = e else { return None };
    let nothing = matches!(super::strip(&n.expr), ast::Expr::Lit(ast::Lit::Null(_))) || matches!(super::strip(&n.expr), ast::Expr::Ident(i) if &*i.sym == "undefined");
    if to.len() < 2 || !nothing {
        return None;
    }
    let set = |a: &&ast::AssignExpr| {
        let a = ast::AssignExpr { right: Box::new(e.clone()), ..(*a).clone() };
        ast::Stmt::Expr(ast::ExprStmt { span: a.span, expr: Box::new(ast::Expr::Assign(a)) })
    };
    Some(ast::Stmt::Block(ast::BlockStmt { span: *span, stmts: to.iter().rev().map(set).collect(), ..Default::default() }))
}
