//! `new String(x)`, `new Number(x)` and `new Boolean(x)` in JavaScript:
//! objects of `__Wrapped` in `library.ts`, and `x instanceof String`, which
//! asks for one. The library has the class only if the program makes some.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::text, strip, this};

fn class<'e>(e: &'e ast::Expr, own: &HashSet<String>) -> Option<&'e str> {
    let ast::Expr::Ident(i) = strip(e) else { return None };
    (matches!(&*i.sym, "String" | "Number" | "Boolean") && !own.contains(&*i.sym)).then_some(&*i.sym)
}

struct Made(HashSet<String>);

impl Made {
    /// `x` in `Object(x)`.
    fn object<'e>(&self, e: &'e ast::Expr) -> Option<&'e ast::Expr> {
        match strip(e) {
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("Object")) && !self.0.contains("Object") => match &c.args[..] {
                [x] if x.spread.is_none() => Some(&x.expr),
                _ => None,
            },
            _ => None,
        }
    }

    /// With `const o = Object(x)`, `o === x` asks whether `x` is an object, and
    /// `k in o` is possible for a string.
    fn compared(&self, b: &mut ast::FunctionBody) {
        struct Vars<'m>(&'m Made, Vec<(String, String)>);
        impl Visit for Vars<'_> {
            fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
                if let (ast::Pat::Ident(o), Some(ast::Expr::Ident(x))) = (&d.name, d.init.as_deref().and_then(|e| self.0.object(e)).map(strip)) {
                    self.1.push((o.id.sym.to_string(), x.sym.to_string()));
                }
                d.visit_children_with(self);
            }
            fn visit_function(&mut self, _: &ast::Function) {}
            fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
            fn visit_class(&mut self, _: &ast::Class) {}
        }
        struct Uses(Vec<(String, String)>);
        impl VisitMut for Uses {
            fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
                e.visit_mut_children_with(self);
                let ast::Expr::Bin(b) = e else { return };
                let of = |e: &ast::Expr| strip(e).as_ident().and_then(|i| self.0.iter().find(|v| *v.0 == *i.sym)).cloned();
                let span = b.span;
                let object = |x: &str| Box::new(this::call("Object", vec![super::records::ident(x, span)], span));
                match b.op {
                    ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq => {
                        if let Some((_, x)) = of(&b.left).filter(|v| b.right.is_ident_ref_to(&*v.1)) {
                            b.left = object(&x);
                        } else if let Some((_, x)) = of(&b.right).filter(|v| b.left.is_ident_ref_to(&*v.1)) {
                            b.right = object(&x);
                        }
                    }
                    ast::BinaryOp::In if of(&b.right).is_some() => {
                        let kind = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: b.right.clone() });
                        let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(kind), right: Box::new(text("string", span)) });
                        let cons = Box::new(this::call("__inText", vec![(*b.right).clone(), (*b.left).clone()], span));
                        let is = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons, alt: Box::new(e.clone()) });
                        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(is) });
                    }
                    _ => {}
                }
            }
        }
        let mut vars = Vars(self, Vec::new());
        b.visit_children_with(&mut vars);
        let mut found = vars.1;
        if found.is_empty() {
            return;
        }
        let stored = super::modules::assigned(&b.stmts);
        found.retain(|(o, x)| !stored.contains(o) && !stored.contains(x));
        b.visit_mut_children_with(&mut Uses(found));
    }
}

/// `f.call(x)` where `f` is the `valueOf` of a symbol, by its name.
fn of_symbol(e: &ast::Expr) -> bool {
    let ast::Expr::Call(c) = strip(e) else { return false };
    let ast::Callee::Expr(f) = &c.callee else { return false };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(f) else { return false };
    let name = match strip(obj) {
        ast::Expr::Ident(i) => i.sym.to_lowercase(),
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => p.sym.to_lowercase(),
        _ => return false,
    };
    &*p.sym == "call" && c.args.len() == 1 && name.ends_with("valueof")
}

impl VisitMut for Made {
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        self.compared(b);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let new = match &*e {
            ast::Expr::New(n) => class(&n.callee, &self.0).map(|c| {
                let given = n.args.iter().flatten().next();
                if given.is_some_and(|a| a.spread.is_some()) {
                    return None;
                }
                let value = match (given, c) {
                    (Some(a), _) => this::call(c, vec![(*a.expr).clone()], n.span),
                    (None, "String") => text("", n.span),
                    (None, "Number") => ast::Expr::Lit(ast::Lit::Num(ast::Number { span: n.span, value: 0.0, raw: None })),
                    (None, _) => super::known::boolean(false, n.span),
                };
                Some(this::call("__wrapped", vec![value], n.span))
            }).flatten(),
            // `Object(symbolValueOf.call(x))`, as functions that copy a symbol have it.
            ast::Expr::Call(c) if self.object(e).is_some_and(of_symbol) => Some(this::call("__objectOf", vec![(*c.args[0].expr).clone()], c.span)),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf => class(&b.right, &self.0).map(|c| this::call("__isWrapped", vec![(*b.left).clone(), text(&c.to_lowercase(), b.span)], b.span)),
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let own = super::undeclared::declared_in(m);
    m.visit_mut_with(&mut Made(own));
}

fn calls<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::CallExpr> {
    let ast::Expr::Call(c) = e else { return None };
    matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to(name)).then_some(c)
}

#[derive(Default)]
struct Any(bool);

impl Visit for Any {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.0 |= calls(e, "__wrapped").is_some() || calls(e, "__objectOf").is_some();
        e.visit_children_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.0 |= matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if i.sym.starts_with("__Wrapped"));
        c.visit_children_with(self);
    }
}

struct Never;

impl VisitMut for Never {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let Some(c) = calls(e, "__isWrapped") else { return };
        let no = Box::new(super::known::boolean(false, c.span));
        let both = ast::Expr::Seq(ast::SeqExpr { span: c.span, exprs: vec![c.args[0].expr.clone(), no] });
        *e = ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(both) });
    }
}

/// Whether the program makes such objects. If not, nothing is one.
pub(super) fn any(files: &mut [Vec<ast::Stmt>]) -> bool {
    let mut any = Any::default();
    files.iter().for_each(|f| f.visit_with(&mut any));
    if !any.0 {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Never));
    }
    any.0
}
