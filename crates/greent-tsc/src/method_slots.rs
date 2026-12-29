//! Methods that a class replaces in one instance, in TypeScript:
//!
//! ```ts
//! class Source<T> {
//!   constructor(read?: (this: Source<T>, to: Sink<T>) => End) { if (read) this.read = read; }
//!   read(to: Sink<any>): End { ... }
//! }
//! ```
//!
//! The function goes to a field of its own, and `read` looks there first. The
//! method, and those that override it, get another name: what an instance has
//! comes before all of them. (`own_methods.rs` does this for JavaScript.)

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;
use super::records::{arg, ident};
use super::strip;

/// Before the name of the field, and before that of the method.
const SLOT: &str = "%slot_";
const PROTO: &str = "%proto_";

struct Class {
    parent: Option<String>,
    methods: HashSet<String>,
}

fn class_of(i: &ast::ModuleItem) -> Option<&ast::ClassDecl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => Some(c),
        _ => None,
    }
}

fn class_mut(i: &mut ast::ModuleItem) -> Option<&mut ast::ClassDecl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => Some(c),
        _ => None,
    }
}

fn method_name(m: &ast::ClassMember) -> Option<String> {
    match m {
        ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method => prop_name(&m.key),
        _ => None,
    }
}

/// The names stored in `this` of a class; functions with a `this` of their own
/// are left out.
#[derive(Default)]
struct Stores(HashSet<String>);

fn target(a: &ast::AssignExpr) -> Option<&str> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) if a.op == ast::AssignOp::Assign && strip(obj).is_this() => Some(&p.sym),
        _ => None,
    }
}

/// `this.m.bind(this)`, which is the method again (`applied.rs`).
fn binds(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) if matches!(strip(f), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "bind"))
}

impl Visit for Stores {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let Some(name) = target(a).filter(|_| !binds(&a.right)) {
            self.0.insert(name.to_string());
        }
        a.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `super.m` as a value, in `this.m = f ? (x) => f(x) : super.m`, as
/// `(x) => super.m(x)`, for an `m` with `n` parameters.
fn call_super(e: &mut ast::Expr, name: &str, n: usize) {
    match e {
        ast::Expr::Paren(p) => call_super(&mut p.expr, name, n),
        ast::Expr::Cond(c) => {
            call_super(&mut c.cons, name, n);
            call_super(&mut c.alt, name, n);
        }
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => call_super(&mut b.right, name, n),
        ast::Expr::SuperProp(s) if matches!(&s.prop, ast::SuperProp::Ident(p) if &*p.sym == name) => {
            let span = s.span;
            let names: Vec<String> = (0..n).map(|i| format!("%a{i}")).collect();
            let args = names.iter().map(|n| arg(ident(n, span))).collect();
            let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(e.clone())), args, ..Default::default() });
            let params = names.iter().map(|n| ast::Pat::Ident(ast::Ident::new_no_ctxt(n.as_str().into(), span).into())).collect();
            *e = ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(call))), ..Default::default() });
        }
        _ => {}
    }
}

/// Renames in a class what `names` has: methods, and how many parameters they
/// have.
struct Rename<'n> {
    names: &'n HashMap<String, usize>,
    /// Whether `this` is an instance of the class.
    own: bool,
}

impl VisitMut for Rename<'_> {
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        let found = target(a).is_some_and(|n| self.own && self.names.contains_key(n)) && !binds(&a.right);
        if let (true, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m))) = (found, &mut a.left) {
            if let ast::MemberProp::Ident(p) = &mut m.prop {
                call_super(&mut a.right, &p.sym, self.names[&*p.sym]);
                p.sym = format!("{SLOT}{}", p.sym).into();
            }
        }
        a.visit_mut_children_with(self);
    }
    fn visit_mut_super_prop_expr(&mut self, s: &mut ast::SuperPropExpr) {
        s.visit_mut_children_with(self);
        if let ast::SuperProp::Ident(p) = &mut s.prop {
            if self.names.contains_key(&*p.sym) {
                p.sym = format!("{PROTO}{}", p.sym).into();
            }
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = std::mem::replace(&mut self.own, false);
        f.visit_mut_children_with(self);
        self.own = before;
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// The field for `m`, and the method that looks there first.
fn members(c: &ast::ClassDecl, m: &ast::ClassMethod, name: &str) -> Option<[ast::ClassMember; 2]> {
    let (span, f) = (m.span, &m.function);
    let ret = f.return_type.as_ref()?;
    if f.type_params.is_some() || f.is_async || f.is_generator || !f.params.iter().all(|p| matches!(p.pat, ast::Pat::Ident(_))) {
        return None;
    }
    let given = c.class.type_params.as_ref().map(|t| {
        let one = |p: &ast::TsTypeParam| Box::new(super::library::type_named(&p.name.sym, span));
        Box::new(ast::TsTypeParamInstantiation { span, params: t.params.iter().map(one).collect() })
    });
    let class = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(c.ident.clone()), type_params: given });
    let mut this = ast::BindingIdent::from(ast::Ident::new_no_ctxt("this".into(), span));
    this.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(class) }));
    let this = ast::Pat::Ident(this);
    let ty = super::desugar::fn_type(std::iter::once(&this).chain(f.params.iter().map(|p| &p.pat)), &ret.type_ann, span)?;
    let undefined = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword });
    let either = ast::TsUnionType { span, types: vec![Box::new(ty), Box::new(undefined)] };
    let either = ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(either));
    let slot = ast::IdentName::new(format!("{SLOT}{name}").into(), span);
    let field = ast::ClassProp {
        span,
        key: ast::PropName::Ident(slot.clone()),
        type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(either) })),
        ..Default::default()
    };
    let this = || ast::Expr::This(ast::ThisExpr { span });
    let member = |x: ast::Expr, p: ast::IdentName| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x), prop: ast::MemberProp::Ident(p) });
    let args: Vec<ast::ExprOrSpread> = f.params.iter().filter_map(|p| p.pat.as_ident()).map(|b| arg(ast::Expr::Ident(ast::Ident { optional: false, ..b.id.clone() }))).collect();
    let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::Ident::new_no_ctxt("%f".into(), span).into()), init: Some(Box::new(member(this(), slot))), definite: false };
    let read = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })));
    let calls = |f: ast::Expr, args: Vec<ast::ExprOrSpread>| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
    let nothing = matches!(strip_type(&ret.type_ann), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsVoidKeyword);
    let returned = |e: ast::Expr| {
        if nothing {
            let stmts = vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) }), ast::Stmt::Return(ast::ReturnStmt { span, arg: None })];
            ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() })
        } else {
            ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(e)) })
        }
    };
    let given = std::iter::once(arg(this())).chain(args.iter().cloned()).collect();
    let found = returned(calls(member(ident("%f", span), ast::IdentName::new("call".into(), span)), given));
    let test = ast::BinExpr { span, op: ast::BinaryOp::NotEqEq, left: Box::new(ident("%f", span)), right: Box::new(ident("undefined", span)) };
    let looks = ast::Stmt::If(ast::IfStmt { span, test: Box::new(ast::Expr::Bin(test)), cons: Box::new(found), alt: None });
    let other = returned(calls(member(this(), ast::IdentName::new(format!("{PROTO}{name}").into(), span)), args));
    let body = ast::FunctionBody { span, stmts: vec![read, looks, other], ..Default::default() };
    let function = Box::new(ast::Function { body: Some(body), ..(**f).clone() });
    Some([ast::ClassMember::ClassProp(field), ast::ClassMember::Method(ast::ClassMethod { function, ..m.clone() })])
}

