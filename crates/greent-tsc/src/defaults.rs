//! `function f({ times = 3, log } = { log: true })` without a type: the one
//! that the default values say, `{ times?: number; log: boolean }`.

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::desugar::{fn_type, shown_type};

/// The type of a default value, as far as its text tells.
fn of(e: &ast::Expr) -> Option<ast::TsType> {
    if let Some(t) = shown_type(e) {
        return Some(t);
    }
    match super::strip(e) {
        // `(x: unknown) => true`
        ast::Expr::Arrow(a) if !a.is_async && !a.is_generator && a.type_params.is_none() => {
            let ast::ArrowFunctionBody::Expr(b) = &*a.body else { return None };
            // `(x: string) => x`
            let own = a.params.iter().find_map(|p| match (p, super::strip(b)) {
                (ast::Pat::Ident(p), ast::Expr::Ident(b)) if p.id.sym == b.sym => p.type_ann.as_ref().map(|t| (*t.type_ann).clone()),
                _ => None,
            });
            fn_type(a.params.iter(), &own.or_else(|| of(b))?, a.span)
        }
        ast::Expr::Object(o) => {
            let field = |p: &ast::PropOrSpread| {
                let ast::PropOrSpread::Prop(p) = p else { return None };
                let ast::Prop::KeyValue(kv) = &**p else { return None };
                Some(signature(super::objects::prop_name(&kv.key)?, of(&kv.value)?, false, kv.key.span()))
            };
            let members = o.props.iter().map(field).collect::<Option<Vec<_>>>()?;
            Some(ast::TsType::TsTypeLit(ast::TsTypeLit { span: o.span, members }))
        }
        _ => None,
    }
}

fn signature(name: String, t: ast::TsType, optional: bool, span: Span) -> ast::TsTypeElement {
    ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature {
        span,
        readonly: false,
        key: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))),
        computed: false,
        optional,
        type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })),
    })
}

/// The type of the parameter `{ a = 1, b } = { b: 2 }`.
fn give(p: &mut ast::Pat) {
    let ast::Pat::Assign(a) = p else { return };
    let (ast::Pat::Object(o), ast::Expr::Object(all)) = (&mut *a.left, super::strip(&a.right)) else { return };
    if o.type_ann.is_some() {
        return;
    }
    let Some(ast::TsType::TsTypeLit(all)) = of(&ast::Expr::Object(all.clone())) else { return };
    let given = |name: &str| all.members.iter().find(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if matches!(&*p.key, ast::Expr::Ident(i) if &*i.sym == name))).cloned();
    let mut members = Vec::new();
    for p in &o.props {
        let (name, default, span) = match p {
            ast::ObjectPatProp::Assign(p) => (p.key.sym.to_string(), p.value.as_deref(), p.span),
            ast::ObjectPatProp::KeyValue(kv) => {
                let Some(name) = super::objects::prop_name(&kv.key) else { return };
                let default = if let ast::Pat::Assign(a) = &*kv.value { Some(&*a.right) } else { None };
                (name, default, kv.key.span())
            }
            ast::ObjectPatProp::Rest(_) => return,
        };
        members.push(match (default, given(&name)) {
            (Some(d), _) => match of(d) {
                Some(t) => signature(name, t, true, span),
                None => return,
            },
            (None, Some(m)) => m,
            (None, None) => return,
        });
    }
    let span = o.span;
    o.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsTypeLit(ast::TsTypeLit { span, members })) }));
}

/// The functions whose parameters nothing else gives a type.
pub(super) struct Defaults;

impl VisitMut for Defaults {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.function.params.iter_mut().for_each(|p| give(&mut p.pat));
        f.visit_mut_children_with(self);
    }

    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.function.params.iter_mut().for_each(|p| give(&mut p.pat));
        m.visit_mut_children_with(self);
    }

    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        for p in &mut c.params {
            if let ast::ParamOrTsParamProp::Param(p) = p {
                give(&mut p.pat);
            }
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let ast::Pat::Ident(ast::BindingIdent { type_ann: None, .. }) = &d.name {
            match d.init.as_deref_mut() {
                Some(ast::Expr::Arrow(a)) => a.params.iter_mut().for_each(give),
                Some(ast::Expr::Fn(f)) => f.function.params.iter_mut().for_each(|p| give(&mut p.pat)),
                _ => {}
            }
        }
        d.visit_mut_children_with(self);
    }
}

/// `AsyncIterator<T, undefined>` as `AsyncIterator<T, any>`, what it is
/// without the second type: a promise of one is not a promise of the other
/// here.
pub(super) fn iterators(m: &mut ast::Module) {
    struct Named(bool);
    impl Visit for Named {
        fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
            self.0 |= matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "AsyncIterator" | "AsyncIterable"));
            r.visit_children_with(self);
        }
    }
    struct Any;
    impl VisitMut for Any {
        fn visit_mut_ts_type_ref(&mut self, r: &mut ast::TsTypeRef) {
            r.visit_mut_children_with(self);
            let ours = matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "AsyncIterator" | "AsyncIterable" | "IteratorResult"));
            let Some(second) = r.type_params.as_mut().filter(|_| ours).and_then(|t| t.params.get_mut(1)) else { return };
            use ast::TsKeywordTypeKind as K;
            if let ast::TsType::TsKeywordType(k) = &mut **second {
                if matches!(k.kind, K::TsUndefinedKeyword | K::TsVoidKeyword) {
                    k.kind = K::TsAnyKeyword;
                }
            }
        }
    }
    let mut named = Named(false);
    m.visit_with(&mut named);
    if named.0 {
        m.visit_mut_with(&mut Any);
    }
}
