//! `set x(v) { .. }` without a type for `v`: the one of the getter, or that of
//! the field that the getter gives.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::desugar::shown_type;

/// The name of a member; private ones start with `#`.
fn key(m: &ast::ClassMember) -> Option<String> {
    match m {
        ast::ClassMember::Method(m) => super::objects::prop_name(&m.key),
        ast::ClassMember::ClassProp(p) => super::objects::prop_name(&p.key),
        ast::ClassMember::PrivateMethod(m) => Some(format!("#{}", m.key.name)),
        ast::ClassMember::PrivateProp(p) => Some(format!("#{}", p.key.name)),
        _ => None,
    }
}

/// What `return this.x` and `return this.x * 2` give.
fn gives(ret: Option<&ast::TsTypeAnn>, body: Option<&ast::FunctionBody>, fields: &HashMap<String, ast::TsType>) -> Option<ast::TsType> {
    if let Some(t) = ret {
        return Some((*t.type_ann).clone());
    }
    let [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] = &body?.stmts[..] else { return None };
    shown(e, fields)
}

/// The type of `e`, where `this` has these fields.
fn shown(e: &ast::Expr, fields: &HashMap<String, ast::TsType>) -> Option<ast::TsType> {
    let is = |t: &ast::TsType, kind| matches!(t, ast::TsType::TsKeywordType(k) if k.kind == kind);
    match super::strip(e) {
        ast::Expr::Member(m) if m.obj.is_this() => match &m.prop {
            ast::MemberProp::Ident(p) => fields.get(&*p.sym).cloned(),
            ast::MemberProp::PrivateName(p) => fields.get(&format!("#{}", p.name)).cloned(),
            _ => None,
        },
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add => {
            let (l, r) = (shown(&b.left, fields), shown(&b.right, fields));
            let text = ast::TsKeywordTypeKind::TsStringKeyword;
            if let Some(t) = [&l, &r].into_iter().flatten().find(|t| is(t, text)) {
                return Some(t.clone());
            }
            l.filter(|l| r.is_some_and(|r| [l, &r].iter().all(|t| is(t, ast::TsKeywordTypeKind::TsNumberKeyword))))
        }
        e => shown_type(e),
    }
}

fn give(p: &mut ast::Pat, ty: Option<&ast::TsType>) {
    if let (ast::Pat::Ident(p), Some(ty)) = (p, ty) {
        p.type_ann.get_or_insert_with(|| Box::new(ast::TsTypeAnn { span: p.id.span, type_ann: Box::new(ty.clone()) }));
    }
}

/// `get name() { return "NotFound"; }` of an error as `name = "NotFound"`:
/// `name` is a field here, which `toString` reads.
fn named_error(m: &mut ast::ClassMember) {
    let ast::ClassMember::Method(g) = m else { return };
    if g.kind != ast::MethodKind::Getter || g.is_static || super::objects::prop_name(&g.key).as_deref() != Some("name") {
        return;
    }
    let Some([ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })]) = g.function.body.as_ref().map(|b| &b.stmts[..]) else { return };
    if matches!(&**e, ast::Expr::Lit(ast::Lit::Str(_))) {
        *m = ast::ClassMember::ClassProp(ast::ClassProp { span: g.span, key: g.key.clone(), value: Some(e.clone()), ..Default::default() });
    }
}

struct Setters;

