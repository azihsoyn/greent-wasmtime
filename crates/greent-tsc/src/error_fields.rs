//! Errors with more properties than their class has:
//! `Object.assign(new Error("no"), { code: "ENOENT" })` is an instance of a
//! class that extends `Error` with these fields, and the
//! `Error & { code?: string }` that reads them an object type.

use std::collections::{BTreeMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::objects::prop_name;
use super::records::{arg, ident};

pub(super) const ERRORS: [&str; 6] = ["Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "EvalError"];

struct Fields<'n> {
    own: &'n HashSet<String>,
    /// The fields of each `interface A extends Error { .. }`, with that error.
    faces: BTreeMap<String, (String, Vec<ast::TsTypeElement>)>,
    /// The classes that are made, by their names.
    made: BTreeMap<String, (String, Vec<String>, Span)>,
    /// Those whose fields are stored later, with the fields.
    later: Vec<(String, String, Vec<ast::TsPropertySignature>, Span)>,
    /// Those with fields that nothing lists, with the names of these.
    hiding: Vec<(String, String, Vec<(String, ast::TsKeywordTypeKind)>, Span)>,
}

fn keyword(kind: ast::TsKeywordTypeKind, span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })
}

fn named(name: &str, span: Span) -> ast::TsType {
    super::library::type_named(name, span)
}

fn ann(t: ast::TsType, span: Span) -> Option<Box<ast::TsTypeAnn>> {
    Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) }))
}

fn field(name: &str, optional: bool, kind: ast::TsKeywordTypeKind, span: Span) -> ast::TsTypeElement {
    let key = Box::new(ast::Expr::Ident(ident_of(name, span)));
    ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { span, readonly: false, key, computed: false, optional, type_ann: ann(keyword(kind, span), span) })
}

fn ident_of(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

/// What can be read of any error.
fn shape(span: Span) -> ast::TsType {
    use ast::TsKeywordTypeKind as K;
    let members = vec![
        field("name", false, K::TsStringKeyword, span),
        field("message", false, K::TsStringKeyword, span),
        field("stack", true, K::TsStringKeyword, span),
        field("cause", true, K::TsUnknownKeyword, span),
    ];
    ast::TsType::TsTypeLit(ast::TsTypeLit { span, members })
}

impl Fields<'_> {
    fn error<'e>(&self, name: &'e ast::Ident) -> Option<&'e str> {
        ERRORS.contains(&&*name.sym).then_some(&*name.sym).filter(|n| !self.own.contains(*n))
    }

    /// `new Error(a)` as the `Error & { status: number }` in which the program
    /// then stores a `status`: an instance of a class with that field.
    fn stored_later(&mut self, e: &ast::Expr, t: &ast::TsType) -> Option<ast::Expr> {
        let ast::Expr::New(n) = super::strip(e) else { return None };
        let ast::Expr::Ident(of) = &*n.callee else { return None };
        let of = self.error(of)?.to_string();
        let one = [Box::new(super::strip_ts(t).clone())];
        let all = match &*one[0] {
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)) => &all.types[..],
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if self.faces.contains_key(&*i.sym) => &one[..],
            _ => return None,
        };
        let mut fields = Vec::new();
        for t in all {
            let members = match super::strip_ts(t) {
                ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) => match self.faces.get(&*i.sym) {
                    Some((_, members)) => Some(members),
                    None => None,
                },
                ast::TsType::TsTypeLit(l) => Some(&l.members),
                _ => None,
            };
            match super::strip_ts(t) {
                ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if self.error(i) == Some(&of) => {}
                _ if members.is_some() => {
                    for m in members.expect("just checked") {
                        let ast::TsTypeElement::TsPropertySignature(p) = m else { return None };
                        let ast::Expr::Ident(k) = &*p.key else { return None };
                        if p.type_ann.is_none() || matches!(&*k.sym, "name" | "message" | "stack" | "cause") {
                            return None;
                        }
                        fields.push(p.clone());
                    }
                }
                _ => return None,
            }
        }
        let class = format!("{of}%at{}", n.span.lo.0);
        self.later.push((class.clone(), of, fields, n.span));
        Some(ast::Expr::New(ast::NewExpr { callee: Box::new(ident(&class, n.span)), ..n.clone() }))
    }

    /// `Object.assign(new Error(a, b), { code, path })` as
    /// `new Error%code%path(a, b, code, path)`.
    fn assigned(&mut self, c: &ast::CallExpr) -> Option<ast::Expr> {
        if !super::is_member(&c.callee, "Object", "assign") || self.own.contains("Object") {
            return None;
        }
        let [e, with] = &c.args[..] else { return None };
        let (ast::Expr::New(n), ast::Expr::Object(o)) = (super::strip(&e.expr), super::strip(&with.expr)) else { return None };
        let ast::Expr::Ident(of) = &*n.callee else { return None };
        let of = self.error(of)?;
        let given = n.args.as_deref().unwrap_or(&[]);
        if given.len() > 2 || given.iter().any(|a| a.spread.is_some()) || e.spread.is_some() || with.spread.is_some() || o.props.is_empty() {
            return None;
        }
        let mut args: Vec<ast::ExprOrSpread> = given.to_vec();
        while args.len() < 2 {
            args.push(arg(ident("undefined", c.span)));
        }
        let mut names = Vec::new();
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key)?, (*kv.value).clone()),
                _ => return None,
            };
            let plain = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            // What an error has already is stored in it.
            if !plain || names.contains(&name) || matches!(&*name, "name" | "message" | "stack" | "cause" | "toString") {
                return None;
            }
            names.push(name);
            args.push(arg(value));
        }
        let class = format!("{of}%{}", names.join("%"));
        self.made.entry(class.clone()).or_insert_with(|| (of.to_string(), names, c.span));
        Some(ast::Expr::New(ast::NewExpr { span: c.span, callee: Box::new(ident(&class, c.span)), args: Some(args), ..Default::default() }))
    }
}

