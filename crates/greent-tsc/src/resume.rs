//! Generators and async functions. Their bodies become closures that can leave in the middle and
//! go on from there when they are called again.
//!
//! A pass over the program (`Rewrite`) turns `function* f() { ... }` into a
//! function that makes a `Generator` (`library.ts`) and gives it the body as
//! a closure without parameters. In that closure `yield x` is a call that
//! stores `x`, and then the statement `__suspend()`. An expression around a
//! `yield` is taken apart, so that nothing is on wasm's stack at a
//! `__suspend()`.
//!
//! `__suspend()` keeps the closure's locals and a number for the place in the
//! closure itself, and returns true. The next call gets them back and walks to
//! that place: it skips the statements before it, enters the branch, the loop,
//! the `case` or the `catch` that has it, and is there. The number is in
//! `$rs`, and 0 once the place is reached.
//!
//! An async function makes a promise in the same way, and
//! `await x` is `__suspend(%p.__wait(x))`: the closure is called again by a job
//! when `x` is settled. `__wait` gives false if that job would be the next
//! thing to run, and then the closure just goes on.

use swc_common::{Span, Spanned, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::{strip, Compiler, Func, Label, R, Ty};

const SUSPEND: &str = "__suspend";
/// The names of types that are found from what is stored (`Spec::guesses`).
pub(super) const GUESS: &str = "%Y";

/// Finds `yield`s, or `__suspend()`s, outside the functions inside.
#[derive(Default)]
pub(super) struct Finds {
    yields: bool,
    suspends: usize,
    returns: bool,
    tries: bool,
}

impl Visit for Finds {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}

    fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
        self.yields = true;
    }

    fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
        self.yields = true;
    }

    fn visit_try_stmt(&mut self, t: &ast::TryStmt) {
        self.tries = true;
        t.visit_children_with(self);
    }

    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.returns = true;
        r.visit_children_with(self);
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if matches!(&c.callee, ast::Callee::Expr(e) if matches!(&**e, ast::Expr::Ident(i) if &*i.sym == SUSPEND)) {
            self.suspends += 1;
        }
        c.visit_children_with(self);
    }
}

pub(super) fn yields<N: VisitWith<Finds>>(n: &N) -> bool {
    let mut f = Finds::default();
    n.visit_with(&mut f);
    f.yields
}

/// How many `__suspend()`s are in `n`.
pub(super) fn suspends<N: VisitWith<Finds> + ?Sized>(n: &N) -> usize {
    let mut f = Finds::default();
    n.visit_with(&mut f);
    f.suspends
}

fn call(callee: ast::Expr, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

fn member(obj: ast::Expr, name: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })
}

fn method(obj: &str, name: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    call(member(ident(obj, span), name, span), args, span)
}

fn effect(e: ast::Expr) -> ast::Stmt {
    ast::Stmt::Expr(ast::ExprStmt { span: e.span(), expr: Box::new(e) })
}

fn boolean(value: bool, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value }))
}

fn block(stmts: Vec<ast::Stmt>, span: Span) -> ast::Stmt {
    ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() })
}

fn named_type(name: &str, params: Vec<Box<ast::TsType>>, span: Span) -> ast::TsType {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    let type_params = (!params.is_empty()).then(|| Box::new(ast::TsTypeParamInstantiation { span, params }));
    ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params })
}

fn declare(kind: ast::VarDeclKind, name: &str, ty: Option<ast::TsType>, init: Option<ast::Expr>, span: Span) -> ast::Stmt {
    let type_ann = ty.map(|t| Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) }));
    let name = ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(name.into(), span), type_ann });
    let d = ast::VarDeclarator { span, name, init: init.map(Box::new), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind, decls: vec![d], ..Default::default() })))
}

/// `Array.fromAsync(xs, f)` as `(async () => { const all = []; let i = 0; for
/// await (const x of xs) all.push(await f(x, i++)); return all; })()`.
pub(super) struct FromAsync;

impl VisitMut for FromAsync {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        if !super::is_member(&c.callee, "Array", "fromAsync") || !matches!(c.args.len(), 1 | 2) || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        let span = c.span;
        let mut args = std::mem::take(&mut c.args).into_iter().map(|a| *a.expr);
        let (xs, f) = (args.next().expect("counted above"), args.next());
        const NAMES: [&str; 4] = ["%all", "%at", "%item", "%made"];
        let [all, at, item, made] = NAMES;
        let paren = |e: ast::Expr| ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(e) });
        let mut stmts = vec![declare(ast::VarDeclKind::Const, all, None, Some(super::library::array_lit(&[], span)), span)];
        let mut inner = Vec::new();
        let mut value = ident(item, span);
        if let Some(f) = f {
            let zero = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None }));
            stmts.push(declare(ast::VarDeclKind::Let, at, None, Some(zero), span));
            let next = ast::Expr::Update(ast::UpdateExpr { span, op: ast::UpdateOp::PlusPlus, prefix: false, arg: Box::new(ident(at, span)) });
            // As many as a function written here takes.
            let one = matches!(strip(&f), ast::Expr::Arrow(a) if matches!(a.params[..], [ast::Pat::Ident(_) | ast::Pat::Object(_) | ast::Pat::Array(_)]));
            let given = if one { vec![value] } else { vec![value, next] };
            let got = ast::Expr::Await(ast::AwaitExpr { span, arg: Box::new(call(paren(f), given, span)) });
            inner.push(declare(ast::VarDeclKind::Const, made, None, Some(got), span));
            value = ident(made, span);
        }
        inner.push(effect(method(all, "push", vec![value], span)));
        let ast::Stmt::Decl(ast::Decl::Var(left)) = declare(ast::VarDeclKind::Const, item, None, None, span) else { unreachable!() };
        stmts.push(ast::Stmt::ForOf(ast::ForOfStmt { span, is_await: true, left: ast::ForHead::VarDecl(left), right: Box::new(xs), body: Box::new(block(inner, span)) }));
        stmts.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(all, span))) }));
        let body = Box::new(ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() }));
        let arrow = ast::ArrowExpr { span, is_async: true, body, ..Default::default() };
        *e = call(paren(ast::Expr::Arrow(arrow)), Vec::new(), span);
    }
}

/// Whether reading `e` twice is the same as reading it once.
fn plain(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Ident(_) | ast::Expr::This(_) | ast::Expr::Lit(_) => true,
        ast::Expr::Member(m) => plain(&m.obj) && matches!(m.prop, ast::MemberProp::Ident(_)),
        _ => false,
    }
}

/// Whether nothing that runs later can change what `e` gives.
fn fixed(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::This(_) => true,
        ast::Expr::Array(a) => a.elems.iter().flatten().all(|e| e.spread.is_none() && fixed(&e.expr)),
        ast::Expr::Object(o) => o.props.iter().all(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if fixed(&kv.value)))),
        _ => false,
    }
}

