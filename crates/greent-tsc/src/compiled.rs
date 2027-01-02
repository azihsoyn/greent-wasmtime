//! JavaScript that tools wrote: the functions that TypeScript adds for older
//! engines (`__extends`, `__awaiter`, ...), and files that look for the kind of
//! module that they are in. They become what they were before, as the rest of
//! the compiler knows it:
//!
//! ```js
//! __awaiter(this, void 0, void 0, function* () { yield f(); })
//! // (async () => { await f(); })()
//! (function (root, factory) { if (...) define([], factory); else module.exports = factory(); })(this, function () { ... });
//! // module.exports = (function () { ... })();
//! ```

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::commonjs::{all_exports, required, target};

/// The name for `m.default` where `m` is what `__importDefault` gives:
/// `exports.default`, or all of a module that does not come from `export`.
pub(super) const EITHER_DEFAULT: &str = "default?";

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn open(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => open(&p.expr),
        e => e,
    }
}

fn is_name(e: &ast::Expr, name: &str) -> bool {
    matches!(open(e), ast::Expr::Ident(i) if &*i.sym == name)
}

/// `x` and `e` in `var __x = (this && this.__x) || e`.
fn helper(s: &ast::Stmt) -> Option<(&str, &ast::Expr)> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Bin(b) = open(init) else { return None };
    let ast::Expr::Bin(has) = open(&b.left) else { return None };
    let of_this = matches!(open(&has.right), ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::This(_)) && matches!(&m.prop, ast::MemberProp::Ident(p) if p.sym == i.id.sym));
    let fits = b.op == ast::BinaryOp::LogicalOr && has.op == ast::BinaryOp::LogicalAnd && matches!(open(&has.left), ast::Expr::This(_)) && of_this;
    (fits && i.id.sym.starts_with("__")).then(|| (&*i.id.sym, open(&b.right)))
}

/// The helper that is called, and its arguments.
fn call(e: &ast::Expr) -> Option<(&str, &ast::CallExpr)> {
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match open(f) {
        ast::Expr::Ident(i) if i.sym.starts_with("__") => Some((&i.sym, c)),
        _ => None,
    }
}

/// `yield` as `await`, but not in functions inside.
struct Awaits;

impl VisitMut for Awaits {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Yield(y) = e {
            let arg = y.arg.take().unwrap_or_else(|| Box::new(ast::Expr::Ident(ident("undefined", y.span))));
            *e = ast::Expr::Paren(ast::ParenExpr { span: y.span, expr: Box::new(ast::Expr::Await(ast::AwaitExpr { span: y.span, arg })) });
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
}

/// `yield* x`, but not in functions inside.
#[derive(Default)]
struct Delegates(bool);

impl Visit for Delegates {
    fn visit_yield_expr(&mut self, y: &ast::YieldExpr) {
        self.0 |= y.delegate;
        y.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
}

struct Calls<'h> {
    /// The helpers of this file.
    helpers: &'h HashSet<String>,
    /// The variables that hold what `__importDefault` or `__importStar` gives.
    modules: HashSet<String>,
}

impl Calls<'_> {
    fn call(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let (name, c) = call(e).filter(|(name, _)| self.helpers.contains(*name))?;
        if c.args.iter().any(|a| a.spread.is_some()) {
            return None;
        }
        let span = c.span;
        match (name, &c.args[..]) {
            ("__assign", _) => {
                let f = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Object", span))), prop: ast::MemberProp::Ident(ast::IdentName::new("assign".into(), span)) };
                Some(ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), ..c.clone() }))
            }
            ("__importDefault" | "__importStar", [m]) if required(&m.expr).is_some() => Some((*m.expr).clone()),
            // `__rest(o, ["a"])` as `(({ a: t, ...r }) => r)(o)`.
            ("__rest", [of, names]) => {
                let ast::Expr::Array(names) = open(&names.expr) else { return None };
                let mut props = Vec::new();
                for (n, e) in names.elems.iter().enumerate() {
                    let ast::Expr::Lit(ast::Lit::Str(s)) = &*e.as_ref()?.expr else { return None };
                    let value = Box::new(ast::Pat::Ident(ident(&format!("%out{n}"), span).into()));
                    props.push(ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key: ast::PropName::Str(s.clone()), value }));
                }
                let rest = Box::new(ast::Pat::Ident(ident("%rest", span).into()));
                props.push(ast::ObjectPatProp::Rest(ast::RestPat { span, dot3_token: span, arg: rest, type_ann: None }));
                let params = vec![ast::Pat::Object(ast::ObjectPat { span, props, optional: false, type_ann: None })];
                let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Ident(ident("%rest", span)))));
                let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() })) });
                Some(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![of.clone()], ..Default::default() }))
            }
            ("__awaiter", [this, args, _, f]) => {
                let ast::Expr::Fn(f) = open(&f.expr) else { return None };
                let mut body = f.function.body.clone().filter(|_| f.function.is_generator && f.ident.is_none())?;
                let mut delegates = Delegates::default();
                body.visit_with(&mut delegates);
                let same = matches!(open(&this.expr), ast::Expr::This(_) | ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::Void, .. }));
                if delegates.0 || !same {
                    return None;
                }
                body.stmts.visit_mut_with(&mut Awaits);
                let mut params: Vec<ast::Pat> = f.function.params.iter().map(|p| p.pat.clone()).collect();
                params.iter_mut().for_each(|p| p.visit_mut_with(&mut Awaits));
                let args = match open(&args.expr) {
                    _ if params.is_empty() => Vec::new(),
                    ast::Expr::Array(a) => a.elems.iter().cloned().collect::<Option<Vec<_>>>()?,
                    e if is_name(e, "arguments") => vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(e.clone()) }],
                    _ => return None,
                };
                let f = ast::ArrowExpr { span: f.function.span, params, body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), is_async: true, ..Default::default() };
                let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) });
                Some(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() }))
            }
            _ => None,
        }
    }
}

impl Calls<'_> {
    /// `function f() { return __awaiter(this, arguments, void 0, function* (a) { ... }); }`
    /// as `async function f(a) { ... }`.
    fn whole(&self, f: &ast::Function) -> Option<(Vec<ast::Param>, ast::FunctionBody)> {
        let [ast::Stmt::Return(r)] = &f.body.as_ref()?.stmts[..] else { return None };
        let (_, c) = call(r.arg.as_deref()?).filter(|(name, _)| *name == "__awaiter" && self.helpers.contains(*name))?;
        let [this, args, _, g] = &c.args[..] else { return None };
        let ast::Expr::Fn(g) = open(&g.expr) else { return None };
        let own = is_name(&args.expr, "arguments");
        let plain = f.params.iter().all(|p| p.pat.is_ident());
        let fits = !f.is_async && !f.is_generator && g.function.is_generator && g.ident.is_none() && plain && matches!(open(&this.expr), ast::Expr::This(_)) && (own || g.function.params.is_empty());
        let mut body = g.function.body.clone().filter(|_| fits)?;
        let mut delegates = Delegates::default();
        body.visit_with(&mut delegates);
        let mut arguments = super::nested::Arguments::default();
        body.visit_with(&mut arguments);
        if delegates.0 || arguments.0 {
            return None;
        }
        body.stmts.visit_mut_with(&mut Awaits);
        Some((if own { g.function.params.clone() } else { f.params.clone() }, body))
    }
}

impl VisitMut for Calls<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        if let Some((params, body)) = self.whole(f) {
            f.params = params;
            f.body = Some(body);
            f.is_async = true;
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some((name, _))) = (&d.name, d.init.as_deref().and_then(call)) {
            if matches!(name, "__importDefault" | "__importStar") && self.helpers.contains(name) {
                self.modules.insert(i.id.sym.to_string());
            }
        }
        d.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // `__importDefault(m).default`
        if let ast::Expr::Member(m) = e {
            if let (Some((name, c)), ast::MemberProp::Ident(p)) = (call(&m.obj), &mut m.prop) {
                if let ("__importDefault" | "__importStar", "default", [a]) = (name, &*p.sym, &c.args[..]) {
                    if self.helpers.contains(name) && a.expr.is_ident() {
                        p.sym = EITHER_DEFAULT.into();
                        m.obj = a.expr.clone();
                        return;
                    }
                }
            }
        }
        e.visit_mut_children_with(self);
        if let Some(new) = self.call(e) {
            *e = new;
        }
    }
}

/// `m.default` of the modules in `Calls`.
struct Defaults(HashSet<String>);

impl VisitMut for Defaults {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if let (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) = (&*m.obj, &mut m.prop) {
            if &*p.sym == "default" && self.0.contains(&*i.sym) {
                p.sym = EITHER_DEFAULT.into();
            }
        }
    }
}

/// The names that are used.
#[derive(Default)]
struct Names(HashSet<String>);

