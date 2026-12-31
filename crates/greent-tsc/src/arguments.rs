//! `arguments` in JavaScript, which is a list like those of a rest parameter
//! (`untyped::with_arguments`), but no array: `Array.isArray(arguments)` is
//! false, and `console.log` and JSON show an object.
//!
//! A function that lets it out marks it: `__markArguments(arguments)`. Where
//! the program asks for an array it asks for the mark, too. Neither is there
//! if no function lets it out, or if nothing asks.

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{is_member, records::ident, strip, this::call};

/// `function f(a, { of = this } = {}) { ... }` as
/// `function f(a, %given1 = undefined) { var { of = this } = %given1 === undefined ? {} : %given1; ... }`:
/// only the body of a function that is no method has a `this`, and
/// `arguments` is only looked for there.
pub(super) fn defaults(m: &mut ast::Module) {
    m.visit_mut_with(&mut Defaults);
}

struct Defaults;

#[derive(Default)]
struct InParams {
    this: bool,
    arguments: bool,
}

impl Visit for InParams {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.arguments |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

impl Defaults {
    fn function(&self, f: &mut ast::Function, method: bool) {
        let asks = |p: &ast::Param| {
            let mut found = InParams::default();
            p.pat.visit_with(&mut found);
            found.arguments || found.this && !method
        };
        let Some(first) = f.params.iter().position(asks) else { return };
        let Some(body) = f.body.as_mut().filter(|_| !f.params.iter().any(|p| p.pat.is_rest())) else { return };
        let mut decls = Vec::new();
        for (i, p) in f.params.iter_mut().enumerate().skip(first) {
            let span = p.pat.span();
            let given = ast::Ident::new_no_ctxt(format!("%given{i}").into(), Span::new(span.lo, span.lo));
            let read = || Box::new(ast::Expr::Ident(given.clone()));
            let undefined = || Box::new(ident("undefined", span));
            let of = std::mem::replace(&mut p.pat, ast::Pat::Ident(given.clone().into()));
            let (name, init) = match of {
                ast::Pat::Assign(a) => {
                    // One with a value of its own does not count for `f.length`.
                    p.pat = ast::Pat::Assign(ast::AssignPat { span, left: Box::new(ast::Pat::Ident(given.clone().into())), right: undefined() });
                    let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: read(), right: undefined() }));
                    (*a.left, Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons: a.right, alt: read() })))
                }
                of => (of, read()),
            };
            decls.push(ast::VarDeclarator { span, name, init: Some(init), definite: false });
        }
        let at = body.stmts.iter().take_while(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).count();
        let v = ast::VarDecl { span: body.span, kind: ast::VarDeclKind::Var, decls, ..Default::default() };
        body.stmts.insert(at, ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
    }
}

/// Those of `Date` that take one number and no more.
const OF_DATE: [&str; 5] = ["setTime", "setDate", "setMilliseconds", "setUTCDate", "setUTCMilliseconds"];

/// `arguments` as `[x]`.
struct AsList(ast::Ident);

impl VisitMut for AsList {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if is_arguments(e) {
            let elems = vec![Some(ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Ident(self.0.clone())) })];
            *e = ast::Expr::Array(ast::ArrayLit { span: e.span(), elems });
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

impl VisitMut for Defaults {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        // A method that overrides one of `Date` has the parameters of that.
        if c.super_class.as_deref().is_some_and(|p| strip(p).is_ident_ref_to("Date")) {
            for m in &mut c.body {
                let ast::ClassMember::Method(m) = m else { continue };
                if m.is_static || !super::objects::prop_name(&m.key).is_some_and(|n| OF_DATE.contains(&&*n)) {
                    continue;
                }
                if let ([ast::Param { pat: ast::Pat::Ident(x), .. }], Some(b)) = (&m.function.params[..], &mut m.function.body) {
                    b.visit_mut_children_with(&mut AsList(x.id.clone()));
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.visit_mut_children_with(self);
        self.function(&mut f.function, false);
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        f.visit_mut_children_with(self);
        self.function(&mut f.function, false);
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.visit_mut_children_with(self);
        self.function(&mut m.function, true);
    }
    fn visit_mut_method_prop(&mut self, m: &mut ast::MethodProp) {
        m.visit_mut_children_with(self);
        self.function(&mut m.function, true);
    }
}

/// The methods of arrays that only read the elements of what `call` gives them.
const READS: [&str; 16] = ["slice", "map", "forEach", "concat", "join", "push", "reduce", "some", "every", "filter", "indexOf", "includes", "splice", "shift", "unshift", "pop"];

fn is_arguments(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "arguments")
}

/// `f` and `name` in `x.f.name(...)` and `f.name(...)`.
fn through(c: &ast::CallExpr) -> Option<(&str, &str)> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(name), .. }) = strip(f) else { return None };
    match strip(obj) {
        ast::Expr::Ident(f) => Some((&f.sym, &name.sym)),
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(f), .. }) => Some((&f.sym, &name.sym)),
        _ => None,
    }
}

/// Whether a function lets its `arguments` out, and whether that already asks.
#[derive(Default)]
struct Out {
    out: bool,
    asks: bool,
}

