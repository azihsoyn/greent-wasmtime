//! Objects with getters or setters that are written as literals, in
//! JavaScript: they have a type of their own, with what is written there. If
//! the program stores properties with other names in some object, they get a
//! table for them (`grown.rs`) and are `any`:
//! `const q = { get size() { return n; } }; q.drained = f;`

use std::collections::HashSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;

fn accessor(p: &ast::PropOrSpread) -> bool {
    matches!(p, ast::PropOrSpread::Prop(p) if matches!(**p, ast::Prop::Getter(_) | ast::Prop::Setter(_)))
}

/// What the program stores in objects other than `this`.
#[derive(Default)]
struct Stored {
    names: HashSet<String>,
    /// Whether some name is only known when the program runs.
    computed: bool,
    literals: bool,
}

impl Visit for Stored {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            match &m.prop {
                _ if m.obj.is_this() => {}
                ast::MemberProp::Ident(p) if !matches!(&*p.sym, "prototype" | "exports" | "length") => _ = self.names.insert(p.sym.to_string()),
                ast::MemberProp::Computed(k) => match super::strip(&k.expr) {
                    ast::Expr::Lit(ast::Lit::Num(_)) => {}
                    ast::Expr::Lit(ast::Lit::Str(s)) => _ = self.names.insert(s.value.to_string_lossy().into_owned()),
                    _ => self.computed = true,
                },
                _ => {}
            }
        }
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.computed |= super::is_member(&c.callee, "Object", "assign") && !matches!(c.args.first().map(|a| super::strip(&a.expr)), Some(ast::Expr::Object(_)));
        c.visit_children_with(self);
    }
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        self.literals |= o.props.iter().any(accessor);
        o.visit_children_with(self);
    }
}

struct Tables(Stored);

fn as_any(e: ast::Expr, span: Span) -> ast::Expr {
    let type_ann = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e), type_ann })) })
}

impl Tables {
    fn open(&self, p: &mut ast::Prop) {
        let over = |k: &ast::PropName| self.0.computed || prop_name(k).is_some_and(|n| self.0.names.contains(&n));
        let (key, value) = match p {
            ast::Prop::Shorthand(i) if self.0.computed || self.0.names.contains(&*i.sym) => (ast::PropName::Ident(i.clone().into()), ast::Expr::Ident(i.clone())),
            ast::Prop::KeyValue(kv) if over(&kv.key) => (kv.key.clone(), (*kv.value).clone()),
            ast::Prop::Method(m) if over(&m.key) => (m.key.clone(), ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
            _ => return,
        };
        let span = value.span();
        *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(as_any(value, span)) });
    }
}

impl VisitMut for Tables {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Object(o) = e else { return };
        if !o.props.iter().any(accessor) {
            return;
        }
        let mut own = HashSet::new();
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return };
            own.extend(match &**p {
                ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                ast::Prop::Method(m) => prop_name(&m.key),
                ast::Prop::Getter(g) => prop_name(&g.key),
                ast::Prop::Setter(s) => prop_name(&s.key),
                ast::Prop::Assign(_) => None,
            });
        }
        let span = o.span;
        // What is stored over can become anything.
        for p in &mut o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            self.open(p);
        }
        if !self.0.computed && self.0.names.is_subset(&own) {
            return;
        }
        let key = ast::PropName::Ident(ast::IdentName::new(super::grown::MORE.into(), span));
        let nothing = super::untyped::no_table(span);
        o.props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(nothing) }))));
        let made = std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span }));
        *e = as_any(made, span);
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut stored = Stored::default();
    files.iter().for_each(|f| f.visit_with(&mut stored));
    if stored.literals {
        let mut tables = Tables(stored);
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut tables));
    }
}
