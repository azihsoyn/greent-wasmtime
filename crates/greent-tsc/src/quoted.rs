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

/// Those of members of classes, unless the compiler makes such names itself.
fn member(key: &mut ast::PropName, span: swc_common::Span) -> Option<String> {
    if !matches!(key, ast::PropName::Str(_) | ast::PropName::Num(_)) {
        return None;
    }
    let plain = |n: &String| !n.contains(['%', '@', '#', '.']) && !["get ", "set "].iter().any(|k| n.starts_with(k)) && n != "constructor";
    let name = super::objects::prop_name(key).filter(plain)?;
    *key = ast::PropName::Ident(ast::IdentName::new(name.as_str().into(), span));
    Some(name)
}

/// `"a"` as a plain name.
fn unquoted_name(s: &ast::Str) -> Option<ast::IdentName> {
    let name = s.value.to_string_lossy();
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$')) && !name.starts_with(|c: char| c.is_ascii_digit());
    (plain && !name.is_empty() && !name.starts_with("__")).then(|| ast::IdentName::new((&*name).into(), s.span))
}

/// `{ "a": 1 }` as `{ a: 1 }`.
fn unquoted(key: &mut ast::PropName) {
    let ast::PropName::Str(s) = key else { return };
    if let Some(name) = unquoted_name(s) {
        *key = ast::PropName::Ident(name);
    }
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

/// The names of the methods of the classes.
fn methods(m: &ast::Module) -> HashSet<String> {
    struct Methods(HashSet<String>);
    impl swc_ecma_visit::Visit for Methods {
        fn visit_class_method(&mut self, m: &ast::ClassMethod) {
            if m.kind == ast::MethodKind::Method {
                self.0.extend(super::objects::prop_name(&m.key));
            }
            swc_ecma_visit::VisitWith::visit_children_with(m, self);
        }
    }
    let mut all = Methods(HashSet::new());
    swc_ecma_visit::VisitWith::visit_with(m, &mut all);
    all.0
}

/// `board["_moves"]()`, which calls a private method from outside, as
/// `board._moves()`.
struct Hidden(HashSet<String>);

impl VisitMut for Hidden {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = c else { return };
        let ast::Expr::Member(m) = &mut **f else { return };
        let ast::MemberProp::Computed(k) = &m.prop else { return };
        if let Some(name) = text(&k.expr).and_then(|k| super::objects::prop_name(&k)).filter(|n| self.0.contains(n)) {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), k.span));
        }
    }
}

/// The fields of the classes in a file of JavaScript: `"x-name";`.
pub(super) fn fields(m: &mut ast::Module) {
    struct Fields(HashSet<String>);
    impl VisitMut for Fields {
        fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
            self.0.extend(member(&mut m.key, m.span));
            m.visit_mut_children_with(self);
        }
        fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
            let name = member(&mut p.key, p.span);
            // A static one is read from the class, as methods are.
            self.0.extend(name.filter(|_| p.is_static));
            p.visit_mut_children_with(self);
        }
        // `x["a"]` as `x.a`.
        fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
            m.visit_mut_children_with(self);
            // Of these, only the names that are there can be read as `x.a`.
            if matches!(&*m.obj, ast::Expr::Ident(i) if ["JSON", "Math", "Reflect", "console", "performance"].contains(&&*i.sym)) {
                return;
            }
            if let ast::MemberProp::Computed(c) = &m.prop {
                if let Some(name) = c.expr.as_lit().and_then(|l| if let ast::Lit::Str(s) = l { unquoted_name(s) } else { None }) {
                    m.prop = ast::MemberProp::Ident(name);
                }
            }
        }
        fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
            match p {
                ast::Prop::KeyValue(kv) => unquoted(&mut kv.key),
                ast::Prop::Method(m) => unquoted(&mut m.key),
                _ => {}
            }
            p.visit_mut_children_with(self);
        }
    }
    let mut fields = Fields(HashSet::new());
    m.visit_mut_with(&mut fields);
    if !fields.0.is_empty() {
        m.visit_mut_with(&mut Uses(fields.0));
    }
}

pub(super) fn plain(m: &mut ast::Module) {
    let mut names = Names::default();
    m.visit_mut_with(&mut names);
    m.visit_mut_with(&mut Hidden(methods(m)));
    // `xs["length"]` is that of any array or string.
    names.methods.insert("length".into());
    m.visit_mut_with(&mut Uses(names.methods));
}
