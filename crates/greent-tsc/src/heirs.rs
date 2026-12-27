//! `interface User extends Row { id: number }`, where `Row` is a record, and
//! getters for what a class above or below has as a field.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;
use super::records::index_and_others;

/// `interface A extends B { ... }` as the `type A = B & { ... }`. `None` if it
/// extends something without a plain name.
pub(super) fn as_type(i: &ast::TsInterfaceDecl) -> Option<ast::TsTypeAliasDecl> {
    let own = Box::new(ast::TsType::TsTypeLit(ast::TsTypeLit { span: i.span, members: i.body.body.clone() }));
    let mut types: Vec<Box<ast::TsType>> = Vec::new();
    for e in &i.extends {
        let ast::Expr::Ident(of) = &*e.expr else { return None };
        let of = ast::TsTypeRef { span: e.span, type_name: ast::TsEntityName::Ident(of.clone()), type_params: e.type_args.clone() };
        types.push(Box::new(ast::TsType::TsTypeRef(of)));
    }
    let type_ann = if types.is_empty() {
        own
    } else {
        types.push(own);
        let all = ast::TsIntersectionType { span: i.span, types };
        Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)))
    };
    Some(ast::TsTypeAliasDecl { span: i.span, declare: false, id: i.id.clone(), type_params: i.type_params.clone(), type_ann })
}

/// Whether values of type `t` are records, where those of `known` are.
fn is_record(t: &ast::TsType, known: &HashSet<String>) -> bool {
    match super::strip_ts(t) {
        ast::TsType::TsTypeLit(l) => index_and_others(&l.members).is_some(),
        // Not `Record<"a" | "b", V>`.
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params, .. }) => {
            known.contains(&*i.sym) || &*i.sym == "Record" && type_params.as_ref().is_some_and(|p| text_keys(&p.params))
        }
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)) => all.types.iter().any(|t| is_record(t, known)),
        _ => false,
    }
}

fn text_keys(args: &[Box<ast::TsType>]) -> bool {
    matches!(args.first().map(|t| super::strip_ts(t)), Some(ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsStringKeyword)
}

/// Interfaces that extend a record are records too, with named properties.
pub(super) fn records(items: &mut [ast::ModuleItem]) {
    let mut known: HashSet<String> = HashSet::new();
    loop {
        let before = known.len();
        for i in items.iter_mut() {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i else { continue };
            let made = match d {
                ast::Decl::TsTypeAlias(t) => {
                    if is_record(&t.type_ann, &known) {
                        known.insert(t.id.sym.to_string());
                    }
                    continue;
                }
                ast::Decl::TsInterface(i) if i.extends.iter().any(|e| matches!(&*e.expr, ast::Expr::Ident(n) if known.contains(&*n.sym) || &*n.sym == "Record" && e.type_args.as_ref().is_some_and(|a| text_keys(&a.params)))) => as_type(i),
                _ => continue,
            };
            if let Some(t) = made {
                known.insert(t.id.sym.to_string());
                *d = ast::Decl::TsTypeAlias(Box::new(t));
            }
        }
        if known.len() == before {
            return;
        }
    }
}

/// `interface List<T> extends Iterable<T>` has a method `[Symbol.iterator]`.
struct Iterates;

impl VisitMut for Iterates {
    fn visit_mut_ts_interface_decl(&mut self, i: &mut ast::TsInterfaceDecl) {
        let Some(at) = i.extends.iter().position(|e| matches!(&*e.expr, ast::Expr::Ident(n) if &*n.sym == "Iterable") && e.type_args.as_ref().is_some_and(|a| a.params.len() == 1)) else { return };
        let of = i.extends.remove(at);
        let span = of.span;
        let ident = |name: &str| ast::Ident::new_no_ctxt(name.into(), span);
        let symbol = ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(ident("Symbol"))), prop: ast::MemberProp::Ident(ast::IdentName { span, sym: "iterator".into() }) };
        let gives = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ident("Iterator")), type_params: of.type_args });
        i.body.body.push(ast::TsTypeElement::TsMethodSignature(ast::TsMethodSignature {
            span,
            key: Box::new(ast::Expr::Member(symbol)),
            computed: true,
            optional: false,
            params: Vec::new(),
            type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(gives) })),
            type_params: None,
        }));
    }
}

pub(super) fn iterables(m: &mut ast::Module) {
    m.visit_mut_with(&mut Iterates);
}

/// What is stored in the field of a property that other classes of the family
/// have a getter for.
pub(super) const STORED: &str = "%stored";

#[derive(Clone, Copy, PartialEq)]
enum Has {
    /// `abstract p: T`
    Asked,
    Field,
    Getter,
}

