//! `const made: any = new Source<T>(f); made.connect = () => ...; return made;`
//! where the program has an `interface Linked<T> extends Source<T> { connect():
//! void }`: that is how a function gives a `Linked`. The interface becomes a
//! class, and what is made is one of it.

use std::collections::{BTreeMap, BTreeSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

struct Heir {
    parent: String,
    fields: BTreeSet<String>,
    params: Vec<String>,
    /// The type arguments of the parent that are a type parameter.
    passed: Vec<Option<String>>,
}

/// The interface, if it extends one class or interface and only adds plain
/// properties and methods.
fn heir(i: &ast::TsInterfaceDecl) -> Option<Heir> {
    let [of] = &i.extends[..] else { return None };
    let field = |m: &ast::TsTypeElement| match m {
        ast::TsTypeElement::TsPropertySignature(p) if !p.computed && p.type_ann.is_some() => p.key.as_ident().map(|k| k.sym.to_string()),
        ast::TsTypeElement::TsMethodSignature(p) if !p.computed && p.type_ann.is_some() && p.type_params.is_none() => p.key.as_ident().map(|k| k.sym.to_string()),
        _ => None,
    };
    let all: Vec<String> = i.body.body.iter().map(field).collect::<Option<_>>()?;
    let fields: BTreeSet<String> = all.iter().cloned().collect();
    if fields.is_empty() || fields.len() != all.len() {
        return None;
    }
    let passed = of.type_args.iter().flat_map(|a| &a.params).map(|t| match super::strip_ts(t) {
        ast::TsType::TsTypeRef(r) if r.type_params.is_none() => r.type_name.as_ident().map(|i| i.sym.to_string()),
        _ => None,
    });
    let params = i.type_params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()).collect();
    Some(Heir { parent: of.expr.as_ident()?.sym.to_string(), fields, params, passed: passed.collect() })
}

/// The class for it.
fn class(i: &ast::TsInterfaceDecl) -> ast::ClassDecl {
    let of = &i.extends[0];
    let field = |m: &ast::TsTypeElement| {
        let (k, span, optional, t) = match m {
            ast::TsTypeElement::TsPropertySignature(p) => (&p.key, p.span, p.optional, p.type_ann.clone().expect("just checked")),
            ast::TsTypeElement::TsMethodSignature(m) => {
                let t = ast::TsFnType { span: m.span, params: m.params.clone(), type_params: None, type_ann: m.type_ann.clone().expect("just checked") };
                let t = ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t));
                (&m.key, m.span, m.optional, Box::new(ast::TsTypeAnn { span: m.span, type_ann: Box::new(t) }))
            }
            _ => unreachable!("just checked"),
        };
        let k = k.as_ident().expect("just checked");
        let key = ast::PropName::Ident(ast::IdentName::new(k.sym.clone(), k.span));
        ast::ClassMember::ClassProp(ast::ClassProp { span, key, type_ann: Some(t), is_optional: optional, definite: !optional, ..Default::default() })
    };
    let class = ast::Class {
        span: i.span,
        body: i.body.body.iter().map(field).collect(),
        super_class: Some(of.expr.clone()),
        type_params: i.type_params.clone(),
        super_type_params: of.type_args.clone(),
        ..Default::default()
    };
    ast::ClassDecl { ident: i.id.clone(), declare: false, class: Box::new(class) }
}

struct Results {
    heirs: BTreeMap<String, Heir>,
    used: BTreeSet<String>,
    /// The type that the function around gives.
    gives: Option<ast::TsTypeRef>,
}

impl Results {
    fn within(&mut self, ret: Option<&ast::TsTypeAnn>, go: impl FnOnce(&mut Self)) {
        let gives = ret.and_then(|t| super::strip_ts(&t.type_ann).as_ts_type_ref().cloned());
        let before = std::mem::replace(&mut self.gives, gives);
        go(self);
        self.gives = before;
    }

