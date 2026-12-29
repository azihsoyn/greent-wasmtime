//! Newer functions of typed arrays, which libraries look for before they use
//! them: `typeof (Uint8Array as any).fromHex === "function"`.

use std::collections::HashSet;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

struct Asked<'n>(&'n HashSet<String>);

impl Asked<'_> {
    /// The class that `e` names, also as `any`.
    fn class<'e>(&self, e: &'e ast::Expr) -> Option<&'e ast::Ident> {
        let i = match super::strip(e) {
            ast::Expr::Ident(i) => i,
            ast::Expr::TsAs(a) => return self.class(&a.expr),
            _ => return None,
        };
        (super::typed::names().any(|n| *n == *i.sym) && !self.0.contains(&*i.sym)).then_some(i)
    }

    /// Whether `e` makes one: `new Uint8Array(1)`, `Uint8Array.from([])`.
    fn made(&self, e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::TsAs(a) => self.made(&a.expr),
            ast::Expr::New(n) => self.class(&n.callee).is_some_and(|c| &*c.sym == "Uint8Array"),
            ast::Expr::Call(c) => {
                let ast::Callee::Expr(f) = &c.callee else { return false };
                matches!(super::strip(f), ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&*p.sym, "from" | "of") && self.class(obj).is_some_and(|c| &*c.sym == "Uint8Array"))
            }
            _ => false,
        }
    }
}

impl VisitMut for Asked<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::TypeOf, arg, .. }) = e {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(arg) {
                let there = match &*p.sym {
                    "fromHex" | "fromBase64" => self.class(obj).is_some_and(|c| &*c.sym == "Uint8Array"),
                    "toHex" | "toBase64" => self.made(obj),
                    // `typeof "".isWellFormed`
                    "isWellFormed" | "toWellFormed" => matches!(super::strip(obj), ast::Expr::Lit(ast::Lit::Str(_))) || matches!(super::strip(obj), ast::Expr::TsAs(a) if matches!(super::strip(&a.expr), ast::Expr::Lit(ast::Lit::Str(_)))),
                    _ => false,
                };
                if there {
                    *e = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: e.span(), value: "function".into(), raw: None }));
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
    }

    // `const f: F = (() => native ? (s) => s.a() : other)()`: what the
    // function around gives is an `F`.
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }), Some(ast::Expr::Call(c))) = (&d.name, d.init.as_deref_mut()) {
            if let (true, ast::Callee::Expr(f)) = (c.args.is_empty(), &mut c.callee) {
                let mut f = &mut **f;
                while let ast::Expr::Paren(p) = f {
                    f = &mut p.expr;
                }
                if let ast::Expr::Arrow(a) = f {
                    if a.return_type.is_none() && a.params.is_empty() && !a.is_async && !a.is_generator {
                        a.return_type = Some(t.clone());
                    }
                }
            }
        }
        d.visit_mut_children_with(self);
    }

    // `function (this: ThisParameterType<F>, ...a: Parameters<F>)`: function
    // values have no `this` here.
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        struct None;
        impl VisitMut for None {
            fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
                if e.is_this() {
                    *e = super::records::ident("undefined", e.span());
                }
                e.visit_mut_children_with(self);
            }
            fn visit_mut_function(&mut self, _: &mut ast::Function) {}
            fn visit_mut_class(&mut self, _: &mut ast::Class) {}
        }
        let of_other = |t: &ast::TsTypeAnn| matches!(&*t.type_ann, ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if &*i.sym == "ThisParameterType");
        if f.this_param.as_ref().is_some_and(|p| p.type_ann.as_deref().is_some_and(of_other)) {
            f.this_param = Option::None;
            f.body.visit_mut_with(&mut None);
        }
        f.visit_mut_children_with(self);
    }

    // `(Uint8Array as any).fromHex(s)`
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "from" | "of" | "fromHex" | "fromBase64")) {
            if let Some(c) = self.class(&m.obj).cloned() {
                m.obj = Box::new(ast::Expr::Ident(c));
            }
        }
        m.visit_mut_children_with(self);
    }
}

/// Rewrites them in a file that declares `own`.
pub(super) fn rewrite(m: &mut ast::Module, own: &HashSet<String>) {
    m.visit_mut_with(&mut Asked(own));
}
