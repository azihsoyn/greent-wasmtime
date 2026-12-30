//! Types that a file does not write, where it shows them in another place:
//!
//! - `class F { zero = _0n; }` with a constant `_0n = BigInt(0)` of the file:
//!   `zero: bigint`.
//! - `interface S { n?: number; with(n: number): S & { n: number } }`: the
//!   type would need itself to be known. The method gives an `S`, which has
//!   an `n`, too.
//!
//! What a type says that every class has, `[Symbol.hasInstance]`, is left out.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The constants at the top of a file whose values show a type of the language.
fn constants(m: &ast::Module) -> HashMap<String, ast::TsType> {
    let mut all = HashMap::new();
    for i in &m.body {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => v,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => v,
            _ => continue,
        };
        if d.kind != ast::VarDeclKind::Const {
            continue;
        }
        for d in &d.decls {
            let (ast::Pat::Ident(b), Some(e)) = (&d.name, &d.init) else { continue };
            let shown = match &b.type_ann {
                Some(t) => Some((*t.type_ann).clone()),
                None => super::desugar::shown_type(e),
            };
            if let Some(t @ ast::TsType::TsKeywordType(_)) = shown {
                all.insert(b.id.sym.to_string(), t);
            }
        }
    }
    all
}

/// The names that something else than the top of the file declares.
#[derive(Default)]
struct Bound(HashSet<String>, usize);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        if self.1 > 0 {
            self.0.insert(b.id.sym.to_string());
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.1 += 1;
        f.visit_children_with(self);
        self.1 -= 1;
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.1 += 1;
        f.visit_children_with(self);
        self.1 -= 1;
    }
    fn visit_constructor(&mut self, f: &ast::Constructor) {
        self.1 += 1;
        f.visit_children_with(self);
        self.1 -= 1;
    }
    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        self.1 += 1;
        b.visit_children_with(self);
        self.1 -= 1;
    }
}

struct Fields(HashMap<String, ast::TsType>);

impl VisitMut for Fields {
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        p.visit_mut_children_with(self);
        if let (None, Some(ast::Expr::Ident(i))) = (&p.type_ann, p.value.as_deref()) {
            if let Some(t) = self.0.get(&*i.sym) {
                p.type_ann = Some(Box::new(ast::TsTypeAnn { span: p.span, type_ann: Box::new(t.clone()) }));
            }
        }
    }
}

/// `S & { n: number }` in `S`, which has these fields, as `S`.
struct Itself {
    name: String,
    fields: HashSet<String>,
}

fn names(all: &[ast::TsTypeElement]) -> Option<HashSet<String>> {
    let one = |m: &ast::TsTypeElement| match m {
        ast::TsTypeElement::TsPropertySignature(p) => p.key.as_ident().map(|i| i.sym.to_string()),
        _ => None,
    };
    all.iter().map(one).collect()
}

impl VisitMut for Itself {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)) = &*t else { return };
        let is = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if *i.sym == *self.name));
        let has = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeLit(l) if names(&l.members).is_some_and(|n| n.is_subset(&self.fields)));
        let Some(own) = all.types.iter().find(|t| is(t)) else { return };
        if all.types.iter().all(|t| is(t) || has(t)) {
            let own = (**own).clone();
            *t = own;
        }
    }
}

struct Interfaces;

/// `[Symbol.hasInstance]: (x: unknown) => boolean`, which every class has.
fn asks_instance(m: &ast::TsTypeElement) -> bool {
    let key = match m {
        ast::TsTypeElement::TsPropertySignature(p) if p.computed => &p.key,
        ast::TsTypeElement::TsMethodSignature(p) if p.computed => &p.key,
        _ => return false,
    };
    matches!(&**key, ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })
        if &*p.sym == "hasInstance" && matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Symbol"))
}

impl VisitMut for Interfaces {
    fn visit_mut_ts_type_lit(&mut self, t: &mut ast::TsTypeLit) {
        t.members.retain(|m| !asks_instance(m));
        t.visit_mut_children_with(self);
    }
    fn visit_mut_ts_interface_decl(&mut self, i: &mut ast::TsInterfaceDecl) {
        i.body.body.retain(|m| !asks_instance(m));
        i.visit_mut_children_with(self);
        if i.type_params.is_some() {
            return;
        }
        let own = |m: &ast::TsTypeElement| match m {
            ast::TsTypeElement::TsPropertySignature(p) => p.key.as_ident().map(|i| i.sym.to_string()),
            _ => None,
        };
        let fields = i.body.body.iter().filter_map(own).collect();
        i.body.visit_mut_with(&mut Itself { name: i.id.sym.to_string(), fields });
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Interfaces);
    let mut all = constants(m);
    if all.is_empty() {
        return;
    }
    let mut bound = Bound::default();
    m.visit_with(&mut bound);
    all.retain(|n, _| !bound.0.contains(n));
    m.visit_mut_with(&mut Fields(all));
}