    /// Makes `stmts[at]` one of the class that has the fields that the
    /// statements after it store.
    fn made(&mut self, stmts: &mut [ast::Stmt], at: usize) -> Option<()> {
        let (first, after) = stmts[at..].split_first_mut()?;
        let ast::Stmt::Decl(ast::Decl::Var(v)) = first else { return None };
        let [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(init), .. }] = &mut v.decls[..] else { return None };
        let any = matches!(b.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)), Some(ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
        let ast::Expr::New(n) = &mut **init else { return None };
        let of = n.callee.as_ident().filter(|_| any && v.kind == ast::VarDeclKind::Const)?.clone();
        let is = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Ident(i) if i.sym == b.id.sym);
        let mut stored = BTreeSet::new();
        for s in after.iter() {
            let ast::Stmt::Expr(s) = s else { continue };
            let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) = &*s.expr else { continue };
            if let (true, ast::MemberProp::Ident(p)) = (is(&m.obj), &m.prop) {
                stored.insert(p.sym.to_string());
            }
        }
        let returned = after.iter().any(|s| matches!(s, ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. }) if is(e)));
        if stored.is_empty() || !returned {
            return None;
        }
        let gives = self.gives.as_ref().and_then(|t| Some((t.type_name.as_ident()?.sym.to_string(), t.type_params.clone())));
        let fits = |h: &Heir| h.parent == *of.sym && stored.is_subset(&h.fields);
        let name = match &gives {
            Some((name, _)) if self.heirs.get(name).is_some_and(fits) => name.clone(),
            _ => self.heirs.iter().find(|(_, h)| fits(h) && h.fields == stored)?.0.clone(),
        };
        let h = &self.heirs[&name];
        let given = gives.filter(|g| g.0 == name).and_then(|g| g.1);
        n.type_args = given.or_else(|| {
            let own = n.type_args.as_ref()?;
            let any = |span: Span| Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
            let of = |p: &String| h.passed.iter().position(|q| q.as_ref() == Some(p)).and_then(|i| own.params.get(i)).cloned().unwrap_or_else(|| any(own.span));
            Some(Box::new(ast::TsTypeParamInstantiation { span: own.span, params: h.params.iter().map(of).collect() }))
        });
        *n.callee = ast::Expr::Ident(ast::Ident { sym: name.as_str().into(), ..of });
        b.type_ann = None;
        self.used.insert(name);
        Some(())
    }
}

impl VisitMut for Results {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        for at in 0..stmts.len() {
            self.made(stmts, at);
        }
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let ret = f.return_type.clone();
        self.within(ret.as_deref(), |this| f.visit_mut_children_with(this));
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let ret = f.return_type.clone();
        self.within(ret.as_deref(), |this| f.visit_mut_children_with(this));
    }
}

/// Gives the names of the new classes with those of their parents, which
/// `constructor.name` is.
pub(super) fn rewrite(items: &mut [ast::ModuleItem]) -> Vec<(String, String)> {
    let mut heirs = BTreeMap::new();
    let mut classes = BTreeSet::new();
    for i in items.iter() {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(i))) => heirs.extend(heir(i).map(|h| (i.id.sym.to_string(), h))),
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => _ = classes.insert(c.ident.sym.to_string()),
            _ => {}
        }
    }
    heirs.retain(|_, h| classes.contains(&h.parent));
    if heirs.is_empty() {
        return Vec::new();
    }
    let mut results = Results { heirs, used: BTreeSet::new(), gives: None };
    items.iter_mut().for_each(|i| i.visit_mut_with(&mut results));
    let mut names = Vec::new();
    for i in items {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i else { continue };
        let made = match d {
            ast::Decl::TsInterface(i) if results.used.contains(&*i.id.sym) => class(i),
            _ => continue,
        };
        let name = made.ident.sym.to_string();
        names.push((name.clone(), results.heirs[&name].parent.clone()));
        *d = ast::Decl::Class(made);
    }
    names
}
