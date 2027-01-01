//! Constructors that JavaScript calls for an instance that is there already:
//!
//! ```js
//! function Index() { this.parts = [...arguments]; }
//! Index.create = function (parts) {
//!   var index = new Index();          // or `Object.create(Index.prototype)`
//!   Index.apply(index, parts);
//!   return index;
//! };
//! ```
//!
//! What the constructor does becomes a method, which both call.

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{prototypes::prototype, records::{arg, ident}, strip};

fn method(f: &str) -> String {
    format!("%init_{f}")
}

fn member(obj: ast::Expr, name: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })
}

/// The `F` in `new F(...)` and `Object.create(F.prototype)`.
fn made(e: &ast::Expr) -> Option<&str> {
    match strip(e) {
        ast::Expr::New(n) => n.callee.as_ident().map(|i| &*i.sym),
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") => match &c.args[..] {
            [a] if a.spread.is_none() => prototype(&a.expr),
            _ => None,
        },
        _ => None,
    }
}

/// The variables of a function that only ever hold an instance, with its class.
#[derive(Default)]
struct Held {
    made: HashMap<String, String>,
    /// How often each is declared or stored in.
    set: HashMap<String, usize>,
}

impl Visit for Held {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(f)) = (&d.name, d.init.as_deref().and_then(made)) {
            self.made.insert(i.id.sym.to_string(), f.to_string());
        }
        d.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.set.entry(i.id.sym.to_string()).or_default() += 1;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Changes the calls `F.call(x, ...)` and `F.apply(x, ...)`.
struct Calls<'n> {
    functions: &'n HashSet<String>,
    held: HashMap<String, String>,
    found: HashSet<String>,
}

impl Calls<'_> {
    fn within(&mut self, body: &[ast::Stmt]) -> HashMap<String, String> {
        let mut held = Held::default();
        body.visit_with(&mut held);
        let Held { made, set } = held;
        std::mem::replace(&mut self.held, made.into_iter().filter(|(x, f)| set.get(x) == Some(&1) && self.functions.contains(f)).collect())
    }
}

impl VisitMut for Calls<'_> {
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        let before = self.within(&b.stmts);
        b.visit_mut_children_with(self);
        self.held = before;
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(callee) = &mut c.callee else { return };
        let ast::Expr::Member(m) = &mut **callee else { return };
        let (ast::Expr::Ident(f), ast::MemberProp::Ident(how)) = (strip(&m.obj), &m.prop) else { return };
        let Some(ast::Expr::Ident(x)) = c.args.first().filter(|a| a.spread.is_none()).map(|a| strip(&a.expr)) else { return };
        if !matches!(&*how.sym, "call" | "apply") || self.held.get(&*x.sym).is_none_or(|of| **of != *f.sym) {
            return;
        }
        let (name, x) = (f.sym.to_string(), x.clone());
        m.obj = Box::new(member(ast::Expr::Ident(x), &method(&name), m.span));
        self.found.insert(name);
    }
}

/// `if (!(this instanceof F)) ...`, which an instance does not do.
fn guard(s: &ast::Stmt, f: &str) -> bool {
    let ast::Stmt::If(i) = s else { return false };
    let ast::Expr::Unary(u) = strip(&i.test) else { return false };
    i.alt.is_none() && u.op == ast::UnaryOp::Bang && matches!(strip(&u.arg), ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.left.is_this() && b.right.is_ident_ref_to(f))
}

fn constructors(stmts: &mut Vec<ast::Stmt>) {
    let names = |s: &ast::Stmt| match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) if !f.function.is_async && !f.function.is_generator => Some(f.ident.sym.to_string()),
        _ => None,
    };
    let functions: HashSet<String> = stmts.iter().filter_map(names).collect();
    if functions.is_empty() {
        return;
    }
    let mut calls = Calls { functions: &functions, held: HashMap::new(), found: HashSet::new() };
    calls.within(stmts);
    stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut calls));
    let found = calls.found;
    if found.is_empty() {
        return;
    }
    for s in std::mem::take(stmts) {
        let name = names(&s).filter(|n| found.contains(n));
        let (Some(name), ast::Stmt::Decl(ast::Decl::Fn(mut f))) = (name, s.clone()) else {
            stmts.push(s);
            continue;
        };
        let span = f.function.span;
        let Some(body) = &mut f.function.body else { continue };
        let (guards, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut body.stmts).into_iter().partition(|s| guard(s, &name));
        let mut does = f.function.clone();
        does.body.as_mut().expect("it has one").stmts = rest;
        let on = member(ast::Expr::This(ast::ThisExpr { span }), &method(&name), span);
        let params: Option<Vec<ast::Expr>> = f.function.params.iter().map(|p| p.pat.as_ident().map(|i| ast::Expr::Ident(i.id.clone()))).collect();
        let mut asks = Arguments(false);
        does.body.visit_with(&mut asks);
        // With `arguments` only where something needs them, or their number.
        let (callee, args) = match params.filter(|_| !asks.0) {
            Some(params) => (on, params.into_iter().map(arg).collect()),
            None => (member(on, "apply", span), vec![arg(ast::Expr::This(ast::ThisExpr { span })), arg(ident("arguments", span))]),
        };
        let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() };
        let statement = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
        let body = f.function.body.as_mut().expect("it has one");
        body.stmts = guards;
        body.stmts.push(statement(ast::Expr::Call(call)));
        let ast::Expr::Member(to) = member(member(ident(&name, span), "prototype", span), &method(&name), span) else { unreachable!() };
        let set = ast::AssignExpr {
            span,
            op: ast::AssignOp::Assign,
            left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)),
            right: Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function: does })),
        };
        stmts.push(ast::Stmt::Decl(ast::Decl::Fn(f)));
        stmts.push(statement(ast::Expr::Assign(set)));
    }
}

struct Arguments(bool);

impl Visit for Arguments {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
}

struct Lists;

impl VisitMut for Lists {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        constructors(stmts);
        stmts.visit_mut_children_with(self);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let (ast::Callee::Expr(f), Some(a)) = (&c.callee, c.args.first()) {
                self.0 |= matches!((&**f, strip(&a.expr)), (ast::Expr::Member(m), ast::Expr::Ident(_)) if m.obj.is_ident() && matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "call" | "apply")));
            }
            c.visit_children_with(self);
        }
    }
    let mut asks = Asks(false);
    m.visit_with(&mut asks);
    if !asks.0 {
        return;
    }
    // The statements between `import` and `export`.
    let mut out = Vec::new();
    let mut stmts = Vec::new();
    for i in std::mem::take(&mut m.body) {
        match i {
            ast::ModuleItem::Stmt(s) => stmts.push(s),
            i => {
                Lists.visit_mut_stmts(&mut stmts);
                out.extend(stmts.drain(..).map(ast::ModuleItem::Stmt));
                let mut i = i;
                i.visit_mut_with(&mut Lists);
                out.push(i);
            }
        }
    }
    Lists.visit_mut_stmts(&mut stmts);
    out.extend(stmts.into_iter().map(ast::ModuleItem::Stmt));
    m.body = out;
}
