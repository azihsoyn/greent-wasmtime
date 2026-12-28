//! What TypeScript made of its `enum`s in the files of JavaScript that a
//! program uses, and fields that tell the classes there apart:
//!
//! ```js
//! var Kind; (function (Kind) { Kind["Text"] = "text"; })(Kind || (Kind = {}));
//! class Text { type = Kind.Text; }    // class Text { type: "text" = "text"; }
//! ```
//!
//! `compiled.rs` makes an object with marked keys of the `enum`. Here, once
//! the names of all files are known, its members become their values, and a
//! field that never holds another string than the one it begins with gets
//! that as its type. TypeScript's `switch (node.type)` then knows the class.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;
use super::untyped::member_prop;

/// The `raw` of a key of such an object.
pub(super) const MARK: &str = "%enum";

/// The members of the enums, by the name of the enum.
#[derive(Default)]
struct Enums(HashMap<String, HashMap<String, ast::Expr>>);

impl Enums {
    fn find(&mut self, s: &mut ast::Stmt) {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return };
        for d in &mut v.decls {
            let (ast::Pat::Ident(name), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref_mut()) else { continue };
            for p in &mut o.props {
                let ast::PropOrSpread::Prop(p) = p else { continue };
                let ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Str(k), value }) = &mut **p else { continue };
                if k.raw.as_deref() == Some(MARK) {
                    k.raw = None;
                    self.0.entry(name.id.sym.to_string()).or_default().insert(k.value.to_string_lossy().into_owned(), (**value).clone());
                }
            }
        }
    }
}

impl VisitMut for Enums {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Member(m) = e else { return };
        let ast::Expr::Ident(i) = strip(&m.obj) else { return };
        let key = match &m.prop {
            ast::MemberProp::Ident(p) => p.sym.to_string(),
            ast::MemberProp::Computed(c) => match strip(&c.expr) {
                ast::Expr::Lit(ast::Lit::Str(s)) => s.value.to_string_lossy().into_owned(),
                _ => return,
            },
            _ => return,
        };
        if let Some(value) = self.0.get(&*i.sym).and_then(|all| all.get(&key)) {
            *e = value.clone();
        }
    }
}

/// The fields that classes declare, and what stores into fields.
#[derive(Default)]
struct Fields {
    /// The class above each class.
    above: HashMap<String, String>,
    /// The classes that declare a field, by its name.
    declared: HashMap<String, Vec<String>>,
    /// The classes with `this.x = ...`, by `x`; an empty name for any other
    /// `a.x = ...`.
    stored: HashMap<String, Vec<String>>,
    class: String,
}

impl Visit for Fields {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let before = std::mem::replace(&mut self.class, c.ident.sym.to_string());
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref().map(strip) {
            self.above.insert(self.class.clone(), p.sym.to_string());
        }
        for m in &c.class.body {
            if let ast::ClassMember::ClassProp(ast::ClassProp { key: ast::PropName::Ident(k), is_static: false, .. }) = m {
                self.declared.entry(k.sym.to_string()).or_default().push(self.class.clone());
            }
        }
        c.class.visit_children_with(self);
        self.class = before;
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        let before = std::mem::take(&mut self.class);
        c.visit_children_with(self);
        self.class = before;
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            let class = if m.obj.is_this() { self.class.clone() } else { String::new() };
            self.stored.entry(member_prop(m).into()).or_default().push(class);
        }
        t.visit_children_with(self);
    }
    // `({ x: a.x } = o)`, `delete a.x`
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = strip(e) {
                self.stored.entry(member_prop(m).into()).or_default().push(String::new());
            }
        }
        p.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, strip(&u.arg)) {
            self.stored.entry(member_prop(m).into()).or_default().push(String::new());
        }
        u.visit_children_with(self);
    }
}

impl Fields {
    fn extends<'s>(&'s self, mut class: &'s str, of: &str) -> bool {
        for _ in 0..=self.above.len() {
            if class == of {
                return true;
            }
            let Some(up) = self.above.get(class) else { return false };
            class = up;
        }
        true
    }

    /// Whether the field `x` of `class` always is what the class gives it.
    fn fixed(&self, class: &str, x: &str) -> bool {
        let related = |c: &String| c.is_empty() || self.extends(c, class) || self.extends(class, c);
        !self.stored.get(x).is_some_and(|all| all.iter().any(related)) && self.declared.get(x).is_some_and(|all| all.iter().filter(|c| related(c)).count() == 1)
    }
}

struct Fixed(Fields);

impl VisitMut for Fixed {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        for m in &mut c.class.body {
            let ast::ClassMember::ClassProp(p) = m else { continue };
            let (ast::PropName::Ident(k), Some(ast::Expr::Lit(ast::Lit::Str(s))), None, false) = (&p.key, p.value.as_deref(), &p.type_ann, p.is_static) else { continue };
            if self.0.fixed(&c.ident.sym, &k.sym) {
                let lit = ast::TsType::TsLitType(ast::TsLitType { span: s.span, lit: ast::TsLit::Str(s.clone()) });
                p.type_ann = Some(Box::new(ast::TsTypeAnn { span: s.span, type_ann: Box::new(lit) }));
            }
        }
        c.visit_mut_children_with(self);
    }
}

/// `scripts` are the files of JavaScript, and `body` is the rest of the program.
pub(super) fn rewrite(scripts: &mut [Vec<ast::Stmt>], body: &mut Vec<ast::ModuleItem>) {
    let mut enums = Enums::default();
    scripts.iter_mut().flatten().for_each(|s| enums.find(s));
    if !enums.0.is_empty() {
        scripts.iter_mut().for_each(|f| f.visit_mut_with(&mut enums));
        body.visit_mut_with(&mut enums);
    }
    if body.is_empty() {
        return;
    }
    let mut fields = Fields::default();
    scripts.iter().for_each(|f| f.visit_with(&mut fields));
    body.iter().for_each(|i| i.visit_with(&mut fields));
    let mut fixed = Fixed(fields);
    scripts.iter_mut().for_each(|f| f.visit_mut_with(&mut fixed));
}