fn has(c: &ast::Class, name: &str) -> Option<Has> {
    let getter = format!("get.{name}");
    c.body.iter().find_map(|m| match m {
        ast::ClassMember::ClassProp(p) if !p.is_static && prop_name(&p.key).as_deref() == Some(name) => Some(if p.is_abstract { Has::Asked } else { Has::Field }),
        ast::ClassMember::Method(m) if !m.is_static && prop_name(&m.key).as_deref() == Some(&getter) => Some(Has::Getter),
        _ => None,
    })
}

fn method(name: String, params: Vec<ast::Param>, returns: Option<Box<ast::TsTypeAnn>>, body: Option<ast::Stmt>, span: Span) -> ast::ClassMember {
    let is_abstract = body.is_none();
    let body = body.map(|s| ast::FunctionBody { span, stmts: vec![s], ..Default::default() });
    let function = Box::new(ast::Function { span, params, body, return_type: returns, ..Default::default() });
    let key = ast::PropName::Ident(ast::IdentName::new(name.into(), span));
    ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, is_abstract, ..Default::default() })
}

fn setter(name: &str, ty: Box<ast::TsTypeAnn>, stores: bool, span: Span) -> ast::ClassMember {
    let ident = |n: &str| ast::Ident::new_no_ctxt(n.into(), span);
    let pat = ast::Pat::Ident(ast::BindingIdent { id: ident("x"), type_ann: Some(ty) });
    let body = stores.then(|| {
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(own(name, span)));
        let expr = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::Ident(ident("x"))) }));
        ast::Stmt::Expr(ast::ExprStmt { span, expr })
    });
    let void = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsVoidKeyword });
    let returns = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(void) }));
    method(format!("set.{name}"), vec![ast::Param { span, decorators: Vec::new(), pat }], returns, body, span)
}

/// `this.p%stored`
fn own(name: &str, span: Span) -> ast::MemberExpr {
    let prop = ast::MemberProp::Ident(ast::IdentName::new(format!("{name}{STORED}").into(), span));
    ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop }
}

/// Where a class has a getter for a property that a class above or below it
/// has as a field, every class of the family has a getter for it: a read of a
/// field does not look for one.
pub(super) fn getters(items: &mut [ast::ModuleItem]) {
    let mut classes: Vec<&mut ast::ClassDecl> = Vec::new();
    for i in items {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i {
            classes.push(c);
        }
    }
    let ids: HashMap<String, usize> = classes.iter().enumerate().map(|(i, c)| (c.ident.sym.to_string(), i)).collect();
    let parents: Vec<Option<usize>> = classes.iter().map(|c| if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() { ids.get(&*p.sym).copied() } else { None }).collect();
    let above = |mut c: usize, a: usize| {
        for _ in 0..parents.len() {
            match parents[c] {
                Some(p) if p == a => return true,
                Some(p) => c = p,
                None => return false,
            }
        }
        false
    };
    let names: BTreeSet<String> = classes.iter().flat_map(|c| &c.class.body).filter_map(|m| if let ast::ClassMember::Method(m) = m { prop_name(&m.key)?.strip_prefix("get.").map(String::from) } else { None }).collect();
    for name in names {
        let kinds: Vec<Option<Has>> = classes.iter().map(|c| has(&c.class, &name)).collect();
        // A field that a getter below hides stays one: what makes the object
        // stores the field in it.
        let clash = |a: usize, b: usize| above(b, a) && matches!((kinds[a], kinds[b]), (Some(Has::Asked), Some(Has::Getter)) | (Some(Has::Getter), Some(Has::Field)));
        let hit: Vec<usize> = (0..classes.len()).filter(|&i| (0..classes.len()).any(|j| clash(i, j) || clash(j, i))).collect();
        if hit.is_empty() {
            continue;
        }
        // Those in the same families.
        let family: Vec<usize> = (0..classes.len()).filter(|&i| kinds[i].is_some() && hit.iter().any(|&h| h == i || above(h, i) || above(i, h))).collect();
        let sets = format!("set.{name}");
        let settable = |c: &ast::Class| c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if prop_name(&m.key).as_deref() == Some(&sets)));
        // Other classes may use the same name: only those with the same first
        // class matter to each other.
        let root = |mut c: usize| {
            for _ in 0..parents.len() {
                match parents[c] {
                    Some(p) => c = p,
                    None => break,
                }
            }
            c
        };
        let fixed: Vec<usize> = family.iter().filter(|&&i| kinds[i] == Some(Has::Getter) && !settable(&classes[i].class)).map(|&i| root(i)).collect();
        for i in family {
            let all_set = !fixed.contains(&root(i));
            let class = &mut *classes[i].class;
            let Some(at) = class.body.iter().position(|m| matches!(m, ast::ClassMember::ClassProp(p) if !p.is_static && prop_name(&p.key).as_deref() == Some(&name))) else { continue };
            let ast::ClassMember::ClassProp(p) = &mut class.body[at] else { unreachable!("as found") };
            let span = p.span;
            let ty = p.type_ann.clone().or_else(|| p.value.as_deref().and_then(super::desugar::shown_type).map(|t| Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })));
            if p.is_abstract {
                let write = !p.readonly && all_set;
                class.body[at] = method(format!("get.{name}"), Vec::new(), ty.clone(), None, span);
                if let (true, Some(ty)) = (write, ty) {
                    class.body.push(setter(&name, ty, false, span));
                }
                continue;
            }
            let written = p.type_ann.clone();
            p.key = ast::PropName::Ident(ast::IdentName::new(format!("{name}{STORED}").into(), span));
            let gives = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Member(own(&name, span)))) });
            // As in what it overrides, a type that is not written is found later.
            class.body.push(method(format!("get.{name}"), Vec::new(), written, Some(gives), span));
            if let Some(ty) = ty {
                class.body.push(setter(&name, ty, true, span));
            }
        }
    }
}

