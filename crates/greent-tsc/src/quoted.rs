//! `{ "content-type": string; 404: string }` and `"max-age" = 0` in a class:
//! names in quotes and numbers as plain names, which the compiler keeps as
//! text and need not be identifiers.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

/// With the names of methods that were in quotes.
#[derive(Default)]
struct Names {
    methods: HashSet<String>,
}

/// The text of a name in a type.
fn text(key: &ast::Expr) -> Option<ast::PropName> {
    match key {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(ast::PropName::Str(s.clone())),
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(ast::PropName::Num(n.clone())),
        _ => None,
    }
}

fn signature(key: &mut ast::Expr, computed: bool, span: swc_common::Span) {
    if let Some(name) = text(key).filter(|_| !computed).and_then(|k| super::objects::prop_name(&k)) {
        *key = ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    }
}

/// The names of members of classes are also those of functions in the wasm
/// text, which has no quotes or spaces in them.
fn member(key: &mut ast::PropName, span: swc_common::Span) -> Option<String> {
    if !matches!(key, ast::PropName::Str(_) | ast::PropName::Num(_)) {
        return None;
    }
    let plain = |n: &String| n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '-' | ':' | '/')) && n != "constructor";
    let name = super::objects::prop_name(key).filter(plain)?;
    *key = ast::PropName::Ident(ast::IdentName::new(name.as_str().into(), span));
    Some(name)
}

impl VisitMut for Names {
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        signature(&mut p.key, p.computed, p.span);
        p.visit_mut_children_with(self);
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        signature(&mut m.key, m.computed, m.span);
        m.visit_mut_children_with(self);
    }

    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        member(&mut p.key, p.span);
        p.visit_mut_children_with(self);
    }

    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        match p {
            ast::Prop::Getter(g) => self.methods.extend(member(&mut g.key, g.span)),
            ast::Prop::Setter(s) => self.methods.extend(member(&mut s.key, s.span)),
            _ => {}
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        self.methods.extend(member(&mut m.key, m.span));
        m.visit_mut_children_with(self);
    }
}

/// `x["max-age"]` as `x.max-age`, for the names of such methods.
struct Uses(HashSet<String>);

impl VisitMut for Uses {
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        p.visit_mut_children_with(self);
        let ast::MemberProp::Computed(c) = p else { return };
        if let Some(name) = text(&c.expr).and_then(|k| super::objects::prop_name(&k)).filter(|n| self.0.contains(n)) {
            *p = ast::MemberProp::Ident(ast::IdentName::new(name.into(), c.span));
        }
    }
}

pub(super) fn plain(m: &mut ast::Module) {
    let mut names = Names::default();
    m.visit_mut_with(&mut names);
    if !names.methods.is_empty() {
        m.visit_mut_with(&mut Uses(names.methods));
    }
}
