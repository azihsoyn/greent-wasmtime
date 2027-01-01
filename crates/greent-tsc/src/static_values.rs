//! Classes as values with their static members, in TypeScript: the function
//! `C%new` that a class is as a value (`ctors.rs`) becomes a field of an
//! object that also has the static members:
//!
//! ```ts
//! class A { static k = 1; static of(n: number) { return new A(n); } .. }
//! // let A%one: A%whole | undefined;
//! // function A%value(): A%whole { return A%one ??= new A%whole(); }
//! // class A%whole {
//! //   %call: (n: number) => A = A%new;
//! //   get k() { return A.k; } set k(v: number) { A.k = v; }
//! //   of(n: number) { return A.of(n); }
//! // }
//! ```
//!
//! Only the static members whose names a program uses on something else than a
//! class are there. A class without any stays a function.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::objects::CALL;
use super::records::{arg, ident};

/// What the names of the classes of these objects end with.
pub(super) const WHOLE: &str = "%whole";

/// What the names of the fields start with that have the functions of classes
/// that extend others: `%call` has the parameters of the class above.
pub(super) const OWN_CALL: &str = "__calls%";

/// The class of the object that class `name` is as a value.
pub(super) fn class(name: &str) -> String {
    format!("{name}{WHOLE}")
}

/// The function that gives this object.
pub(super) fn value(name: &str) -> String {
    format!("{name}%value")
}

fn id(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn key(name: &str, span: Span) -> ast::PropName {
    ast::PropName::Ident(ast::IdentName::new(name.into(), span))
}

fn of(name: &str, member: &str, span: Span) -> ast::MemberExpr {
    ast::MemberExpr { span, obj: Box::new(ident(name, span)), prop: ast::MemberProp::Ident(ast::IdentName::new(member.into(), span)) }
}

fn named(name: &str, span: Span) -> ast::TsType {
    ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id(name, span)), type_params: None })
}

fn ann(t: ast::TsType, span: Span) -> Box<ast::TsTypeAnn> {
    Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })
}

fn returns(e: ast::Expr, span: Span) -> ast::Stmt {
    ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(e)) })
}

/// The names that are read of something else than a class of the program, and
/// those that types of functions with properties have.
struct Wanted<'c> {
    classes: &'c HashMap<String, ast::Class>,
    names: HashSet<String>,
    /// The classes of which a member is read by a key: `C[k]`.
    keyed: HashSet<String>,
}

impl Wanted<'_> {
    fn members(&mut self, all: &[ast::TsTypeElement]) {
        let called = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsCallSignatureDecl(_) | ast::TsTypeElement::TsConstructSignatureDecl(_));
        if !all.iter().any(called) {
            return;
        }
        for m in all {
            let key = match m {
                ast::TsTypeElement::TsPropertySignature(p) => &p.key,
                ast::TsTypeElement::TsMethodSignature(p) => &p.key,
                _ => continue,
            };
            if let ast::Expr::Ident(k) = &**key {
                self.names.insert(k.sym.to_string());
            }
        }
    }
}

impl Visit for Wanted<'_> {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        let own = match super::strip(&m.obj) {
            ast::Expr::This(_) => true,
            ast::Expr::Ident(i) => self.classes.contains_key(&*i.sym),
            _ => false,
        };
        if let (ast::MemberProp::Computed(k), ast::Expr::Ident(i), true) = (&m.prop, super::strip(&m.obj), own) {
            if !k.expr.is_lit() {
                self.keyed.insert(i.sym.to_string());
            }
        }
        if let (ast::MemberProp::Ident(p), false) = (&m.prop, own) {
            self.names.insert(p.sym.to_string());
        }
        m.visit_children_with(self);
    }
    fn visit_object_pat(&mut self, o: &ast::ObjectPat) {
        for p in &o.props {
            let k = match p {
                ast::ObjectPatProp::KeyValue(p) => super::objects::prop_name(&p.key),
                ast::ObjectPatProp::Assign(p) => Some(p.key.id.sym.to_string()),
                ast::ObjectPatProp::Rest(_) => None,
            };
            self.names.extend(k);
        }
        o.visit_children_with(self);
    }
    fn visit_ts_interface_body(&mut self, b: &ast::TsInterfaceBody) {
        self.members(&b.body);
        b.visit_children_with(self);
    }
    fn visit_ts_type_lit(&mut self, l: &ast::TsTypeLit) {
        self.members(&l.members);
        l.visit_children_with(self);
    }
}

