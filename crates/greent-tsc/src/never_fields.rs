//! `{ x: T; y: T } & { Z?: never }`: TypeScript refuses an object with a `Z`
//! there, and says nothing of what an object has. Through a type parameter one
//! with a `Z` still gets there, so the second part is left out. In a union it
//! stays, as `o.Z` tells the types apart there.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

struct Never;

/// `{ Z?: never }`
fn says_nothing(t: &ast::TsType) -> bool {
    let never = |t: &ast::TsType| matches!(t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword);
    let absent = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.optional && p.type_ann.as_ref().is_some_and(|t| never(super::strip_ts(&t.type_ann))));
    matches!(super::strip_ts(t), ast::TsType::TsTypeLit(l) if !l.members.is_empty() && l.members.iter().all(absent))
}

impl VisitMut for Never {
    fn visit_mut_ts_union_type(&mut self, _: &mut ast::TsUnionType) {}
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(i)) = t else { return };
        if !i.types.iter().all(|t| says_nothing(t)) {
            i.types.retain(|t| !says_nothing(t));
        }
        if let [one] = &i.types[..] {
            *t = (**one).clone();
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Never);
}
