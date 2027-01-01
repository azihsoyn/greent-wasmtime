//! Files of CommonJS that a function or a condition requires, and that do more
//! than declare things. What they do goes in a function, which runs when the
//! first `require` does:
//!
//! ```js
//! const table = make(); function f() { return table; } exports.f = f;
//! // let table; function f() { return table; } let %exports;
//! // let %loaded = false;
//! // function %load() { if (!%loaded) { %loaded = true; table = make(); ... } }
//! ```

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

/// The function, which such a file exports.
pub(super) const LOAD: &str = "%load";
const LOADED: &str = "%loaded";
/// What a text starts with that stands for the call of the function, before
/// the file is known: `("%load 12", m)`.
const HERE: &str = "%load ";

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn read(name: &str, span: Span) -> Box<ast::Expr> {
    Box::new(ast::Expr::Ident(ident(name, span)))
}

fn set(name: &str, value: Box<ast::Expr>, span: Span) -> ast::Stmt {
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(name, span).into()));
    let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value }));
    ast::Stmt::Expr(ast::ExprStmt { span, expr })
}

fn variable(kind: ast::VarDeclKind, name: ast::Pat, init: Option<Box<ast::Expr>>, span: Span) -> ast::Stmt {
    let decls = vec![ast::VarDeclarator { span, name, init, definite: false }];
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind, decls, ..Default::default() })))
}

/// `x` after the file that import `at` names has run.
pub(super) fn after(at: Span, x: ast::Expr) -> ast::Expr {
    let span = x.span();
    let here = super::records::text(&format!("{HERE}{}", at.lo.0), span);
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(here), Box::new(x)] })) })
}

/// Puts the calls where `after` was, or nothing. `.0` gives the name of the
/// function for the place of an import.
pub(super) struct Calls<'f>(pub(super) &'f dyn Fn(u32) -> Option<String>);

impl VisitMut for Calls<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Paren(p) = e else { return };
        let ast::Expr::Seq(s) = &mut *p.expr else { return };
        let Some(ast::Expr::Lit(ast::Lit::Str(t))) = s.exprs.first().map(|e| &**e) else { return };
        let Some(at) = t.value.to_string_lossy().strip_prefix(HERE).and_then(|n| n.parse().ok()) else { return };
        match (self.0)(at) {
            Some(f) => *s.exprs[0] = call(&f, p.span),
            None => *e = *s.exprs.pop().expect("there are two"),
        }
    }
}

pub(super) fn call(f: &str, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(read(f, span)), ..Default::default() })
}

/// Whether a constant can have its value from the start.
fn known(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Lit(_) | ast::Expr::Fn(_) | ast::Expr::Arrow(_) => true,
        ast::Expr::Unary(u) => known(&u.arg),
        _ => false,
    }
}

/// The statements of a file with those that do something in the function.
/// `stays` says which are not to be moved. In a file with types, a variable
/// that gets its value later needs one.
pub(super) fn wrap(stmts: Vec<ast::Stmt>, stays: impl Fn(&ast::Stmt) -> bool, typed: bool) -> Vec<ast::Stmt> {
    let span = Span::default();
    let mut out = Vec::new();
    let mut body = vec![set(LOADED, Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }))), span)];
    for s in stmts {
        match s {
            s if stays(&s) => out.push(s),
            ast::Stmt::Decl(ast::Decl::Var(v)) => {
                for d in v.decls {
                    let at = d.span;
                    match (d.name, d.init) {
                        (name, Some(e)) if v.kind == ast::VarDeclKind::Const && known(&e) => out.push(variable(v.kind, name, Some(e), at)),
                        (name @ ast::Pat::Ident(_), None) => out.push(variable(ast::VarDeclKind::Let, name, None, at)),
                        (ast::Pat::Ident(i), Some(e)) => {
                            body.push(set(&i.id.sym, e, at));
                            out.push(variable(ast::VarDeclKind::Let, ast::Pat::Ident(i), None, at));
                        }
                        (mut name, init) => {
                            // `const { a } = x`: `const { a: a%in } = x; a = a%in;`
                            let mut names: Vec<String> = super::nested::heads(&name).into_iter().collect();
                            names.sort();
                            for n in &names {
                                name.visit_mut_with(&mut super::nested::Rename(n, &format!("{n}%in")));
                                out.push(variable(ast::VarDeclKind::Let, ast::Pat::Ident(ident(n, at).into()), None, at));
                            }
                            body.push(variable(ast::VarDeclKind::Const, name, init, at));
                            body.extend(names.iter().map(|n| set(n, read(&format!("{n}%in"), at), at)));
                        }
                    }
                }
            }
            s @ ast::Stmt::Decl(_) => out.push(s),
            s => body.push(s),
        }
    }
    if typed {
        for s in &mut out {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            for d in v.decls.iter_mut().filter(|d| d.init.is_none()) {
                if let ast::Pat::Ident(i) = &mut d.name {
                    let any = || Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })) });
                    i.type_ann.get_or_insert_with(any);
                }
            }
        }
    }
    let test = Box::new(ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: read(LOADED, span) }));
    let cons = Box::new(ast::Stmt::Block(ast::BlockStmt { span, stmts: body, ..Default::default() }));
    let stmts = vec![ast::Stmt::If(ast::IfStmt { span, test, cons, alt: None })];
    let function = ast::Function { span, body: Some(ast::FunctionBody { span, stmts, ..Default::default() }), ..Default::default() };
    let no = Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false })));
    out.push(variable(ast::VarDeclKind::Let, ast::Pat::Ident(ident(LOADED, span).into()), Some(no), span));
    out.push(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: ident(LOAD, span), declare: false, function: Box::new(function) })));
    out
}
