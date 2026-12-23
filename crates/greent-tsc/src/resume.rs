//! Generators. Their bodies become closures that can leave in the middle and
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
}

impl Visit for Finds {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}

    fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
        self.yields = true;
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

fn yields<N: VisitWith<Finds>>(n: &N) -> bool {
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
    pub(super) error: Option<(Span, String)>,
}

/// A body being rewritten: the variable with its `Generator`.
struct Body<'p> {
    pass: &'p mut Rewrite,
    me: String,
    /// The name of the type of what it yields, if it is to be found.
    item: Option<String>,
}

impl Rewrite {
    fn name(&mut self, of: &str, span: Span) -> String {
        self.names += 1;
        format!("{of}{}_{}", span.lo.0, self.names)
    }

    fn fail(&mut self, span: Span, why: &str) {
        self.error.get_or_insert((span, why.to_string()));
    }

    /// The new body of a generator that gives a `ret`.
    fn generator(&mut self, stmts: Vec<ast::Stmt>, ret: Option<&ast::TsType>, span: Span) -> Vec<ast::Stmt> {
        let me = self.name("%g", span);
        let item = self.name(GUESS, span);
        let given: Vec<Box<ast::TsType>> = match ret {
            Some(ast::TsType::TsTypeRef(r)) => match &r.type_name {
                ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Generator" | "IterableIterator" | "Iterable" | "Iterator") => {
                    r.type_params.as_ref().map_or(Vec::new(), |p| p.params.clone())
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let find = given.is_empty().then(|| item.clone());
        let mut given = given.into_iter();
        let mut next = |or: ast::TsType| given.next().unwrap_or(Box::new(or));
        let any = || ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
        let types = vec![next(named_type(&item, Vec::new(), span)), next(any()), next(any())];
        let mut out = Vec::new();
        let mut body = Body { pass: self, me: me.clone(), item: find };
        body.stmts(stmts, &mut out);
        out.push(body.done(span));
        let run = resumable(out, span);
        let made = ast::Expr::New(ast::NewExpr {
            span,
            callee: Box::new(ident("Generator", span)),
            args: Some(Vec::new()),
            type_args: Some(Box::new(ast::TsTypeParamInstantiation { span, params: types })),
            ..Default::default()
        });
        vec![
            declare(ast::VarDeclKind::Const, &me, None, Some(made), span),
            effect(method(&me, "__start", vec![run], span)),
            ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(&me, span))) }),
        ]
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
        ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(boolean(false, span))) })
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
                    let e = self.take(*e, out);
                    out.push(effect(method(&self.me, "__returned", vec![e], r.span)));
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
                    self.pass.fail(d.test.span(), "`await` and `yield` in this place are not supported yet");
                }
                let body = Box::new(self.one(*d.body));
                out.push(S::DoWhile(ast::DoWhileStmt { body, ..d }));
            }
            S::For(f) => {
                if yields(&f.test) || yields(&f.update) || yields(&f.init) {
                    self.pass.fail(f.span, "`await` and `yield` in the head of a `for` loop are not supported yet");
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
            E::Yield(y) if y.delegate => {
                let from = self.take(*y.arg.expect("`yield*` has a value"), out);
                let from = self.keep(from, out);
                let x = self.pass.name("%d", span);
                let each = E::Yield(ast::YieldExpr { span, arg: Some(Box::new(ident(&x, span))), delegate: false });
                let ast::Stmt::Decl(ast::Decl::Var(left)) = declare(ast::VarDeclKind::Const, &x, None, None, span) else { unreachable!() };
                let body = Box::new(self.one(block(vec![effect(each)], span)));
                out.push(ast::Stmt::ForOf(ast::ForOfStmt { span, is_await: false, left: ast::ForHead::VarDecl(left), right: Box::new(from.clone()), body }));
                call(ident("__delegated", span), vec![from], span)
            }
            E::Yield(y) => {
                let v = match y.arg {
                    Some(a) => self.take(*a, out),
                    None => ident("undefined", span),
                };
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

/// `[Symbol.iterator]`, as a name.
const ITERATOR: &str = "@iterator";

fn is_symbol_iterator(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == "Symbol") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "iterator"))
}

impl VisitMut for Rewrite {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        if f.is_generator && !f.is_async {
            if let Some(b) = &mut f.body {
                let ret = f.return_type.as_ref().map(|t| &*t.type_ann);
                b.stmts = self.generator(std::mem::take(&mut b.stmts), ret, f.span);
                f.is_generator = false;
            }
        }
    }

    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        match p {
            ast::PropName::Computed(c) if is_symbol_iterator(&c.expr) => *p = ast::PropName::Ident(ast::IdentName::new(ITERATOR.into(), c.span)),
            p => p.visit_mut_children_with(self),
        }
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if is_symbol_iterator(&m.key) {
            (*m.key, m.computed) = (ident(ITERATOR, m.span), false);
        }
        m.visit_mut_children_with(self);
    }

    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        match p {
            ast::MemberProp::Computed(c) if is_symbol_iterator(&c.expr) => *p = ast::MemberProp::Ident(ast::IdentName::new(ITERATOR.into(), c.span)),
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
        let Some(last) = last else { return stmts.iter().try_for_each(|s| self.stmt(func, s)) };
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

    /// `__suspend()`; false if `e` is something else.
    pub(super) fn suspend(func: &mut Func, e: &ast::Expr) -> bool {
        let is = matches!(e, ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == SUSPEND)));
        let (true, Some(r)) = (is, &mut func.resume) else { return false };
        let n = r.next;
        r.next += 1;
        func.emit(&format!("local.get $rs\nif\ni32.const 0\nlocal.set $rs\nelse\ni32.const {n}\nlocal.set $rs\nbr $suspend\nend"));
        true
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
                t if t.starts_with("(ref null") || t == "anyref" => "ref.null none\n".into(),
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
        func.emit("drop\nglobal.get $undef");
        Ok(self.unknown())
    }

    /// `__learn("%Y1", e)`: `e`, whose type is one of those that the type
    /// `%Y1` stands for. A type it did not have is in the next compile.
    pub(super) fn learn(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ast::Expr::Lit(ast::Lit::Str(name)) = &*c.args[0].expr else { unreachable!("made by `Body::learned`") };
        let name = name.value.to_string_lossy().into_owned();
        let known = self.guess(&name);
        let ty = match self.expr_hint(func, &c.args[1].expr, known)? {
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
        let all = match known {
            Some(k) => self.joined(k, ty),
            None => ty,
        };
        if known != Some(all) {
            let key = self.ty_key(all);
            self.spec.guesses.insert(self.guess_key(&name), key);
        }
        Ok(ty)
    }

    /// The type that `%Y1` stands for in this instance, as far as is known.
    pub(super) fn guess(&self, name: &str) -> Option<Ty> {
        let key = self.spec.guesses.get(&self.guess_key(name))?.clone();
        Some(self.key_ty(&key))
    }

    fn guess_key(&self, name: &str) -> String {
        let env = self.type_env.borrow();
        let mut of: Vec<String> = env.last().map_or(Vec::new(), |e| e.iter().filter(|(k, _)| !k.starts_with('%')).map(|(k, t)| format!("{k}={}", self.tn(*t))).collect());
        of.sort();
        format!("{name} {}", of.join(","))
    }
}