impl VisitMut for Setters {
    // `get x(): T; set x(v: T)` in an object type says what `x: T` does.
    fn visit_mut_ts_type_elements(&mut self, all: &mut Vec<ast::TsTypeElement>) {
        all.visit_mut_children_with(self);
        let name = |k: &ast::Expr| if let ast::Expr::Ident(k) = k { Some(k.sym.clone()) } else { None };
        let getters: Vec<_> = all.iter().filter_map(|m| if let ast::TsTypeElement::TsGetterSignature(g) = m { name(&g.key) } else { None }).collect();
        all.retain(|m| !matches!(m, ast::TsTypeElement::TsSetterSignature(s) if name(&s.key).is_some_and(|n| getters.contains(&n))));
        for m in all {
            let (span, key, computed, type_ann) = match m {
                ast::TsTypeElement::TsGetterSignature(g) => (g.span, g.key.clone(), g.computed, g.type_ann.clone()),
                ast::TsTypeElement::TsSetterSignature(ast::TsSetterSignature { span, key, computed, param: ast::TsFnParam::Ident(p) }) => (*span, key.clone(), *computed, p.type_ann.clone()),
                _ => continue,
            };
            *m = ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { span, readonly: false, key, computed, optional: false, type_ann });
        }
    }

    // `Promise.try(f, x)` as `(async () => f(x))()`, and `Iterator.from(x)` as
    // `x[Symbol.iterator]()`.
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        if super::is_member(&c.callee, "Iterator", "from") {
            if let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] {
                let symbol = ast::Expr::Ident(ast::Ident::new_no_ctxt("Symbol".into(), c.span));
                let key = ast::MemberExpr { span: c.span, obj: Box::new(symbol), prop: ast::MemberProp::Ident(ast::IdentName::new("iterator".into(), c.span)) };
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span: c.span, expr: Box::new(ast::Expr::Member(key)) });
                let of = Box::new(ast::Expr::Paren(ast::ParenExpr { span: expr.span(), expr: expr.clone() }));
                c.callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: c.span, obj: of, prop })));
                c.args.clear();
            }
            return;
        }
        if !super::is_member(&c.callee, "Promise", "try") || c.args.first().is_none_or(|a| a.spread.is_some()) {
            return;
        }
        let f = c.args.remove(0).expr;
        let call = |callee: Box<ast::Expr>, args| ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(callee), args, ..Default::default() });
        let body = Box::new(call(Box::new(ast::Expr::Paren(ast::ParenExpr { span: f.span(), expr: f })), std::mem::take(&mut c.args)));
        let arrow = ast::ArrowExpr { span: c.span, is_async: true, body: Box::new(ast::ArrowFunctionBody::Expr(body)), ..Default::default() };
        *e = call(Box::new(ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(ast::Expr::Arrow(arrow)) })), Vec::new());
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if i.sym.ends_with("Error")) {
            c.body.iter_mut().for_each(named_error);
        }
        let typed = |t: &Option<Box<ast::TsTypeAnn>>, value: &Option<Box<ast::Expr>>| t.as_ref().map(|t| (*t.type_ann).clone()).or_else(|| shown_type(value.as_ref()?));
        let mut fields = HashMap::new();
        for m in &c.body {
            let ty = match m {
                ast::ClassMember::ClassProp(p) => typed(&p.type_ann, &p.value),
                ast::ClassMember::PrivateProp(p) => typed(&p.type_ann, &p.value),
                _ => None,
            };
            if let (Some(name), Some(ty)) = (key(m), ty) {
                fields.insert(name, ty);
            }
        }
        let gives = |f: &ast::Function| gives(f.return_type.as_deref(), f.body.as_ref(), &fields);
        let mut getters = HashMap::new();
        for m in &c.body {
            let (function, is_static) = match m {
                ast::ClassMember::Method(m) if m.kind == ast::MethodKind::Getter => (&m.function, m.is_static),
                ast::ClassMember::PrivateMethod(m) if m.kind == ast::MethodKind::Getter => (&m.function, m.is_static),
                _ => continue,
            };
            if let (Some(name), Some(ty)) = (key(m), gives(function)) {
                getters.insert((name, is_static), ty);
            }
        }
        for m in &mut c.body {
            let name = key(m);
            let (function, is_static) = match m {
                ast::ClassMember::Method(m) if m.kind == ast::MethodKind::Setter => (&mut m.function, m.is_static),
                ast::ClassMember::PrivateMethod(m) if m.kind == ast::MethodKind::Setter => (&mut m.function, m.is_static),
                _ => continue,
            };
            if let (Some(name), Some(p)) = (name, function.params.first_mut()) {
                give(&mut p.pat, getters.get(&(name, is_static)));
            }
        }
    }

    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        o.visit_mut_children_with(self);
        let props = || o.props.iter().filter_map(|p| if let ast::PropOrSpread::Prop(p) = p { Some(&**p) } else { None });
        let field = |p: &ast::Prop| if let ast::Prop::KeyValue(kv) = p { Some((super::objects::prop_name(&kv.key)?, shown_type(&kv.value)?)) } else { None };
        let fields: HashMap<String, ast::TsType> = props().filter_map(field).collect();
        let getter = |p: &ast::Prop| if let ast::Prop::Getter(g) = p { Some((super::objects::prop_name(&g.key)?, gives(g.function.return_type.as_deref(), g.function.body.as_ref(), &fields)?)) } else { None };
        let getters: HashMap<String, ast::TsType> = props().filter_map(getter).collect();
        for p in &mut o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let ast::Prop::Setter(p) = &mut **p else { continue };
            if let Some(name) = super::objects::prop_name(&p.key) {
                if let Some(param) = p.function.params.first_mut() {
                    give(&mut param.pat, getters.get(&name));
                }
            }
        }
    }
}

pub(super) fn typed(m: &mut ast::Module) {
    m.visit_mut_with(&mut Setters);
}