/// The pass over a file.
#[derive(Default)]
pub(super) struct Rewrite {
    names: usize,
    /// How many functions are around what is visited.
    depth: usize,
    javascript: bool,
    /// The variables for what a `yield*` of an async generator gives, and
    /// for what is sent on to it.
    through: Option<(String, String)>,
    pub(super) error: Option<(Span, String)>,
}

/// A body being rewritten: the variable with its `Generator`.
struct Body<'p> {
    pass: &'p mut Rewrite,
    me: String,
    /// The name of the type of what it yields, if it is to be found.
    item: Option<String>,
    /// The same for what it returns.
    result: Option<String>,
    /// Whether it can `await`.
    waits: bool,
    /// Whether it is that of a generator.
    generator: bool,
    /// Whether it is that of an async function without `await`, which needs
    /// no closure: it settles the promise and returns it.
    direct: bool,
}

/// Makes the promise of an async function.
const ASYNC: &str = "__async_new";

/// The type arguments of `Promise<T>` and the like.
fn type_args(ret: Option<&ast::TsType>, names: &[&str]) -> Vec<Box<ast::TsType>> {
    match ret {
        Some(ast::TsType::TsTypeRef(r)) => match &r.type_name {
            ast::TsEntityName::Ident(i) if names.contains(&&*i.sym) => r.type_params.as_ref().map_or(Vec::new(), |p| p.params.clone()),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

impl Rewrite {
    pub(super) fn for_javascript() -> Self {
        Rewrite { javascript: true, ..Default::default() }
    }

    fn name(&mut self, of: &str, span: Span) -> String {
        self.names += 1;
        format!("{of}{}_{}", span.lo.0, self.names)
    }

    fn fail(&mut self, span: Span, why: &str) {
        self.error.get_or_insert((span, why.to_string()));
    }

    /// The new body of an async function that gives a `ret`.
    fn asynchronous(&mut self, stmts: Vec<ast::Stmt>, ret: Option<&ast::TsType>, span: Span) -> Vec<ast::Stmt> {
        let (me, guess) = (self.name("%p", span), self.name(GUESS, span));
        let given = type_args(ret, &["Promise"]).into_iter().next();
        let result = given.is_none().then(|| guess.clone());
        let ty = given.unwrap_or_else(|| Box::new(named_type(&guess, Vec::new(), span)));
        let ended = super::returns::ends(&stmts);
        let mut out = Vec::new();
        let mut has = Finds::default();
        stmts.iter().for_each(|s| s.visit_with(&mut has));
        // A `finally` can still change what it returns.
        let direct = !has.yields && !has.tries;
        let mut body = Body { pass: self, me: me.clone(), item: None, result, waits: true, generator: false, direct };
        body.stmts(stmts, &mut out);
        if !ended {
            let mut v = ident("undefined", span);
            if let Some(name) = &body.result {
                v = body.learned(name, v, span);
            }
            if direct {
                v = method(&me, "__resolve", vec![v], span);
            }
            if direct || body.result.is_some() {
                out.push(effect(v));
            }
        }
        if !direct || !ended {
            out.push(body.done(span));
        }
        if direct {
            let e = self.name("%e", span);
            let param = Some(ast::Pat::Ident(ast::Ident::new_no_ctxt(e.as_str().into(), span).into()));
            let of = |stmts| ast::BlockStmt { span, stmts, ..Default::default() };
            let end = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(&me, span))) });
            let failed = of(vec![effect(method(&me, "__reject", vec![ident(&e, span)], span)), end]);
            let handler = Some(ast::CatchClause { span, param, body: failed });
            return vec![
                declare(ast::VarDeclKind::Const, &me, None, Some(made(ASYNC, vec![ty], span)), span),
                ast::Stmt::Try(Box::new(ast::TryStmt { span, block: of(out), handler, finalizer: None })),
            ];
        }
        started(&me, ASYNC, vec![ty], out, ident(&me, span), span)
    }

    /// `for await (const x of xs) { ... }`:
    /// `while (true) { const r = await i.next(); if (r.done) break; ... }`,
    /// and `return()` of the iterator if it is left early.
    fn for_await(&mut self, f: ast::ForOfStmt) -> Vec<ast::Stmt> {
        let span = f.span;
        let through = self.through.take();
        let (i, r, ended) = (self.name("%i", span), self.name("%r", span), self.name("%e", span));
        let wait = |e| ast::Expr::Await(ast::AwaitExpr { span, arg: Box::new(e) });
        let set = |value| {
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(ended.as_str().into(), span).into()));
            effect(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(boolean(value, span)) }))
        };
        let ast::ForHead::VarDecl(mut v) = f.left else {
            self.fail(span, "`for await` needs a `const` or `let` here");
            return Vec::new();
        };
        v.decls.truncate(1);
        v.decls[0].init = Some(Box::new(member(ident(&r, span), "value", span)));
        let store = |to: &str, value: ast::Expr| {
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(to.into(), span).into()));
            effect(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) }))
        };
        let result = through.as_ref().map(|(last, _)| store(last, member(ident(&r, span), "value", span)));
        let sent = through.iter().filter(|_| self.javascript).map(|(_, sent)| ident(sent, span)).collect();
        let leave = Box::new(block(result.into_iter().chain([set(true), ast::Stmt::Break(ast::BreakStmt { span, label: None })]).collect(), span));
        let pass = vec![
            declare(ast::VarDeclKind::Const, &r, None, Some(wait(method(&i, "next", sent, span))), span),
            ast::Stmt::If(ast::IfStmt { span, test: Box::new(member(ident(&r, span), "done", span)), cons: leave, alt: None }),
            set(false),
            ast::Stmt::Decl(ast::Decl::Var(v)),
            *f.body,
            // What is thrown by `next()` does not close it.
            set(true),
        ];
        let looped = ast::Stmt::While(ast::WhileStmt { span, test: Box::new(boolean(true, span)), body: Box::new(block(pass, span)) });
        let not = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(ident(&ended, span)) });
        let close = effect(wait(call(ident("__async_close", span), vec![ident(&i, span)], span)));
        let close = ast::Stmt::If(ast::IfStmt { span, test: Box::new(not), cons: Box::new(close), alt: None });
        let of = |s| ast::BlockStmt { span, stmts: vec![s], ..Default::default() };
        let iterator = call(ident("__async_iterator", span), vec![*f.right], span);
        vec![
            declare(ast::VarDeclKind::Const, &i, None, Some(iterator), span),
            declare(ast::VarDeclKind::Let, &ended, None, Some(boolean(true, span)), span),
            ast::Stmt::Try(Box::new(ast::TryStmt { span, block: of(looped), handler: None, finalizer: Some(of(close)) })),
        ]
    }

    /// The new body of a generator that gives a `ret`.
    fn generator(&mut self, mut stmts: Vec<ast::Stmt>, ret: Option<&ast::TsType>, waits: bool, span: Span) -> Vec<ast::Stmt> {
        // The call itself fills in and takes apart what it was given.
        let begins = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *BEGINS));
        let mut before: Vec<_> = stmts.iter().position(begins).map(|at| stmts.drain(..=at).collect()).unwrap_or_default();
        before.pop();
        let me = self.name("%g", span);
        let item = self.name(GUESS, span);
        let names: &[&str] = if waits {
            &["AsyncGenerator", "AsyncIterableIterator", "AsyncIterable", "AsyncIterator"]
        } else {
            &["Generator", "IterableIterator", "Iterable", "Iterator"]
        };
        let given = type_args(ret, names);
        let find = given.is_empty().then(|| item.clone());
        let mut given = given.into_iter();
        let mut next = |or: ast::TsType| given.next().unwrap_or(Box::new(or));
        let any = || ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
        let types = vec![next(named_type(&item, Vec::new(), span)), next(any()), next(any())];
        let mut out = Vec::new();
        let mut body = Body { pass: self, me: me.clone(), item: find, result: None, waits, generator: true, direct: false };
        body.stmts(stmts, &mut out);
        out.push(body.done(span));
        before.extend(started(&me, if waits { "AsyncGenerator" } else { "Generator" }, types, out, ident(&me, span), span));
        before
    }
}