impl Visit for Names {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
}

/// How the function around a file calls the file's own with the parameter
/// `factory`, where there is `module` or `exports`.
struct Given<'f> {
    factory: &'f str,
    /// The arguments, and whether the value is all of the exports.
    found: Option<(Vec<ast::ExprOrSpread>, bool)>,
    /// Whether it looks for `module` or `exports`.
    looks: bool,
}

impl Given<'_> {
    fn args(&self, e: &ast::Expr) -> Option<Vec<ast::ExprOrSpread>> {
        let ast::Expr::Call(c) = open(e) else { return None };
        matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, self.factory)).then(|| c.args.clone())
    }
}

impl Visit for Given<'_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Assign(a) = e {
            if target(a).as_ref().is_some_and(all_exports) {
                let mut value = &*a.right;
                while let ast::Expr::Assign(b) = open(value) {
                    value = &b.right;
                }
                if let Some(args) = self.args(value) {
                    self.found = Some((args, true));
                    return;
                }
            }
        }
        if let Some(args) = self.args(e).filter(|a| a.iter().any(|a| all_exports(&a.expr))) {
            self.found.get_or_insert((args, false));
        }
        e.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        self.looks |= u.op == ast::UnaryOp::TypeOf && (is_name(&u.arg, "module") || all_exports(&u.arg));
        u.visit_children_with(self);
    }
}

/// What variable `name` of the function is another name of.
struct Same<'n> {
    name: &'n str,
    is: Option<ast::Ident>,
}

impl Visit for Same<'_> {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Ident(to))) = (&d.name, d.init.as_deref()) {
            if &*i.id.sym == self.name {
                self.is = Some(to.clone());
            }
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
}

/// Whether `e` asks, with `typeof`, only for what a CommonJS module has:
/// `typeof module != "undefined" && module.exports`.
fn asks_for_module(e: &ast::Expr, typeofs: &mut bool) -> bool {
    match open(e) {
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => asks_for_module(&b.left, typeofs) && asks_for_module(&b.right, typeofs),
        ast::Expr::Bin(b) => {
            let (ast::Expr::Unary(u), ast::Expr::Lit(ast::Lit::Str(s))) = (open(&b.left), open(&b.right)) else { return false };
            let there = match b.op {
                ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => s.value == *"object",
                ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => s.value == *"undefined",
                _ => false,
            };
            let is = there && u.op == ast::UnaryOp::TypeOf && (is_name(&u.arg, "module") || all_exports(&u.arg));
            *typeofs |= is;
            is
        }
        e => is_name(e, "module") || all_exports(e),
    }
}

/// Such a question in the function around a file, if the function does not
/// get the file's own (`universal`), is answered here, so that what is done
/// after it stands alone.
pub(super) fn answered(m: &mut ast::Module) {
    struct Answers;
    impl VisitMut for Answers {
        fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
            i.visit_mut_children_with(self);
            let mut typeofs = false;
            if asks_for_module(&i.test, &mut typeofs) && typeofs {
                i.test = Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: i.test.span(), value: true })));
            }
        }
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
        fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    }
    if m.body.iter().any(|i| !i.is_stmt()) || ["module", "exports"].iter().any(|n| super::undeclared::declared_in(m).contains(*n)) {
        return;
    }
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) = i else { continue };
        let mut called = unwrap(&mut e.expr);
        if let ast::Expr::Unary(u) = called {
            called = unwrap(&mut u.arg);
        }
        let ast::Expr::Call(c) = called else { continue };
        if c.args.iter().any(|a| parts(&a.expr).is_some()) {
            continue;
        }
        let ast::Callee::Expr(f) = &mut c.callee else { continue };
        let f = match unwrap(f) {
            // `(function () { ... }).call(this)`
            ast::Expr::Member(m) => unwrap(&mut m.obj),
            f => f,
        };
        match f {
            ast::Expr::Fn(f) => f.function.body.visit_mut_with(&mut Answers),
            ast::Expr::Arrow(a) => a.body.visit_mut_with(&mut Answers),
            _ => {}
        }
    }
}

fn parts(e: &ast::Expr) -> Option<(Vec<&ast::Pat>, &ast::FunctionBody)> {
    match open(e) {
        ast::Expr::Fn(f) if f.ident.is_none() && !f.function.is_async && !f.function.is_generator => Some((f.function.params.iter().map(|p| &p.pat).collect(), f.function.body.as_ref()?)),
        ast::Expr::Arrow(a) if !a.is_async => match &*a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => Some((a.params.iter().collect(), b)),
            _ => None,
        },
        _ => None,
    }
}

/// A file in a function that is given to one that looks for the kind of
/// module: the call that is made in a CommonJS module.
fn universal(s: &ast::Stmt) -> Option<ast::Stmt> {
    let ast::Stmt::Expr(e) = s else { return None };
    let mut called = open(&e.expr);
    if let ast::Expr::Unary(u) = called {
        called = open(&u.arg);
    }
    let ast::Expr::Call(c) = called else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let (params, body) = parts(f)?;
    let at = c.args.iter().position(|a| parts(&a.expr).is_some())?;
    let ast::Pat::Ident(factory) = params.get(at)? else { return None };
    let mut given = Given { factory: &factory.id.sym, found: None, looks: false };
    body.visit_with(&mut given);
    let (mut args, whole) = given.found.filter(|_| given.looks)?;
    // `var x = table; module.exports = factory(x);`
    for a in &mut args {
        let ast::Expr::Ident(i) = open(&a.expr) else { continue };
        let mut same = Same { name: &i.sym, is: None };
        body.visit_with(&mut same);
        if let Some(to) = same.is {
            a.expr = Box::new(ast::Expr::Ident(to));
        }
    }
    let span = c.span;
    let mut function = c.args[at].expr.clone();
    // `const p = require("p")` in the function, instead of an argument.
    let mut left = Vec::new();
    let mut first = Vec::new();
    for (n, a) in args.into_iter().enumerate() {
        let p = parts(&function)?.0.get(n - first.len()).map(|p| (*p).clone());
        match p {
            Some(p @ ast::Pat::Ident(_)) if required(&a.expr).is_some() => {
                match unwrap(&mut function) {
                    ast::Expr::Fn(f) => _ = f.function.params.remove(n - first.len()),
                    ast::Expr::Arrow(f) => _ = f.params.remove(n - first.len()),
                    _ => return None,
                }
                let decls = vec![ast::VarDeclarator { span: a.expr.span(), name: p, init: Some(a.expr), definite: false }];
                first.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls, ..Default::default() }))));
            }
            _ => left.push(a),
        }
    }
    let body = match unwrap(&mut function) {
        ast::Expr::Fn(f) => f.function.body.as_mut()?,
        ast::Expr::Arrow(f) => match &mut *f.body {
            ast::ArrowFunctionBody::FunctionBody(b) => b,
            _ => return None,
        },
        _ => return None,
    };
    body.stmts.splice(0..0, first);
    let function = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: function }));
    let mut value = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(function), args: left, ..Default::default() }));
    if whole {
        let to = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("module", span))), prop: ast::MemberProp::Ident(ast::IdentName::new("exports".into(), span)) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
        value = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value }));
    }
    Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: value }))
}

fn unwrap(e: &mut ast::Expr) -> &mut ast::Expr {
    match e {
        ast::Expr::Paren(p) => unwrap(&mut p.expr),
        e => e,
    }
}

/// `Promise` for the class `P` that `__awaiter` is given, which TypeScript
/// always leaves out here.
struct OwnPromise;

impl VisitMut for OwnPromise {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // `P || (P = Promise)`
        let either = matches!(open(e), ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalOr && is_name(&b.left, "P"));
        if either || is_name(e, "P") {
            *e = ast::Expr::Ident(ident("Promise", e.span()));
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// `{}` for the object that `__generator` makes from the prototype of all
/// iterators.
struct NoPrototype;

impl VisitMut for NoPrototype {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Call(c) = e {
            if super::is_member(&c.callee, "Object", "create") {
                *e = ast::Expr::Object(ast::ObjectLit { span: c.span, props: Vec::new() });
            }
        }
    }
}

/// The uses of a function that only gets modules, and all of them.
struct OfModules<'n>(&'n str, usize, usize);

impl Visit for OfModules<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let fits = matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, self.0)) && matches!(&c.args[..], [a] if required(&a.expr).is_some());
        self.1 += usize::from(fits);
        c.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.2 += usize::from(*i.sym == *self.0);
    }
}

