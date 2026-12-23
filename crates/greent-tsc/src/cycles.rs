//! Type aliases that name themselves.
//!
//! `type E = { k: "num"; v: number } | { k: "neg"; e: E }`: each object type
//! in it becomes an interface, which can name any type, and `E` is a union
//! of the interfaces. What names itself without an object type in between, as
//! `type Json = string | Json[]` does, is `unknown` there.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The types that a type names.
#[derive(Default)]
struct Named(HashSet<String>);

impl Visit for Named {
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        if let ast::TsEntityName::Ident(i) = &r.type_name {
            self.0.insert(i.sym.to_string());
        }
        r.visit_children_with(self);
    }
}

/// Whether `from` leads to `to`.
fn leads(names: &HashMap<String, HashSet<String>>, from: &str, to: &str) -> bool {
    let (mut seen, mut todo) = (HashSet::new(), vec![from]);
    while let Some(n) = todo.pop() {
        for next in names.get(n).into_iter().flatten() {
            if next == to {
                return true;
            }
            if seen.insert(next) {
                todo.push(next);
            }
        }
    }
    false
}

/// Makes an interface of each object type.
struct Lift<'a> {
    alias: &'a ast::TsTypeAliasDecl,
    made: Vec<ast::TsInterfaceDecl>,
}

impl VisitMut for Lift<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        let ast::TsType::TsTypeLit(l) = t else { return t.visit_mut_children_with(self) };
        if super::records::index_signature(&l.members).is_some() {
            return t.visit_mut_children_with(self);
        }
        let (span, params) = (l.span, &self.alias.type_params);
        let id = ast::Ident::new_no_ctxt(format!("{}%{}", self.alias.id.sym, self.made.len()).into(), span);
        self.made.push(ast::TsInterfaceDecl {
            span,
            id: id.clone(),
            declare: false,
            type_params: params.clone(),
            extends: Vec::new(),
            body: ast::TsInterfaceBody { span, body: std::mem::take(&mut l.members) },
        });
        let args = params.as_ref().map(|p| {
            let name = |p: &ast::TsTypeParam| ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None };
            let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(name(p)))).collect();
            Box::new(ast::TsTypeParamInstantiation { span, params })
        });
        *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id), type_params: args });
    }
}

/// Makes `unknown` of the names that lead back to `alias`, inside of arrays,
/// tuples, records and type arguments.
struct Cut<'a> {
    alias: &'a str,
    names: &'a HashMap<String, HashSet<String>>,
    inside: bool,
}

impl VisitMut for Cut<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), .. }) = t {
            if self.inside && (*i.sym == *self.alias || leads(self.names, &i.sym, self.alias)) {
                *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
                return;
            }
        }
        let before = self.inside;
        self.inside |= matches!(t, ast::TsType::TsArrayType(_) | ast::TsType::TsTupleType(_) | ast::TsType::TsTypeLit(_) | ast::TsType::TsTypeRef(_));
        t.visit_mut_children_with(self);
        self.inside = before;
    }
}

fn alias(item: &mut ast::ModuleItem) -> Option<&mut ast::TsTypeAliasDecl> {
    match item {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(t))) => Some(t),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::TsTypeAlias(t), .. })) => Some(t),
        _ => None,
    }
}

/// Rewrites the type aliases of a file that name themselves.
pub(super) fn rewrite(m: &mut ast::Module) {
    let mut names: HashMap<String, HashSet<String>> = HashMap::new();
    let used = |t: &ast::TsTypeAliasDecl| {
        let mut n = Named::default();
        t.type_ann.visit_with(&mut n);
        n.0
    };
    for t in m.body.iter_mut().filter_map(alias) {
        names.insert(t.id.sym.to_string(), used(t));
    }
    let own: Vec<String> = names.keys().filter(|n| leads(&names, n, n)).cloned().collect();
    if own.is_empty() {
        return;
    }
    let mut made = Vec::new();
    for t in m.body.iter_mut().filter_map(alias).filter(|t| own.iter().any(|o| *o == *t.id.sym)) {
        // `type L = { next: L | null }` declares an object type already.
        if !matches!(super::strip_ts(&t.type_ann), ast::TsType::TsTypeLit(_)) {
            let from = t.clone();
            let mut lift = Lift { alias: &from, made: Vec::new() };
            t.type_ann.visit_mut_with(&mut lift);
            made.append(&mut lift.made);
        }
        names.insert(t.id.sym.to_string(), used(t));
    }
    for t in m.body.iter_mut().filter_map(alias) {
        let name = t.id.sym.to_string();
        let object = matches!(super::strip_ts(&t.type_ann), ast::TsType::TsTypeLit(l) if super::records::index_signature(&l.members).is_none());
        if !object && leads(&names, &name, &name) {
            t.type_ann.visit_mut_with(&mut Cut { alias: &name, names: &names, inside: false });
            names.insert(name, used(t));
        }
    }
    m.body.extend(made.into_iter().map(|i| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(Box::new(i))))));
}
