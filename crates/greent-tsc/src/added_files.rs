//! Files of JavaScript in `node/` that become files of a program that needs
//! what they have:
//!
//! - `new Function("a", "b", text)`, where the text is only known as the
//!   program runs, is a call of `make` in `evaluator.js`.
//! - `Headers` and `WritableStream`, which are global in Node, are in `web.js`;
//!   `Blob` and `File` are in `blob.js`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{by_name::{all_globals, made_function}, records::ident};

/// Each file, its text, and the names in programs of what it exports.
const FILES: [(&str, &str, &[(&str, &str)]); 3] = [
    ("greent:evaluator.js", include_str!("node/evaluator.js"), &[(MAKE, "make")]),
    ("greent:web.js", include_str!("node/web.js"), &[("Headers", "Headers"), ("WritableStream", "WritableStream")]),
    ("greent:blob.js", include_str!("node/blob.js"), &[("Blob", "Blob"), ("File", "File")]),
];
const MAKE: &str = "$$from_text";

struct Calls;

impl VisitMut for Calls {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // `Function("return this")()` is known.
        if all_globals(e) {
            return;
        }
        e.visit_mut_children_with(self);
        let Some(args) = made_function(e) else { return };
        let (span, args) = (e.span(), args.to_vec());
        *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(MAKE, span))), args, ..Default::default() });
    }
}

/// Whether the file has a `Function` of its own.
struct Own(bool);

impl Visit for Own {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0 |= &*i.sym == "Function";
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0 |= &*f.ident.sym == "Function";
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0 |= &*c.ident.sym == "Function";
        c.visit_children_with(self);
    }
}

/// Before the file is rewritten for the common base.
pub(super) fn rewrite(m: &mut ast::Module) {
    let mut own = Own(false);
    m.visit_with(&mut own);
    if !own.0 {
        m.visit_mut_with(&mut Calls);
    }
}

/// The names of a file that are read and that nothing in it declares.
#[derive(Default)]
struct Names {
    read: HashMap<String, Span>,
    declared: HashSet<String>,
}

impl Visit for Names {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.read.insert(i.sym.to_string(), i.span);
        }
        self.declared.extend(match e {
            ast::Expr::Fn(f) => f.ident.as_ref().map(|i| i.sym.to_string()),
            ast::Expr::Class(c) => c.ident.as_ref().map(|i| i.sym.to_string()),
            _ => None,
        });
        e.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declared.insert(i.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared.insert(p.key.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.declared.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.declared.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_import_specifier(&mut self, i: &ast::ImportSpecifier) {
        self.declared.insert(i.local().sym.to_string());
    }
}

/// The imports of those files that the module needs.
pub(super) fn imports(m: &ast::Module) -> Vec<ast::ImportDecl> {
    let mut names = Names::default();
    m.visit_with(&mut names);
    let mut out = Vec::new();
    for (file, _, all) in &FILES {
        for (local, name) in *all {
            let Some(&span) = names.read.get(*local).filter(|_| !names.declared.contains(*local)) else { continue };
            let named = ast::ImportNamedSpecifier { span, local: ast::Ident::new_no_ctxt((*local).into(), span), imported: Some(ast::ModuleExportName::Ident(ast::Ident::new_no_ctxt((*name).into(), span))), is_type_only: false };
            let src = ast::Str { span: DUMMY_SP, value: (*file).into(), raw: None };
            out.push(ast::ImportDecl { span, specifiers: vec![ast::ImportSpecifier::Named(named)], src: Box::new(src), type_only: false, with: None, phase: ast::ImportPhase::Evaluation });
        }
    }
    out
}

/// The path and the text of such a file.
pub(super) fn source(spec: &str) -> Option<(&'static str, &'static str)> {
    FILES.iter().find(|f| f.0 == spec).map(|f| (f.0.strip_prefix("greent:").unwrap_or(f.0), f.1))
}
