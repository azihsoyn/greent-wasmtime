//! Forms of Node's modules that need more than a function: a class as what
//! `assert.throws(f, TypeError)` expects, and `process.hrtime.bigint()`.

use std::collections::HashSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::{arg, ident};

struct Forms {
    /// What the file calls `node:assert`, and its `throws` and `rejects`.
    asserts: HashSet<String>,
    checks: HashSet<String>,
    /// Its classes.
    classes: HashSet<String>,
}

fn member_of<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::Expr> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(e) else { return None };
    (&*p.sym == name).then_some(&**obj)
}

/// `new __Thrown("C", (e: unknown) => e instanceof C)`
fn is_of(class: &ast::Expr, span: Span) -> ast::Expr {
    let ty = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword }));
    let mut name: ast::BindingIdent = ast::Ident::new_no_ctxt("%thrown".into(), span).into();
    name.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: ty }));
    let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(ident("%thrown", span)), right: Box::new(class.clone()) });
    let test = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(name)], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(test))), ..Default::default() });
    let name = class.as_ident().map_or(String::new(), |i| i.sym.to_string());
    let name = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.as_str().into(), raw: None }));
    ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident("__Thrown", span)), args: Some(vec![arg(name), arg(test)]), ..Default::default() })
}

impl VisitMut for Forms {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(callee) = &c.callee else { return };
        if c.args.is_empty() && member_of(callee, "bigint").and_then(|h| member_of(h, "hrtime")).is_some_and(|p| matches!(p, ast::Expr::Ident(i) if &*i.sym == "process")) {
            let span = c.span;
            let call = |f: ast::Expr, args| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
            let of = |o: &str, p: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(o, span)), prop: ast::MemberProp::Ident(ast::IdentName::new(p.into(), span)) });
            let million = Box::new(ast::Expr::Lit(ast::Lit::Num(1e6.into())));
            let ns = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::Mul, left: Box::new(call(of("performance", "now"), Vec::new())), right: million });
            *e = call(ident("BigInt", span), vec![arg(call(of("Math", "trunc"), vec![arg(ns)]))]);
            return;
        }
        let checks = match &**callee {
            ast::Expr::Ident(i) => self.checks.contains(&*i.sym),
            f => ["throws", "rejects"].iter().any(|n| member_of(f, n).is_some_and(|o| {
                let o = member_of(o, "strict").unwrap_or(o);
                matches!(o, ast::Expr::Ident(i) if self.asserts.contains(&*i.sym))
            })),
        };
        if !checks {
            return;
        }
        let Some(want) = c.args.get_mut(1).filter(|a| a.spread.is_none()) else { return };
        let class = matches!(&*want.expr, ast::Expr::Ident(i) if self.classes.contains(&*i.sym) || i.sym.ends_with("Error") && super::known::is_function(&i.sym));
        if class {
            *want.expr = is_of(&want.expr, want.expr.span());
        }
    }
}

/// For a file of TypeScript.
pub(super) fn rewrite(m: &mut ast::Module) {
    let (mut asserts, mut checks, mut classes) = (HashSet::new(), HashSet::new(), HashSet::new());
    for i in &m.body {
        let d = match i {
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => {
                let of_assert = matches!(&*i.src.value.to_string_lossy(), "assert" | "node:assert" | "assert/strict" | "node:assert/strict");
                for s in &i.specifiers {
                    let name = s.local().sym.to_string();
                    match s {
                        ast::ImportSpecifier::Named(n) => {
                            let from = match &n.imported {
                                Some(ast::ModuleExportName::Ident(i)) => i.sym.to_string(),
                                Some(ast::ModuleExportName::Str(s)) => s.value.to_string_lossy().into_owned(),
                                None => name.clone(),
                            };
                            if of_assert && matches!(&*from, "throws" | "rejects") {
                                checks.insert(name);
                            } else if of_assert && matches!(&*from, "strict" | "default" | "ok") {
                                asserts.insert(name);
                            } else if from.ends_with("Error") {
                                classes.insert(name);
                            }
                        }
                        _ if of_assert => {
                            asserts.insert(name);
                        }
                        _ => {}
                    }
                }
                continue;
            }
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            _ => continue,
        };
        if let ast::Decl::Class(c) = d {
            classes.insert(c.ident.sym.to_string());
        }
    }
    m.visit_mut_with(&mut Forms { asserts, checks, classes });
}
