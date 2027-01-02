//! `import("./a.js")`: the file is one of the program, and runs when the first
//! call does (`lazy.rs`).
//!
//! ```js
//! import * as %dyn0 from "./a.js";
//! Promise.resolve().then(() => (%load(), %dyn0))
//! ```
//!
//! `%dyn0` is an object that is made there, when the file has run.

use std::collections::HashSet;

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

pub(super) const NAME: &str = "%dyn";

pub(super) struct Imports<'f> {
    /// Whether there is such a file.
    pub(super) there: &'f dyn Fn(&str) -> bool,
    pub(super) made: Vec<ast::ImportDecl>,
    /// Whether something reads `default`.
    pub(super) defaults: bool,
}

/// Whether a file has `x.default` or `{ default: x }`.
#[derive(Default)]
struct Defaults(bool);

impl Visit for Defaults {
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.0 |= &*i.sym == "default";
    }
}

pub(super) fn defaults(m: &ast::Module) -> bool {
    let mut found = Defaults::default();
    m.visit_with(&mut found);
    found.0
}

/// `Promise.resolve().then(() => x)`
fn later(x: ast::Expr, span: Span) -> ast::Expr {
    let member = |obj: ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
    let call = |f: ast::Expr, args| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
    let started = call(member(ident("Promise", span), "resolve"), Vec::new());
    let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(x)));
    let f = ast::Expr::Arrow(ast::ArrowExpr { span, body, ..Default::default() });
    call(member(started, "then"), vec![arg(f)])
}

impl VisitMut for Imports<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &*e else { return };
        let (ast::Callee::Import(_), [ast::ExprOrSpread { spread: None, expr }]) = (&c.callee, &c.args[..]) else { return };
        let src = match super::strip(expr) {
            ast::Expr::Lit(ast::Lit::Str(s)) => s.clone(),
            ast::Expr::Tpl(t) if t.exprs.is_empty() => {
                let Some(s) = t.quasis[0].cooked.as_ref() else { return };
                ast::Str { span: t.span, value: s.clone(), raw: None }
            }
            // A name that is only known as the program runs.
            x => {
                let x = x.clone();
                *e = later(super::this::call("__noSuchImport", vec![x], c.span), c.span);
                return;
            }
        };
        let span = c.span;
        let name = src.value.to_string_lossy().into_owned();
        if !(self.there)(&name) {
            *e = later(super::this::call("__noImport", vec![super::records::text(&name, span)], span), span);
            return;
        }
        // Those of Node are there from the start.
        let of_node = super::modules::of_node(&name);
        let local = ast::Ident::new_no_ctxt(format!("{}{}", if of_node { "%node" } else { NAME }, self.made.len()).into(), span);
        let mut specifiers = vec![ast::ImportSpecifier::Namespace(ast::ImportStarAsSpecifier { span, local: local.clone() })];
        let mut whole = ast::Expr::Ident(local.clone());
        if of_node && self.defaults && !super::modules::of_one(&name) {
            // Node gives all of the module as `default`, too.
            let default = ast::Ident::new_no_ctxt(format!("%default{}", self.made.len()).into(), span);
            specifiers.insert(0, ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local: default.clone() }));
            let key = ast::PropName::Ident(ast::IdentName::new("default".into(), span));
            let props = vec![
                ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(whole) }),
                ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(default)) }))),
            ];
            // The object for the names is at `span`, and types go by that.
            whole = ast::Expr::Object(ast::ObjectLit { span: Span::new(span.lo + BytePos(1), span.hi), props });
        }
        self.made.push(ast::ImportDecl { span, specifiers, src: Box::new(src), type_only: false, with: None, phase: ast::ImportPhase::Evaluation });
        *e = later(if of_node { whole } else { super::lazy::after(span, whole) }, span);
    }
}

/// Whether a file with `import` and `export` does no more than declare
/// something, besides what the files it imports do.
pub(super) fn quiet(m: &ast::Module) -> bool {
    m.body.iter().all(|i| match i {
        ast::ModuleItem::Stmt(s) => super::commonjs::quiet_stmt(s),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => super::commonjs::quiet_stmt(&ast::Stmt::Decl(e.decl.clone())),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDefaultExpr(e)) => super::commonjs::quiet_stmt(&ast::Stmt::Expr(ast::ExprStmt { span: e.span, expr: e.expr.clone() })),
        _ => true,
    })
}

/// The imports of a file that runs late, which run when it does.
pub(super) fn spans(made: &[ast::ImportDecl]) -> HashSet<Span> {
    made.iter().map(|d| d.span).collect()
}