/// The parameters of a static method and what to pass on, if they are plain.
fn passed(params: &[ast::Param], span: Span) -> Option<(Vec<ast::Param>, Vec<ast::ExprOrSpread>)> {
    let (mut all, mut args) = (Vec::new(), Vec::new());
    for (i, p) in params.iter().enumerate() {
        let new = id(&format!("%p{i}"), span);
        let pat = match &p.pat {
            ast::Pat::Ident(b) => {
                b.type_ann.as_ref()?;
                args.push(arg(ast::Expr::Ident(new.clone())));
                let mut b = b.clone();
                b.id = ast::Ident { optional: b.id.optional, ..new };
                ast::Pat::Ident(b)
            }
            ast::Pat::Assign(a) => {
                let ast::Pat::Ident(b) = &*a.left else { return None };
                let type_ann = b.type_ann.clone().or_else(|| super::made_statics::shown(&a.right, a.span).map(|t| ann(t, a.span)));
                type_ann.as_ref()?;
                args.push(arg(ast::Expr::Ident(new.clone())));
                ast::Pat::Ident(ast::BindingIdent { id: ast::Ident { optional: true, ..new }, type_ann })
            }
            ast::Pat::Rest(r) => {
                r.type_ann.as_ref()?;
                args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(new.clone())) });
                ast::Pat::Rest(ast::RestPat { arg: Box::new(ast::Pat::Ident(new.into())), ..r.clone() })
            }
            _ => return None,
        };
        all.push(ast::Param { span, decorators: Vec::new(), pat });
    }
    Some((all, args))
}

fn method(name: &str, params: Vec<ast::Param>, body: ast::Stmt, span: Span) -> ast::ClassMethod {
    let body = Some(ast::FunctionBody { span, stmts: vec![body], ..Default::default() });
    let function = Box::new(ast::Function { span, params, body, ..Default::default() });
    ast::ClassMethod { span, key: key(name, span), function, kind: ast::MethodKind::Method, ..Default::default() }
}

/// What reads and changes the static member `m` of class `name`.
fn member(name: &str, m: &ast::ClassMember) -> Vec<ast::ClassMember> {
    let set = |k: &str, t: Option<ast::TsType>, span: Span| {
        let value = id("%value", span);
        let param = ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id: value.clone(), type_ann: Some(ann(t?, span)) }) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(of(name, k, span)));
        let e = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::Ident(value)) });
        Some(method(&format!("set.{k}"), vec![param], ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) }), span))
    };
    let get = |k: &str, t: Option<Box<ast::TsTypeAnn>>, span: Span| {
        let mut m = method(&format!("get.{k}"), Vec::new(), returns(ast::Expr::Member(of(name, k, span)), span), span);
        m.function.return_type = t;
        m
    };
    let made: Vec<ast::ClassMethod> = match m {
        ast::ClassMember::ClassProp(p) => {
            let Some(k) = super::objects::prop_name(&p.key) else { return Vec::new() };
            let store = if p.readonly { None } else { set(&k, super::made_statics::type_of(p), p.span) };
            std::iter::once(get(&k, p.type_ann.clone(), p.span)).chain(store).collect()
        }
        ast::ClassMember::Method(m) => {
            let Some(k) = super::objects::prop_name(&m.key) else { return Vec::new() };
            let f = &m.function;
            match m.kind {
                ast::MethodKind::Getter => vec![get(&k, f.return_type.clone(), m.span)],
                ast::MethodKind::Setter => {
                    let t = f.params.first().and_then(|p| super::ctors::annotation(&p.pat)).cloned();
                    set(&k, t, m.span).into_iter().collect()
                }
                ast::MethodKind::Method => {
                    let Some((params, args)) = f.body.as_ref().and_then(|_| passed(&f.params, m.span)) else { return Vec::new() };
                    let one = |p: &ast::TsTypeParam| Box::new(named(&p.name.sym, m.span));
                    let type_args = f.type_params.as_ref().map(|t| Box::new(ast::TsTypeParamInstantiation { span: m.span, params: t.params.iter().map(one).collect() }));
                    let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(of(name, &k, m.span))));
                    let call = ast::Expr::Call(ast::CallExpr { span: m.span, callee, args, type_args, ..Default::default() });
                    let mut made = method(&k, params, returns(call, m.span), m.span);
                    made.function.type_params = f.type_params.clone();
                    // `this` as a type is that of an instance.
                    made.function.return_type = f.return_type.clone();
                    vec![made]
                }
            }
        }
        _ => Vec::new(),
    };
    made.into_iter().map(ast::ClassMember::Method).collect()
}