/// The statement before the body of a generator, after those that are about
/// its parameters.
pub(super) const BEGINS: &str = "%begins";

/// `new class<types>()`, or a call of the function `class`.
fn made(class: &str, types: Vec<Box<ast::TsType>>, span: Span) -> ast::Expr {
    let type_args = Some(Box::new(ast::TsTypeParamInstantiation { span, params: types }));
    let callee = Box::new(ident(class, span));
    if class == ASYNC {
        ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(callee), args: Vec::new(), type_args, ..Default::default() })
    } else {
        ast::Expr::New(ast::NewExpr { span, callee, args: Some(Vec::new()), type_args, ..Default::default() })
    }
}

/// `const me = made; me.__start(body); return result;`
fn started(me: &str, class: &str, types: Vec<Box<ast::TsType>>, body: Vec<ast::Stmt>, result: ast::Expr, span: Span) -> Vec<ast::Stmt> {
    vec![
        declare(ast::VarDeclKind::Const, me, None, Some(made(class, types, span)), span),
        effect(method(me, "__start", vec![resumable(body, span)], span)),
        ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(result)) }),
    ]
}

/// The name of the type that is found for what an async function returns, if
/// `body` is that of one.
pub(super) fn async_guess(body: &[ast::Stmt]) -> Option<&str> {
    let [ast::Stmt::Decl(ast::Decl::Var(v)), ..] = body else { return None };
    let ast::Expr::Call(n) = &**v.decls.first()?.init.as_ref()? else { return None };
    let ast::Callee::Expr(f) = &n.callee else { return None };
    match (&**f, &n.type_args.as_ref()?.params[..]) {
        (ast::Expr::Ident(c), [t]) if &*c.sym == ASYNC => match &**t {
            ast::TsType::TsTypeRef(r) => match &r.type_name {
                ast::TsEntityName::Ident(i) if i.sym.starts_with(GUESS) => Some(&i.sym),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// The closure with body `stmts`; `is_generator` tells the compiler that it
/// can suspend.
fn resumable(stmts: Vec<ast::Stmt>, span: Span) -> ast::Expr {
    let bool_type = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsBooleanKeyword });
    let mut body = ast::FunctionBody::default();
    body.span = span;
    body.stmts = stmts;
    ast::Expr::Arrow(ast::ArrowExpr {
        span,
        params: Vec::new(),
        body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)),
        is_generator: true,
        return_type: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(bool_type) })),
        ..Default::default()
    })
}