impl Visit for Out {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.out |= &*i.sym == "arguments";
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if is_arguments(&m.obj) {
            m.prop.visit_with(self);
        } else {
            m.visit_children_with(self);
        }
    }
    fn visit_expr_or_spread(&mut self, a: &ast::ExprOrSpread) {
        if a.spread.is_none() || !is_arguments(&a.expr) {
            a.visit_children_with(self);
        }
    }
    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        f.left.visit_with(self);
        f.body.visit_with(self);
        if !is_arguments(&f.right) {
            f.right.visit_with(self);
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.callee.visit_with(self);
        let read = match through(c) {
            Some((_, "apply")) => Some(1),
            Some((f, "call")) if READS.contains(&f) => Some(0),
            Some(("Array", "from" | "isArray")) => Some(0),
            _ => None,
        };
        for (i, a) in c.args.iter().enumerate() {
            if read != Some(i) || !is_arguments(&a.expr) {
                a.visit_with(self);
                self.asks |= is_arguments(&a.expr) && matches!(through(c), Some(("console" | "JSON" | "util", _)));
            }
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Whether the program has such a function, and whether it asks.
#[derive(Default)]
struct Find {
    out: bool,
    asks: bool,
}

impl Visit for Find {
    fn visit_function(&mut self, f: &ast::Function) {
        let mut own = Out::default();
        f.body.visit_children_with(&mut own);
        self.out |= own.out;
        self.asks |= own.asks;
        f.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.asks |= matches!((strip(&m.obj), &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Array" && &*p.sym == "isArray");
        m.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.asks |= matches!(through(c), Some((f, "call")) if f.to_lowercase().contains("tostring"));
        c.visit_children_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        self.asks |= b.op == ast::BinaryOp::InstanceOf && matches!(strip(&b.right), ast::Expr::Ident(i) if &*i.sym == "Array");
        b.visit_children_with(self);
    }
}

struct Mark;

impl VisitMut for Mark {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let mut own = Out::default();
        f.body.visit_children_with(&mut own);
        f.visit_mut_children_with(self);
        if let (true, Some(b)) = (own.out, &mut f.body) {
            let span = Span::new(b.span.lo, b.span.lo);
            let at = b.stmts.iter().take_while(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).count();
            b.stmts.insert(at, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call("__markArguments", vec![ident("arguments", span)], span)) }));
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let (x, array) = match &*e {
            ast::Expr::Call(c) if is_member(&c.callee, "Array", "isArray") && c.args.len() == 1 && c.args[0].spread.is_none() => (&c.args[0].expr, true),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && matches!(strip(&b.right), ast::Expr::Ident(i) if &*i.sym == "Array") => (&b.left, false),
            ast::Expr::Member(m) if matches!((strip(&m.obj), &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Array" && &*p.sym == "isArray") => {
                *e = ident("__isRealArray", span);
                return;
            }
            _ => return,
        };
        if strip(x).is_ident() {
            // The type of the variable is still that of an array after it.
            let marked = call("__isArguments", vec![(**x).clone()], span);
            let not = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(marked) });
            let both = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalAnd, left: Box::new(e.clone()), right: Box::new(not) });
            *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(both) });
        } else if array {
            *e = call("__isRealArray", vec![(**x).clone()], span);
        }
    }
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        // `Array.isArray` in `Array.isArray(x)` stays.
        if !is_member(c, "Array", "isArray") {
            c.visit_mut_children_with(self);
        }
    }
}

/// Questions about `arguments` itself.
struct Direct;

impl VisitMut for Direct {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        match e {
            ast::Expr::Call(c) if is_member(&c.callee, "Array", "isArray") && matches!(&c.args[..], [a] if is_arguments(&a.expr)) => *e = super::known::boolean(false, span),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && is_arguments(&b.left) && matches!(strip(&b.right), ast::Expr::Ident(i) if &*i.sym == "Array") => *e = super::known::boolean(false, span),
            ast::Expr::Call(c) if is_member(&c.callee, "JSON", "stringify") && c.args.first().is_some_and(|a| is_arguments(&a.expr)) => {
                let given = &mut c.args[0].expr;
                **given = call("__argumentsRecord", vec![(**given).clone()], span);
            }
            // `if (arguments.slice)`
            ast::Expr::Member(m) if is_arguments(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if READS.contains(&&*p.sym)) => *e = ident("undefined", span),
            _ => {}
        }
    }
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(f) if f.is_member() => f.visit_mut_children_with(self),
            c => c.visit_mut_children_with(self),
        }
    }
}

/// Marks them. Whether there are any.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) -> bool {
    if super::undeclared::declared(files).contains("Array") {
        return false;
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Direct));
    let mut find = Find::default();
    files.iter().for_each(|f| f.visit_with(&mut find));
    if !find.out || !find.asks {
        return false;
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Mark));
    true
}

/// Whether `rewrite` marked some.
pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    struct Any(bool);
    impl Visit for Any {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 |= matches!(&*i.sym, "__markArguments" | "__argumentsRecord");
        }
    }
    let mut any = Any(false);
    files.iter().for_each(|f| f.visit_with(&mut any));
    any.0
}
