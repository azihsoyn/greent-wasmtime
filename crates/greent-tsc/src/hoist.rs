//! Functions declared in blocks of scripts. JavaScript that is not strict
//! gives such a function to the whole function around it, from when the block
//! is entered. If something outside of the block uses the name,
//! `if (x) { function f() {} }` becomes `var f; if (x) { f = function f() {}; }`.

use std::collections::HashSet;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{direct, heads, Free, Vars};

fn plain(s: &ast::Stmt) -> Option<&ast::FnDecl> {
    match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) if !f.function.is_async && !f.function.is_generator => Some(f),
        _ => None,
    }
}

/// The names of the functions in blocks, but not in functions inside.
#[derive(Default)]
struct InBlocks(HashSet<String>);

impl InBlocks {
    fn add(&mut self, stmts: &[ast::Stmt]) {
        self.0.extend(stmts.iter().filter_map(plain).map(|f| f.ident.sym.to_string()));
    }
}

impl Visit for InBlocks {
    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        self.add(&b.stmts);
        b.visit_children_with(self);
    }
    fn visit_switch_case(&mut self, c: &ast::SwitchCase) {
        self.add(&c.cons);
        c.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Empties the blocks that declare a name themselves.
struct Without<'n>(&'n str);

impl VisitMut for Without<'_> {
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        if direct(&b.stmts).contains(self.0) {
            b.stmts.clear();
        }
        b.visit_mut_children_with(self);
    }
    fn visit_mut_switch_stmt(&mut self, s: &mut ast::SwitchStmt) {
        if direct(s.cases.iter().flat_map(|c| &c.cons)).contains(self.0) {
            s.cases.clear();
        }
        s.visit_mut_children_with(self);
    }
}

/// Makes the functions of these names assignments, first in their blocks.
struct Assign<'n>(&'n HashSet<String>);

impl Assign<'_> {
    fn list(&self, stmts: &mut Vec<ast::Stmt>) {
        let (found, rest): (Vec<_>, Vec<_>) = std::mem::take(stmts).into_iter().partition(|s| plain(s).is_some_and(|f| self.0.contains(&*f.ident.sym)));
        for s in found {
            let ast::Stmt::Decl(ast::Decl::Fn(f)) = s else { unreachable!() };
            let span = f.function.span;
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(f.ident.clone().into()));
            let right = Box::new(ast::Expr::Fn(ast::FnExpr { ident: Some(f.ident), function: f.function }));
            let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right }));
            stmts.push(ast::Stmt::Expr(ast::ExprStmt { span, expr }));
        }
        stmts.extend(rest);
    }
}

impl VisitMut for Assign<'_> {
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.list(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
    fn visit_mut_switch_case(&mut self, c: &mut ast::SwitchCase) {
        self.list(&mut c.cons);
        c.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

fn body(stmts: &mut Vec<ast::Stmt>, params: &HashSet<String>) {
    let mut found = InBlocks::default();
    stmts.visit_with(&mut found);
    let own = direct(stmts.iter());
    let mut vars = Vars::default();
    stmts.visit_with(&mut vars);
    let vars = vars.0 .0;
    found.0.retain(|n| (!own.contains(n) || vars.contains(n)) && !params.contains(n));
    found.0.retain(|n| {
        let mut rest = stmts.clone();
        rest.visit_mut_with(&mut Without(n));
        let mut free = Free::default();
        rest.visit_with(&mut free);
        free.names.contains(n)
    });
    if found.0.is_empty() {
        return;
    }
    stmts.visit_mut_with(&mut Assign(&found.0));
    let mut names: Vec<_> = found.0.into_iter().filter(|n| !vars.contains(n)).collect();
    names.sort();
    let Some(span) = stmts.first().map(|s| s.span()) else { return };
    for n in names {
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(n.into(), span).into());
        let decls = vec![ast::VarDeclarator { span, name, init: None, definite: false }];
        // After the directives, such as "use strict".
        let at = stmts.iter().take_while(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).count();
        stmts.insert(at, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls, ..Default::default() }))));
    }
}

struct Functions;

impl VisitMut for Functions {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let params = heads(&f.params);
        if let Some(b) = &mut f.body {
            body(&mut b.stmts, &params);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        let params = heads(&f.params);
        if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
            body(&mut b.stmts, &params);
        }
    }
}

