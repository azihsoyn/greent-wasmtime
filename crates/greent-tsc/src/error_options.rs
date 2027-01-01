//! `super(message, x)` in a class of errors, and `new Error(message, x)`,
//! where `x` can be anything in JavaScript. Only an object with a `cause` says
//! something, so it becomes `__causeOf(x)`.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::arg;

const ERRORS: [&str; 7] = ["Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "URIError", "EvalError"];

fn error(e: &ast::Expr) -> bool {
    matches!(super::strip(e), ast::Expr::Ident(i) if ERRORS.contains(&&*i.sym))
}

fn change(args: &mut [ast::ExprOrSpread]) {
    let [message, options, ..] = args else { return };
    let plain = matches!(super::strip(&options.expr), ast::Expr::Object(_)) || matches!(super::strip(&options.expr), ast::Expr::Ident(i) if &*i.sym == "undefined");
    if message.spread.is_some() || options.spread.is_some() || plain {
        return;
    }
    let (span, old) = (swc_common::Spanned::span(&options.expr), options.expr.clone());
    *options = arg(super::this::call("__causeOf", vec![*old], span));
}

/// `super(...)` of one class.
struct Supers;

impl VisitMut for Supers {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if c.callee.is_super_() {
            change(&mut c.args);
        }
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Options;

impl VisitMut for Options {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        if c.super_class.as_deref().is_some_and(error) {
            for m in &mut c.body {
                if let ast::ClassMember::Constructor(k) = m {
                    k.body.visit_mut_with(&mut Supers);
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        if error(&n.callee) {
            change(n.args.as_deref_mut().unwrap_or_default());
        }
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let declared = super::undeclared::declared(files);
    if !ERRORS.iter().any(|e| declared.contains(*e)) {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Options));
    }
}
