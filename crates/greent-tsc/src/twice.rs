//! What a file can write in two ways, as the way that the passes know:
//!
//! - `var f = g;` where the same function or file also has `function f() {}`.
//!   There is one variable, which has the function until then: `f = g;`.
//! - `(a.b) = c`, which is `a.b = c`.
//! - `const f = (() => {});` without the parentheses.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_mut_type, VisitMut, VisitMutWith};

struct Targets;

impl VisitMut for Targets {
    noop_visit_mut_type!();
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        t.visit_mut_children_with(self);
        let ast::SimpleAssignTarget::Paren(p) = t else { return };
        let to = match super::strip(&p.expr) {
            ast::Expr::Ident(i) => ast::SimpleAssignTarget::Ident(i.clone().into()),
            ast::Expr::Member(m) => ast::SimpleAssignTarget::Member(m.clone()),
            _ => return,
        };
        *t = to;
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let Some(e) = &mut d.init {
            if e.is_paren() && matches!(super::strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
                *e = Box::new(super::strip(e).clone());
            }
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        if let Some(b) = &mut f.body {
            one(&mut b.stmts);
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        one(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
}

/// Changes the `var`s of one function.
struct Vars(HashSet<String>);

impl VisitMut for Vars {
    noop_visit_mut_type!();
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_getter_prop(&mut self, _: &mut ast::GetterProp) {}
    fn visit_mut_setter_prop(&mut self, _: &mut ast::SetterProp) {}
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let again = |d: &ast::VarDeclarator| matches!(&d.name, ast::Pat::Ident(i) if self.0.contains(&*i.id.sym));
        if !stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind == ast::VarDeclKind::Var && v.decls.iter().any(again))) {
            return;
        }
        for s in std::mem::take(stmts) {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else {
                stmts.push(s);
                continue;
            };
            if v.kind != ast::VarDeclKind::Var || !v.decls.iter().any(again) {
                stmts.push(ast::Stmt::Decl(ast::Decl::Var(v)));
                continue;
            }
            for d in v.decls.iter().cloned() {
                let (span, other) = (d.span, !again(&d));
                match (d.name, d.init) {
                    (name, init) if other => {
                        let d = ast::VarDeclarator { span, name, init, definite: false };
                        stmts.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { decls: vec![d], ..(*v).clone() }))));
                    }
                    (ast::Pat::Ident(i), Some(right)) => {
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i));
                        let store = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right });
                        stmts.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(store) }));
                    }
                    _ => {}
                }
            }
        }
    }
}

fn functions<'s>(stmts: impl Iterator<Item = &'s ast::Stmt>) -> HashSet<String> {
    stmts.filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f.ident.sym.to_string()) } else { None }).collect()
}

fn one(stmts: &mut Vec<ast::Stmt>) {
    let names = functions(stmts.iter());
    if !names.is_empty() {
        stmts.visit_mut_with(&mut Vars(names));
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    if module.body.iter().all(|i| matches!(i, ast::ModuleItem::Stmt(_))) {
        let mut stmts: Vec<ast::Stmt> = std::mem::take(&mut module.body).into_iter().filter_map(|i| i.stmt()).collect();
        one(&mut stmts);
        module.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
    }
    module.visit_mut_with(&mut Targets);
}
