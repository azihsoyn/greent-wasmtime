//! What a file can write in two ways, as the way that the passes know:
//!
//! - `var f = g;` where the same function or file also has `function f() {}`.
//!   There is one variable, which has the function until then: `f = g;`.
//! - `(a.b) = c`, which is `a.b = c`.
//! - `const f = (() => {});` without the parentheses.
//! - `const { replace } = "";`, which is `const replace = "".replace;`.
//! - `var m = r.exec(s); m[1] = 5;`, where the match has to be a list that
//!   takes anything: `__matchList(r.exec(s))`.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_mut_type, Visit, VisitMut, VisitMutWith, VisitWith};

/// The variables that get a match, and those that get something at an index.
#[derive(Default)]
struct Matches {
    given: HashSet<String>,
    stored: HashSet<String>,
}

fn matches_of(e: &ast::Expr) -> bool {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = super::strip(e) else { return false };
    args.len() == 1 && matches!(super::strip(f), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "exec" | "match")))
}

impl Matches {
    fn store(&mut self, m: &ast::MemberExpr) {
        if let (ast::Expr::Ident(i), ast::MemberProp::Computed(_)) = (super::strip(&m.obj), &m.prop) {
            self.stored.insert(i.sym.to_string());
        }
    }
}

impl Visit for Matches {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.visit_children_with(self);
        if let (ast::Pat::Ident(i), Some(e)) = (&d.name, &d.init) {
            if matches_of(e) {
                self.given.insert(i.id.sym.to_string());
            }
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        a.visit_children_with(self);
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if matches_of(&a.right) => {
                self.given.insert(i.id.sym.to_string());
            }
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.store(m),
            _ => {}
        }
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        u.visit_children_with(self);
        if let ast::Expr::Member(m) = super::strip(&u.arg) {
            self.store(m);
        }
    }
}

/// Makes lists of the matches that these variables get.
struct Lists(HashSet<String>);

impl Lists {
    fn change(&self, name: &str, e: &mut Box<ast::Expr>) {
        if self.0.contains(name) && matches_of(e) {
            let span = swc_common::Spanned::span(&**e);
            **e = super::this::call("__matchList", vec![(**e).clone()], span);
        }
    }
}

impl VisitMut for Lists {
    noop_visit_mut_type!();
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let (ast::Pat::Ident(i), Some(e)) = (&d.name, &mut d.init) {
            self.change(&i.id.sym, e);
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            let name = i.id.sym.to_string();
            self.change(&name, &mut a.right);
        }
    }
}

/// The names in `const { a, b } = ""`, if that is what it is.
fn of_literal(d: &ast::VarDeclarator) -> Option<Vec<ast::VarDeclarator>> {
    let (ast::Pat::Object(o), Some(from)) = (&d.name, &d.init) else { return None };
    let simple = match super::strip(from) {
        ast::Expr::Lit(ast::Lit::Str(_) | ast::Lit::Num(_)) => true,
        ast::Expr::Array(a) => a.elems.is_empty(),
        _ => false,
    };
    if !simple {
        return None;
    }
    o.props.iter().map(|p| {
        let (key, name) = match p {
            ast::ObjectPatProp::Assign(a) if a.value.is_none() => (a.key.id.sym.clone(), ast::Pat::Ident(a.key.clone())),
            ast::ObjectPatProp::KeyValue(k) => (k.key.as_ident()?.sym.clone(), (k.value.as_ident()?.clone()).into()),
            _ => return None,
        };
        let get = ast::MemberExpr { span: d.span, obj: from.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new(key, d.span)) };
        Some(ast::VarDeclarator { span: d.span, name, init: Some(Box::new(ast::Expr::Member(get))), definite: false })
    }).collect()
}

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
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        if v.decls.iter().any(|d| of_literal(d).is_some()) {
            v.decls = std::mem::take(&mut v.decls).into_iter().flat_map(|d| of_literal(&d).unwrap_or_else(|| vec![d])).collect();
        }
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
    let mut matches = Matches::default();
    module.visit_with(&mut matches);
    let lists: HashSet<String> = matches.given.intersection(&matches.stored).cloned().collect();
    if !lists.is_empty() {
        module.visit_mut_with(&mut Lists(lists));
    }
}