/// Whether a file starts with "use strict".
pub(super) fn strict(m: &ast::Module) -> bool {
    m.body.iter().map_while(|i| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) => match &*e.expr {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy() == "use strict"),
            _ => None,
        },
        _ => None,
    }).any(|s| s)
}

/// `function f() { f = ...; }` as `var f = function () { f = ...; };`, before
/// what is next to it.
fn stored(stmts: &mut Vec<ast::Stmt>) {
    let names: Vec<String> = stmts.iter().filter_map(plain).map(|f| f.ident.sym.to_string()).collect();
    if names.is_empty() {
        return;
    }
    let assigned = super::captures::assigned(stmts);
    for n in names.iter().filter(|n| assigned.contains(*n)) {
        if direct(stmts.iter()).contains(n) && super::nested::changes(stmts, n) {
            let at = stmts.iter().rposition(|s| plain(s).is_some_and(|f| *f.ident.sym == **n)).expect("one of these");
            let ast::Stmt::Decl(ast::Decl::Fn(f)) = stmts.remove(at) else { unreachable!() };
            let span = f.function.span;
            let init = Some(Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function: f.function })));
            let decls = vec![ast::VarDeclarator { span, name: ast::Pat::Ident(f.ident.into()), init, definite: false }];
            let at = stmts.iter().take_while(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).count();
            stmts.insert(at, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls, ..Default::default() }))));
        }
    }
}

struct Stored;

impl VisitMut for Stored {
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        stored(&mut b.stmts);
    }
}

/// `stored` for a file.
pub(super) fn functions(m: &mut ast::Module) {
    m.visit_mut_with(&mut Stored);
    super::accessors::statements(m, |mut stmts, _| {
        stored(&mut stmts);
        stmts
    });
}

pub(super) fn rewrite(m: &mut ast::Module) {
    if strict(m) || m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) {
        return;
    }
    m.visit_mut_with(&mut Functions);
    let mut stmts: Vec<_> = std::mem::take(&mut m.body).into_iter().filter_map(|i| i.stmt()).collect();
    body(&mut stmts, &HashSet::new());
    // `x = 1` makes a variable if there is none.
    let Some(span) = stmts.first().map(|s| s.span()) else { return };
    let decls: Vec<_> = super::undeclared::only_stored(&stmts).into_iter().map(|n| {
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(n.into(), span).into());
        ast::VarDeclarator { span, name, init: None, definite: false }
    }).collect();
    if !decls.is_empty() {
        stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls, ..Default::default() }))));
    }
    m.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
}

/// `function f(...a) { a = b; }` as `function f(...%a) { let a = %a; a = b; }`:
/// what the variable holds later need not be an array.
pub(super) struct Rests;

impl Rests {
    fn apart(p: &mut ast::Pat, stmts: &mut Vec<ast::Stmt>) {
        let ast::Pat::Rest(r) = p else { return };
        if r.arg.is_array() || r.arg.is_object() {
            // `(...[a, b])`
            let span = r.dot3_token;
            let given = ast::Ident::new_no_ctxt(format!("%r{}", span.lo.0).into(), span);
            let name = std::mem::replace(&mut *r.arg, ast::Pat::Ident(given.clone().into()));
            let d = ast::VarDeclarator { span, name, init: Some(Box::new(ast::Expr::Ident(given))), definite: false };
            stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
            return;
        }
        let ast::Pat::Ident(i) = &mut *r.arg else { return };
        if !super::nested::changes(stmts, &i.id.sym) {
            return;
        }
        let own = i.id.clone();
        let given = ast::Ident::new_no_ctxt(format!("%{}", own.sym).into(), r.dot3_token);
        i.id = given.clone();
        let d = ast::VarDeclarator { span: own.span, name: ast::Pat::Ident(own.into()), init: Some(Box::new(ast::Expr::Ident(given))), definite: false };
        stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind: ast::VarDeclKind::Var, decls: vec![d], ..Default::default() }))));
    }
}

impl VisitMut for Rests {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        if let (Some(p), Some(b)) = (f.params.last_mut(), &mut f.body) {
            Self::apart(&mut p.pat, &mut b.stmts);
        }
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        a.visit_mut_children_with(self);
        if let (Some(p), ast::ArrowFunctionBody::FunctionBody(b)) = (a.params.last_mut(), &mut *a.body) {
            Self::apart(p, &mut b.stmts);
        }
    }
}