/// `function f(m) { return m && m.__esModule ? m : { default: m }; }`, as
/// Babel writes it, is TypeScript's `__importDefault`, and
/// `_interopRequireWildcard` is `__importStar`.
fn babel(m: &mut ast::Module) -> Vec<String> {
    let mut found = Vec::new();
    // `function _typeof(o) { return _typeof = ..., _typeof(o); }` for engines
    // whose symbols are objects.
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i else { continue };
        let (Some(b), [ast::Param { pat: ast::Pat::Ident(p), .. }]) = (&mut f.function.body, &f.function.params[..]) else { continue };
        if &*f.ident.sym == "_typeof" {
            let arg = Box::new(ast::Expr::Ident(p.id.clone()));
            let value = ast::Expr::Unary(ast::UnaryExpr { span: b.span, op: ast::UnaryOp::TypeOf, arg });
            b.stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span: b.span, arg: Some(Box::new(value)) })];
        }
    }
    for i in &m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i else { continue };
        let name = &*f.ident.sym;
        if name == "_interopRequireWildcard" {
            found.push((name.to_string(), "__importStar"));
        }
        let (Some(b), [ast::Param { pat: ast::Pat::Ident(p), .. }]) = (&f.function.body, &f.function.params[..]) else { continue };
        let [ast::Stmt::Return(r)] = &b.stmts[..] else { continue };
        let Some(ast::Expr::Cond(c)) = r.arg.as_deref().map(open) else { continue };
        let ast::Expr::Bin(test) = open(&c.test) else { continue };
        let of = &*p.id.sym;
        let marked = is_name(&test.left, of) && matches!(open(&test.right), ast::Expr::Member(m) if is_name(&m.obj, of) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "__esModule"));
        let made = match open(&c.alt) {
            ast::Expr::Object(o) => matches!(&o.props[..], [ast::PropOrSpread::Prop(p)] if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("default") && is_name(&kv.value, of))),
            _ => false,
        };
        if test.op == ast::BinaryOp::LogicalAnd && marked && is_name(&c.cons, of) && made {
            found.push((name.to_string(), "__importDefault"));
        }
    }
    found.retain(|(name, _)| {
        let mut uses = OfModules(name, 0, 0);
        m.visit_with(&mut uses);
        // With its declaration, and what is in `_interopRequireWildcard`.
        let own = m.body.iter().filter(|i| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) if *f.ident.sym == **name)).count();
        uses.1 + own == uses.2
    });
    for (name, new) in &found {
        m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) if *f.ident.sym == **name));
        m.visit_mut_with(&mut super::nested::Global::one(name, new));
    }
    found.into_iter().map(|(_, new)| new.to_string()).collect()
}

/// What the rest of the compiler should not see.
struct Plain {
    /// The classes of the file that extend an error.
    errors: HashSet<String>,
    /// The variables that are set after they are declared.
    assigned: HashSet<String>,
}

impl Plain {
    /// `for (this.x of xs)`: only an assignment makes a field.
    fn each(&self, head: &mut ast::ForHead, body: &mut ast::Stmt) {
        if matches!(head, ast::ForHead::Pat(p) if p.is_expr()) {
            let t = format!("%each{}", head.span().lo.0);
            _ = super::desugar::stored_each(head, body, &t);
        }
    }
}

/// `if (a, b, c) ...` as `a; b; if (c) ...`, and `a, b;` as `a; b;`, which
/// tools that make code smaller write.
fn apart(stmts: &mut Vec<ast::Stmt>) {
    let seq = |e: &ast::Expr| matches!(open(e), ast::Expr::Seq(_));
    if !stmts.iter().any(|s| matches!(s, ast::Stmt::If(i) if seq(&i.test)) || matches!(s, ast::Stmt::Expr(e) if seq(&e.expr))) {
        return;
    }
    for s in std::mem::take(stmts) {
        let mut all = Vec::new();
        match s {
            ast::Stmt::If(mut i) if seq(&i.test) => {
                super::protos::parts(*i.test, &mut all);
                i.test = Box::new(all.pop().expect("a sequence has parts"));
                stmts.extend(all.into_iter().map(super::protos::statement));
                stmts.push(ast::Stmt::If(i));
            }
            ast::Stmt::Expr(e) if seq(&e.expr) => {
                super::protos::parts(*e.expr, &mut all);
                stmts.extend(all.into_iter().map(super::protos::statement));
            }
            s => stmts.push(s),
        }
    }
}

/// `const p = new.target.prototype; ... Object.setPrototypeOf(this, p)` with
/// `new.target.prototype` in the call.
fn proto_given(stmts: &mut [ast::Stmt]) {
    struct Given(String, ast::Expr);
    impl VisitMut for Given {
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            c.visit_mut_children_with(self);
            if super::is_member(&c.callee, "Object", "setPrototypeOf") {
                if let Some(p) = c.args.get_mut(1).filter(|p| is_name(&p.expr, &self.0)) {
                    *p.expr = self.1.clone();
                }
            }
        }
    }
    let of_target = |e: &ast::Expr| matches!(e, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::MetaProp(t) if t.kind == ast::MetaPropKind::NewTarget) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"));
    let found = stmts.iter().find_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().find_map(|d| match (&d.name, d.init.as_deref()) {
            (ast::Pat::Ident(i), Some(e)) if of_target(e) => Some(Given(i.id.sym.to_string(), e.clone())),
            _ => None,
        }),
        _ => None,
    });
    if let Some(mut given) = found {
        stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut given));
    }
}

/// `!new.target` in `function F` is `!(this instanceof F)`.
struct Called(Option<String>);

impl VisitMut for Called {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        let old = self.0.replace(f.ident.sym.to_string());
        f.function.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let old = self.0.take();
        f.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let old = self.0.take();
        c.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let (Some(name), ast::Expr::Unary(u)) = (&self.0, e) else { return };
        if u.op == ast::UnaryOp::Bang && matches!(open(&u.arg), ast::Expr::MetaProp(t) if t.kind == ast::MetaPropKind::NewTarget) {
            let span = u.arg.span();
            let test = ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(ast::Expr::This(ast::ThisExpr { span })), right: Box::new(ast::Expr::Ident(ident(name, span))) };
            *u.arg = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Bin(test)) });
        }
    }
}

pub(super) fn called(m: &mut ast::Module) {
    m.visit_mut_with(&mut Called(None));
    m.visit_mut_with(&mut ErrorsAsThis);
    let functions = m.body.iter().filter_map(|i| i.as_stmt()).filter_map(declared_function).collect();
    m.visit_mut_with(&mut Spaces(functions));
}

/// Whether `e` is `Object.assign.bind(Object)`, perhaps only if there is an
/// `Object.assign`, which there is.
fn is_assign(e: &ast::Expr) -> bool {
    let has = |e: &ast::Expr| matches!(open(e), ast::Expr::Member(m) if is_name(&m.obj, "Object") && matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *"assign"));
    match open(e) {
        ast::Expr::Call(c) => {
            let ast::Callee::Expr(f) = &c.callee else { return false };
            let ast::Expr::Member(m) = open(f) else { return false };
            has(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *"bind") && matches!(&c.args[..], [a] if a.spread.is_none() && is_name(&a.expr, "Object"))
        }
        ast::Expr::Cond(c) => {
            let test = match open(&c.test) {
                ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq) => {
                    has(&b.left) && (matches!(open(&b.right), ast::Expr::Lit(ast::Lit::Null(_))) || is_name(&b.right, "undefined"))
                }
                e => has(e),
            };
            test && is_assign(&c.cons)
        }
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalOr => has(&b.left) || is_assign(&b.left),
        _ => false,
    }
}

/// Calls of the variable `.0` as those of `Object.assign`.
struct AssignCalls<'n>(&'n str);

impl VisitMut for AssignCalls<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        if is_name(f, self.0) {
            let span = f.span();
            let assign = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Object", span))), prop: ast::MemberProp::Ident(ast::IdentName::new("assign".into(), span)) };
            **f = ast::Expr::Member(assign);
        }
    }
}

/// `var extend = Object.assign.bind(Object); extend(a, b);` as
/// `Object.assign(a, b)`, whose first argument other passes look at.
pub(super) fn assign_calls(m: &mut ast::Module) {
    /// Whether anything is called `Object` here.
    #[derive(Default)]
    struct Own(bool);
    impl Visit for Own {
        fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
            self.0 |= *b.id.sym == *"Object";
        }
        fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
            self.0 |= *f.ident.sym == *"Object";
            f.visit_children_with(self);
        }
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.0 |= *c.ident.sym == *"Object";
            c.visit_children_with(self);
        }
        fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
            self.0 |= i.specifiers.iter().any(|s| *s.local().sym == *"Object");
        }
    }
    let found: Vec<String> = m
        .body
        .iter()
        .filter_map(|i| if let Some(ast::Stmt::Decl(ast::Decl::Var(v))) = i.as_stmt() { Some(v) } else { None })
        .flat_map(|v| &v.decls)
        .filter_map(|d| match (&d.name, &d.init) {
            (ast::Pat::Ident(i), Some(e)) if is_assign(e) => Some(i.id.sym.to_string()),
            _ => None,
        })
        .collect();
    if found.is_empty() {
        return;
    }
    let mut own = Own::default();
    m.visit_with(&mut own);
    let assigned = super::captures::assigned(m);
    if own.0 {
        return;
    }
    for name in found.iter().filter(|n| !assigned.contains(*n)) {
        let new = format!("{name}%assign");
        m.visit_mut_with(&mut super::nested::Global::one(name, &new));
        m.visit_mut_with(&mut AssignCalls(&new));
        m.visit_mut_with(&mut super::nested::Global::one(&new, name));
    }
}

