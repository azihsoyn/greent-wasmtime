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

/// Names that passes know. `(function (global) { ... })(this)` is common, next
/// to `typeof global` for that of Node.
fn language(name: &str) -> bool {
    name == "global" || KNOWN.contains(&name)
}

/// The names that patterns bind, and those that functions and classes in the
/// body have, which programs can ask for.
struct Bound<'n> {
    /// The variables of the file that hold modules.
    modules: &'n HashSet<String>,
    names: HashSet<String>,
    shown: HashSet<String>,
}

impl<'n> Bound<'n> {
    fn new(modules: &'n HashSet<String>) -> Bound<'n> {
        Bound { modules, names: HashSet::new(), shown: HashSet::new() }
    }
}

impl Visit for Bound<'_> {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.names.extend(Some(i.id.sym.to_string()).filter(|n| language(n)));
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.names.extend(Some(p.key.id.sym.to_string()).filter(|n| language(n)));
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        // `const { Buffer } = require("buffer")` is the one of the language.
        let mut asks = Requires(self.modules, false);
        d.init.visit_with(&mut asks);
        // Lodash has `var Symbol = root.Symbol` in functions.
        if !asks.1 || matches!(&d.name, ast::Pat::Ident(i) if &*i.id.sym == "Symbol") {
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

struct Requires<'n>(&'n HashSet<String>, bool);

impl Visit for Requires<'_> {
    /// `getNative(root, "Map")` can be another one.
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.callee.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 |= matches!(&*i.sym, "require" | "globalThis" | "global" | "self" | "window" | "root") && !self.0.contains(&*i.sym);
    }
}

/// Every such name in a function, which are all its own or those of what is
/// in it.
struct Rename<'n>(&'n HashSet<String>, &'static str);

/// Classes of the library that only it uses where the program has classes with
/// the same names, as packages for older engines have.
const APART: [&str; 2] = ["AbortSignal", "AbortController"];

impl VisitMut for Rename<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if self.0.contains(&*i.sym) {
            i.sym = format!("{}{}", i.sym, self.1).into();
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

/// The variables of the file that hold modules, and the names that the file
/// declares itself.
struct Functions(HashSet<String>, HashSet<String>);

fn own(bound: Bound) -> Option<HashSet<String>> {
    let names: HashSet<String> = bound.names.difference(&bound.shown).cloned().collect();
    (!names.is_empty()).then_some(names)
}

impl VisitMut for Functions {
    /// `{ Array: function Array(x) { ... } }`: only that function can use the
    /// name, which it still has.
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        f.visit_mut_children_with(self);
        let Some(name) = f.ident.as_ref().map(|i| i.sym.to_string()) else { return };
        if KNOWN.contains(&&*name) && !self.1.contains(&name) {
            f.visit_mut_with(&mut Rename(&HashSet::from([name]), "%c0"));
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let mut bound = Bound::new(&self.0);
        f.params.visit_with(&mut bound);
        if let Some(b) = &f.body {
            b.stmts.visit_with(&mut bound);
        }
        if let Some(names) = own(bound) {
            f.visit_mut_children_with(&mut Rename(&names, "$own"));
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let mut bound = Bound::new(&self.0);
        f.params.visit_with(&mut bound);
        if let ast::ArrowFunctionBody::FunctionBody(b) = &*f.body {
            b.stmts.visit_with(&mut bound);
        }
        if let Some(names) = own(bound) {
            f.visit_mut_children_with(&mut Rename(&names, "$own"));
        }
        f.visit_mut_children_with(self);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut modules = HashSet::new();
    for i in &m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in &v.decls {
            // `var global = require("ext/global-this")`
            if let (ast::Pat::Ident(i), Some(ast::Expr::Call(c))) = (&d.name, d.init.as_deref()) {
                if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(r) if &*r.sym == "require")) {
                    modules.insert(i.id.sym.to_string());
                }
            }
        }
    }
    let none = HashSet::new();
    let mut top = Bound::new(&none);
    m.body.iter().for_each(|i| i.visit_with(&mut top));
    let names = top.names.into_iter().chain(top.shown).collect();
    m.visit_mut_with(&mut Functions(modules, names));
}

/// Gives the classes of `APART` other names, each with the one to show.
pub(super) fn apart(m: &mut ast::Module) -> Vec<(String, String)> {
    let apart: HashSet<String> = m.body.iter().filter_map(|i| i.as_stmt()?.as_decl()?.as_class()).map(|c| c.ident.sym.to_string()).filter(|n| APART.contains(&&**n)).collect();
    if !apart.is_empty() {
        m.visit_mut_with(&mut Rename(&apart, "%mine"));
    }
    apart.into_iter().map(|n| (format!("{n}%mine"), n)).collect()
}