impl Body<'_> {
    /// `return false`: the body has ended.
    fn done(&self, span: Span) -> ast::Stmt {
        let arg = if self.direct { ident(&self.me, span) } else { boolean(false, span) };
        ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(arg)) })
    }

    fn suspend(&self, span: Span) -> ast::Stmt {
        effect(call(ident(SUSPEND, span), Vec::new(), span))
    }

    fn learned(&self, name: &str, e: ast::Expr, span: Span) -> ast::Expr {
        call(ident("__learn", span), vec![super::records::text(name, span), e], span)
    }

    fn stmts(&mut self, stmts: Vec<ast::Stmt>, out: &mut Vec<ast::Stmt>) {
        for s in stmts {
            self.stmt(s, out);
        }
    }

    fn inner(&mut self, b: ast::BlockStmt) -> ast::BlockStmt {
        let mut stmts = Vec::new();
        self.stmts(b.stmts, &mut stmts);
        ast::BlockStmt { stmts, ..b }
    }

    fn one(&mut self, s: ast::Stmt) -> ast::Stmt {
        let span = s.span();
        let mut out = Vec::new();
        self.stmt(s, &mut out);
        if out.len() == 1 { out.pop().expect("has one") } else { block(out, span) }
    }

    fn stmt(&mut self, s: ast::Stmt, out: &mut Vec<ast::Stmt>) {
        use ast::Stmt as S;
        let mut has = Finds::default();
        s.visit_with(&mut has);
        if !has.yields && !has.returns {
            return out.push(s);
        }
        match s {
            S::Block(b) => {
                let b = self.inner(b);
                out.push(S::Block(b));
            }
            S::Expr(e) => {
                let v = self.take(*e.expr, out);
                out.push(effect(v));
            }
            S::Return(r) => {
                if let Some(e) = r.arg {
                    let mut e = self.take(*e, out);
                    if let Some(name) = &self.result {
                        e = self.learned(name, e, r.span);
                    } else if self.waits && self.generator {
                        e = self.wait(e, r.span, out);
                    }
                    out.push(effect(method(&self.me, if self.direct { "__resolve" } else { "__returned" }, vec![e], r.span)));
                } else {
                    let mut v = ident("undefined", r.span);
                    if let Some(name) = &self.result {
                        v = self.learned(name, v, r.span);
                    }
                    if self.direct {
                        v = method(&self.me, "__resolve", vec![v], r.span);
                    }
                    out.push(effect(v));
                }
                out.push(self.done(r.span));
            }
            S::Throw(t) => {
                let e = self.take(*t.arg, out);
                out.push(S::Throw(ast::ThrowStmt { arg: Box::new(e), ..t }));
            }
            S::Decl(ast::Decl::Var(v)) => {
                for d in v.decls {
                    let init = d.init.map(|e| Box::new(self.take(*e, out)));
                    let decls = vec![ast::VarDeclarator { init, ..d }];
                    out.push(S::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: v.kind, decls, ..Default::default() }))));
                }
            }
            S::If(i) => {
                let test = Box::new(self.take(*i.test, out));
                let cons = Box::new(self.one(*i.cons));
                let alt = i.alt.map(|a| Box::new(self.one(*a)));
                out.push(S::If(ast::IfStmt { span: i.span, test, cons, alt }));
            }
            S::While(w) => {
                if !yields(&w.test) {
                    let body = Box::new(self.one(*w.body));
                    return out.push(S::While(ast::WhileStmt { body, ..w }));
                }
                let mut stmts = Vec::new();
                let test = self.take(*w.test, &mut stmts);
                let not = ast::Expr::Unary(ast::UnaryExpr { span: w.span, op: ast::UnaryOp::Bang, arg: Box::new(test) });
                let leave = Box::new(S::Break(ast::BreakStmt { span: w.span, label: None }));
                stmts.push(S::If(ast::IfStmt { span: w.span, test: Box::new(not), cons: leave, alt: None }));
                self.stmt(*w.body, &mut stmts);
                out.push(S::While(ast::WhileStmt { span: w.span, test: Box::new(boolean(true, w.span)), body: Box::new(block(stmts, w.span)) }));
            }
            S::DoWhile(d) => {
                if yields(&d.test) {
                    return self.looped(d.span, None, Some(d.test), *d.body, false, out);
                }
                let body = Box::new(self.one(*d.body));
                out.push(S::DoWhile(ast::DoWhileStmt { body, ..d }));
            }
            S::For(f) => {
                if yields(&f.test) || yields(&f.update) || yields(&f.init) {
                    let mut stmts = Vec::new();
                    let mut f = f;
                    match f.init {
                        Some(ast::VarDeclOrExpr::VarDecl(mut v)) => {
                            let mut made = Functions::default();
                            f.body.visit_with(&mut made);
                            if made.0 && v.kind == ast::VarDeclKind::Let {
                                // Each pass has a variable of its own, which the
                                // functions in the body keep.
                                let mut names = std::collections::HashSet::new();
                                super::modules::declared(&ast::Decl::Var(v.clone()), &mut names);
                                let mut names: Vec<String> = names.into_iter().collect();
                                names.sort();
                                if super::narrow::assigns(&f.body, &names) {
                                    self.pass.fail(f.span, "`await` and `yield` in the head of a `for` loop whose body has functions and assigns the variable are not supported yet");
                                }
                                let mut stmts = Vec::new();
                                for n in names {
                                    let head = format!("{n}%for");
                                    let mut rename = super::nested::Rename(&n, &head);
                                    v.visit_mut_with(&mut rename);
                                    f.test.visit_mut_with(&mut rename);
                                    f.update.visit_mut_with(&mut rename);
                                    stmts.push(declare(ast::VarDeclKind::Const, &n, None, Some(ident(&head, f.span)), f.span));
                                }
                                stmts.push(*f.body);
                                f.body = Box::new(block(stmts, f.span));
                            }
                            self.stmt(S::Decl(ast::Decl::Var(v)), &mut stmts);
                        }
                        Some(ast::VarDeclOrExpr::Expr(e)) => self.stmt(effect(*e), &mut stmts),
                        None => {}
                    }
                    self.looped(f.span, f.update, f.test, *f.body, true, &mut stmts);
                    return out.push(block(stmts, f.span));
                }
                let body = Box::new(self.one(*f.body));
                out.push(S::For(ast::ForStmt { body, ..f }));
            }
            S::ForOf(f) => {
                let right = Box::new(self.take(*f.right, out));
                let body = Box::new(self.one(*f.body));
                out.push(S::ForOf(ast::ForOfStmt { right, body, ..f }));
            }
            S::Switch(s) => {
                let discriminant = Box::new(self.take(*s.discriminant, out));
                let mut cases = Vec::new();
                for c in s.cases {
                    if yields(&c.test) {
                        self.pass.fail(c.span, "`await` and `yield` in this place are not supported yet");
                    }
                    let mut cons = Vec::new();
                    self.stmts(c.cons, &mut cons);
                    cases.push(ast::SwitchCase { cons, ..c });
                }
                out.push(S::Switch(ast::SwitchStmt { discriminant, cases, ..s }));
            }
            S::Labeled(l) => {
                let mut stmts = Vec::new();
                self.stmt(*l.body, &mut stmts);
                let body = Box::new(stmts.pop().expect("the statement itself is last"));
                out.append(&mut stmts);
                out.push(S::Labeled(ast::LabeledStmt { body, ..l }));
            }
            S::Try(t) => {
                let t = *t;
                let block = self.inner(t.block);
                let handler = t.handler.map(|h| ast::CatchClause { body: self.inner(h.body), ..h });
                let finalizer = t.finalizer.map(|f| self.inner(f));
                out.push(S::Try(Box::new(ast::TryStmt { span: t.span, block, handler, finalizer })));
            }
            s => {
                self.pass.fail(s.span(), "`await` and `yield` in this place are not supported yet");
            }
        }
    }

    /// A loop whose `test` or `update`, which are before every pass but the
    /// first (`test` before that too if `first`), has a `yield`.
    fn looped(&mut self, span: Span, update: Option<Box<ast::Expr>>, test: Option<Box<ast::Expr>>, body: ast::Stmt, first: bool, out: &mut Vec<ast::Stmt>) {
        let again = self.pass.name("%l", span);
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(again.as_str().into(), span).into()));
        let set = effect(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(boolean(true, span)) }));
        let (mut head, mut stmts) = (Vec::new(), Vec::new());
        if let Some(u) = update {
            self.stmt(effect(*u), &mut head);
        }
        let mut leave = Vec::new();
        if let Some(t) = test {
            let t = self.take(*t, &mut leave);
            let not = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(t) });
            let cons = Box::new(ast::Stmt::Break(ast::BreakStmt { span, label: None }));
            leave.push(ast::Stmt::If(ast::IfStmt { span, test: Box::new(not), cons, alt: None }));
        }
        if !first {
            head.append(&mut leave);
        }
        stmts.push(ast::Stmt::If(ast::IfStmt { span, test: Box::new(ident(&again, span)), cons: Box::new(block(head, span)), alt: None }));
        stmts.push(set);
        stmts.append(&mut leave);
        self.stmt(body, &mut stmts);
        out.push(declare(ast::VarDeclKind::Let, &again, None, Some(boolean(false, span)), span));
        out.push(ast::Stmt::While(ast::WhileStmt { span, test: Box::new(boolean(true, span)), body: Box::new(block(stmts, span)) }));
    }

    /// `await e`, for an `e` that was taken apart.
    fn wait(&mut self, e: ast::Expr, span: Span, out: &mut Vec<ast::Stmt>) -> ast::Expr {
        let w = self.pass.name("%w", span);
        out.push(declare(ast::VarDeclKind::Const, &w, None, Some(call(ident("__promise", span), vec![e], span)), span));
        let must = method(&self.me, "__wait", vec![ident(&w, span)], span);
        out.push(effect(call(ident(SUSPEND, span), vec![must], span)));
        method(&w, "__taken", Vec::new(), span)
    }

    /// Keeps `e` in a variable, unless what runs later cannot change it.
    fn keep(&mut self, e: ast::Expr, out: &mut Vec<ast::Stmt>) -> ast::Expr {
        if fixed(&e) {
            return e;
        }
        let span = e.span();
        let t = self.pass.name("%k", span);
        out.push(declare(ast::VarDeclKind::Const, &t, None, Some(e), span));
        ident(&t, span)
    }

    /// `parts` in order: those before the last one with a `yield` are kept.
    fn list(&mut self, parts: Vec<&mut Box<ast::Expr>>, out: &mut Vec<ast::Stmt>) {
        let last = parts.iter().rposition(|p| yields(&***p));
        for (i, p) in parts.into_iter().enumerate() {
            let Some(last) = last else { return };
            if i > last {
                return;
            }
            let e = std::mem::replace(&mut **p, ast::Expr::Invalid(ast::Invalid { span: DUMMY_SP }));
            let e = self.take(e, out);
            **p = if i < last { self.keep(e, out) } else { e };
        }
    }

    /// What is assigned to in the statements that `f` adds is the value of an
    /// expression with branches.
    fn branches(&mut self, span: Span, out: &mut Vec<ast::Stmt>, f: impl FnOnce(&mut Self, &dyn Fn(ast::Expr) -> ast::Stmt) -> ast::Stmt) -> ast::Expr {
        let (t, ty) = (self.pass.name("%b", span), self.pass.name(GUESS, span));
        out.push(declare(ast::VarDeclKind::Let, &t, Some(named_type(&ty, Vec::new(), span)), None, span));
        let store = |e: ast::Expr| {
            let value = call(ident("__learn", span), vec![super::records::text(&ty, span), e], span);
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(t.as_str().into(), span).into()));
            effect(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) }))
        };
        let s = f(self, &store);
        out.push(s);
        ident(&t, span)
    }

    /// `e` without its `yield`s, which run in the statements added to `out`.
    fn take(&mut self, e: ast::Expr, out: &mut Vec<ast::Stmt>) -> ast::Expr {
        use ast::Expr as E;
        if !yields(&e) {
            return e;
        }
        let span = e.span();
        match e {
            E::Await(a) => {
                let e = self.take(*a.arg, out);
                self.wait(e, span, out)
            }
            E::Yield(y) if y.delegate && self.waits => {
                let x = self.pass.name("%d", span);
                let each = E::Yield(ast::YieldExpr { span, arg: Some(Box::new(ident(&x, span))), delegate: false });
                let ast::Stmt::Decl(ast::Decl::Var(left)) = declare(ast::VarDeclKind::Const, &x, None, None, span) else { unreachable!() };
                let (last, sent) = (self.pass.name("%l", span), self.pass.name("%s", span));
                let any = || Some(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                for name in [&last, &sent] {
                    out.push(declare(ast::VarDeclKind::Let, name, any(), Some(ident("undefined", span)), span));
                }
                let each = if self.pass.javascript {
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(sent.as_str().into(), span).into()));
                    E::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(each) })
                } else {
                    call(ident("__notSent", span), vec![each], span)
                };
                let (right, body) = (y.arg.expect("`yield*` has a value"), Box::new(block(vec![effect(each)], span)));
                self.pass.through = Some((last.clone(), sent));
                let all = self.pass.for_await(ast::ForOfStmt { span, is_await: true, left: ast::ForHead::VarDecl(left), right, body });
                self.stmts(all, out);
                ident(&last, span)
            }
            E::Yield(y) if y.delegate => {
                let from = self.take(*y.arg.expect("`yield*` has a value"), out);
                let from = self.keep(from, out);
                let x = self.pass.name("%d", span);
                let each = E::Yield(ast::YieldExpr { span, arg: Some(Box::new(ident(&x, span))), delegate: false });
                let ast::Stmt::Decl(ast::Decl::Var(left)) = declare(ast::VarDeclKind::Const, &x, None, None, span) else { unreachable!() };
                let mut inner = Vec::new();
                let sent = self.take(each, &mut inner);
                inner.push(effect(call(ident("__passed", span), vec![sent, ident(&self.me, span), from.clone()], span)));
                let body = Box::new(block(inner, span));
                out.push(ast::Stmt::ForOf(ast::ForOfStmt { span, is_await: false, left: ast::ForHead::VarDecl(left), right: Box::new(from.clone()), body }));
                call(ident("__delegated", span), vec![from], span)
            }
            E::Yield(y) => {
                let v = match y.arg {
                    Some(a) => self.take(*a, out),
                    None => ident("undefined", span),
                };
                // `yield*` has waited for it.
                let waited = matches!(&v, ast::Expr::Ident(i) if i.sym.starts_with("%d"));
                let v = if self.waits && !waited { self.wait(v, span, out) } else { v };
                let v = match &self.item {
                    Some(item) => self.learned(item, v, span),
                    None => v,
                };
                out.push(effect(method(&self.me, "__yielded", vec![v], span)));
                out.push(self.suspend(span));
                let stopped = method(&self.me, "__stopped", Vec::new(), span);
                out.push(ast::Stmt::If(ast::IfStmt { span, test: Box::new(stopped), cons: Box::new(self.done(span)), alt: None }));
                method(&self.me, "__sent", Vec::new(), span)
            }
            E::Paren(mut p) => {
                p.expr = Box::new(self.take(*p.expr, out));
                E::Paren(p)
            }
            E::TsAs(mut a) => {
                a.expr = Box::new(self.take(*a.expr, out));
                E::TsAs(a)
            }
            E::TsConstAssertion(mut a) => {
                a.expr = Box::new(self.take(*a.expr, out));
                E::TsConstAssertion(a)
            }
            E::TsNonNull(mut a) => {
                a.expr = Box::new(self.take(*a.expr, out));
                E::TsNonNull(a)
            }
            E::TsSatisfies(mut a) => {
                a.expr = Box::new(self.take(*a.expr, out));
                E::TsSatisfies(a)
            }
            E::Unary(mut u) => {
                u.arg = Box::new(self.take(*u.arg, out));
                E::Unary(u)
            }
            E::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => {
                let left = self.take(*b.left, out);
                let left = if plain(&left) { left } else { self.keep(left, out) };
                self.branches(span, out, |this, store| {
                    let mut right = Vec::new();
                    let v = this.take(*b.right, &mut right);
                    right.push(store(v));
                    let (right, left_too) = (Box::new(block(right, span)), Box::new(store(left.clone())));
                    let (test, cons, alt) = match b.op {
                        ast::BinaryOp::LogicalAnd => (left, right, left_too),
                        ast::BinaryOp::LogicalOr => (left, left_too, right),
                        _ => {
                            let null = Box::new(E::Lit(ast::Lit::Null(ast::Null { span })));
                            (E::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEq, left: Box::new(left), right: null }), right, left_too)
                        }
                    };
                    ast::Stmt::If(ast::IfStmt { span, test: Box::new(test), cons, alt: Some(alt) })
                })
            }
            E::Cond(c) => {
                let test = Box::new(self.take(*c.test, out));
                self.branches(span, out, |this, store| {
                    let mut side = |e: ast::Expr| {
                        let mut stmts = Vec::new();
                        let v = this.take(e, &mut stmts);
                        stmts.push(store(v));
                        Box::new(block(stmts, span))
                    };
                    let (cons, alt) = (side(*c.cons), side(*c.alt));
                    ast::Stmt::If(ast::IfStmt { span, test, cons, alt: Some(alt) })
                })
            }
            E::Bin(mut b) => {
                let ast::BinExpr { left, right, .. } = &mut b;
                self.list(vec![left, right], out);
                E::Bin(b)
            }
            E::Assign(mut a) => {
                let mut old = match &mut a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => E::Ident(i.id.clone()),
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                        if !matches!(&*m.obj, E::Ident(_) | E::This(_)) {
                            let obj = std::mem::replace(&mut *m.obj, E::Invalid(ast::Invalid { span }));
                            let obj = self.take(obj, out);
                            *m.obj = self.keep(obj, out);
                        }
                        if let ast::MemberProp::Computed(c) = &mut m.prop {
                            let key = std::mem::replace(&mut *c.expr, E::Invalid(ast::Invalid { span }));
                            let key = self.take(key, out);
                            *c.expr = self.keep(key, out);
                        }
                        E::Member(m.clone())
                    }
                    t => {
                        self.pass.fail(t.span(), "`await` and `yield` in this place are not supported yet");
                        return E::Assign(a);
                    }
                };
                if let Some(op) = a.op.to_update() {
                    if matches!(op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) {
                        self.pass.fail(span, "`await` and `yield` in this place are not supported yet");
                    }
                    old = self.keep(old, out);
                    let right = self.take(*a.right, out);
                    a.op = ast::AssignOp::Assign;
                    a.right = Box::new(E::Bin(ast::BinExpr { span, op, left: Box::new(old), right: Box::new(right) }));
                } else {
                    a.right = Box::new(self.take(*a.right, out));
                }
                E::Assign(a)
            }
            E::Call(mut c) => {
                let mut parts = Vec::new();
                if let ast::Callee::Expr(f) = &mut c.callee {
                    if !matches!(&**f, E::Member(_) | E::Ident(_)) {
                        parts.push(f);
                    } else if let E::Member(m) = &mut **f {
                        if !matches!(&*m.obj, E::Ident(_) | E::This(_)) {
                            parts.push(&mut m.obj);
                        }
                    }
                }
                parts.extend(c.args.iter_mut().map(|a| &mut a.expr));
                self.list(parts, out);
                E::Call(c)
            }
            E::New(mut n) => {
                self.list(n.args.iter_mut().flatten().map(|a| &mut a.expr).collect(), out);
                E::New(n)
            }
            E::Array(mut a) => {
                self.list(a.elems.iter_mut().flatten().map(|e| &mut e.expr).collect(), out);
                E::Array(a)
            }
            E::Tpl(mut t) => {
                self.list(t.exprs.iter_mut().collect(), out);
                E::Tpl(t)
            }
            E::Object(mut o) => {
                let mut parts = Vec::new();
                for p in &mut o.props {
                    match p {
                        ast::PropOrSpread::Spread(s) => parts.push(&mut s.expr),
                        ast::PropOrSpread::Prop(p) => {
                            if let ast::Prop::Shorthand(i) = &**p {
                                let key = ast::PropName::Ident(i.clone().into());
                                **p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(E::Ident(i.clone())) });
                            }
                            if let ast::Prop::KeyValue(kv) = &mut **p {
                                if let ast::PropName::Computed(k) = &mut kv.key {
                                    parts.push(&mut k.expr);
                                }
                                parts.push(&mut kv.value);
                            }
                        }
                    }
                }
                self.list(parts, out);
                E::Object(o)
            }
            E::Member(mut m) => {
                let mut parts = vec![&mut m.obj];
                if let ast::MemberProp::Computed(c) = &mut m.prop {
                    parts.push(&mut c.expr);
                }
                self.list(parts, out);
                E::Member(m)
            }
            E::OptChain(mut o) => {
                match &mut *o.base {
                    ast::OptChainBase::Member(m) => m.obj = Box::new(self.take(*m.obj.clone(), out)),
                    ast::OptChainBase::Call(c) => {
                        if yields(&c.args) {
                            self.pass.fail(span, "`await` and `yield` in this place are not supported yet");
                        } else {
                            c.callee = Box::new(self.take(*c.callee.clone(), out));
                        }
                    }
                }
                E::OptChain(o)
            }
            E::Seq(s) => {
                let mut last = None;
                for e in s.exprs {
                    if let Some(e) = last.take() {
                        out.push(effect(e));
                    }
                    last = Some(self.take(*e, out));
                }
                last.expect("not empty")
            }
            e => {
                self.pass.fail(span, "`await` and `yield` in this place are not supported yet");
                e
            }
        }
    }
}