/// `var e = new Error(m); ... Object.setPrototypeOf(e, Object.getPrototypeOf(this)); ... return e;`
/// in a constructor: an instance of its class with a message, which `this` is.
struct ErrorsAsThis;

impl ErrorsAsThis {
    /// Whether `s` gives `e` the prototype of `this`, perhaps if it can.
    fn sets(s: &ast::Stmt, e: &str) -> bool {
        match s {
            ast::Stmt::Expr(x) => matches!(open(&x.expr), ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "setPrototypeOf") && matches!(&c.args[..], [a, p]
                if is_name(&a.expr, e) && matches!(open(&p.expr), ast::Expr::Call(g) if super::is_member(&g.callee, "Object", "getPrototypeOf") && matches!(&g.args[..], [t] if t.expr.is_this())))),
            ast::Stmt::If(i) => i.alt.is_none() && matches!(open(&i.test), ast::Expr::Member(m) if is_name(&m.obj, "Object")) && Self::sets(&i.cons, e),
            ast::Stmt::Block(b) => matches!(&b.stmts[..], [s] if Self::sets(s, e)),
            _ => false,
        }
    }
}

impl VisitMut for ErrorsAsThis {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let Some(b) = &mut f.body else { return };
        let Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(back), .. })) = b.stmts.last() else { return };
        let ast::Expr::Ident(e) = open(back) else { return };
        let e = e.clone();
        let Some(set) = b.stmts.iter().position(|s| Self::sets(s, &e.sym)) else { return };
        for at in 0..set {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut b.stmts[at] else { continue };
            let Some(d) = v.decls.iter_mut().find(|d| matches!(&d.name, ast::Pat::Ident(i) if i.id.sym == e.sym)) else { continue };
            let Some(ast::Expr::New(n)) = d.init.as_deref().map(open) else { return };
            let args = n.args.clone().unwrap_or_default();
            if !matches!(open(&n.callee), ast::Expr::Ident(c) if c.sym.ends_with("Error")) || args.len() > 1 || args.iter().any(|a| a.spread.is_some()) {
                return;
            }
            let span = n.span;
            d.init = Some(Box::new(ast::Expr::This(ast::ThisExpr { span })));
            b.stmts.remove(set);
            if let Some(m) = args.into_iter().next() {
                let prop = ast::MemberProp::Ident(ast::IdentName::new("message".into(), span));
                let left = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(e)), prop }.into();
                let store = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: m.expr });
                b.stmts.insert(at + 1, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(store) }));
            }
            return;
        }
    }
}

fn declared_function(s: &ast::Stmt) -> Option<String> {
    match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) => Some(f.ident.sym.to_string()),
        _ => None,
    }
}

/// `(function (F) { ... })(F || (F = {}))` for functions `F`, which are never
/// false: a namespace that adds to a function.
struct Spaces(HashSet<String>);

impl VisitMut for Spaces {
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        let before = self.0.clone();
        let mut own = super::nested::Vars::default();
        b.stmts.visit_with(&mut own);
        for n in own.0 .0.into_iter().chain(super::nested::direct(b.stmts.iter())) {
            self.0.remove(&n);
        }
        self.0.extend(b.stmts.iter().filter_map(declared_function));
        b.visit_mut_children_with(self);
        self.0 = before;
    }
    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        s.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &mut *s.expr else { return };
        let (ast::Callee::Expr(f), [given]) = (&c.callee, &mut c.args[..]) else { return };
        if !matches!(open(f), ast::Expr::Fn(_) | ast::Expr::Arrow(_)) {
            return;
        }
        let ast::Expr::Bin(ast::BinExpr { op: ast::BinaryOp::LogicalOr, left, right, .. }) = open(&given.expr) else { return };
        let ast::Expr::Ident(name) = open(left) else { return };
        let begins = matches!(open(right), ast::Expr::Assign(a) if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if i.id.sym == name.sym) && matches!(open(&a.right), ast::Expr::Object(o) if o.props.is_empty()));
        if begins && self.0.contains(&*name.sym) {
            given.expr = Box::new(ast::Expr::Ident(name.clone()));
        }
    }
}

/// `Error.captureStackTrace(...)` and `Object.setPrototypeOf(this, A.prototype)`,
/// which change nothing that a program sees here.
fn without_effect(s: &ast::Stmt) -> bool {
    let e = match s {
        ast::Stmt::Expr(e) => match open(&e.expr) {
            // `this.stack = new Error().stack`
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
                let stack = |m: &ast::MemberExpr| matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "stack");
                let to = matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if stack(m) && matches!(&*m.obj, ast::Expr::This(_)));
                return to && matches!(open(&a.right), ast::Expr::Member(m) if stack(m) && matches!(open(&m.obj), ast::Expr::New(_)));
            }
            e => e,
        },
        // `if (Error.captureStackTrace) ...`
        ast::Stmt::If(i) if i.alt.as_deref().is_none_or(without_effect) => {
            let test = match open(&i.test) {
                ast::Expr::Bin(b) => match open(&b.left) {
                    ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf => open(&u.arg),
                    _ => return false,
                },
                e => e,
            };
            let known = matches!(test, ast::Expr::Member(m) if is_name(&m.obj, "Error") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "captureStackTrace"));
            return known && without_effect(&i.cons);
        }
        ast::Stmt::Block(b) => return !b.stmts.is_empty() && b.stmts.iter().all(without_effect),
        _ => return false,
    };
    // `Error.captureStackTrace?.(this)`
    if let ast::Expr::OptChain(o) = e {
        return matches!(&*o.base, ast::OptChainBase::Call(c) if super::is_member(&ast::Callee::Expr(c.callee.clone()), "Error", "captureStackTrace"));
    }
    let ast::Expr::Call(c) = e else { return false };
    if super::is_member(&c.callee, "Error", "captureStackTrace") {
        return true;
    }
    let of_class = |e: &ast::Expr| matches!(e, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(_) | ast::Expr::MetaProp(_)) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"));
    let this = |e: &ast::Expr| matches!(open(e), ast::Expr::This(_)) || is_name(e, "_this");
    super::is_member(&c.callee, "Object", "setPrototypeOf") && matches!(&c.args[..], [a, b] if this(&a.expr) && of_class(open(&b.expr)))
}

/// `Error.captureStackTrace(o)` stores a stack in what is no error; an error
/// has its own. As a value it is a function that does so.
struct Captured;

/// `o instanceof Error || (o.stack = new Error().stack)`
fn captured(of: Box<ast::Expr>, span: Span) -> ast::Expr {
    let name = |n: &str| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span)));
    let stack = |obj| ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new("stack".into(), span)) };
    let new = ast::Expr::New(ast::NewExpr { span, callee: name("Error"), args: Some(Vec::new()), ..Default::default() });
    let store = ast::Expr::Assign(ast::AssignExpr {
        span,
        op: ast::AssignOp::Assign,
        left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(stack(of.clone()))),
        right: Box::new(ast::Expr::Member(stack(Box::new(new)))),
    });
    let store = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(store) }));
    let is = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: of, right: name("Error") }));
    ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: is, right: store })
}

impl VisitMut for Captured {
    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        // See `without_effect`.
        if !matches!(open(&s.expr), ast::Expr::Call(c) if super::is_member(&c.callee, "Error", "captureStackTrace") && c.args.iter().all(|a| !a.expr.is_ident())) {
            s.visit_mut_children_with(self);
        }
    }
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        if !super::is_member(c, "Error", "captureStackTrace") {
            c.visit_mut_children_with(self);
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        // `Error.stackTraceLimit`, which only the program itself asks for
        let limit = |m: &ast::MemberExpr| is_name(&m.obj, "Error") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "stackTraceLimit");
        match e {
            ast::Expr::Member(m) if limit(m) => {
                *e = super::this::call("__stackTraceLimit", Vec::new(), m.span);
                return;
            }
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if limit(m)) => {
                *e = super::this::call("__setStackTraceLimit", vec![(*a.right).clone()], a.span);
                return;
            }
            _ => {}
        }
        if let ast::Expr::Member(m) = &*e {
            if is_name(&m.obj, "Error") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "captureStackTrace") {
                let (span, of) = (m.span, ast::Ident::new_no_ctxt("%o".into(), m.span));
                let nothing = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Void, arg: Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(captured(Box::new(ast::Expr::Ident(of.clone())), span)) })) });
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(of.into())], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(nothing))), ..Default::default() })) });
            }
            return;
        }
        let ast::Expr::Call(c) = &*e else { return };
        if !super::is_member(&c.callee, "Error", "captureStackTrace") {
            return;
        }
        let Some(ast::ExprOrSpread { spread: None, expr: of }) = c.args.first() else { return };
        // A constructor's own call changes nothing: see `without_effect`. Here
        // it is a part of another expression.
        let this = of.is_this() && super::base::on();
        if !this && !matches!(&**of, ast::Expr::Ident(i) if &*i.sym != "_this") {
            return;
        }
        let span = c.span;
        *e = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Void, arg: Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(captured(of.clone(), span)) })) });
    }
}

