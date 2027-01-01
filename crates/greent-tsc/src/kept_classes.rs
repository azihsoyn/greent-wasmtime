//! `I.K = class { .. }` in JavaScript, where `I` is an object and the file
//! changes `I.K.prototype` or extends `I.K`. The class becomes one with a name
//! of its own, which is used in those places:
//!
//! ```js
//! I.K = class { go() {} };        // class class%7 { go() {} } I.K = class%7;
//! I.K.prototype.kind = "k";       // class%7.prototype.kind = "k";
//! I.L = class extends I.K {};     // I.L = class extends class%7 {};
//! ```

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

type Key = (String, String);

/// `I.K` with a plain name for each.
fn plain(e: &ast::Expr) -> Option<Key> {
    match strip(e) {
        ast::Expr::Member(m) => match (strip(&m.obj), &m.prop) {
            (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) => Some((i.sym.to_string(), p.sym.to_string())),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Default)]
struct Found {
    /// How often each is set.
    sets: HashMap<Key, usize>,
    /// Those whose prototype something is stored in, or that a class extends.
    used: HashSet<Key>,
    /// The objects that get names which are not known.
    computed: HashSet<String>,
    declared: HashMap<String, usize>,
}

impl Found {
    fn set(&mut self, e: &ast::Expr) {
        self.sets.entry(plain(e).unwrap_or_default()).and_modify(|n| *n += 1).or_insert(1);
        if let ast::Expr::Member(m) = strip(e) {
            if let (ast::Expr::Ident(i), ast::MemberProp::Computed(_)) = (strip(&m.obj), &m.prop) {
                self.computed.insert(i.sym.to_string());
            }
        }
    }
    fn declare(&mut self, i: &ast::Ident) {
        *self.declared.entry(i.sym.to_string()).or_default() += 1;
    }
}

impl Visit for Found {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.set(&ast::Expr::Member(m.clone()));
            // `I.K.prototype.name = value`
            if let ast::Expr::Member(p) = strip(&m.obj) {
                if matches!(&p.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                    self.used.extend(plain(&p.obj));
                }
            }
        }
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            self.declare(&i.id);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.set(&u.arg);
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete {
            self.set(&u.arg);
            self.set(&u.arg);
        }
        u.visit_children_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.used.extend(c.super_class.as_deref().and_then(plain));
        c.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declare(&i.id);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declare(&p.key.id);
        p.visit_children_with(self);
    }
    fn visit_import_specifier(&mut self, i: &ast::ImportSpecifier) {
        self.declare(i.local());
    }
}

struct Kept {
    found: Found,
    /// The names of the classes.
    names: HashMap<Key, String>,
    /// The names that they show.
    shown: Vec<(String, String)>,
}

impl Kept {
    /// The class that this statement stores, if it is one to name.
    fn take(&mut self, s: &mut ast::Stmt) -> Option<ast::Stmt> {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Assign(a) = &mut *e.expr else { return None };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
        let key = plain(&ast::Expr::Member(m.clone())).filter(|_| a.op == ast::AssignOp::Assign)?;
        let ast::Expr::Class(c) = strip(&a.right) else { return None };
        let f = &self.found;
        let once = f.sets.get(&key) == Some(&1) && f.declared.get(&key.0).is_none_or(|n| *n == 1) && !f.computed.contains(&key.0);
        if !once || !f.used.contains(&key) {
            return None;
        }
        let (mut class, own) = (c.class.clone(), c.ident.as_ref().map_or(String::new(), |i| i.sym.to_string()));
        let name = format!("class%{}", class.span.lo.0);
        if !own.is_empty() {
            class.visit_mut_with(&mut super::nested::Global::one(&own, &name));
        }
        let ident = ast::Ident::new_no_ctxt(name.as_str().into(), class.span);
        a.right = Box::new(ast::Expr::Ident(ident.clone()));
        self.shown.push((name.clone(), own));
        self.names.insert(key, name);
        Some(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident, declare: false, class })))
    }

    fn name(&self, e: &mut ast::Expr) {
        if let Some(name) = plain(e).and_then(|k| self.names.get(&k)) {
            *e = super::records::ident(name, swc_common::Spanned::span(e));
        }
    }
}

impl VisitMut for Kept {
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        let mut out = Vec::new();
        for mut i in std::mem::take(items) {
            if let ast::ModuleItem::Stmt(s) = &mut i {
                out.extend(self.take(s).map(|mut c| {
                    c.visit_mut_with(self);
                    ast::ModuleItem::Stmt(c)
                }));
            }
            i.visit_mut_with(self);
            out.push(i);
        }
        *items = out;
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.super_class.iter_mut().for_each(|e| self.name(e));
        c.visit_mut_children_with(self);
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
            self.name(&mut m.obj);
        }
        m.visit_mut_children_with(self);
    }
}

/// Gives the new names of classes, each with the one that it shows.
pub(super) fn rewrite(m: &mut ast::Module) -> Vec<(String, String)> {
    let mut found = Found::default();
    m.visit_with(&mut found);
    if found.used.is_empty() {
        return Vec::new();
    }
    let mut kept = Kept { found, names: HashMap::new(), shown: Vec::new() };
    m.visit_mut_with(&mut kept);
    kept.shown
}