/// The static members of class `name` and of those it extends, by name. An
/// accessor has two.
fn all(classes: &HashMap<String, ast::Class>, name: &str) -> BTreeMap<String, Vec<ast::ClassMember>> {
    let mut found = BTreeMap::<String, Vec<ast::ClassMember>>::new();
    let mut at = Some(name.to_string());
    for _ in 0..=classes.len() {
        let Some(c) = at.and_then(|n| classes.get(&n)) else { break };
        let mut own = BTreeMap::<String, Vec<ast::ClassMember>>::new();
        for m in &c.body {
            let k = match m {
                ast::ClassMember::Method(m) if m.is_static && m.accessibility != Some(ast::Accessibility::Private) => super::objects::prop_name(&m.key),
                ast::ClassMember::ClassProp(p) if p.is_static && !p.declare && p.accessibility != Some(ast::Accessibility::Private) => super::objects::prop_name(&p.key),
                _ => None,
            };
            if let Some(k) = k {
                own.entry(k).or_default().push(m.clone());
            }
        }
        for (k, m) in own {
            found.entry(k).or_insert(m);
        }
        at = c.super_class.as_deref().and_then(|p| p.as_ident()).map(|p| p.sym.to_string());
    }
    found
}

/// The classes whose static members are read of a value, with the names.
pub(super) fn wanted(body: &[ast::ModuleItem], classes: &HashMap<String, ast::Class>) -> HashMap<String, BTreeSet<String>> {
    let mut names = Wanted { classes, names: HashSet::new(), keyed: HashSet::new() };
    body.iter().for_each(|i| i.visit_with(&mut names));
    let of_class = |n: &String| {
        let mut own: BTreeSet<String> = all(classes, n).into_keys().filter(|k| names.keyed.contains(n) || names.names.contains(k)).collect();
        if !own.is_empty() && names.names.contains("name") {
            own.insert("name".into());
        }
        (!own.is_empty()).then(|| (n.clone(), own))
    };
    classes.keys().filter_map(of_class).collect()
}

