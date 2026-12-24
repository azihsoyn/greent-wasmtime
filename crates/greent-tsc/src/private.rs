//! `#x` members of classes: fields and methods whose names start with `#`,
//! which no other member can have.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

/// The private names of the classes around what is visited, innermost last,
/// and what they are called.
#[derive(Default)]
pub(super) struct Private(Vec<HashMap<String, String>>);

impl VisitMut for Private {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.super_class.visit_mut_with(self);
        // `#x` of a class and `#x` of the one it extends are not the same.
        let end = if c.super_class.is_some() { format!("%{}", c.span.lo.0) } else { String::new() };
        let own = c.body.iter().filter_map(|m| match m {
            ast::ClassMember::PrivateProp(p) => Some(&p.key.name),
            ast::ClassMember::PrivateMethod(m) => Some(&m.key.name),
            _ => None,
        });
        self.0.push(own.map(|n| (n.to_string(), format!("#{n}{end}"))).collect());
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
