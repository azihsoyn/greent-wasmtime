//! `P<any, P<any, P<any, any>>>`, written out for as many steps as the checker
//! of TypeScript should know: two of them are enough here, as the rest is only
//! what a type parameter extends. More would look like a type without end.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Shorten);
}

struct Shorten;

fn is_any(t: &ast::TsType) -> bool {
    matches!(t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword)
}

fn parts(t: &ast::TsType) -> Option<(&ast::Ident, &[Box<ast::TsType>])> {
    match t {
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(name), type_params: Some(p), .. }) => Some((name, &p.params)),
        _ => None,
    }
}

/// How often `t` is in itself, if the rest of it is `any`.
fn steps(t: &ast::TsType) -> Option<usize> {
    let (name, args) = parts(t)?;
    let mut inner = args.iter().filter(|a| !is_any(a));
    match (inner.next(), inner.next()) {
        (None, _) => Some(1),
        (Some(i), None) if parts(i)?.0.sym == name.sym => Some(steps(i)? + 1),
        _ => None,
    }
}

impl VisitMut for Shorten {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        while steps(t).is_some_and(|n| n > 2) {
            let inner = parts(t).and_then(|(_, args)| args.iter().find(|a| !is_any(a)).cloned());
            *t = *inner.expect("one is not `any`");
        }
        t.visit_mut_children_with(self);
    }
}
