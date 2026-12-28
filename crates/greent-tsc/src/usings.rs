//! `using x = open(); rest` as
//! `const x = open(); try { rest } finally { if (x != null) x[Symbol.dispose](); }`,
//! and `await using` with `await x[Symbol.asyncDispose]()`.

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::ident;

fn dispose(name: &ast::Expr, waits: bool, span: Span) -> ast::Stmt {
    let member = |obj: ast::Expr, prop: ast::MemberProp| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop });
    let key = if waits { "asyncDispose" } else { "dispose" };
    let symbol = member(ident("Symbol", span), ast::MemberProp::Ident(ast::IdentName::new(key.into(), span)));
    let method = member(name.clone(), ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(symbol) }));
    let mut call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(method)), ..Default::default() });
    if waits {
        call = ast::Expr::Await(ast::AwaitExpr { span, arg: Box::new(call) });
    }
    let null = ast::Expr::Lit(ast::Lit::Null(ast::Null { span }));
    let there = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NotEq, left: Box::new(name.clone()), right: Box::new(null) });
    let call = ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call) });
    ast::Stmt::If(ast::IfStmt { span, test: Box::new(there), cons: Box::new(call), alt: None })
}

fn list(stmts: &mut Vec<ast::Stmt>) {
    let Some(at) = stmts.iter().position(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Using(u)) if u.decls.iter().all(|d| d.name.is_ident()))) else { return };
    let mut rest = stmts.split_off(at + 1);
    let Some(ast::Stmt::Decl(ast::Decl::Using(u))) = stmts.pop() else { unreachable!("just found") };
    let span = u.span;
    // The last one is disposed of first.
    for d in u.decls.into_iter().rev() {
        let ast::Pat::Ident(name) = &d.name else { unreachable!("just checked") };
        let end = dispose(&ast::Expr::Ident(name.id.clone()), u.is_await, span);
        list(&mut rest);
        let block = |stmts| ast::BlockStmt { span, stmts, ..Default::default() };
        let all = ast::Stmt::Try(Box::new(ast::TryStmt { span, block: block(rest), handler: None, finalizer: Some(block(vec![end])) }));
        let held = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() };
        rest = vec![ast::Stmt::Decl(ast::Decl::Var(Box::new(held))), all];
    }
    stmts.append(&mut rest);
}

/// At the top level of a file, what follows `using` ends up in a block too. So
/// it cannot export anything from there on, and imports stay outside.
fn top(m: &mut ast::Module) {
    let using = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Using(_))));
    let Some(at) = m.body.iter().position(using) else { return };
    let empty = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(e)) if e.specifiers.is_empty() && e.src.is_none());
    let import = |i: &ast::ModuleItem| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(_)));
    if m.body[at..].iter().any(|i| !i.is_stmt() && !empty(i) && !import(i)) {
        return;
    }
    let mut stmts = Vec::new();
    let mut others = Vec::new();
    for i in m.body.split_off(at) {
        match i {
            ast::ModuleItem::Stmt(s) => stmts.push(s),
            i => others.push(i),
        }
    }
    list(&mut stmts);
    m.body.extend(others);
    m.body.extend(stmts.into_iter().map(ast::ModuleItem::Stmt));
}

/// For the blocks of a file.
pub(super) struct Usings;

impl VisitMut for Usings {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        top(m);
        m.visit_mut_children_with(self);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        list(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        list(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
}