/// Whether there are functions inside.
#[derive(Default)]
struct Functions(bool);

impl Visit for Functions {
    fn visit_function(&mut self, _: &ast::Function) {
        self.0 = true;
    }
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {
        self.0 = true;
    }
}

/// `[Symbol.iterator]` and `[Symbol.asyncIterator]` as names.
fn symbol(e: &ast::Expr) -> Option<&'static str> {
    let ast::Expr::Member(m) = strip(e) else { return None };
    match (&*m.obj, &m.prop) {
        (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Symbol" => match &*p.sym {
            "iterator" => Some("@iterator"),
            "asyncIterator" => Some("@asyncIterator"),
            _ => None,
        },
        _ => None,
    }
}

impl VisitMut for Rewrite {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.depth += 1;
        f.visit_mut_children_with(self);
        self.depth -= 1;
        let (Some(b), true) = (&mut f.body, f.is_generator || f.is_async) else { return };
        let ret = f.return_type.as_ref().map(|t| &*t.type_ann);
        let stmts = std::mem::take(&mut b.stmts);
        b.stmts = if f.is_generator { self.generator(stmts, ret, f.is_async, f.span) } else { self.asynchronous(stmts, ret, f.span) };
        (f.is_generator, f.is_async) = (false, false);
    }

    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.depth += 1;
        c.visit_mut_children_with(self);
        self.depth -= 1;
    }

    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        self.depth += 1;
        a.visit_mut_children_with(self);
        self.depth -= 1;
        if !a.is_async {
            return;
        }
        let ret = a.return_type.as_ref().map(|t| &*t.type_ann);
        let (stmts, span) = match &mut *a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => (std::mem::take(&mut b.stmts), b.span),
            ast::ArrowFunctionBody::Expr(e) => {
                let e = std::mem::replace(e, Box::new(ast::Expr::Invalid(ast::Invalid { span: DUMMY_SP })));
                (vec![ast::Stmt::Return(ast::ReturnStmt { span: a.span, arg: Some(e) })], a.span)
            }
        };
        let mut body = ast::FunctionBody::default();
        (body.span, body.stmts) = (span, self.asynchronous(stmts, ret, a.span));
        *a.body = ast::ArrowFunctionBody::FunctionBody(body);
        a.is_async = false;
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        match s {
            ast::Stmt::ForOf(f) if f.is_await => {
                let span = f.span;
                let ast::Stmt::ForOf(f) = std::mem::replace(s, ast::Stmt::Empty(ast::EmptyStmt { span })) else { unreachable!() };
                *s = block(self.for_await(f), span);
            }
            _ => {}
        }
        s.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        // Outside functions, `await` runs the jobs until there is a value.
        if let (ast::Expr::Await(a), 0) = (&mut *e, self.depth) {
            let arg = std::mem::replace(&mut *a.arg, ast::Expr::Invalid(ast::Invalid { span: DUMMY_SP }));
            *e = call(ident("__await", a.span), vec![arg], a.span);
        }
    }

    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        match p {
            ast::PropName::Computed(c) => match symbol(&c.expr) {
                Some(name) => *p = ast::PropName::Ident(ast::IdentName::new(name.into(), c.span)),
                None => c.visit_mut_children_with(self),
            },
            p => p.visit_mut_children_with(self),
        }
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if let Some(name) = symbol(&m.key) {
            (*m.key, m.computed) = (ident(name, m.span), false);
        }
        m.visit_mut_children_with(self);
    }

    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        match p {
            ast::MemberProp::Computed(c) => match symbol(&c.expr) {
                Some(name) => *p = ast::MemberProp::Ident(ast::IdentName::new(name.into(), c.span)),
                None => c.visit_mut_children_with(self),
            },
            p => p.visit_mut_children_with(self),
        }
    }
}

