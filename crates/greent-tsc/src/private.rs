//! `#x` members of classes: fields and methods whose names start with `#`,
//! which no other member can have.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The private names of the classes around what is visited, innermost last,
/// and what they are called; the names of the classes that are declared.
#[derive(Default)]
pub(super) struct Private(Vec<HashMap<String, String>>, Vec<String>);

/// What the private names of class `c` end with: `#x` of a class and `#x` of
/// the one it extends are not the same.
fn end(c: &ast::Class) -> String {
    if c.super_class.is_some() { format!("%{}", c.span.lo.0) } else { String::new() }
}

/// The private names of class `c`, and what they are called.
fn names(c: &ast::Class) -> HashMap<String, String> {
    let own = c.body.iter().filter_map(|m| match m {
        ast::ClassMember::PrivateProp(p) => Some(&p.key.name),
        ast::ClassMember::PrivateMethod(m) => Some(&m.key.name),
        _ => None,
    });
    let end = end(c);
    own.map(|n| (n.to_string(), format!("#{n}{end}"))).collect()
}

/// `outer.#x` in a class in a method of the class that has `#x`. The one
/// inside goes to the top level (`nested.rs`), where `#x` would mean nothing.
#[derive(Default)]
pub(super) struct Outer(pub(super) Vec<HashMap<String, String>>, pub(super) bool);

/// `static #x` of a class in a function, as `static "%#x"`: each call of the
/// function makes another class, which `nested.rs` does for fields with names.
pub(super) struct OfCalls(pub(super) bool);

impl VisitMut for OfCalls {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let old = std::mem::replace(&mut self.0, true);
        f.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let old = std::mem::replace(&mut self.0, true);
        f.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let mut stored = Stored::default();
        if self.0 {
            c.visit_with(&mut stored);
        }
        let mut own = HashMap::new();
        for m in &mut c.body {
            let ast::ClassMember::PrivateProp(p) = m else { continue };
            let fixed = matches!(p.value.as_deref(), Some(ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_))) && !stored.0.contains(&*p.key.name);
            if !self.0 || !p.is_static || fixed {
                continue;
            }
            let new = format!("%#{}", p.key.name);
            let key = ast::PropName::Ident(ast::IdentName::new(new.as_str().into(), p.key.span));
            own.insert(p.key.name.to_string(), new);
            *m = ast::ClassMember::ClassProp(ast::ClassProp { span: p.span, key, value: p.value.take(), is_static: true, ..Default::default() });
        }
        if !own.is_empty() {
            c.visit_mut_with(&mut Outer(vec![own, HashMap::new()], true));
        }
        c.visit_mut_children_with(self);
    }
}

/// The private names that are stored in.
#[derive(Default)]
struct Stored(HashSet<String>);

impl Stored {
    fn add(&mut self, e: &ast::MemberProp) {
        if let ast::MemberProp::PrivateName(n) = e {
            self.0.insert(n.name.to_string());
        }
    }
}

impl Visit for Stored {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            self.add(&m.prop);
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(m) = super::strip(&u.arg) {
            self.add(&m.prop);
        }
        u.visit_children_with(self);
    }
    // `[A.#x] = [1]`
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = &**e {
                self.add(&m.prop);
            }
        }
        p.visit_children_with(self);
    }
}

impl VisitMut for Outer {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        // The types of JavaScript are found by the names as they are.
        let own = if self.1 && c.super_class.is_some() { HashMap::new() } else { names(c) };
        self.0.push(own);
        c.visit_mut_children_with(self);
        self.0.pop();
    }
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        if let (ast::MemberProp::PrivateName(n), Some((own, around))) = (&*p, self.0.split_last()) {
            if !own.contains_key(&*n.name) {
                if let Some(new) = around.iter().rev().find_map(|c| c.get(&*n.name)) {
                    *p = ast::MemberProp::Ident(ast::IdentName::new(new.as_str().into(), n.span));
                }
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

impl VisitMut for Private {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        self.1.push(c.ident.sym.to_string());
        c.class.visit_mut_with(self);
        self.1.pop();
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        // `#x in o`: only what the class made has it.
        if let ast::Expr::Bin(b) = e {
            if let (ast::BinaryOp::In, ast::Expr::PrivateName(n), Some(class)) = (b.op, &*b.left, self.1.last()) {
                if self.0.last().is_some_and(|c| c.contains_key(&*n.name)) {
                    let right = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(class.as_str().into(), n.span)));
                    let left = std::mem::replace(&mut b.right, right);
                    b.left = left;
                    b.op = ast::BinaryOp::InstanceOf;
                }
            }
        }
        e.visit_mut_children_with(self);
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.super_class.visit_mut_with(self);
        let end = end(c);
        self.0.push(names(c));
        for m in &mut c.body {
            let key = |n: &ast::PrivateName| ast::PropName::Ident(ast::IdentName::new(format!("#{}{end}", n.name).into(), n.span));
            let new = match m {
                ast::ClassMember::PrivateProp(p) => ast::ClassMember::ClassProp(ast::ClassProp {
                    span: p.span,
                    key: key(&p.key),
                    value: p.value.take(),
                    type_ann: p.type_ann.take(),
                    is_static: p.is_static,
                    is_optional: p.is_optional,
                    readonly: p.readonly,
                    definite: p.definite,
                    ..Default::default()
                }),
                ast::ClassMember::PrivateMethod(m) => {
                    ast::ClassMember::Method(ast::ClassMethod { span: m.span, key: key(&m.key), function: std::mem::take(&mut m.function), kind: m.kind, is_static: m.is_static, ..Default::default() })
                }
                _ => continue,
            };
            *m = new;
        }
        c.body.visit_mut_with(self);
        self.0.pop();
    }

    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        if let ast::MemberProp::PrivateName(n) = p {
            if let Some(new) = self.0.iter().rev().find_map(|c| c.get(&*n.name)) {
                *p = ast::MemberProp::Ident(ast::IdentName::new(new.as_str().into(), n.span));
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}
