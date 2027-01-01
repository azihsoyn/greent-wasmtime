//! The text of functions and classes, for `String(f)`: some packages tell a
//! class from a function by it. Only a program that looks at such texts has
//! them.

use std::collections::HashMap;

use swc_common::{SourceMap, SourceMapper, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// What programs that look at the text of any function have.
const MARKS: [&str; 6] = ["Function.prototype.toString", "native code", "^class", "^\\s*class", "^(class", "^(?:class"];

#[derive(Default)]
pub(super) struct Sources {
    /// Where each function and class ends, by where it starts.
    ends: HashMap<u32, u32>,
    asked: bool,
    /// The functions and classes that the files declare.
    names: Vec<String>,
}

impl Sources {
    /// Notes those of a file as it is written.
    pub(super) fn file(&mut self, m: &ast::Module, text: &str) {
        self.asked |= MARKS.iter().any(|t| text.contains(t));
        let from = self.names.len();
        m.visit_with(self);
        if !self.asked {
            let mut asks = Asks(&self.names[from..], false);
            m.visit_with(&mut asks);
            self.asked = asks.1;
        }
    }

    /// The text of what starts at `lo`.
    pub(super) fn text(&self, cm: &SourceMap, lo: u32) -> Option<String> {
        let hi = self.ends.get(&lo).filter(|_| self.asked)?;
        let text = cm.span_to_snippet(Span::new(swc_common::BytePos(lo), swc_common::BytePos(*hi))).ok()?;
        if text.starts_with("function $$") {
            // One of the language's own (`builtin_protos.rs`).
            return None;
        }
        if let Some(text) = super::base::original(&text) {
            return Some(text);
        }
        Some(text.strip_prefix("static ").map(|t| t.trim_start().to_string()).unwrap_or(text))
    }

    pub(super) fn all(&self, cm: &SourceMap) -> HashMap<u32, String> {
        self.ends.keys().filter_map(|&lo| Some((lo, self.text(cm, lo)?))).collect()
    }

    fn add(&mut self, span: Span) {
        self.ends.entry(span.lo.0).or_insert(span.hi.0);
    }
}

impl Visit for Sources {
    fn visit_function(&mut self, f: &ast::Function) {
        self.add(f.span);
        f.visit_children_with(self);
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.add(a.span);
        a.visit_children_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.add(c.span);
        c.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Fn(_) | ast::Expr::Class(_))) = (&d.name, d.init.as_deref()) {
            self.names.push(i.id.sym.to_string());
        }
        d.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.names.push(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.names.push(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
}

/// Finds `String(f)`, `` `${f}` `` and `f.toString()` of a declared `f`.
struct Asks<'n>(&'n [String], bool);

impl Asks<'_> {
    fn on(&mut self, e: &ast::Expr) {
        self.1 |= matches!(super::strip(e), ast::Expr::Ident(i) if self.0.iter().any(|n| *n == *i.sym));
    }
}

impl Visit for Asks<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            match (&**f, &c.args[..]) {
                (ast::Expr::Ident(f), [a]) if &*f.sym == "String" => self.on(&a.expr),
                (ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }), []) if &*p.sym == "toString" => self.on(obj),
                _ => {}
            }
        }
        c.visit_children_with(self);
    }
    fn visit_tpl(&mut self, t: &ast::Tpl) {
        t.exprs.iter().for_each(|e| self.on(e));
        t.visit_children_with(self);
    }
}
