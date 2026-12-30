//! Object types that say what an array has:
//!
//! ```ts
//! interface Row<T> { [i: number]: T; length: number; slice(from?: number): this }
//! ```
//!
//! What is given for one is an array or a typed array, so that it is read as
//! `type Row<T> = ArrayLike<T>`. A type with only a `length` stays an object
//! type if the file makes objects or classes with one: `{ length: 1, 0: "a" }`.

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// What such a type can say besides `[i: number]: T` and `length`.
const MEMBERS: [&str; 9] = ["slice", "subarray", "fill", "set", "indexOf", "includes", "at", "join", "reverse"];

/// Whether arrays have a member with this name: `slice`, `[Symbol.iterator]`.
fn known(key: &ast::Expr, computed: bool) -> bool {
    match key {
        // `symbols.rs` makes this name of `[Symbol.iterator]`.
        ast::Expr::Ident(k) if &*k.sym == "@iterator" => true,
        ast::Expr::Ident(k) if !computed => MEMBERS.contains(&&*k.sym),
        ast::Expr::Member(s) => matches!((&*s.obj, &s.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Symbol" && &*p.sym == "iterator"),
        _ => false,
    }
}

/// Whether `prop` is the name of a method that arrays have.
pub(super) fn method(prop: &ast::MemberProp) -> bool {
    match prop {
        ast::MemberProp::Ident(p) => {
            &*p.sym == "@iterator" || METHODS.contains(&&*p.sym)
        }
        ast::MemberProp::Computed(c) => known(super::strip(&c.expr), true),
        _ => false,
    }
}

const METHODS: [&str; 32] = [
    "at", "concat", "copyWithin", "entries", "every", "fill", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap", "forEach", "includes", "indexOf", "join", "keys",
    "lastIndexOf", "map", "pop", "push", "reduce", "reduceRight", "reverse", "shift", "slice", "some", "sort", "splice", "unshift", "values",
];

/// Whether member `m` of a type says only what an array has anyway.
pub(super) fn of_array(m: &ast::TsTypeElement) -> bool {
    match m {
        ast::TsTypeElement::TsPropertySignature(p) => known(&p.key, p.computed),
        ast::TsTypeElement::TsMethodSignature(m) => known(&m.key, m.computed),
        _ => false,
    }
}

/// `T`, and whether there is more than `length`, if this is such a type.
fn element(members: &[ast::TsTypeElement]) -> Option<(&ast::TsType, bool)> {
    let (mut of, mut length, mut more) = (None, false, false);
    for m in members {
        match m {
            ast::TsTypeElement::TsIndexSignature(i) => {
                let number = |t: &ast::TsType| matches!(t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword);
                let [ast::TsFnParam::Ident(k)] = &i.params[..] else { return None };
                if of.is_some() || !k.type_ann.as_ref().is_some_and(|t| number(&t.type_ann)) {
                    return None;
                }
                of = Some(&*i.type_ann.as_ref()?.type_ann);
            }
            ast::TsTypeElement::TsPropertySignature(p) if matches!(&*p.key, ast::Expr::Ident(k) if &*k.sym == "length") => length = !p.optional,
            ast::TsTypeElement::TsMethodSignature(m) if !m.optional && known(&m.key, m.computed) => more = true,
            _ => return None,
        }
    }
    of.filter(|_| length).map(|t| (t, more))
}

/// Whether the file has objects or classes with a `length`, and a type
/// `ArrayLike` of its own.
#[derive(Default)]
struct Own {
    length: bool,
    named: bool,
}

impl Own {
    fn key(&mut self, k: &ast::PropName) {
        self.length |= matches!(k, ast::PropName::Ident(i) if &*i.sym == "length");
    }
}

impl Visit for Own {
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            match &**p {
                ast::Prop::Shorthand(i) => self.length |= &*i.sym == "length",
                ast::Prop::KeyValue(kv) => self.key(&kv.key),
                ast::Prop::Getter(g) => self.key(&g.key),
                _ => {}
            }
        }
        o.visit_children_with(self);
    }
    fn visit_class_member(&mut self, m: &ast::ClassMember) {
        match m {
            ast::ClassMember::ClassProp(p) => self.key(&p.key),
            ast::ClassMember::Method(m) => self.key(&m.key),
            _ => {}
        }
        m.visit_children_with(self);
    }
    fn visit_ts_interface_decl(&mut self, i: &ast::TsInterfaceDecl) {
        self.named |= &*i.id.sym == "ArrayLike";
    }
    fn visit_ts_type_alias_decl(&mut self, i: &ast::TsTypeAliasDecl) {
        self.named |= &*i.id.sym == "ArrayLike";
    }
}

struct Alike(Own);

impl Alike {
    fn of(&self, members: &[ast::TsTypeElement], span: swc_common::Span) -> Option<Box<ast::TsType>> {
        let (of, more) = element(members)?;
        if !more && self.0.length {
            return None;
        }
        let mut t = super::library::type_named("ArrayLike", span);
        if let ast::TsType::TsTypeRef(r) = &mut t {
            r.type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![Box::new(of.clone())] }));
        }
        Some(Box::new(t))
    }
}

impl VisitMut for Alike {
    fn visit_mut_decl(&mut self, d: &mut ast::Decl) {
        d.visit_mut_children_with(self);
        let ast::Decl::TsInterface(i) = d else { return };
        if !i.extends.is_empty() {
            return;
        }
        if let Some(type_ann) = self.of(&i.body.body, i.span) {
            let alias = ast::TsTypeAliasDecl { span: i.span, declare: i.declare, id: i.id.clone(), type_params: i.type_params.clone(), type_ann };
            *d = ast::Decl::TsTypeAlias(Box::new(alias));
        }
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        if let ast::TsType::TsTypeLit(l) = t {
            if let Some(of) = self.of(&l.members, l.span) {
                *t = *of;
            }
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut own = Own::default();
    m.visit_with(&mut own);
    if !own.named {
        m.visit_mut_with(&mut Alike(own));
    }
}