/// `createErrorClass((_super) => function E(a) { _super(this); ... })`, of
/// `rxjs`, as `class E extends Error { constructor(a) { super(); ... } }`.
fn error_class(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let known = match open(f) {
        ast::Expr::Ident(i) => &*i.sym == "createErrorClass",
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => &*p.sym == "createErrorClass",
        _ => false,
    };
    let [with] = &c.args[..] else { return None };
    let ast::Expr::Fn(with) = open(&with.expr) else { return None };
    let [ast::Param { pat: ast::Pat::Ident(parent), .. }] = &with.function.params[..] else { return None };
    let [ast::Stmt::Return(ast::ReturnStmt { arg: Some(made), .. })] = &with.function.body.as_ref()?.stmts[..] else { return None };
    let ast::Expr::Fn(made) = open(made).clone() else { return None };
    let mut body = made.function.body?;
    let first = body.stmts.iter_mut().find_map(|s| match s {
        ast::Stmt::Expr(e) => match &mut *e.expr {
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if is_name(f, &parent.id.sym)) => Some(c),
            _ => None,
        },
        _ => None,
    });
    let first = first.filter(|_| known)?;
    let span = c.span;
    first.callee = ast::Callee::Super(ast::Super { span });
    first.args.clear();
    let params = made.function.params.into_iter().map(ast::ParamOrTsParamProp::Param).collect();
    let made_by = ast::Constructor { span, key: ast::PropName::Ident(ast::IdentName::new("constructor".into(), span)), params, body: Some(body), ..Default::default() };
    let class = ast::Class { span, super_class: Some(Box::new(ast::Expr::Ident(ident("Error", span)))), body: vec![ast::ClassMember::Constructor(made_by)], ..Default::default() };
    Some(ast::Expr::Class(ast::ClassExpr { ident: made.ident, class: Box::new(class) }))
}

/// `Object.create(P.prototype, Object.getOwnPropertyDescriptors(x))` as
/// `Object.assign(Object.create(P.prototype), x)`, and
/// `Object.create(P.prototype, { ... })` with `Object.defineProperties`.
fn copies(e: &mut ast::Expr) {
    let ast::Expr::Call(c) = &*e else { return };
    let [proto, from] = &c.args[..] else { return };
    let of_class = matches!(open(&proto.expr), ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if obj.is_ident() && &*p.sym == "prototype");
    if !of_class || !super::is_member(&c.callee, "Object", "create") {
        return;
    }
    let (how, from) = match open(&from.expr) {
        ast::Expr::Call(all) if all.args.len() == 1 && super::is_member(&all.callee, "Object", "getOwnPropertyDescriptors") => ("assign", all.args[0].clone()),
        // One with `constructor` says what a class extends (`prototypes.rs`).
        ast::Expr::Object(o) if !o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("constructor")))) => ("defineProperties", from.clone()),
        _ => return,
    };
    let span = c.span;
    let made = ast::Expr::Call(ast::CallExpr { args: vec![proto.clone()], ..c.clone() });
    let assign = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Object", span))), prop: ast::MemberProp::Ident(ast::IdentName::new(how.into(), span)) };
    let args = vec![ast::ExprOrSpread { spread: None, expr: Box::new(made) }, from];
    *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(assign))), args, ..Default::default() });
}

/// `Error.prototype.constructor.call(this, m)` as `new Error(m)`: an error
/// that is called makes another one.
fn error_called(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    fn of<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::Expr> {
        match open(e) {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == name => Some(obj),
            _ => None,
        }
    }
    let error = of(of(of(f, "call")?, "constructor")?, "prototype")?;
    let args = match &c.args[..] {
        [this, args @ ..] if this.spread.is_none() => args.to_vec(),
        _ => return None,
    };
    let known = matches!(error, ast::Expr::Ident(i) if super::prototypes::is_error(&i.sym));
    known.then(|| ast::Expr::New(ast::NewExpr { span: c.span, callee: Box::new(error.clone()), args: Some(args), ..Default::default() }))
}

/// Whether these are the statements of a function that makes any class extend
/// any other, as the helper `__extends` does. Classes are known here before
/// the program runs, so that cannot work.
fn extends_any(stmts: &[ast::Stmt]) -> bool {
    struct News(bool);
    impl Visit for News {
        fn visit_new_expr(&mut self, n: &ast::NewExpr) {
            self.0 |= is_name(&n.callee, "__");
        }
        fn visit_function(&mut self, _: &ast::Function) {}
    }
    let mut news = News(false);
    let declared = stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if &*f.ident.sym == "__"));
    if declared {
        stmts.iter().for_each(|s| s.visit_with(&mut news));
    }
    declared && news.0
}

/// What `require` gives for `util.inherits`: the function (true), or an
/// object with it.
fn gives_inherits(e: &ast::Expr) -> Option<bool> {
    match open(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => (&*p.sym == "inherits" && gives_inherits(obj) == Some(false)).then_some(true),
        e => match required(e)?.value.as_str()? {
            "inherits" => Some(true),
            "util" | "node:util" => Some(false),
            _ => None,
        },
    }
}

/// `inherits(T, stream.Transform)` with a name for `stream.Transform`, there
/// and everywhere else in the file, where `stream` is a module.
fn parents_of_modules(m: &mut ast::Module) {
    /// `stream.Transform` as `stream` and `Transform`.
    fn both(e: &ast::Expr) -> Option<(String, String)> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = open(e) else { return None };
        Some((open(obj).as_ident()?.sym.to_string(), p.sym.to_string()))
    }
    #[derive(Default)]
    struct Parents(Vec<(String, String)>);
    impl Visit for Parents {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            c.visit_children_with(self);
            let ast::Callee::Expr(f) = &c.callee else { return };
            let named = matches!(open(f), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "inherits") || is_name(f, "inherits");
            if let (true, [a, b]) = (named, &c.args[..]) {
                if let (true, Some(parent)) = (a.expr.is_ident(), both(&b.expr)) {
                    if !self.0.contains(&parent) {
                        self.0.push(parent);
                    }
                }
            }
        }
    }
    let mut parents = Parents::default();
    m.visit_with(&mut parents);
    if parents.0.is_empty() {
        return;
    }
    let assigned = super::captures::assigned(m);
    let mut names = HashMap::new();
    let mut at = 0;
    while at < m.body.len() {
        let mut new = Vec::new();
        for (of, member) in &parents.0 {
            if assigned.contains(of) || names.contains_key(&(of.clone(), member.clone())) {
                continue;
            }
            let name = format!("{member}$of${of}");
            match &m.body[at] {
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => {
                    let whole = i.specifiers.iter().any(|s| !s.is_named() && *s.local().sym == **of);
                    if whole && i.src.value.as_str().is_some_and(super::modules::is_node_module) {
                        let named = ast::ImportNamedSpecifier { span: i.span, local: ident(&name, i.span), imported: Some(ast::ModuleExportName::Ident(ident(member, i.span))), is_type_only: false };
                        new.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl { specifiers: vec![ast::ImportSpecifier::Named(named)], ..i.clone() })));
                        names.insert((of.clone(), member.clone()), name);
                    }
                }
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => {
                    for d in &v.decls {
                        let Some(init) = d.init.as_deref().filter(|e| required(e).is_some()) else { continue };
                        if matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == **of) {
                            let value = ast::Expr::Member(ast::MemberExpr { span: d.span, obj: Box::new(init.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(member.as_str().into(), d.span)) });
                            let decls = vec![ast::VarDeclarator { span: d.span, name: ast::Pat::Ident(ident(&name, d.span).into()), init: Some(Box::new(value)), definite: false }];
                            new.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: v.kind, decls, ..Default::default() })))));
                            names.insert((of.clone(), member.clone()), name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        at += 1 + new.len();
        m.body.splice(at - new.len()..at - new.len(), new);
    }
    struct Named(HashMap<(String, String), String>);
    impl VisitMut for Named {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            match both(e).and_then(|of| self.0.get(&of)) {
                Some(name) => *e = ast::Expr::Ident(ident(name, e.span())),
                None => e.visit_mut_children_with(self),
            }
        }
    }
    m.visit_mut_with(&mut Named(names));
}