/// The variable, the function and the class for class `name`, with `params` of
/// its constructor and what it makes.
pub(super) fn made(name: &str, classes: &HashMap<String, ast::Class>, with: &HashMap<String, BTreeSet<String>>, found: &HashSet<String>, params: Vec<ast::TsFnParam>, makes: Box<ast::TsTypeAnn>, maker: &str, span: Span) -> [ast::ModuleItem; 3] {
    let (one, class_name) = (format!("{name}%one"), class(name));
    // The nearest one above that is a value too.
    let mut above = None;
    let mut at = classes.get(name);
    for _ in 0..classes.len() {
        let Some(p) = at.and_then(|c| c.super_class.as_deref()).and_then(|p| p.as_ident()) else { break };
        if found.contains(&*p.sym) && with.contains_key(&*p.sym) {
            above = Some(class(&p.sym));
            break;
        }
        at = classes.get(&*p.sym);
    }
    let mut body = Vec::new();
    let own_call = format!("{OWN_CALL}{name}");
    {
        let f = ast::TsFnType { span, params, type_params: None, type_ann: makes };
        let ty = ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f));
        body.push(ast::ClassMember::ClassProp(ast::ClassProp { span, key: key(if above.is_none() { CALL } else { &own_call }, span), value: Some(Box::new(ident(maker, span))), type_ann: Some(ann(ty, span)), ..Default::default() }));
    }
    if above.is_some() {
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Super(ast::Super { span }), ..Default::default() });
        let this = ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop: ast::MemberProp::Ident(ast::IdentName::new(CALL.into(), span)) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(this));
        // It can take more than the class above.
        let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
        let right = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ident(maker, span)), type_ann: Box::new(any) });
        let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(right) });
        let stmts = [call, set].map(|e| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) })).to_vec();
        let body_of = ast::FunctionBody { span, stmts, ..Default::default() };
        body.push(ast::ClassMember::Constructor(ast::Constructor { span, key: key("constructor", span), body: Some(body_of), ..Default::default() }));
    }
    let own = |k: &str| classes[name].body.iter().any(|m| matches!(m, ast::ClassMember::ClassProp(p) if p.is_static && super::objects::prop_name(&p.key).as_deref() == Some(k)));
    let mut has_name = false;
    for (k, members) in all(classes, name) {
        if !with[name].contains(&k) {
            continue;
        }
        has_name |= k == "name";
        for m in &members {
            let mut made = member(name, m);
            // A store in a field of the parent would make one of the class.
            if m.is_class_prop() && !own(&k) {
                for m in &mut made {
                    if let ast::ClassMember::Method(m) = m {
                        if !m.function.params.is_empty() {
                            let why = format!("the static field `{k}` of the class above cannot be changed through this class yet");
                            let error = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident("TypeError", span)), args: Some(vec![arg(super::records::text(&why, span))]), ..Default::default() });
                            m.function.body = Some(ast::FunctionBody { span, stmts: vec![ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(error) })], ..Default::default() });
                        }
                    }
                }
            }
            body.extend(made);
        }
    }
    if with[name].contains("name") && !has_name {
        body.push(ast::ClassMember::Method(method("get.name", Vec::new(), returns(ast::Expr::Member(of(maker, "name", span)), span), span)));
    }
    let super_class = above.map(|a| Box::new(ident(&a, span)));
    let c = ast::ClassDecl { ident: id(&class_name, span), declare: false, class: Box::new(ast::Class { span, body, super_class, ..Default::default() }) };
    let none = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword });
    let ty = ast::TsUnionType { span, types: vec![Box::new(named(&class_name, span)), Box::new(none)] };
    let ty = ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ty));
    let decl = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::BindingIdent { id: id(&one, span), type_ann: Some(ann(ty, span)) }), init: None, definite: false };
    let var = ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![decl], ..Default::default() }));
    let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident(&class_name, span)), args: Some(Vec::new()), ..Default::default() });
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(id(&one, span).into()));
    let e = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::NullishAssign, left, right: Box::new(new) });
    let body = Some(ast::FunctionBody { span, stmts: vec![returns(e, span)], ..Default::default() });
    let function = Box::new(ast::Function { span, body, return_type: Some(ann(named(&class_name, span), span)), ..Default::default() });
    let f = ast::Decl::Fn(ast::FnDecl { ident: id(&value(name), span), declare: false, function });
    [var, f, ast::Decl::Class(c)].map(|d| ast::ModuleItem::Stmt(ast::Stmt::Decl(d)))
}
