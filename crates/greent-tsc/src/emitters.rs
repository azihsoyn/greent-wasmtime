//! `EventEmitter.prototype` as a value, in JavaScript, after the forms that
//! make a class (`inherits(A, EventEmitter)`): objects that are no instances of
//! the class get its methods in other ways, such as
//! `Object.setPrototypeOf(x, EventEmitter.prototype)`,
//! `Object.assign(x, EventEmitter.prototype)` or
//! `EventEmitter.prototype.on.call(x, ...)`. What such an object listens to is
//! in properties of its own, as in Node (`node/plain_emitter.js`).

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::ident;
use super::strip;

const PROTO: &str = "$$emitter_proto";

struct Rewrite<'c> {
    class: &'c str,
    /// Node's `Stream`, which extends it.
    stream: Option<&'c str>,
    used: bool,
    /// Only `x instanceof EventEmitter`, once the object is there.
    last: bool,
}

impl Rewrite<'_> {
    fn class(&self, e: &ast::Expr) -> bool {
        strip(e).is_ident_ref_to(self.class)
    }
    fn prototype(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && self.class(&m.obj))
    }
    /// `x instanceof EventEmitter`
    fn is_one<'e>(&self, e: &'e ast::Expr) -> Option<&'e ast::Expr> {
        match strip(e) {
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && self.class(&b.right) => Some(&b.left),
            _ => None,
        }
    }
}

impl VisitMut for Rewrite<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if self.last {
            e.visit_mut_children_with(self);
            if let Some(x) = self.is_one(e) {
                let above = super::this::call("$$emitter_is", vec![x.clone()], span);
                let either = ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: Box::new(e.clone()), right: Box::new(above) };
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Bin(either)) });
            }
            return;
        }
        if self.prototype(e) {
            *e = ident(PROTO, span);
            self.used = true;
            return;
        }
        // What `idle.rs` makes of `Object.setPrototypeOf(x, ...)`.
        if let ast::Expr::Cond(c) = e {
            if let Some(x) = self.is_one(&c.test).filter(|_| matches!(&*c.alt, ast::Expr::Call(a) if matches!(&a.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__noClassGiven")))) {
                let object = Box::new(ident("Object", span));
                let set = ast::MemberExpr { span, obj: object, prop: ast::MemberProp::Ident(ast::IdentName::new("setPrototypeOf".into(), span)) };
                let args = [x.clone(), ident(PROTO, span)].map(|x| ast::ExprOrSpread { spread: None, expr: Box::new(x) }).into();
                c.alt = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(set))), args, ..Default::default() }));
                self.used = true;
            }
        }
        // `EventEmitter.call(x)`, and `Stream.call(x)`, which does the same
        if let ast::Expr::Call(c) = e {
            let calls = matches!(&c.callee, ast::Callee::Expr(f) if matches!(strip(f), ast::Expr::Member(m) if (self.class(&m.obj) || self.stream.is_some_and(|s| strip(&m.obj).is_ident_ref_to(s))) && matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "call" | "apply"))));
            if let (true, Some(x)) = (calls, c.args.first().filter(|x| x.spread.is_none())) {
                *e = super::this::call("$$emitter_init", vec![(*x.expr).clone()], span);
                self.used = true;
            }
        }
        e.visit_mut_children_with(self);
    }
}

/// `class` is the name of Node's class in these files, and `parse` reads a text.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], class: &str, stream: Option<&str>, parse: &mut dyn FnMut(&str, String) -> Vec<ast::Stmt>) {
    let mut all = Rewrite { class, stream, used: false, last: false };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut all));
    if !all.used {
        return;
    }
    all.last = true;
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut all));
    let mut stmts = parse("emitter.js", include_str!("node/plain_emitter.js").replace("$$EMITTER", "$$emitter_class"));
    struct Named<'c>(&'c str);
    impl VisitMut for Named<'_> {
        fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
            if &*i.sym == "$$emitter_class" {
                i.sym = self.0.into();
            }
        }
    }
    stmts.visit_mut_with(&mut Named(class));
    files[0].splice(0..0, stmts);
}