/// `B.super_` as `A` after `util.inherits(B, A)`, so that
/// `B.super_.call(this, x)` is a call of the constructor of the parent.
fn parents_by_name(m: &mut ast::Module) {
    #[derive(Default)]
    struct Find {
        times: HashMap<String, usize>,
        parents: HashMap<String, Vec<String>>,
    }
    impl Visit for Find {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            *self.times.entry(i.id.sym.to_string()).or_default() += 1;
        }
        fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
            *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
            f.function.visit_with(self);
        }
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
            c.class.visit_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if super::is_member(&c.callee, "%util", "inherits") || super::is_member(&c.callee, "util", "inherits") {
                if let [ast::ExprOrSpread { expr: b, .. }, ast::ExprOrSpread { expr: a, .. }] = &c.args[..] {
                    if let (ast::Expr::Ident(b), ast::Expr::Ident(a)) = (&**b, &**a) {
                        self.parents.entry(b.sym.to_string()).or_default().push(a.sym.to_string());
                    }
                }
            }
            c.visit_children_with(self);
        }
    }
    let mut find = Find::default();
    m.visit_with(&mut find);
    let once = |n: &String| find.times.get(n).copied().unwrap_or(1) == 1;
    let parents: HashMap<String, String> = find.parents.iter().filter(|(b, a)| a.len() == 1 && once(b) && once(&a[0])).map(|(b, a)| (b.clone(), a[0].clone())).collect();
    struct Named(HashMap<String, String>);
    impl VisitMut for Named {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), span }) = &*e else { return };
            let ast::Expr::Ident(b) = open(obj) else { return };
            if let (true, Some(a)) = (&*p.sym == "super_", self.0.get(&*b.sym)) {
                *e = ast::Expr::Ident(ident(a, *span));
            }
        }
    }
    if !parents.is_empty() {
        m.visit_mut_with(&mut Named(parents));
    }
}

/// Calls of `inherits(B, A)`, from the package `inherits` or from `util`, as
/// `%util.inherits(B, A)`, which `prototypes.rs` knows, whatever the file calls
/// `util`.
fn inherits(m: &mut ast::Module) {
    parents_of_modules(m);
    struct Calls {
        functions: HashSet<String>,
        objects: HashSet<String>,
        /// Whether something uses `B.super_`.
        parents: bool,
    }
    impl Calls {
        fn known(&self, s: &ast::Stmt) -> Option<ast::CallExpr> {
            let ast::Stmt::Expr(e) = s else { return None };
            let ast::Expr::Call(c) = open(&e.expr) else { return None };
            let ast::Callee::Expr(f) = &c.callee else { return None };
            let is = match open(f) {
                ast::Expr::Ident(i) => self.functions.contains(&*i.sym),
                ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => &*p.sym == "inherits" && (matches!(open(obj), ast::Expr::Ident(i) if self.objects.contains(&*i.sym)) || gives_inherits(obj) == Some(false)),
                f => gives_inherits(f) == Some(true),
            };
            (is && matches!(&c.args[..], [a, b] if a.expr.is_ident() && b.expr.is_ident())).then(|| c.clone())
        }
        fn each(&self, s: ast::Stmt) -> Vec<ast::Stmt> {
            let Some(mut c) = self.known(&s) else { return vec![s] };
            let span = c.span;
            let member = |of: ast::Expr, name: &str| ast::MemberExpr { span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
            c.callee = ast::Callee::Expr(Box::new(ast::Expr::Member(member(ast::Expr::Ident(ident("%util", span)), "inherits"))));
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member((*c.args[0].expr).clone(), "super_")));
            let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: c.args[1].expr.clone() };
            let statement = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
            let mut all = vec![statement(ast::Expr::Call(c))];
            all.extend(self.parents.then(|| statement(ast::Expr::Assign(set))));
            all
        }
    }
    impl VisitMut for Calls {
        fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
            stmts.visit_mut_children_with(self);
            *stmts = std::mem::take(stmts).into_iter().flat_map(|s| self.each(s)).collect();
        }
        fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
            items.visit_mut_children_with(self);
            let each = |i: ast::ModuleItem| match i {
                ast::ModuleItem::Stmt(s) => self.each(s).into_iter().map(ast::ModuleItem::Stmt).collect(),
                i => vec![i],
            };
            *items = std::mem::take(items).into_iter().flat_map(each).collect();
        }
    }
    #[derive(Default)]
    struct Parents(bool);
    impl Visit for Parents {
        fn visit_ident_name(&mut self, i: &ast::IdentName) {
            self.0 |= &*i.sym == "super_";
        }
    }
    let mut parents = Parents::default();
    m.visit_with(&mut parents);
    let mut calls = Calls { functions: HashSet::new(), objects: HashSet::new(), parents: parents.0 };
    for i in &m.body {
        // `import { inherits } from "node:util"`
        if let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) = i {
            let of_util = match i.src.value.as_str() {
                Some("util" | "node:util") => true,
                Some("inherits") => false,
                _ => continue,
            };
            for s in &i.specifiers {
                match s {
                    ast::ImportSpecifier::Named(n) => {
                        let name = n.imported.as_ref().map_or(n.local.sym.to_string(), |x| match x {
                            ast::ModuleExportName::Ident(i) => i.sym.to_string(),
                            ast::ModuleExportName::Str(s) => s.value.to_string_lossy().into_owned(),
                        });
                        if of_util && name == "inherits" {
                            calls.functions.insert(n.local.sym.to_string());
                        }
                    }
                    ast::ImportSpecifier::Default(d) => drop(if of_util { calls.objects.insert(d.local.sym.to_string()) } else { calls.functions.insert(d.local.sym.to_string()) }),
                    ast::ImportSpecifier::Namespace(n) => drop(of_util && calls.objects.insert(n.local.sym.to_string())),
                }
            }
        }
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in &v.decls {
            let Some(what) = d.init.as_deref().and_then(gives_inherits) else { continue };
            match &d.name {
                ast::Pat::Ident(i) => drop(if what { calls.functions.insert(i.id.sym.to_string()) } else { calls.objects.insert(i.id.sym.to_string()) }),
                ast::Pat::Object(o) if !what => calls.functions.extend(o.props.iter().filter_map(|p| match p {
                    ast::ObjectPatProp::Assign(a) if &*a.key.sym == "inherits" => Some("inherits".to_string()),
                    ast::ObjectPatProp::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("inherits") => Some(kv.value.as_ident()?.id.sym.to_string()),
                    _ => None,
                })),
                _ => {}
            }
        }
    }
    m.visit_mut_with(&mut calls);
    if parents.0 {
        parents_by_name(m);
    }
    // The package itself is not needed then.
    let mut names = HashMap::<String, usize>::new();
    struct Count<'n>(&'n mut HashMap<String, usize>);
    impl Visit for Count<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            *self.0.entry(i.sym.to_string()).or_default() += 1;
        }
    }
    m.visit_with(&mut Count(&mut names));
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        v.decls.retain(|d| !matches!((&d.name, &d.init), (ast::Pat::Ident(i), Some(e)) if gives_inherits(e) == Some(true) && names.get(&*i.id.sym) == Some(&1)));
    }
    m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.is_empty()));
}

/// `Object.assign(new Error(m), { a: 1 })` as `((e) => { e.a = 1; return e; })(new Error(m))`.
fn error_with(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Call(c) = e else { return None };
    let [to, from] = &c.args[..] else { return None };
    let (ast::Expr::New(n), ast::Expr::Object(o)) = (open(&to.expr), open(&from.expr)) else { return None };
    let error = matches!(&*n.callee, ast::Expr::Ident(i) if i.sym.ends_with("Error"));
    if !error || !super::is_member(&c.callee, "Object", "assign") || to.spread.is_some() || from.spread.is_some() {
        return None;
    }
    let span = c.span;
    let it = format!("%error{}", span.lo.0);
    let mut stmts = Vec::new();
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let (name, value) = match &**p {
            ast::Prop::Shorthand(i) => (ast::IdentName::new(i.sym.clone(), i.span), ast::Expr::Ident(i.clone())),
            ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(k), value }) => (k.clone(), (**value).clone()),
            _ => return None,
        };
        let left = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident(&it, span))), prop: ast::MemberProp::Ident(name) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
        let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) });
        stmts.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(set) }));
    }
    let mut arguments = super::nested::Arguments::default();
    o.visit_with(&mut arguments);
    let mut waits = Waits::default();
    o.visit_with(&mut waits);
    if arguments.0 || waits.0 {
        return None;
    }
    stmts.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Ident(ident(&it, span)))) }));
    let body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() });
    let f = ast::ArrowExpr { span, params: vec![ast::Pat::Ident(ident(&it, span).into())], body: Box::new(body), ..Default::default() };
    let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) });
    Some(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![to.clone()], ..Default::default() }))
}

