//! `const Client = process.env.NODE_ENV !== "development" ? NoOp : Real`, as
//! packages choose between two classes that they import. What a class extends
//! has to be known when the program is compiled, so `Client` becomes another
//! name of the class for a `NODE_ENV` that is not set. A program that runs
//! with one that would choose the other class stops with an error.

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMutWith, VisitWith};

use super::strip;

/// What `process.env.NODE_ENV === "text"` and the like give if it is not set.
fn unset(test: &ast::Expr) -> Option<bool> {
    without(test, &|name| name == "NODE_ENV")
}

/// The same for the variables whose names are `of`.
fn without(test: &ast::Expr, of: &dyn Fn(&str) -> bool) -> Option<bool> {
    let ast::Expr::Bin(b) = strip(test) else { return None };
    let env = |e: &ast::Expr| {
        let e = strip(e);
        matches!(e, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if of(&p.sym))) && matches!(e, ast::Expr::Member(m) if super::is_member(&ast::Callee::Expr(m.obj.clone()), "process", "env"))
    };
    let text = |e: &ast::Expr| matches!(strip(e), ast::Expr::Lit(ast::Lit::Str(_)));
    if !(env(&b.left) && text(&b.right) || text(&b.left) && env(&b.right)) {
        return None;
    }
    match b.op {
        ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => Some(false),
        ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => Some(true),
        _ => None,
    }
}

/// `if (process.env.X === "text" && y) { module.exports = a; } else { ... }` at
/// the top of a file as what is after `else`: a program that runs where the
/// test is true stops with an error. For `NODE_ENV` both sides are there.
pub(super) fn exports(stmts: &mut Vec<ast::Stmt>) {
    let mut at = 0;
    while at < stmts.len() {
        at += 1;
        let ast::Stmt::If(i) = &stmts[at - 1] else { continue };
        let first = match strip(&i.test) {
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd && super::decided::quiet(&b.right) => &b.left,
            _ => &i.test,
        };
        let (Some(false), Some(ast::Stmt::Block(alt))) = (without(first, &|name| name != "NODE_ENV"), i.alt.as_deref()) else { continue };
        let sets = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(a) if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if super::commonjs::all_exports(&ast::Expr::Member(m.clone())))
            || matches!(&*e.expr, ast::Expr::Assign(a) if matches!(strip(&a.right), ast::Expr::Assign(_)))));
        if !matches!(&*i.cons, ast::Stmt::Block(b) if b.stmts.iter().any(sets)) || !alt.stmts.iter().all(ast::Stmt::is_expr) {
            continue;
        }
        let span = i.span;
        let why = super::records::text("the program was compiled for environment variables that are not set, and needs another module here", span);
        let error = ast::NewExpr { span, callee: Box::new(super::records::ident("Error", span)), args: Some(vec![super::records::arg(why)]), ..Default::default() };
        let throw = ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(ast::Expr::New(error)) });
        let check = ast::Stmt::If(ast::IfStmt { span, test: i.test.clone(), cons: Box::new(throw), alt: None });
        let rest = alt.stmts.clone();
        stmts.splice(at - 1..at, std::iter::once(check).chain(rest));
    }
}

/// How often the names of a file are declared.
#[derive(Default)]
struct Declared(std::collections::HashMap<String, usize>);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.0.entry(i.id.sym.to_string()).or_default() += 1;
        i.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.0.entry(f.ident.sym.to_string()).or_default() += 1;
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.0.entry(c.ident.sym.to_string()).or_default() += 1;
        c.visit_children_with(self);
    }
}

/// The class that `d` chooses, and whether its test has to be true.
fn chosen(d: &ast::VarDeclarator, classes: &[String]) -> Option<(ast::Ident, bool)> {
    let ast::Expr::Cond(c) = strip(d.init.as_deref()?) else { return None };
    let yes = unset(&c.test)?;
    let class = |e: &ast::Expr| match strip(e) {
        ast::Expr::Ident(i) if classes.iter().any(|c| *c == *i.sym) => Some(i.clone()),
        _ => None,
    };
    let (a, b) = (class(&c.cons)?, class(&c.alt)?);
    Some((if yes { a } else { b }, yes))
}