/// How a closure that can suspend is compiled.
pub(super) struct Resume {
    /// The number of the next `__suspend()`.
    next: usize,
    /// How many of the first raw locals the prologue sets.
    fixed: usize,
}

impl Resume {
    pub(super) fn new(fixed: usize) -> Resume {
        Resume { next: 1, fixed }
    }
}

/// Code for whether the place to go on from is before number `end`, once it
/// is known that it is not before what is about to be compiled.
fn before(end: usize) -> String {
    format!("local.get $rs\ni32.const {end}\ni32.lt_u\n")
}

impl<'a> Compiler<'a> {
    /// Statements in order. In a closure that can suspend, those before the
    /// place to go on from are skipped.
    pub(super) fn stmts(&mut self, func: &mut Func, stmts: &[ast::Stmt]) -> R<()> {
        let last = if func.resume.is_some() { stmts.iter().rposition(|s| suspends(s) > 0) } else { None };
        let Some(last) = last else {
            for (i, s) in stmts.iter().enumerate() {
                self.note_units(func, &stmts[i..]);
                self.stmt(func, s)?;
                if func.dead {
                    break;
                }
            }
            return Ok(());
        };
        let mut open = false;
        for (i, s) in stmts.iter().enumerate() {
            let n = if i < last { suspends(s) } else { 0 };
            if open && (n > 0 || i == last) {
                Self::unguard(func);
                open = false;
            }
            if i < last && n == 0 && !open {
                Self::guard(func);
                open = true;
            }
            if n > 0 {
                let end = func.resume.as_ref().expect("checked above").next + n;
                func.code.push_str(&before(end));
                func.emit("if");
                func.labels.push(Label::Other);
            }
            self.stmt(func, s)?;
            if n > 0 {
                Self::unguard(func);
            }
        }
        Ok(())
    }