/// `await` and `yield`, but not in functions inside.
#[derive(Default)]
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

/// `name = "E"` in a class of an error as `this.name = "E"` after `super()`:
/// all errors have the fields that the program stores in any.
pub(super) fn error_fields(c: &mut ast::Class, errors: &HashSet<String>) {
    if !matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if i.sym.ends_with("Error") || errors.contains(&*i.sym)) {
        return;
    }
    let span = c.span;
    let made = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None });
    let mut hidden = HashSet::new();
    if let Some(k) = made {
        // Its parameters and variables can hide what the values use.
        k.visit_with(&mut Bound(&mut hidden));
        let mut supers = Supers::default();
        k.body.visit_with(&mut supers);
        if supers.all == 0 || supers.all != supers.stmts {
            return;
        }
    }
    let made = made.is_some();
    let field = |m: &ast::ClassMember| match m {
        ast::ClassMember::ClassProp(p) if !p.is_static => {
            let (ast::PropName::Ident(k), Some(v)) = (&p.key, &p.value) else { return None };
            let to = ast::MemberExpr { span: p.span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: p.span })), prop: ast::MemberProp::Ident(k.clone()) };
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
            let set = ast::Expr::Assign(ast::AssignExpr { span: p.span, op: ast::AssignOp::Assign, left, right: v.clone() });
            Some(ast::Stmt::Expr(ast::ExprStmt { span: p.span, expr: Box::new(set) }))
        }
        _ => None,
    };
    let sets: Vec<ast::Stmt> = c.body.iter().filter_map(field).collect();
    let mut used = Names::default();
    sets.visit_with(&mut used);
    if sets.is_empty() || !used.0.is_disjoint(&hidden) {
        return;
    }
    c.body.retain(|m| field(m).is_none());
    if !made {
        // Another class of the program can take more.
        let rest = !matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if super::prototypes::is_error(&i.sym));
        let names: &[&str] = if rest { &["%all"] } else { &["%message", "%options"] };
        let args = names.iter().map(|n| ast::ExprOrSpread { spread: rest.then_some(span), expr: Box::new(ast::Expr::Ident(ident(n, span))) }).collect();
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Super(ast::Super { span }), args, ..Default::default() });
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call) })], ..Default::default() };
        let pat = |n: &str| {
            let name = ast::Pat::Ident(ident(n, span).into());
            if rest { ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(name), type_ann: None }) } else { name }
        };
        let params = names.iter().map(|n| ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat: pat(n) })).collect();
        let key = ast::PropName::Ident(ast::IdentName::new("constructor".into(), span));
        c.body.push(ast::ClassMember::Constructor(ast::Constructor { span, key, params, body: Some(body), ..Default::default() }));
    }
    for m in &mut c.body {
        if let ast::ClassMember::Constructor(k) = m {
            k.body.visit_mut_with(&mut AfterSuper(&sets));
        }
    }
}

fn is_super(s: &ast::Stmt) -> bool {
    matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_))))
}

/// How many calls of `super` there are, and how many of these are statements.
#[derive(Default)]
struct Supers {
    all: usize,
    stmts: usize,
}

impl Visit for Supers {
    fn visit_super(&mut self, _: &ast::Super) {
        self.all += 1;
    }
    fn visit_super_prop_expr(&mut self, p: &ast::SuperPropExpr) {
        p.prop.visit_with(self);
    }
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        self.stmts += usize::from(is_super(s));
        s.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Puts statements after each `super(...);`.
struct AfterSuper<'s>(&'s [ast::Stmt]);

impl VisitMut for AfterSuper<'_> {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        for mut s in std::mem::take(all) {
            let after = is_super(&s);
            if !after {
                s.visit_mut_with(self);
            }
            all.push(s);
            if after {
                all.extend(self.0.iter().cloned());
            }
        }
    }
    // `if (x) super(1);`
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        if is_super(s) {
            let mut stmts = vec![s.clone()];
            stmts.extend(self.0.iter().cloned());
            *s = ast::Stmt::Block(ast::BlockStmt { stmts, ..Default::default() });
            return;
        }
        s.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// The names that are declared.
struct Bound<'n>(&'n mut HashSet<String>);

impl Visit for Bound<'_> {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
}

impl VisitMut for Plain {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        error_fields(c, &self.errors);
        c.visit_mut_children_with(self);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        apart(stmts);
        proto_given(stmts);
        stmts.retain(|s| !without_effect(s) && helper(s).is_none_or(|h| h.0 != "__extends"));
        if extends_any(stmts) {
            let span = stmts[0].span();
            let thrown = super::this::call("__noExtends", Vec::new(), span);
            *stmts = vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(thrown) })];
        }
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        copies(e);
        if let Some(new) = error_with(e).or_else(|| error_called(e)).or_else(|| error_class(e)) {
            *e = new;
        }
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        f.visit_mut_children_with(self);
        self.each(&mut f.left, &mut f.body);
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        f.visit_mut_children_with(self);
        self.each(&mut f.left, &mut f.body);
    }

    /// `(function (Math, undefined) { ... })(Math)` without these parameters.
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        let ast::Expr::Fn(f) = unwrap(f) else { return };
        if super::nested::names_itself(f) {
            return;
        }
        let f = &mut *f.function;
        let mut own = super::nested::Arguments::default();
        f.body.iter().for_each(|b| b.visit_with(&mut own));
        if own.0 || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        while f.params.len() > c.args.len() && matches!(f.params.last().map(|p| &p.pat), Some(ast::Pat::Ident(i)) if &*i.id.sym == "undefined") {
            f.params.pop();
        }
        for at in (0..f.params.len().min(c.args.len())).rev() {
            let same = matches!((&f.params[at].pat, &*c.args[at].expr), (ast::Pat::Ident(p), ast::Expr::Ident(v)) if p.id.sym == v.sym && !self.assigned.contains(&*v.sym));
            if same {
                f.params.remove(at);
                c.args.remove(at);
            }
        }
    }
}

/// The helpers of `tslib` that need no code of their own here.
const TSLIB: [&str; 8] = ["__extends", "__assign", "__rest", "__awaiter", "__importDefault", "__importStar", "__exportStar", "__createBinding"];

/// `tslib_1.__awaiter` as `__awaiter`, where `tslib_1` is `require("tslib")`.
struct Tslib(String);

impl VisitMut for Tslib {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            if let (true, ast::MemberProp::Ident(p)) = (is_name(&m.obj, &self.0), &m.prop) {
                if TSLIB.contains(&&*p.sym) {
                    *e = ast::Expr::Ident(ident(&p.sym, p.span));
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
    }
}

/// Takes `const tslib_1 = require("tslib")` out, if only `TSLIB` is used.
fn tslib(m: &mut ast::Module) -> bool {
    let found = m.body.iter().enumerate().find_map(|(at, i)| {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { return None };
        let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { return None };
        required(init).filter(|s| s.value == *"tslib").map(|_| (at, i.id.sym.to_string()))
    });
    let Some((at, name)) = found else { return false };
    let item = m.body.remove(at);
    let mut new = m.clone();
    new.visit_mut_with(&mut Tslib(name.clone()));
    let mut names = Names::default();
    new.visit_with(&mut names);
    if names.0.contains(&name) {
        m.body.insert(at, item);
        return false;
    }
    *m = new;
    true
}

/// Rewrites a file of JavaScript.
/// The classes of a file that extend an error.
fn errors(m: &ast::Module) -> HashSet<String> {
    #[derive(Default)]
    struct Extends(Vec<(String, String)>);
    impl Visit for Extends {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
                self.0.push((c.ident.sym.to_string(), p.sym.to_string()));
            }
            c.visit_children_with(self);
        }
    }
    let mut extends = Extends::default();
    m.visit_with(&mut extends);
    let mut out = HashSet::new();
    loop {
        let more: Vec<String> = extends.0.iter().filter(|(c, p)| !out.contains(c) && (p.ends_with("Error") || out.contains(p))).map(|(c, _)| c.clone()).collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// `E["A"] = "a"` and `E[E["B"] = 1] = "B"`, as keys and values.
fn enum_member(s: &ast::Stmt, name: &str) -> Option<Vec<(String, ast::Expr)>> {
    let ast::Stmt::Expr(e) = s else { return None };
    let stored = |e: &ast::Expr| -> Option<(ast::Expr, ast::Expr)> {
        let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = open(e) else { return None };
        let key = match &m.prop {
            ast::MemberProp::Computed(c) => open(&c.expr).clone(),
            ast::MemberProp::Ident(i) => ast::Expr::Lit(ast::Lit::Str(i.sym.clone().into())),
            _ => return None,
        };
        is_name(&m.obj, name).then(|| (key, open(right).clone()))
    };
    let text = |e: &ast::Expr| if let ast::Expr::Lit(ast::Lit::Str(s)) = e { s.value.as_str().map(String::from) } else { None };
    let number = |e: &ast::Expr| match e {
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value),
        ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::Minus, arg, .. }) => if let ast::Expr::Lit(ast::Lit::Num(n)) = open(arg) { Some(-n.value) } else { None },
        _ => None,
    };
    let (key, value) = stored(&e.expr)?;
    if let Some(key) = text(&key) {
        return (text(&value).is_some() || number(&value).is_some()).then(|| vec![(key, value)]);
    }
    let (own, n) = stored(&key)?;
    let at = number(&n).filter(|n| n.fract() == 0.0 && n.abs() < 1e9)?;
    Some(vec![(text(&own)?, n), (format!("{}", at as i64), value)]).filter(|all| text(&all[1].1).is_some())
}

