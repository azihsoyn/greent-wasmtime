//! `arguments` in TypeScript, as a rest parameter:
//!
//! ```ts
//! function f(a: number) { return g.apply(null, arguments); }
//! // function f(a: number, ...%arguments: any[]) { return g.apply(null, [a, ...%arguments]); }
//! ```
//!
//! `arguments[0]` is `a` then, and `arguments[1]` is `%arguments[0]`. What a
//! function that has parameters which can be left out was given cannot be told,
//! apart from what comes after them.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;
use super::strip;

const REST: &str = "%arguments";

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Functions);
}

/// The uses of `arguments` in a function, and what it stores in.
#[derive(Default)]
struct Uses {
    any: bool,
    /// Its names that get another value.
    stored: HashSet<String>,
}

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.any |= &*i.sym == "arguments";
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Ident(i) = t {
            self.stored.insert(i.id.sym.to_string());
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Ident(i) = strip(&u.arg) {
            self.stored.insert(i.sym.to_string());
        }
        u.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Puts the parameters for `arguments`.
struct Put {
    /// Those before the rest parameter, if each has a name and keeps its value.
    names: Option<Vec<String>>,
    /// How many there are.
    n: usize,
    /// Whether all of them are always given.
    all: bool,
    /// Whether something was left.
    left: bool,
}

fn at(span: Span, i: usize) -> ast::Expr {
    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::library::number(i as f64, span)) });
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(REST, span)), prop })
}

impl VisitMut for Put {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            if matches!(strip(&m.obj), ast::Expr::Ident(i) if &*i.sym == "arguments") {
                if let ast::MemberProp::Computed(k) = &m.prop {
                    if let ast::Expr::Lit(ast::Lit::Num(k)) = strip(&k.expr) {
                        let (k, span) = (k.value as usize, m.span);
                        match self.n.checked_sub(k + 1) {
                            None => {
                                *e = at(span, k - self.n);
                                return;
                            }
                            Some(_) => {
                                if let Some(names) = &self.names {
                                    *e = ident(&names[k], span);
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
        if let ast::Expr::Ident(i) = e {
            if &*i.sym != "arguments" {
                return;
            }
            let span = i.span;
            if self.n == 0 {
                *e = ident(REST, span);
            } else if let (Some(names), true) = (&self.names, self.all) {
                let one = |spread: Option<Span>, n: &str| Some(ast::ExprOrSpread { spread, expr: Box::new(ident(n, span)) });
                let elems = names.iter().map(|n| one(None, n)).chain([one(Some(span), REST)]).collect();
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                let type_ann = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: Box::new(any) }));
                let expr = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Array(ast::ArrayLit { span, elems })), type_ann }));
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr });
            } else {
                self.left = true;
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Functions;

impl VisitMut for Functions {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        if let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), type_params: None }) = t {
            if &*i.sym == "IArguments" {
                let (span, kind) = (*span, ast::TsKeywordTypeKind::TsAnyKeyword);
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind });
                *t = ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: Box::new(any) });
            }
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let Some(body) = &f.body else { return };
        let mut uses = Uses::default();
        body.visit_with(&mut uses);
        if !uses.any || f.params.last().is_some_and(|p| p.pat.is_rest()) {
            return;
        }
        let own: Vec<&ast::Pat> = f.params.iter().map(|p| &p.pat).filter(|p| !matches!(p, ast::Pat::Ident(b) if &*b.id.sym == "this")).collect();
        let name = |p: &&ast::Pat| match p {
            ast::Pat::Ident(b) if !uses.stored.contains(&*b.id.sym) => Some(b.id.sym.to_string()),
            _ => None,
        };
        let names = own.iter().map(name).collect();
        let all = own.iter().all(|p| matches!(p, ast::Pat::Ident(b) if !b.id.optional));
        let mut put = Put { names, n: own.len(), all, left: false };
        let mut body = body.clone();
        body.visit_mut_with(&mut put);
        if put.left {
            return;
        }
        f.body = Some(body);
        let span = f.span;
        let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
        let type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: Box::new(any) })) }));
        let arg = Box::new(ast::Pat::Ident(ast::Ident::new_no_ctxt(REST.into(), span).into()));
        f.params.push(ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg, type_ann }) });
    }
}
