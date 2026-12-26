//! Proxies, `Object.create`, `Object.defineProperty` and prototypes as values
//! in JavaScript. Their code is in `reflect.ts`. Only a program that uses one
//! gets it, with the lines of `library.ts` that start with `//%p `.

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

#[derive(Default)]
struct Uses {
    any: bool,
    creates: bool,
}

impl Visit for Uses {
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.any |= matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Proxy");
        n.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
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

/// Whether the program needs the code of `reflect.ts`. Its prototypes become
/// calls.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) -> bool {
    let mut uses = Uses::default();
    files.iter().for_each(|f| f.visit_with(&mut uses));
    if !uses.any && !uses.creates {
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
        if name.starts_with("__define") {
            let ty = self.aside(func, &c.args[0].expr)?.0;
            let ty = self.non_nullish(ty);
            if matches!(ty, Ty::Obj(_)) && self.record_value(ty).is_none() && !self.is_unknown(ty) {
                return self.err(c.span, "properties can only be defined on object literals yet");
            }
        }
        let mut args: Vec<ast::Expr> = c.args.iter().map(|a| (*a.expr).clone()).collect();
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
