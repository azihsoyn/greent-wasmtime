//! `type Distribute<T> = T extends T ? T : never`: a type that is its
//! argument. `Distribute<A>` becomes `A`, so that what looks at how a type is
//! written, as the inference of type arguments does, sees `A`.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip_ts;

#[derive(Default)]
struct Same {
    names: HashSet<String>,
    /// Those that are declared twice, in any scope.
    seen: HashSet<String>,
}

/// Whether `d` is `type D<T> = T extends T ? T : never`, where `T` can also
/// extend `any` or `unknown`.
fn same(d: &ast::TsTypeAliasDecl) -> bool {
    let Some([p]) = d.type_params.as_ref().map(|p| &p.params[..]) else { return false };
    let is = |t: &ast::TsType| matches!(strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if i.sym == p.name.sym));
    let keyword = |t: &ast::TsType, kinds: &[ast::TsKeywordTypeKind]| matches!(strip_ts(t), ast::TsType::TsKeywordType(k) if kinds.contains(&k.kind));
    use ast::TsKeywordTypeKind as K;
    let ast::TsType::TsConditionalType(c) = strip_ts(&d.type_ann) else { return false };
    is(&c.check_type) && (is(&c.extends_type) || keyword(&c.extends_type, &[K::TsAnyKeyword, K::TsUnknownKeyword])) && is(&c.true_type) && keyword(&c.false_type, &[K::TsNeverKeyword])
}

impl Visit for Same {
    fn visit_ts_type_alias_decl(&mut self, d: &ast::TsTypeAliasDecl) {
        let name = d.id.sym.to_string();
        if !self.seen.insert(name.clone()) {
            self.names.remove(&name);
        } else if same(d) {
            self.names.insert(name);
        }
        d.visit_children_with(self);
    }
    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.seen.insert(p.name.sym.to_string());
        self.names.remove(&*p.name.sym);
        p.visit_children_with(self);
    }
}

impl VisitMut for Same {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsTypeRef(r) = t else { return };
        let ast::TsEntityName::Ident(i) = &r.type_name else { return };
        if !self.names.contains(&*i.sym) {
            return;
        }
        if let Some([_]) = r.type_params.as_ref().map(|p| &p.params[..]) {
            let of = r.type_params.take().expect("just seen").params.remove(0);
            *t = ast::TsType::TsParenthesizedType(ast::TsParenthesizedType { span: r.span, type_ann: of });
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut s = Same::default();
    m.visit_with(&mut s);
    if !s.names.is_empty() {
        m.visit_mut_with(&mut s);
    }
}
