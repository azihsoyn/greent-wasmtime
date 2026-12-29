//! `function f(xs: Iterable<T>) { if (Array.isArray(xs)) ... }`: what is given
//! as an `Iterable` is behind an object of the library here, which is no
//! array. A parameter that is asked becomes an `Iterable<T> | T[]`, to which
//! what is behind such an object goes (`Compiler::to_iteration`).

use std::collections::BTreeSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// What the body asks of `name`: `Array`, a class of typed arrays, `Set`,
/// `Map`, or `string`.
struct Asked<'n>(&'n str, BTreeSet<String>);

impl Asked<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Ident(i) if *i.sym == *self.0)
    }
}

impl Visit for Asked<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if super::is_member(&c.callee, "Array", "isArray") && c.args.first().is_some_and(|a| self.is(&a.expr)) {
            self.1.insert("Array".into());
        }
        c.visit_children_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        if let (ast::BinaryOp::InstanceOf, true, ast::Expr::Ident(c)) = (b.op, self.is(&b.left), strip(&b.right)) {
            if matches!(&*c.sym, "Array" | "Set" | "Map") || super::typed::names().any(|n| *n == *c.sym) {
                self.1.insert(c.sym.to_string());
            }
        }
        // `typeof x === "string"`
        if let (ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::TypeOf, arg, .. }), ast::Expr::Lit(ast::Lit::Str(s))) = (strip(&b.left), strip(&b.right)) {
            if self.is(arg) && s.value.as_str() == Some("string") {
                self.1.insert("string".into());
            }
        }
        b.visit_children_with(self);
    }
}

fn widen(p: &mut ast::Pat, asks: impl Fn(&mut Asked)) -> bool {
    let i = match p {
        ast::Pat::Ident(i) => i,
        ast::Pat::Assign(a) => match &mut *a.left {
            ast::Pat::Ident(i) => i,
            _ => return false,
        },
        _ => return false,
    };
    let Some(ann) = &mut i.type_ann else { return false };
    use ast::TsKeywordTypeKind as K;
    let mut types = match super::strip_ts(&ann.type_ann) {
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.clone(),
        _ => vec![ann.type_ann.clone()],
    };
    let item = types.iter().find_map(|t| match super::strip_ts(t) {
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(n), type_params: Some(of), .. }) if &*n.sym == "Iterable" => of.params.first().cloned(),
        _ => None,
    });
    let Some(item) = item else { return false };
    let mut asked = Asked(&i.id.sym, BTreeSet::new());
    asks(&mut asked);
    let span: Span = ann.span;
    let keyword = |t: &ast::TsType, of: &[K]| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if of.contains(&k.kind));
    let list = |t: &ast::TsType| super::strip_ts(t).is_ts_array_type();
    let of_any = keyword(&item, &[K::TsUnknownKeyword, K::TsAnyKeyword]);
    let mut more = Vec::new();
    for c in asked.1 {
        let other = |c: &str, n: usize| {
            let params = vec![item.clone(); n];
            let type_params = (n > 0).then(|| Box::new(ast::TsTypeParamInstantiation { span, params }));
            let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(c.into(), span));
            Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: name, type_params }))
        };
        let there = |name: &str| types.iter().any(|t| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if &*i.sym == name));
        more.push(match &*c {
            "Array" if types.iter().any(|t| list(t)) || there("Array") => continue,
            "Array" => Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: item.clone() })),
            // A `Set<number>` is an `Iterable<number>` itself.
            "Set" | "Map" if !of_any || there(&c) => continue,
            "Set" => other(&c, 1),
            "Map" => other(&c, 2),
            "string" if types.iter().any(|t| keyword(t, &[K::TsStringKeyword])) || !of_any && !keyword(&item, &[K::TsStringKeyword]) => continue,
            "string" => Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: K::TsStringKeyword })),
            _ if there(&c) => continue,
            _ => Box::new(super::library::type_named(&c, span)),
        });
    }
    if more.is_empty() {
        return false;
    }
    types.extend(more);
    ann.type_ann = Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types })));
    true
}

/// Whether there was one.
struct Params(bool);

impl VisitMut for Params {
    // One that the program has written.
    fn visit_mut_ts_union_type(&mut self, u: &mut ast::TsUnionType) {
        u.visit_mut_children_with(self);
        let named = |t: &ast::TsType, name: &str| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if &*i.sym == name);
        self.0 |= u.types.iter().any(|t| named(t, "Iterable")) && u.types.iter().any(|t| super::strip_ts(t).is_ts_array_type() || named(t, "Array") || super::typed::names().any(|n| named(t, n)));
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let ast::Function { params, body, .. } = f;
        params.iter_mut().for_each(|p| self.0 |= widen(&mut p.pat, |a| body.visit_with(a)));
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        let ast::ArrowExpr { params, body, .. } = f;
        params.iter_mut().for_each(|p| self.0 |= widen(p, |a| body.visit_with(a)));
    }
}

/// Gives whether there was one.
pub(super) fn rewrite(m: &mut ast::Module) -> bool {
    let mut params = Params(false);
    m.visit_mut_with(&mut params);
    params.0
}
