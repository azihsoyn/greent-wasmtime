//! `class Up extends Command { exec(a: string) {} }`, where `Command` has
//! `exec(...a: string[])`: the method takes the list too, and its parameters
//! are variables that begin with the elements.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::objects::prop_name;

/// The type of the list, by the method's name, and what the class extends.
type Lists = (HashMap<String, ast::RestPat>, Option<String>);

fn lists(c: &ast::Class) -> Lists {
    let mut found = HashMap::new();
    for m in &c.body {
        let ast::ClassMember::Method(m) = m else { continue };
        if let ([ast::Param { pat: ast::Pat::Rest(r), .. }], Some(name), false) = (&m.function.params[..], prop_name(&m.key), m.is_static) {
            if r.type_ann.is_some() {
                found.insert(name, r.clone());
            }
        }
    }
    (found, c.super_class.as_deref().and_then(|e| e.as_ident()).map(|i| i.sym.to_string()))
}

struct Overrides(HashMap<String, Lists>);

impl VisitMut for Overrides {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        let own = classes(all.iter().filter_map(|s| s.as_decl()));
        if own.is_empty() {
            return all.visit_mut_children_with(self);
        }
        let mut inner = self.0.clone();
        inner.extend(own);
        all.visit_mut_children_with(&mut Overrides(inner));
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        let Some(parent) = c.super_class.as_deref().and_then(|e| e.as_ident()) else { return };
        for m in &mut c.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = prop_name(&m.key).filter(|_| !m.is_static && m.kind == ast::MethodKind::Method && m.function.type_params.is_none()) else { continue };
            let (mut at, mut list) = (Some(parent.sym.to_string()), None);
            // A class cannot be above itself, but a wrong program can say so.
            for _ in 0..64 {
                let Some((own, next)) = at.as_ref().and_then(|n| self.0.get(n)) else { break };
                list = own.get(&name);
                if list.is_some() {
                    break;
                }
                at = next.clone();
            }
            let f = &mut *m.function;
            let plain = |p: &ast::Param| matches!(&p.pat, ast::Pat::Ident(i) if i.type_ann.is_some());
            let (Some(list), Some(body), true) = (list, &mut f.body, f.params.iter().all(plain)) else { continue };
            let span = m.span;
            let given = ast::Ident::new_no_ctxt("%given".into(), span);
            let mut first = Vec::new();
            for (i, p) in f.params.iter().enumerate() {
                let ast::Pat::Ident(name) = &p.pat else { unreachable!("just checked") };
                let index = Box::new(ast::Expr::Lit(ast::Lit::Num((i as f64).into())));
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: index });
                let value = Box::new(ast::Expr::Member(ast::MemberExpr { span: p.span(), obj: Box::new(ast::Expr::Ident(given.clone())), prop }));
                let mut ty = name.type_ann.clone().expect("just checked").type_ann;
                if name.optional {
                    let none = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword }));
                    ty = Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types: vec![ty, none] })));
                }
                let init = Some(Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: value, type_ann: ty })));
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(name.id.clone().into()), init, definite: false };
                first.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
            }
            body.stmts.splice(0..0, first);
            let pat = ast::Pat::Rest(ast::RestPat { arg: Box::new(ast::Pat::Ident(given.into())), ..list.clone() });
            f.params = vec![ast::Param { span, decorators: Vec::new(), pat }];
        }
    }
}

/// The classes among these declarations.
fn classes<'a>(all: impl Iterator<Item = &'a ast::Decl>) -> HashMap<String, Lists> {
    all.filter_map(|d| d.as_class()).map(|c| (c.ident.sym.to_string(), lists(&c.class))).collect()
}

/// For a file of TypeScript.
pub(super) fn rewrite(m: &mut ast::Module) {
    let all = classes(m.body.iter().filter_map(|i| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&e.decl),
        _ => None,
    }));
    m.visit_mut_with(&mut Overrides(all));
}