/// `if (test !== yes) throw new Error(...)`.
fn check(d: &ast::VarDeclarator, yes: bool, span: Span) -> ast::Stmt {
    let Some(ast::Expr::Cond(c)) = d.init.as_deref().map(strip) else { unreachable!("it chooses") };
    let test = match yes {
        true => ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: c.test.clone() })) }),
        false => (*c.test).clone(),
    };
    let why = super::records::text("the program was compiled for a NODE_ENV that is not set, and another class is needed here", span);
    let error = ast::NewExpr { span, callee: Box::new(super::records::ident("Error", span)), args: Some(vec![super::records::arg(why)]), ..Default::default() };
    let throw = ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(ast::Expr::New(error)) });
    ast::Stmt::If(ast::IfStmt { span, test: Box::new(test), cons: Box::new(throw), alt: None })
}

pub(super) fn rewrite(m: &mut ast::Module) {
    // What can be a class: those of the file, and imports with such a name.
    let mut classes = Vec::new();
    let upper = |n: &str| n.starts_with(|c: char| c.is_ascii_uppercase());
    for i in &m.body {
        match i {
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => {
                classes.extend(i.specifiers.iter().map(|s| s.local().sym.to_string()).filter(|n| upper(n)));
            }
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => classes.push(c.ident.sym.to_string()),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. })) => classes.push(c.ident.sym.to_string()),
            _ => {}
        }
    }
    let mut declared = Declared::default();
    m.visit_with(&mut declared);
    let assigned = super::captures::assigned(m);
    let mut names: Vec<(String, ast::Ident)> = Vec::new();
    let mut exported = Vec::new();
    for item in &mut m.body {
        let (v, out) = match &*item {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => (v, false),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => (v, true),
            _ => continue,
        };
        let [d] = &v.decls[..] else { continue };
        let (ast::Pat::Ident(name), Some((class, yes))) = (&d.name, chosen(d, &classes)) else { continue };
        let name = name.id.sym.to_string();
        if !upper(&name) || declared.0.get(&name) != Some(&1) || assigned.contains(&name) {
            continue;
        }
        if out {
            exported.push(name.clone());
        }
        names.push((name, class));
        *item = ast::ModuleItem::Stmt(check(d, yes, v.span));
    }
    for (name, class) in names {
        let span = class.span;
        let mut out = exported.contains(&name).then(|| ast::Ident::new_no_ctxt(name.as_str().into(), span)).into_iter().collect::<Vec<_>>();
        // `export { Client }`
        for i in &mut m.body {
            let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(e)) = i else { continue };
            for s in e.specifiers.iter_mut().filter(|_| e.src.is_none()) {
                let ast::ExportSpecifier::Named(s) = s else { continue };
                let ast::ModuleExportName::Ident(of) = &mut s.orig else { continue };
                if *of.sym == *name {
                    s.exported.get_or_insert(ast::ModuleExportName::Ident(of.clone()));
                    of.sym = class.sym.clone();
                }
            }
        }
        m.body.iter_mut().filter(|i| !matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(_) | ast::ModuleDecl::Import(_)))).for_each(|i| i.visit_mut_with(&mut super::nested::Global::one(&name, &class.sym)));
        for of in out.drain(..) {
            let one = ast::ExportNamedSpecifier { span, orig: ast::ModuleExportName::Ident(class.clone()), exported: Some(ast::ModuleExportName::Ident(of)), is_type_only: false };
            let all = ast::NamedExport { span, specifiers: vec![ast::ExportSpecifier::Named(one)], src: None, type_only: false, with: None };
            m.body.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(all)));
        }
    }
}
