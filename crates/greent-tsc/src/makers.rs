//! Constructors of JavaScript that give another object: `return x` in one. The
//! object is kept in a private field, and `new C(...)` asks for it.
//!
//! ```js
//! class C { constructor(x) { if (x instanceof C) return x; this.x = x; } }
//! // class C { #back; constructor(x) { if (x instanceof C) { this.#back = x; return; } this.x = x; }
//! //   __made$() { return this.#back ?? this; } }
//! new C(y)  // new C(y).__made$()
//! ```

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The method that gives the object.
pub(super) const MADE: &str = "__made$";
const BACK: &str = "back%";

fn back(span: Span) -> ast::MemberExpr {
    ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop: ast::MemberProp::PrivateName(ast::PrivateName { span, name: BACK.into() }) }
}

/// Whether `e` keeps the object that a constructor gives.
fn keeps(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Assign(ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) if matches!(&m.prop, ast::MemberProp::PrivateName(p) if &*p.name == BACK))
}

/// Whether a statement can end a constructor. One that then gives another
/// object does not count: nobody sees this one.
pub(super) fn ends(s: &ast::Stmt) -> bool {
    #[derive(Default)]
    struct Ends(bool);
    impl Visit for Ends {
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
        fn visit_class(&mut self, _: &ast::Class) {}
        fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
            if !matches!(&b.stmts[..], [ast::Stmt::Expr(e), ast::Stmt::Return(_)] if keeps(&e.expr)) {
                b.visit_children_with(self);
            }
        }
        fn visit_return_stmt(&mut self, _: &ast::ReturnStmt) {
            self.0 = true;
        }
    }
    let mut ends = Ends::default();
    s.visit_with(&mut ends);
    ends.0
}

/// Whether `return e` gives the instance itself.
fn itself(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::This(_) | ast::Expr::Lit(_) => true,
        ast::Expr::Ident(i) => &*i.sym == "undefined",
        ast::Expr::Unary(u) => u.op == ast::UnaryOp::Void,
        _ => false,
    }
}

#[derive(Default)]
struct Returns(bool);

impl Visit for Returns {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0 |= r.arg.as_deref().is_some_and(|e| !itself(e));
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `return x` as `{ this.#back = x; return; }`.
struct Keep;

impl VisitMut for Keep {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        let ast::Stmt::Return(r) = s else { return };
        let Some(e) = r.arg.take() else { return };
        if itself(&e) {
            return;
        }
        let span = r.span;
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(back(span)));
        let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: e });
        let stmts = vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(set) }), ast::Stmt::Return(ast::ReturnStmt { span, arg: None })];
        *s = ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() });
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// The names of the classes that others extend.
#[derive(Default)]
struct Parents(HashSet<String>);

impl Visit for Parents {
    fn visit_class(&mut self, c: &ast::Class) {
        if let Some(ast::Expr::Ident(i)) = c.super_class.as_deref().map(super::strip) {
            self.0.insert(i.sym.to_string());
        }
        c.visit_children_with(self);
    }
}

struct Ask(HashSet<String>);

impl VisitMut for Ask {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::New(n) = e else { return };
        if matches!(&*n.callee, ast::Expr::Ident(i) if self.0.contains(&*i.sym)) {
            let span = n.span;
            *e = asked(e.clone(), span);
        }
    }
}

/// `new.__made$()`
fn asked(new: ast::Expr, span: Span) -> ast::Expr {
    let f = ast::MemberExpr { span, obj: Box::new(new), prop: ast::MemberProp::Ident(ast::IdentName::new(MADE.into(), span)) };
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), ..Default::default() })
}

/// Whether `new` of this class has to ask.
pub(super) fn asks(c: &ast::Class) -> bool {
    c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if matches!(&m.key, ast::PropName::Ident(i) if &*i.sym == MADE)))
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut parents = None;
    let mut found = HashSet::new();
    for at in 0..files.len() {
        for n in 0..files[at].len() {
            let ast::Stmt::Decl(ast::Decl::Class(c)) = &files[at][n] else { continue };
            let returns = c.class.body.iter().any(|m| {
                let mut r = Returns::default();
                if let ast::ClassMember::Constructor(c) = m {
                    c.body.visit_with(&mut r);
                }
                r.0
            });
            if !returns {
                continue;
            }
            let parents = parents.get_or_insert_with(|| {
                let mut p = Parents::default();
                files.iter().for_each(|f| f.visit_with(&mut p));
                p.0
            });
            // `super(...)` cannot give another object yet.
            if parents.contains(&*c.ident.sym) {
                continue;
            }
            found.insert(c.ident.sym.to_string());
            let ast::Stmt::Decl(ast::Decl::Class(c)) = &mut files[at][n] else { unreachable!() };
            for m in &mut c.class.body {
                if let ast::ClassMember::Constructor(c) = m {
                    c.body.visit_mut_with(&mut Keep);
                }
            }
            let span = c.class.span;
            let key = ast::PrivateName { span, name: BACK.into() };
            c.class.body.insert(0, ast::ClassMember::PrivateProp(ast::PrivateProp { span, key, ..Default::default() }));
            let either = ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: Box::new(ast::Expr::Member(back(span))), right: Box::new(ast::Expr::This(ast::ThisExpr { span })) };
            let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Bin(either))) })];
            // The inference knows functions by where they are. A function that
            // became a class starts where its constructor does.
            let place = swc_common::BytePos(0x6000_0000 + found.len() as u32);
            let function = ast::Function { span: Span::new(place, place), body: Some(ast::FunctionBody { span, stmts, ..Default::default() }), ..Default::default() };
            let key = ast::PropName::Ident(ast::IdentName::new(MADE.into(), span));
            c.class.body.push(ast::ClassMember::Method(ast::ClassMethod { span, key, function: Box::new(function), ..Default::default() }));
        }
    }
    if !found.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Ask(found.clone())));
    }
}
