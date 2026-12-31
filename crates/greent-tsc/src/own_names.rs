//! Parameters and variables of functions with the name of one of the
//! language's own classes, in JavaScript:
//!
//! ```js
//! function later(Promise, f) { return new Promise(f); }
//! later(options.Promise, f);
//! ```
//!
//! Many passes know `Promise` and the like by name, so such a variable gets
//! another one, in all of its function.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::class_values::KNOWN;

/// The names that patterns bind, and those that functions and classes in the
/// body have, which programs can ask for.
#[derive(Default)]
struct Bound {
    names: HashSet<String>,
    shown: HashSet<String>,
}

impl Visit for Bound {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.names.extend(Some(i.id.sym.to_string()).filter(|n| KNOWN.contains(&&**n)));
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.names.extend(Some(p.key.id.sym.to_string()).filter(|n| KNOWN.contains(&&**n)));
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        // `const { Buffer } = require("buffer")` is the one of the language.
        let mut asks = Requires(false);
        d.init.visit_with(&mut asks);
        if !asks.0 {
            d.name.visit_with(self);
        }
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.shown.insert(f.ident.sym.to_string());
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.shown.insert(c.ident.sym.to_string());
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

struct Requires(bool);

impl Visit for Requires {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= matches!(&*i.sym, "require" | "globalThis" | "global" | "self" | "window" | "root");
    }
}

/// Every such name in a function, which are all its own or those of what is
/// in it.
struct Rename<'n>(&'n HashSet<String>);

fn new_name(name: &str) -> String {
    format!("{name}$own")
}

impl VisitMut for Rename<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if self.0.contains(&*i.sym) {
            i.sym = new_name(&i.sym).into();
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if self.0.contains(&*i.sym) {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(i.clone())) });
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_object_pat_prop(&mut self, p: &mut ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            if self.0.contains(&*a.key.id.sym) {
                let key = ast::PropName::Ident(ast::IdentName::new(a.key.id.sym.clone(), a.span));
                let name = ast::Pat::Ident(a.key.clone());
                let value = match a.value.take() {
                    Some(right) => ast::Pat::Assign(ast::AssignPat { span: a.span, left: Box::new(name), right }),
                    None => name,
                };
                *p = ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key, value: Box::new(value) });
            }
        }
        p.visit_mut_children_with(self);
    }
}

struct Functions;

fn own(bound: Bound) -> Option<HashSet<String>> {
    let names: HashSet<String> = bound.names.difference(&bound.shown).cloned().collect();
    (!names.is_empty()).then_some(names)
}

impl VisitMut for Functions {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let mut bound = Bound::default();
        f.params.visit_with(&mut bound);
        if let Some(b) = &f.body {
            b.stmts.visit_with(&mut bound);
        }
        if let Some(names) = own(bound) {
            f.visit_mut_children_with(&mut Rename(&names));
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let mut bound = Bound::default();
        f.params.visit_with(&mut bound);
        if let ast::ArrowFunctionBody::FunctionBody(b) = &*f.body {
            b.stmts.visit_with(&mut bound);
        }
        if let Some(names) = own(bound) {
            f.visit_mut_children_with(&mut Rename(&names));
        }
        f.visit_mut_children_with(self);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Functions);
}
