//! `const require = createRequire(import.meta.url)` in a module: each
//! `require("./data.json")` of it becomes an import.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::strip;

fn of_module(i: &ast::ImportDecl) -> bool {
    matches!(i.src.value.as_str(), Some("module" | "node:module"))
}

struct Calls<'t> {
    /// The file of the module of this name, if there is one.
    file: &'t dyn Fn(&str) -> Option<String>,
    makers: HashSet<String>,
    requires: HashSet<String>,
    imports: Vec<ast::ModuleItem>,
    names: Vec<String>,
}

impl Calls<'_> {
    /// `createRequire(import.meta.url)`
    fn makes(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) if f.as_ident().is_some_and(|i| self.makers.contains(&*i.sym)))
    }
}

impl VisitMut for Calls<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &*e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let requires = |f: &ast::Expr| strip(f).as_ident().is_some_and(|i| self.requires.contains(&*i.sym)) || self.makes(f);
        // `require.resolve("name")`
        let resolve = matches!(strip(f), ast::Expr::Member(m) if requires(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "resolve"));
        let [a] = &c.args[..] else { return };
        let ast::Expr::Lit(ast::Lit::Str(s)) = strip(&a.expr) else { return };
        if !resolve && !requires(f) {
            return;
        }
        let span: Span = c.span;
        let of = s.value.to_string_lossy().into_owned();
        let Some(file) = (self.file)(&of) else {
            *e = super::this::call("__noModule", vec![super::records::text(&of, span)], span);
            return;
        };
        if resolve {
            *e = super::records::text(&file, span);
            return;
        }
        let at = self.names.iter().position(|n| *n == of).unwrap_or_else(|| {
            let local = ast::Ident::new_no_ctxt(format!("%required{}", self.names.len()).into(), span);
            let specifiers = vec![ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local })];
            let import = ast::ImportDecl { span, specifiers, src: Box::new(s.clone()), type_only: false, with: None, phase: ast::ImportPhase::Evaluation };
            self.imports.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(import)));
            self.names.push(of);
            self.names.len() - 1
        });
        *e = super::records::ident(&format!("%required{at}"), span);
    }
}

pub(super) fn rewrite(m: &mut ast::Module, file: &dyn Fn(&str) -> Option<String>) {
    let mut makers = HashSet::new();
    for i in &m.body {
        let ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) = i else { continue };
        if of_module(i) {
            for s in &i.specifiers {
                let ast::ImportSpecifier::Named(n) = s else { return };
                if n.imported.as_ref().map_or(&*n.local.sym == "createRequire", |i| &**i.atom() == "createRequire") {
                    makers.insert(n.local.sym.to_string());
                }
            }
        }
    }
    if makers.is_empty() {
        return;
    }
    let mut calls = Calls { file, makers, requires: HashSet::new(), imports: Vec::new(), names: Vec::new() };
    for i in &mut m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        v.decls.retain(|d| {
            let made = d.init.as_deref().is_some_and(|e| calls.makes(e));
            match &d.name {
                ast::Pat::Ident(n) if made => {
                    calls.requires.insert(n.id.sym.to_string());
                    false
                }
                _ => true,
            }
        });
    }
    m.visit_mut_with(&mut calls);
    m.body.retain(|i| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => !v.decls.is_empty(),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => !(of_module(i) && i.specifiers.len() == 1),
        _ => true,
    });
    m.body.splice(0..0, calls.imports);
}
