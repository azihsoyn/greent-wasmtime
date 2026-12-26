//! `const r = { ...o }; delete r[k];` in TypeScript: the fields of `r` can be
//! missing later, so `r` is a `Partial` of the type of `o`.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The names whose properties are deleted by a key.
#[derive(Default)]
struct Deleted(HashSet<String>);

impl Visit for Deleted {
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, super::strip(&u.arg)) {
            if let (ast::Expr::Ident(o), ast::MemberProp::Computed(_)) = (super::strip(&m.obj), &m.prop) {
                self.0.insert(o.sym.to_string());
            }
        }
        u.visit_children_with(self);
    }
}

struct Copies {
    deleted: HashSet<String>,
    /// The types that the names in scope are declared with.
    types: HashMap<String, Option<Box<ast::TsType>>>,
}

impl VisitMut for Copies {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let outer = self.types.clone();
        f.visit_mut_children_with(self);
        self.types = outer;
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let outer = self.types.clone();
        a.visit_mut_children_with(self);
        self.types = outer;
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        let outer = self.types.clone();
        b.visit_mut_children_with(self);
        self.types = outer;
    }
    fn visit_mut_binding_ident(&mut self, b: &mut ast::BindingIdent) {
        self.types.insert(b.id.sym.to_string(), b.type_ann.as_ref().map(|t| t.type_ann.clone()));
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        let copied = d.init.as_ref().and_then(|e| match super::strip(e) {
            ast::Expr::Object(o) => match &o.props[..] {
                [ast::PropOrSpread::Spread(s)] => super::strip(&s.expr).as_ident().map(|i| i.sym.to_string()),
                _ => None,
            },
            _ => None,
        });
        if let (ast::Pat::Ident(b), Some(Some(of))) = (&mut d.name, copied.map(|c| self.types.get(&c).cloned().flatten())) {
            if b.type_ann.is_none() && self.deleted.contains(&*b.id.sym) {
                let span = of.span();
                let params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![of] }));
                let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("Partial".into(), span));
                let partial = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: name, type_params: params });
                b.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(partial) }));
            }
        }
        d.visit_mut_children_with(self);
    }
}

/// Gives the copies of a TypeScript file their types.
pub(super) fn copies(m: &mut ast::Module) {
    let mut deleted = Deleted::default();
    m.visit_with(&mut deleted);
    if !deleted.0.is_empty() {
        m.visit_mut_with(&mut Copies { deleted: deleted.0, types: HashMap::new() });
    }
}