/// `(function (E) { E["A"] = "a"; ... })(E || (E = {}))`: the object that it
/// makes of `E`, and what else is given it, `exports.E`.
fn enum_object(s: &ast::Stmt, name: &str) -> Option<(ast::Expr, Option<ast::AssignTarget>)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = open(&e.expr) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let (ast::Expr::Fn(f), [given]) = (open(f), &c.args[..]) else { return None };
    let ast::Expr::Bin(ast::BinExpr { op: ast::BinaryOp::LogicalOr, left, right, .. }) = open(&given.expr) else { return None };
    let ast::Expr::Assign(a) = open(right) else { return None };
    let begins = |a: &ast::AssignExpr| {
        let own = matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if i.id.sym == *name);
        own && a.op == ast::AssignOp::Assign && matches!(open(&a.right), ast::Expr::Object(o) if o.props.is_empty())
    };
    let also = match open(&a.right) {
        _ if begins(a) => None,
        ast::Expr::Assign(b) if begins(b) && a.op == ast::AssignOp::Assign => Some(a.left.clone()),
        _ => return None,
    };
    let ([p], Some(body)) = (&f.function.params[..], &f.function.body) else { return None };
    if !is_name(left, name) || body.stmts.is_empty() {
        return None;
    }
    let inner = &p.pat.as_ident()?.id.sym;
    let mut all: Vec<(String, ast::Expr)> = Vec::new();
    for s in &body.stmts {
        for (key, value) in enum_member(s, inner)? {
            match all.iter_mut().find(|m| m.0 == key) {
                Some(m) => m.1 = value,
                None => all.push((key, value)),
            }
        }
    }
    // The order that JavaScript lists them in.
    let index = |k: &str| k.parse::<u32>().ok().filter(|n| n.to_string() == k);
    all.sort_by_key(|(k, _)| index(k).map_or((1, 0), |n| (0, n)));
    let props = all.into_iter().map(|(key, value)| {
        let key = ast::PropName::Str(ast::Str { span: value.span(), value: key.into(), raw: Some(super::js_enums::MARK.into()) });
        ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) })))
    });
    Some((ast::Expr::Object(ast::ObjectLit { span: c.span, props: props.collect() }), also))
}

/// What TypeScript makes of an `enum`, `var E; (function (E) { ... })(E || (E = {}));`:
/// an object with its members.
fn enums(m: &mut ast::Module) {
    let mut i = 0;
    while i + 1 < m.body.len() {
        let (before, after) = m.body.split_at_mut(i + 1);
        i += 1;
        let v = match &mut before[i - 1] {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => v,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => v,
            _ => continue,
        };
        let [ast::VarDeclarator { name: ast::Pat::Ident(name), init: init @ None, .. }] = &mut v.decls[..] else { continue };
        let ast::ModuleItem::Stmt(s) = &mut after[0] else { continue };
        let Some((object, also)) = enum_object(s, &name.id.sym) else { continue };
        *init = Some(Box::new(object));
        let span = s.span();
        *s = match also {
            None => ast::Stmt::Empty(ast::EmptyStmt { span }),
            Some(left) => {
                let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::Ident(name.id.clone())) };
                ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) })
            }
        };
    }
}

/// `var x = __toESM(require("m"));` of esbuild and rolldown is what TypeScript
/// writes with `__importDefault`. With a second argument, as for a file that
/// Node takes as a module, `x.default` is all of `m`.
fn to_esm(m: &mut ast::Module) -> bool {
    fn var<'d>(i: &'d mut ast::ModuleItem) -> Option<&'d mut Vec<ast::VarDeclarator>> {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i { Some(&mut v.decls) } else { None }
    }
    let named = |d: &ast::VarDeclarator, name: &str| matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == *name);
    if !m.body.iter_mut().filter_map(var).flatten().any(|d| named(d, "__toESM")) {
        return false;
    }
    let mut whole = HashSet::new();
    for d in m.body.iter_mut().filter_map(var).flatten() {
        let (ast::Pat::Ident(name), Some(init)) = (&d.name, &mut d.init) else { continue };
        let ast::Expr::Call(c) = open(init) else { continue };
        let ast::Callee::Expr(f) = &c.callee else { continue };
        if !is_name(f, "__toESM") || !c.args.first().is_some_and(|a| required(&a.expr).is_some()) {
            continue;
        }
        let mut c = c.clone();
        if c.args.len() > 1 {
            whole.insert(name.id.sym.to_string());
            *init = c.args.swap_remove(0).expr;
        } else {
            c.callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident("__importDefault", c.span))));
            **init = ast::Expr::Call(c);
        }
    }
    struct Whole(HashSet<String>);
    impl VisitMut for Whole {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            if let ast::Expr::Member(m) = e {
                if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) if &*p.sym == "default" && self.0.contains(&*i.sym)) {
                    *e = (*m.obj).clone();
                }
            }
        }
    }
    m.visit_mut_with(&mut Whole(whole));
    for helper in ["__toESM", "__copyProps"] {
        let mut names = OfModules(helper, 0, 0);
        m.visit_with(&mut names);
        if names.2 == 1 {
            m.body.iter_mut().filter_map(var).for_each(|v| v.retain(|d| !named(d, helper)));
        }
    }
    m.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.is_empty()));
    true
}

pub(super) fn rewrite(m: &mut ast::Module) {
    super::described::rewrite(m);
    let esm = to_esm(m);
    enums(m);
    inherits(m);
    super::peg::rewrite(m);
    m.visit_mut_with(&mut Captured);
    let babel = babel(m);
    let assigned = super::captures::assigned(m);
    m.visit_mut_with(&mut Plain { assigned, errors: errors(m) });
    let mut helpers: HashSet<String> = if tslib(m) { TSLIB.iter().map(|n| n.to_string()).collect() } else { HashSet::new() };
    helpers.extend(babel);
    if esm {
        helpers.insert("__importDefault".into());
    }
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(s) = i else { continue };
        if let Some((name, _)) = helper(s) {
            helpers.insert(name.to_string());
        } else if let Some(new) = universal(s) {
            *s = new;
        }
    }
    if helpers.is_empty() {
        return;
    }
    let mut calls = Calls { helpers: &helpers, modules: HashSet::new() };
    for i in &mut m.body {
        if !matches!(i, ast::ModuleItem::Stmt(s) if helper(s).is_some()) {
            i.visit_mut_with(&mut calls);
        }
    }
    let mut defaults = Defaults(calls.modules);
    if !defaults.0.is_empty() {
        m.visit_mut_with(&mut defaults);
    }
    // `__extends(B, A)` and `__exportStar(m, exports)` are known by name.
    let known = ["__extends", "__exportStar", "__createBinding"];
    let mut used = HashSet::new();
    // A helper can use another one before it.
    for i in m.body.iter().rev() {
        let mut names = Names::default();
        match i {
            ast::ModuleItem::Stmt(s) if helper(s).is_some() => {
                let (name, value) = helper(s).expect("just seen");
                if used.contains(name) && !known.contains(&name) {
                    value.visit_with(&mut names);
                }
            }
            i => i.visit_with(&mut names),
        }
        used.extend(names.0);
    }
    m.body.retain_mut(|i| {
        let ast::ModuleItem::Stmt(s) = i else { return true };
        let Some((name, value)) = helper(s) else { return true };
        if !used.contains(name) || known.contains(&name) {
            return false;
        }
        let mut value = value.clone();
        if name == "__awaiter" {
            value.visit_mut_with(&mut OwnPromise);
        }
        if name == "__generator" {
            value.visit_mut_with(&mut NoPrototype);
        }
        if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
            v.decls[0].init = Some(Box::new(value));
        }
        true
    });
}
