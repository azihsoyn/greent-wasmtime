//! `import("./a.ts").T` and `typeof import("./a.ts")` in types: the file gets
//! an `import type * as` for each path, and the types name what that has.

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

#[derive(Default)]
struct Imports(Vec<ast::Str>);

impl Imports {
    fn name(&mut self, path: &ast::Str) -> ast::Ident {
        let i = self.0.iter().position(|p| p.value == path.value).unwrap_or_else(|| {
            self.0.push(path.clone());
            self.0.len() - 1
        });
        ast::Ident::new_no_ctxt(format!("%types{i}").into(), path.span)
    }

    fn of(&mut self, t: &ast::TsImportType) -> ast::TsEntityName {
        fn put(name: &ast::TsEntityName, first: ast::Ident) -> ast::TsEntityName {
            let (left, right) = match name {
                ast::TsEntityName::Ident(i) => (ast::TsEntityName::Ident(first), ast::IdentName::new(i.sym.clone(), i.span)),
                ast::TsEntityName::TsQualifiedName(q) => (put(&q.left, first), q.right.clone()),
            };
            ast::TsEntityName::TsQualifiedName(Box::new(ast::TsQualifiedName { span: right.span, left, right }))
        }
        let first = self.name(&t.arg);
        match &t.qualifier {
            Some(q) => put(q, first),
            None => ast::TsEntityName::Ident(first),
        }
    }
}

impl VisitMut for Imports {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        // `keyof typeof import("./models.ts")`: names, for which the file,
        // which may do anything as it runs, is not needed.
        if let ast::TsType::TsTypeOperator(o) = t {
            if o.op == ast::TsTypeOperatorOp::KeyOf && matches!(super::strip_ts(&o.type_ann), ast::TsType::TsTypeQuery(q) if matches!(&q.expr_name, ast::TsTypeQueryExpr::Import(i) if i.qualifier.is_none())) {
                *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: o.span, kind: ast::TsKeywordTypeKind::TsStringKeyword });
                return;
            }
        }
        t.visit_mut_children_with(self);
        match t {
            ast::TsType::TsImportType(i) if i.qualifier.is_some() => {
                let type_name = self.of(i);
                *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span: i.span, type_name, type_params: i.type_args.take() });
            }
            ast::TsType::TsTypeQuery(q) => {
                if let ast::TsTypeQueryExpr::Import(i) = &q.expr_name {
                    q.expr_name = ast::TsTypeQueryExpr::TsEntityName(self.of(i));
                }
            }
            _ => {}
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut imports = Imports::default();
    m.visit_mut_with(&mut imports);
    for (i, path) in imports.0.into_iter().enumerate() {
        let local = ast::Ident::new_no_ctxt(format!("%types{i}").into(), path.span);
        let one = ast::ImportSpecifier::Namespace(ast::ImportStarAsSpecifier { span: path.span, local });
        let import = ast::ImportDecl { span: DUMMY_SP, specifiers: vec![one], src: Box::new(path), type_only: true, with: None, phase: ast::ImportPhase::Evaluation };
        m.body.insert(0, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(import)));
    }
}