/// `class Error%code<T0> extends Error { code: T0; constructor(...) { ... } }`
fn class(name: &str, of: &str, fields: &[String], span: Span) -> ast::ModuleItem {
    let t = |i: usize| format!("T{i}");
    let optional = |t: ast::TsType| {
        let types = vec![Box::new(t), Box::new(keyword(ast::TsKeywordTypeKind::TsUndefinedKeyword, span))];
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types }))
    };
    let param = |name: &str, t: ast::TsType| {
        let pat = ast::Pat::Ident(ast::BindingIdent { id: ident_of(name, span), type_ann: ann(t, span) });
        ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat })
    };
    let cause = ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![field("cause", true, ast::TsKeywordTypeKind::TsUnknownKeyword, span)] });
    let mut params = vec![param("message", optional(keyword(ast::TsKeywordTypeKind::TsStringKeyword, span))), param("options", optional(cause))];
    let up = ast::CallExpr { span, callee: ast::Callee::Super(ast::Super { span }), args: vec![arg(ident("message", span)), arg(ident("options", span))], ..Default::default() };
    let mut stmts = vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(up)) })];
    let mut body = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        let key = || ast::IdentName::new(f.as_str().into(), span);
        body.push(ast::ClassMember::ClassProp(ast::ClassProp { span, key: ast::PropName::Ident(key()), type_ann: ann(named(&t(i), span), span), ..Default::default() }));
        let given = format!("f{i}");
        params.push(param(&given, named(&t(i), span)));
        let to = ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop: ast::MemberProp::Ident(key()) };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
        let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ident(&given, span)) };
        stmts.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }));
    }
    let made = ast::Constructor {
        span,
        key: ast::PropName::Ident(ast::IdentName::new("constructor".into(), span)),
        params,
        body: Some(ast::FunctionBody { span, stmts, ..Default::default() }),
        ..Default::default()
    };
    body.push(ast::ClassMember::Constructor(made));
    let type_param = |i: usize| ast::TsTypeParam { span, name: ident_of(&t(i), span), is_in: false, is_out: false, is_const: false, constraint: None, default: None };
    let type_params = Some(Box::new(ast::TsTypeParamDecl { span, params: (0..fields.len()).map(type_param).collect() }));
    let class = Box::new(ast::Class { span, body, super_class: Some(Box::new(ident(of, span))), type_params, ..Default::default() });
    ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident_of(name, span), declare: false, class })))
}

/// `class Error%at9 extends Error { status!: number }`
fn plain_class(name: &str, of: &str, fields: Vec<ast::TsPropertySignature>, span: Span) -> ast::ModuleItem {
    let field = |p: ast::TsPropertySignature| {
        let ast::Expr::Ident(k) = *p.key else { unreachable!("as checked") };
        let key = ast::PropName::Ident(ast::IdentName::new(k.sym, k.span));
        ast::ClassMember::ClassProp(ast::ClassProp { span: p.span, key, type_ann: p.type_ann, is_optional: p.optional, definite: !p.optional, ..Default::default() })
    };
    let body = fields.into_iter().map(field).collect();
    let class = Box::new(ast::Class { span, body, super_class: Some(Box::new(ident(of, span))), ..Default::default() });
    ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident_of(name, span), declare: false, class })))
}