    /// What is compiled until `unguard` does not run on the way to a place to
    /// go on from.
    pub(super) fn guard(func: &mut Func) {
        func.emit("local.get $rs\ni32.eqz\nif");
        func.labels.push(Label::Other);
    }

    pub(super) fn unguard(func: &mut Func) {
        func.labels.pop();
        func.emit("end");
    }

    /// Whether `n` has a `__suspend()` that is about to be compiled.
    pub(super) fn suspending<N: VisitWith<Finds> + ?Sized>(func: &Func, n: &N) -> bool {
        func.resume.is_some() && suspends(n) > 0
    }

    /// The condition `test` of something that has places to go on from: on
    /// the way to one, whether it is among the first `n`.
    pub(super) fn cond_or_resume(&mut self, func: &mut Func, test: &ast::Expr, n: usize) -> R<()> {
        let end = func.resume.as_ref().expect("can suspend").next + n;
        func.emit("local.get $rs\nif (result i32)");
        func.code.push_str(&before(end));
        func.emit("else");
        func.labels.push(Label::Other);
        self.cond(func, test)?;
        Self::unguard(func);
        Ok(())
    }

    /// Goes to `label` on the way to one of the `n` places that come after
    /// the next `skip`.
    pub(super) fn resume_at(func: &mut Func, skip: usize, n: usize, label: &str) {
        let Some(r) = &func.resume else { return };
        if n > 0 {
            let start = r.next + skip;
            func.emit(&format!("local.get $rs\ni32.const {start}\ni32.sub\ni32.const {n}\ni32.lt_u\nbr_if {label}"));
        }
    }