/// `area = () => this.r * this.r` in a class below one with
/// `area(): number` is also a method, which replaces that one: the `this` of the arrow
/// function is the instance. The field stays for `xs.map(c.area)`.
pub(super) fn arrows(items: &mut [ast::ModuleItem]) {
    let class = |i: &ast::ModuleItem| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i { Some(c.clone()) } else { None };
    let parent = |c: &ast::Class| if let Some(ast::Expr::Ident(p)) = c.super_class.as_deref() { Some(p.sym.to_string()) } else { None };
    let mut parents: HashMap<String, Option<String>> = HashMap::new();
    let mut asked: HashSet<(String, String)> = HashSet::new();
    for c in items.iter().filter_map(class) {
        parents.insert(c.ident.sym.to_string(), parent(&c.class));
        for m in &c.class.body {
            if let ast::ClassMember::Method(m) = m {
                if let (false, ast::MethodKind::Method, Some(name)) = (m.is_static, m.kind, prop_name(&m.key)) {
                    asked.insert((c.ident.sym.to_string(), name));
                }
            }
        }
    }
    if asked.is_empty() {
        return;
    }
    // A field that is stored later can be another function.
    let mut stored = Stored::default();
    items.iter().for_each(|i| i.visit_with(&mut stored));
    for i in items {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let mut made = Vec::new();
        let mut above = Vec::new();
        let mut at = parent(&c.class);
        while let Some(p) = at.filter(|p| !above.contains(p)) {
            at = parents.get(&p).cloned().flatten();
            above.push(p);
        }
        for m in &c.class.body {
            let ast::ClassMember::ClassProp(p) = m else { continue };
            let Some(name) = prop_name(&p.key).filter(|n| !p.is_static && !p.is_abstract && !stored.0.contains(n)) else { continue };
            let Some(ast::Expr::Arrow(f)) = p.value.as_deref().map(super::strip) else { continue };
            if !above.iter().any(|a| asked.contains(&(a.clone(), name.clone()))) {
                continue;
            }
            let span = p.span;
            let mut f = f.clone();
            // `area: (k: number) => number = (k) => …`
            if let Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t))) = p.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)) {
                f.return_type = f.return_type.or_else(|| Some(t.type_ann.clone()));
                for (own, of) in f.params.iter_mut().zip(&t.params) {
                    if let (ast::Pat::Ident(own), ast::TsFnParam::Ident(of)) = (own, of) {
                        own.type_ann = own.type_ann.take().or_else(|| of.type_ann.clone());
                    }
                }
            }
            let body = match *f.body {
                ast::ArrowFunctionBody::FunctionBody(b) => b,
                ast::ArrowFunctionBody::Expr(e) => ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(e) })], ..Default::default() },
            };
            let params = f.params.into_iter().map(|pat| ast::Param { span, decorators: Vec::new(), pat }).collect();
            let function = Box::new(ast::Function { span, params, body: Some(body), is_async: f.is_async, type_params: f.type_params, return_type: f.return_type, ..Default::default() });
            made.push(ast::ClassMember::Method(ast::ClassMethod { span, key: p.key.clone(), function, kind: ast::MethodKind::Method, ..Default::default() }));
        }
        c.class.body.extend(made);
    }
}

/// The names of the properties that something is assigned to.
#[derive(Default)]
struct Stored(HashSet<String>);

impl Visit for Stored {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = t {
            self.0.insert(p.sym.to_string());
        }
        t.visit_children_with(self);
    }
}