/// `k` and `v` of `Object.defineProperty(name, "k", { value: v })`, which
/// nothing lists.
fn hidden<'s>(s: &'s ast::Stmt, name: &str) -> Option<(String, &'s ast::Expr)> {
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return None };
    let ast::Expr::Call(c) = &**expr else { return None };
    let [of, k, with] = &c.args[..] else { return None };
    let named = matches!(&*of.expr, ast::Expr::Ident(i) if &*i.sym == name);
    let (ast::Expr::Lit(ast::Lit::Str(k)), ast::Expr::Object(o), true, true) = (&*k.expr, &*with.expr, named, super::is_member(&c.callee, "Object", "defineProperty")) else { return None };
    let k = k.value.to_string_lossy().into_owned();
    let plain = !k.is_empty() && !k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !plain || matches!(&*k, "name" | "message" | "stack" | "cause") {
        return None;
    }
    let mut value = None;
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(kv) = &**p else { return None };
        match (&*prop_name(&kv.key)?, &*kv.value) {
            ("value", v) => value = Some(v),
            ("writable" | "configurable" | "enumerable", ast::Expr::Lit(ast::Lit::Bool(b))) if !b.value => {}
            _ => return None,
        }
    }
    Some((k, value?))
}

/// `class Error%hid9 extends Error { #code: unknown; .. }`, with a getter for
/// each of `names` and a method that stores it.
fn hiding_class(name: &str, of: &str, names: &[(String, ast::TsKeywordTypeKind)], span: Span) -> ast::ModuleItem {
    let slot = |n: &str| ast::PrivateName { span, name: n.into() };
    let own = |n: &str| ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop: ast::MemberProp::PrivateName(slot(n)) };
    let mut body = Vec::new();
    for (n, kind) in names {
        let unknown = || ann(keyword(*kind, span), span);
        body.push(ast::ClassMember::PrivateProp(ast::PrivateProp { span, key: slot(n), type_ann: unknown(), ..Default::default() }));
        let method = |key: &str, params: Vec<ast::Param>, stmt: ast::Stmt, return_type, kind| {
            let function = Box::new(ast::Function { span, params, body: Some(ast::FunctionBody { span, stmts: vec![stmt], ..Default::default() }), return_type, ..Default::default() });
            ast::ClassMember::Method(ast::ClassMethod { span, key: ast::PropName::Ident(ast::IdentName::new(key.into(), span)), function, kind, ..Default::default() })
        };
        let gives = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Member(own(n)))) });
        body.push(method(n, Vec::new(), gives, unknown(), ast::MethodKind::Getter));
        let v = ast::Param { span, decorators: Vec::new(), pat: ast::BindingIdent { id: ident_of("v", span), type_ann: unknown() }.into() };
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(own(n)));
        let stores = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ident("v", span)) });
        let stores = ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(stores) });
        body.push(method(&format!("__hide_{n}"), vec![v], stores, ann(keyword(ast::TsKeywordTypeKind::TsVoidKeyword, span), span), ast::MethodKind::Method));
    }
    let class = Box::new(ast::Class { span, body, super_class: Some(Box::new(ident(of, span))), ..Default::default() });
    ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident_of(name, span), declare: false, class })))
}

impl VisitMut for Fields<'_> {
    // `const e = new Error("no"); Object.defineProperty(e, "code", { value: 1 });`
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        for i in 0..all.len() {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = &all[i] else { continue };
            let [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(e), .. }] = &v.decls[..] else { continue };
            let (ast::Expr::New(n), None, ast::VarDeclKind::Const) = (&**e, &b.type_ann, v.kind) else { continue };
            let Some(of) = n.callee.as_ident().and_then(|c| self.error(c)).map(str::to_string) else { continue };
            let name = b.id.sym.to_string();
            let mut names: Vec<(String, ast::TsKeywordTypeKind)> = Vec::new();
            for s in &all[i + 1..] {
                if let Some((k, v)) = hidden(s, &name) {
                    use ast::TsKeywordTypeKind as K;
                    let kind = match v {
                        ast::Expr::Lit(ast::Lit::Str(_)) => K::TsStringKeyword,
                        ast::Expr::Lit(ast::Lit::Num(_)) => K::TsNumberKeyword,
                        ast::Expr::Lit(ast::Lit::Bool(_)) => K::TsBooleanKeyword,
                        _ => K::TsUnknownKeyword,
                    };
                    match names.iter_mut().find(|(n, _)| *n == k) {
                        Some(old) if old.1 != kind => old.1 = K::TsUnknownKeyword,
                        Some(_) => {}
                        None => names.push((k, kind)),
                    }
                }
            }
            if names.is_empty() {
                continue;
            }
            let class = format!("{of}%hid{}", n.span.lo.0);
            let span = n.span;
            for s in &mut all[i + 1..] {
                let Some((k, v)) = hidden(s, &name).map(|(k, v)| (k, v.clone())) else { continue };
                let prop = ast::MemberProp::Ident(ast::IdentName::new(format!("__hide_{k}").into(), span));
                let callee = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(&name, span)), prop });
                let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: vec![arg(v)], ..Default::default() });
                *s = ast::Stmt::Expr(ast::ExprStmt { span: s.span(), expr: Box::new(call) });
            }
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut all[i] {
                if let Some(ast::Expr::New(n)) = v.decls[0].init.as_deref_mut() {
                    *n.callee = ident(&class, span);
                }
            }
            self.hiding.push((class, of, names, span));
        }
        all.visit_mut_children_with(self);
    }

    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(b), Some(e)) = (&mut d.name, &mut d.init) {
            if let Some(new) = b.type_ann.as_ref().and_then(|t| self.stored_later(e, &t.type_ann)) {
                b.type_ann = None;
                **e = new;
            }
        }
        d.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::TsAs(a) = e {
            if let Some(new) = self.stored_later(&a.expr, &a.type_ann) {
                *e = new;
            }
        }
        if let ast::Expr::Call(c) = e {
            if let Some(new) = self.assigned(c) {
                *e = new;
            }
        }
        e.visit_mut_children_with(self);
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let error = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if self.error(i).is_some());
        match t {
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)) if all.types.iter().any(|t| error(t)) && !all.types.iter().all(|t| error(t)) => {
                for t in all.types.iter_mut().filter(|t| error(t)) {
                    **t = shape(t.span());
                }
            }
            // `NodeJS.ErrnoException`
            ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::TsQualifiedName(q), .. }) if &*q.right.sym == "ErrnoException" && matches!(&q.left, ast::TsEntityName::Ident(i) if &*i.sym == "NodeJS" && !self.own.contains("NodeJS")) => {
                use ast::TsKeywordTypeKind as K;
                let ast::TsType::TsTypeLit(mut l) = shape(*span) else { unreachable!("as made") };
                l.members.extend([("code", K::TsStringKeyword), ("errno", K::TsNumberKeyword), ("path", K::TsStringKeyword), ("syscall", K::TsStringKeyword)].map(|(n, k)| field(n, true, k, *span)));
                *t = ast::TsType::TsTypeLit(l);
            }
            _ => {}
        }
    }
}