    /// `__suspend()`, or `__suspend(must)`, which goes on if `must` is false.
    /// False if `e` is something else.
    pub(super) fn suspend(&mut self, func: &mut Func, e: &ast::Expr) -> R<bool> {
        let ast::Expr::Call(c) = e else { return Ok(false) };
        let is = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == SUSPEND));
        let (true, Some(r)) = (is, &mut func.resume) else { return Ok(false) };
        let n = r.next;
        r.next += 1;
        if let [must] = &c.args[..] {
            func.emit("local.get $rs\nif\ni32.const 0\nlocal.set $rs\nelse");
            func.labels.push(Label::Other);
            self.cond(func, &must.expr)?;
            func.labels.pop();
            func.emit(&format!("if\ni32.const {n}\nlocal.set $rs\nbr $suspend\nend\nend"));
            return Ok(true);
        }
        func.emit(&format!("local.get $rs\nif\ni32.const 0\nlocal.set $rs\nelse\ni32.const {n}\nlocal.set $rs\nbr $suspend\nend"));
        Ok(true)
    }

    /// Puts what gets the locals back and what keeps them around the code of
    /// closure `$C{c}`, whose first field for them has number `first`. Gives
    /// the fields' types and first values.
    pub(super) fn finish_resumable(&self, func: &mut Func, c: usize, first: usize) -> (String, String) {
        let fixed = func.resume.as_ref().expect("can suspend").fixed;
        let locals = func.locals.iter().map(|(n, t)| (n.clone(), self.wt(*t)));
        let kept: Vec<(String, String)> = locals.chain(func.raw_locals[fixed..].iter().cloned()).collect();
        let (mut fields, mut zeros) = (String::from(" (field (mut i32))"), String::from("i32.const 0\n"));
        let (mut load, mut store) = (String::new(), format!("local.get $envc\nlocal.get $rs\nstruct.set $C{c} {first}\n"));
        let mut at = first;
        for (name, ty) in kept {
            // One that is not nullable is used only right after it is set.
            let zero = match ty.as_str() {
                "i32" | "i64" | "f64" | "f32" => format!("{ty}.const 0\n"),
                "exnref" => "ref.null exn\n".into(),
                t if t.starts_with("(ref null") || t == "eqref" => "ref.null none\n".into(),
                _ => continue,
            };
            at += 1;
            fields.push_str(&format!(" (field (mut {ty}))"));
            zeros.push_str(&zero);
            load.push_str(&format!("local.get $envc\nstruct.get $C{c} {at}\nlocal.set {name}\n"));
            store.push_str(&format!("local.get $envc\nlocal.get {name}\nstruct.set $C{c} {at}\n"));
        }
        func.raw_locals.push(("$rs".into(), "i32".into()));
        let body = std::mem::take(&mut func.code);
        func.code = format!(
            "local.get $envc\nstruct.get $C{c} {first}\nlocal.tee $rs\nif\n{load}end\nblock $suspend\n{body}end\n{store}i32.const 1\n"
        );
        (fields, zeros)
    }

    /// `__delegated(x)`: what `yield* x` gives, which is what generator `x`
    /// returned.
    pub(super) fn delegated(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ty = self.expr(func, &c.args[0].expr)?;
        if matches!(ty, Ty::Obj(k) if matches!(&self.classes[k].generic, Some((g, _)) if g == "Generator")) {
            return self.accessor(func, c.span, ty, "__delegated", Vec::new());
        }
        let unknown = self.unknown();
        if matches!(ty, Ty::Arr(_) | Ty::Str) {
            func.emit("drop\nglobal.get $undef");
            return Ok(unknown);
        }
        self.library_call(func, c.span, "__endOf", ty, Vec::new(), None)
    }

    /// `__passed(me.__sent(), me, x)` after a `yield` of `yield* x`: a
    /// generator `x` gets what was sent to `me`, others nothing.
    pub(super) fn passed(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let [sent, me, from] = &c.args[..] else { unreachable!("made by `Body::take`") };
        let ty = self.type_aside(func, &from.expr)?;
        if !matches!(ty, Ty::Obj(k) if matches!(&self.classes[k].generic, Some((g, _)) if g == "Generator")) {
            let e = if matches!(ty, Ty::Arr(_) | Ty::Str) {
                (*sent.expr).clone()
            } else {
                if matches!(ty, Ty::Obj(k) if self.classes[k].methods.get("next").is_some_and(|m| !m.0.params.is_empty())) {
                    return self.err(c.span, "`yield*` of an iterator whose `next` takes a value is not supported yet");
                }
                let of = |name: &str| member((*me.expr).clone(), name, c.span);
                let test = Box::new(call(ident("__passOn", c.span), vec![(*from.expr).clone(), of("how"), of("error"), of("input")], c.span));
                let cons = Box::new(call(of("__passedOn"), Vec::new(), c.span));
                let alt = Box::new(call(ident("__sendOn", c.span), vec![(*sent.expr).clone()], c.span));
                ast::Expr::Cond(ast::CondExpr { span: c.span, test, cons, alt })
            };
            if self.expr(func, &e)? != Ty::Void {
                func.emit("drop");
            }
            return Ok(Ty::Void);
        }
        let of = |of: &ast::ExprOrSpread, name: &str| member((*of.expr).clone(), name, c.span);
        for e in [call(of(from, "__take"), vec![of(me, "how"), of(me, "error"), of(me, "input")], c.span), call(of(me, "__passedOn"), Vec::new(), c.span)] {
            if self.expr(func, &e)? != Ty::Void {
                func.emit("drop");
            }
        }
        Ok(Ty::Void)
    }

    /// `__learn("%Y1", e)`: `e`, whose type is one of those that the type
    /// `%Y1` stands for. A type it did not have is in the next compile.
    pub(super) fn learn(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ast::Expr::Lit(ast::Lit::Str(name)) = &*c.args[0].expr else { unreachable!("made by `Body::learned`") };
        let name = name.value.to_string_lossy().into_owned();
        let known = self.guess(&name);
        let outer = name.starts_with(super::captures::OUTER);
        // One with other fields than those before is a type of its own.
        let hint = known.filter(|k| self.in_javascript || self.same_names(&c.args[1].expr, *k));
        let ty = match self.expr_hint(func, &c.args[1].expr, hint)? {
            Ty::Int => {
                func.emit("f64.convert_i32_s");
                Ty::Num
            }
            Ty::Void => {
                func.emit("global.get $undef");
                Ty::Undef
            }
            t => t,
        };
        // An async function that returns a promise gives what is in it.
        let given = if outer { ty } else { self.awaited(ty) };
        // The variable has no type yet itself.
        if outer && given == Ty::Undef {
            return Ok(ty);
        }
        let all = match known {
            Some(k) => self.joined(k, given),
            None => given,
        };
        if known != Some(all) {
            self.learned_type(&name, all);
        }
        Ok(ty)
    }

    /// Whether `e` can be an `ty` by the names of its fields, if it is an
    /// object literal and `ty` an object type.
    fn same_names(&self, e: &ast::Expr, ty: Ty) -> bool {
        let (ast::Expr::Object(o), Ty::Obj(c)) = (super::strip(e), ty) else { return true };
        if self.classes[c].object.is_none() || self.record_value(ty).is_some() {
            return true;
        }
        let names: Option<Vec<String>> = o
            .props
            .iter()
            .map(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                    ast::Prop::KeyValue(kv) => super::objects::prop_name(&kv.key),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let Some(names) = names else { return true };
        names.iter().all(|n| self.field(c, n).is_some()) && self.classes[c].fields.iter().all(|f| names.contains(&f.0) || self.takes_undefined(f.1))
    }

    pub(super) fn learned_type(&mut self, name: &str, ty: Ty) {
        let key = self.ty_key(ty);
        let guess = self.guess_key(name);
        if self.spec.guesses.insert(guess.clone(), key).is_none() {
            self.new_guesses.insert(guess);
        }
    }

    /// The type that `%Y1` stands for in this instance, as far as is known.
    pub(super) fn guess(&self, name: &str) -> Option<Ty> {
        let key = self.spec.guesses.get(&self.guess_key(name))?.clone();
        Some(self.key_ty(&key))
    }

    pub(super) fn guess_key(&self, name: &str) -> String {
        if name.starts_with(super::captures::OUTER) {
            // Learned outside the class that has it, which has the same type
            // parameters.
            let env = self.type_env.borrow();
            let of = |p: &str| env.last().and_then(|e| e.get(p)).map_or(String::new(), |t| self.tn(*t));
            return super::captures::types_of(name).fold(name.to_string(), |k, p| format!("{k} {p}={}", of(p)));
        }
        let env = self.type_env.borrow();
        let mut of: Vec<String> = env.last().map_or(Vec::new(), |e| e.iter().filter(|(k, _)| !k.starts_with('%')).map(|(k, t)| format!("{k}={}", self.tn(*t))).collect());
        of.sort();
        format!("{name} {}", of.join(","))
    }
}
