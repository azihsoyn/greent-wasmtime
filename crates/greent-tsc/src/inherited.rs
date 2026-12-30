//! What JavaScript asks of objects and prototypes that every object has:
//!
//! ```js
//! const has = {}.hasOwnProperty;
//! const names = Object.getOwnPropertyNames(P.prototype);
//! class P { ["m"]() {} }
//! ```

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident, text};
use super::strip;

fn dot(obj: ast::Expr, name: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })
}

/// The methods of a class, whether something adds others, and the constants
/// that are `{}`.
#[derive(Default)]
struct Found {
    classes: HashMap<String, Option<Vec<String>>>,
    empty: HashSet<String>,
    /// Variables of which a property is stored.
    stored: HashSet<String>,
}

fn prototype(e: &ast::Expr) -> Option<&str> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident().map(|i| &*i.sym),
        _ => None,
    }
}

fn methods(c: &ast::Class) -> Option<Vec<String>> {
    let mut names = vec!["constructor".to_string()];
    for m in &c.body {
        let name = match m {
            ast::ClassMember::Method(m) if !m.is_static => match &m.key {
                // Symbols are no names here.
                ast::PropName::Computed(k) if matches!(strip(&k.expr), ast::Expr::Member(s) if s.obj.is_ident_ref_to("Symbol")) => continue,
                k => super::objects::prop_name(k)?,
            },
            _ => continue,
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Some(names)
}

impl Visit for Found {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let own = methods(&c.class);
        self.classes.entry(c.ident.sym.to_string()).and_modify(|n| *n = None).or_insert(own);
        c.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.classes.insert(f.ident.sym.to_string(), None);
        f.visit_children_with(self);
    }
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            if let (ast::Pat::Ident(i), Some(ast::Expr::Object(o)), true) = (&d.name, d.init.as_deref().map(strip), v.kind == ast::VarDeclKind::Const) {
                if o.props.is_empty() {
                    self.empty.insert(i.id.sym.to_string());
                }
            }
        }
        v.visit_children_with(self);
    }
    fn visit_assign_target(&mut self, t: &ast::AssignTarget) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = t {
            self.stored.extend(m.obj.as_ident().map(|i| i.sym.to_string()));
            // `P.prototype.x = ...`
            if let Some(p) = prototype(&m.obj) {
                self.classes.insert(p.to_string(), None);
            }
        }
        t.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // `Object.defineProperty(P.prototype, ...)` and `f(P.prototype)`
        if !super::is_member(&c.callee, "Object", "getOwnPropertyNames") {
            for a in &c.args {
                if let Some(p) = prototype(&a.expr) {
                    self.classes.insert(p.to_string(), None);
                }
                self.stored.extend(a.expr.as_ident().map(|i| i.sym.to_string()));
            }
        }
        c.visit_children_with(self);
    }
}

struct Rewrite(Found);

impl Rewrite {
    /// `x.toString`, which is not called, for an `x` that is a name.
    fn common(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::Expr::Member(m) = e else { return None };
        let (of, name) = match (strip(&m.obj), &m.prop) {
            (of @ (ast::Expr::Ident(_) | ast::Expr::Object(_)), ast::MemberProp::Ident(p)) => (of, &*p.sym),
            _ => return None,
        };
        if !matches!(name, "hasOwnProperty" | "toString" | "valueOf" | "isPrototypeOf" | "propertyIsEnumerable") {
            return None;
        }
        let span = m.span;
        let plain = dot(dot(ident("Object", span), "prototype", span), name, span);
        match of {
            ast::Expr::Object(o) => o.props.is_empty().then_some(plain),
            ast::Expr::Ident(i) if self.0.empty.contains(&*i.sym) && !self.0.stored.contains(&*i.sym) => Some(plain),
            _ => None,
        }
    }
}

impl VisitMut for Rewrite {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        // `x.toString()` is a call of it, and not a value.
        if let ast::Callee::Expr(f) = &mut c.callee {
            match &mut **f {
                ast::Expr::Member(m) => m.obj.visit_mut_with(self),
                f => f.visit_mut_with(self),
            }
        }
        c.args.visit_mut_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let Some(new) = self.common(e) {
            *e = new;
            return;
        }
        if let ast::Expr::Call(c) = e {
            if let (true, [a]) = (super::is_member(&c.callee, "Object", "getOwnPropertyNames"), &c.args[..]) {
                if let Some(Some(names)) = prototype(&a.expr).and_then(|p| self.0.classes.get(p)) {
                    let elems = names.iter().map(|n| Some(arg(text(n, c.span)))).collect();
                    *e = ast::Expr::Array(ast::ArrayLit { span: c.span, elems });
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
    }
    /// `["m"]() {}` as `m() {}`
    fn visit_mut_prop_name(&mut self, n: &mut ast::PropName) {
        n.visit_mut_children_with(self);
        let ast::PropName::Computed(c) = &*n else { return };
        let name = match strip(&c.expr) {
            ast::Expr::Lit(ast::Lit::Str(s)) => s.clone(),
            _ => return,
        };
        // `{ ["__proto__"]: 1 }` is another thing.
        if name.value.as_str().is_some_and(|s| !s.is_empty() && s != "__proto__" && s != "constructor") {
            *n = ast::PropName::Str(name);
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut found = Found::default();
    m.visit_with(&mut found);
    m.visit_mut_with(&mut Rewrite(found));
}