/// `interface A extends Error { code: string }` as one that has the fields of
/// an error itself. Those that it adds, by its name.
fn faces(m: &mut ast::Module, own: &HashSet<String>) -> BTreeMap<String, (String, Vec<ast::TsTypeElement>)> {
    let mut faces = BTreeMap::new();
    for item in &mut m.body {
        let i = match item {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(i))) => i,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::TsInterface(i), .. })) => i,
            _ => continue,
        };
        let error = |e: &ast::TsExprWithTypeArgs| matches!(&*e.expr, ast::Expr::Ident(n) if e.type_args.is_none() && ERRORS.contains(&&*n.sym) && !own.contains(&*n.sym));
        let Some(at) = i.extends.iter().position(error) else { continue };
        let up = i.extends.remove(at);
        let ast::Expr::Ident(of) = &*up.expr else { unreachable!("just checked") };
        if i.type_params.is_none() && i.extends.is_empty() {
            faces.insert(i.id.sym.to_string(), (of.sym.to_string(), i.body.body.clone()));
        }
        let ast::TsType::TsTypeLit(l) = shape(up.span) else { unreachable!("as made") };
        let named = |m: &ast::TsTypeElement| match m {
            ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { key, .. }) => if let ast::Expr::Ident(k) = &**key { Some(k.sym.to_string()) } else { None },
            _ => None,
        };
        let has: Vec<String> = i.body.body.iter().filter_map(named).collect();
        let more: Vec<ast::TsTypeElement> = l.members.into_iter().filter(|m| !named(m).is_some_and(|n| has.contains(&n))).collect();
        i.body.body.splice(0..0, more);
    }
    faces
}

/// Rewrites them in a file of TypeScript that declares `own`. The classes that
/// are made, with the names that the program knows them by.
pub(super) fn rewrite(m: &mut ast::Module, own: &HashSet<String>) -> Vec<(String, String)> {
    let mut f = Fields { own, faces: faces(m, own), made: BTreeMap::new(), later: Vec::new(), hiding: Vec::new() };
    m.visit_mut_with(&mut f);
    let (made, later, hiding) = (f.made, f.later, f.hiding);
    let mut names: Vec<(String, String)> = later.iter().map(|(name, of, ..)| (name.clone(), of.clone())).collect();
    names.extend(hiding.iter().map(|(name, of, ..)| (name.clone(), of.clone())));
    m.body.splice(0..0, hiding.into_iter().map(|(name, of, fields, span)| hiding_class(&name, &of, &fields, span)));
    m.body.splice(0..0, later.into_iter().map(|(name, of, fields, span)| plain_class(&name, &of, fields, span)));
    let items: Vec<ast::ModuleItem> = made.iter().map(|(name, (of, fields, span))| class(name, of, fields, *span)).collect();
    m.body.splice(0..0, items);
    names.extend(made.into_iter().map(|(name, (of, _, _))| (name, of)));
    names
}
