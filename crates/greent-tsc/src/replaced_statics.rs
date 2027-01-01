//! `Math.random = f`, which changes what all files call. Each function of the
//! language that the program stores in so is a variable of all files then.

use std::collections::BTreeSet;

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// How many arguments each takes.
fn count(of: &str, name: &str) -> Option<usize> {
    match (of, name) {
        ("JSON", "stringify") => Some(3),
        ("JSON", "parse") => Some(2),
        _ => super::desugar::built_in(of, name),
    }
}

/// A place of its own: the types of parameters are known by these.
fn place(n: usize) -> Span {
    let at = BytePos(u32::MAX - 50_000 - n as u32);
    Span::new(at, at)
}

fn variable(of: &str, name: &str) -> String {
    format!("$$own_{of}_{name}")
}

/// The class and the name, if it is a function of the language.
fn own(m: &ast::MemberExpr) -> Option<(String, String)> {
    let (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) = (strip(&m.obj), &m.prop) else { return None };
    count(&of.sym, &p.sym).is_some().then(|| (of.sym.to_string(), p.sym.to_string()))
}

#[derive(Default)]
struct Stores(BTreeSet<(String, String)>);

impl Visit for Stores {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.0.extend(own(m));
        }
        a.visit_children_with(self);
    }
}

struct Named(BTreeSet<(String, String)>);

impl Named {
    fn variable(&self, m: &ast::MemberExpr) -> Option<ast::Ident> {
        own(m).filter(|o| self.0.contains(o)).map(|(of, name)| ast::Ident::new_no_ctxt(variable(&of, &name).into(), m.span))
    }
}

impl VisitMut for Named {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) if self.variable(m).is_some() => *e = ast::Expr::Ident(self.variable(m).expect("just seen")),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) if self.variable(m).is_some() => *t = ast::SimpleAssignTarget::Ident(self.variable(m).expect("just seen").into()),
            t => t.visit_mut_children_with(self),
        }
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut stores = Stores::default();
    files.iter().for_each(|f| f.visit_with(&mut stores));
    if stores.0.is_empty() {
        return;
    }
    let declared = super::undeclared::declared(files);
    stores.0.retain(|s| !declared.contains(&s.0));
    let mut named = Named(stores.0);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut named));
    let first = named.0.iter().enumerate().map(|(at, (of, name))| {
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), Default::default()));
        let f = ast::Expr::Member(ast::MemberExpr { span: Default::default(), obj: Box::new(super::records::ident(of, Default::default())), prop });
        let count = count(of, name).expect("it is one of these");
        let many = count == usize::MAX;
        let params: Vec<_> = (0..if many { 1 } else { count }).map(|i| ast::Ident::new_no_ctxt(format!("%a{i}").into(), place(at * 8 + i + 1))).collect();
        let args = params.iter().map(|p| ast::ExprOrSpread { spread: many.then(Default::default), expr: Box::new(ast::Expr::Ident(p.clone())) }).collect();
        let body = ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
        let pat = |p: ast::Ident| match ast::Pat::Ident(p.into()) {
            p if many => ast::Pat::Rest(ast::RestPat { span: Default::default(), dot3_token: Default::default(), arg: Box::new(p), type_ann: None }),
            p => p,
        };
        let value = ast::Expr::Arrow(ast::ArrowExpr { span: place(at * 8), params: params.into_iter().map(pat).collect(), body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() });
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(variable(of, name).into(), Default::default()).into());
        let d = ast::VarDeclarator { span: Default::default(), name, init: Some(Box::new(value)), definite: false };
        ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() })))
    });
    files[0].splice(0..0, first);
}