fn strip_type(t: &ast::TsType) -> &ast::TsType {
    super::strip_ts(t)
}

pub(super) fn rewrite(body: &mut [ast::ModuleItem]) {
    let mut classes: HashMap<String, Class> = HashMap::new();
    let mut stores: Vec<(String, String)> = Vec::new();
    for c in body.iter().filter_map(class_of) {
        let methods: HashSet<String> = c.class.body.iter().filter_map(method_name).collect();
        let parent = c.class.super_class.as_deref().and_then(|e| strip(e).as_ident()).map(|i| i.sym.to_string());
        let mut found = Stores::default();
        for m in &c.class.body {
            match m {
                ast::ClassMember::Constructor(k) => k.body.visit_with(&mut found),
                ast::ClassMember::Method(m) if !m.is_static => m.function.body.visit_with(&mut found),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_with(&mut found),
                _ => {}
            }
        }
        stores.extend(found.0.into_iter().map(|n| (c.ident.sym.to_string(), n)));
        classes.insert(c.ident.sym.to_string(), Class { parent, methods });
    }
    // The class and those that it extends.
    let line = |c: &str| {
        let (mut out, mut at) = (Vec::new(), Some(c.to_string()));
        while let Some(c) = at.filter(|c| !out.contains(c)) {
            at = classes.get(&c).and_then(|k| k.parent.clone());
            out.push(c);
        }
        out
    };
    let mut made: HashMap<(String, String), [ast::ClassMember; 2]> = HashMap::new();
    for (class, name) in stores {
        let Some(first) = line(&class).into_iter().rfind(|c| classes.get(c).is_some_and(|k| k.methods.contains(&name))) else { continue };
        let Some(c) = body.iter().filter_map(class_of).find(|c| *c.ident.sym == first) else { continue };
        let all: Vec<&ast::ClassMethod> = c.class.body.iter().filter(|m| method_name(m).as_ref() == Some(&name)).filter_map(|m| m.as_method()).collect();
        let [one] = all[..] else { continue };
        if let (Some(m), true) = (members(c, one, &name), one.function.body.is_some()) {
            made.insert((first, name), m);
        }
    }
    if made.is_empty() {
        return;
    }
    let heirs: HashMap<String, Vec<String>> = classes.keys().map(|c| (c.clone(), line(c))).collect();
    for c in body.iter_mut().filter_map(class_mut) {
        let above = &heirs[&*c.ident.sym];
        let names: HashMap<String, usize> = made.iter().filter(|((first, _), _)| above.contains(first)).map(|((_, n), m)| (n.clone(), m[1].as_method().map_or(0, |m| m.function.params.len()))).collect();
        if names.is_empty() {
            continue;
        }
        for m in &mut c.class.body {
            let name = method_name(m).filter(|n| names.contains_key(n));
            let mut rename = Rename { names: &names, own: true };
            match m {
                ast::ClassMember::Method(m) if !m.is_static => {
                    m.function.visit_mut_children_with(&mut rename);
                    if let Some(name) = name {
                        m.key = ast::PropName::Ident(ast::IdentName::new(format!("{PROTO}{name}").into(), m.span));
                    }
                }
                ast::ClassMember::Constructor(k) => k.visit_mut_children_with(&mut rename),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_mut_with(&mut rename),
                _ => {}
            }
        }
        let class = c.ident.sym.to_string();
        let mut own: Vec<_> = made.iter().filter(|((first, _), _)| *first == class).collect();
        own.sort_by(|a, b| a.0.cmp(b.0));
        c.class.body.extend(own.into_iter().flat_map(|(_, m)| m.iter().cloned()));
    }
}
