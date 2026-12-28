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

impl VisitMut for Fields<'_> {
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
    let mut f = Fields { own, faces: faces(m, own), made: BTreeMap::new(), later: Vec::new() };
    m.visit_mut_with(&mut f);
    let (made, later) = (f.made, f.later);
    let mut names: Vec<(String, String)> = later.iter().map(|(name, of, ..)| (name.clone(), of.clone())).collect();
    m.body.splice(0..0, later.into_iter().map(|(name, of, fields, span)| plain_class(&name, &of, fields, span)));
    let items: Vec<ast::ModuleItem> = made.iter().map(|(name, (of, fields, span))| class(name, of, fields, *span)).collect();
    m.body.splice(0..0, items);
    names.extend(made.into_iter().map(|(name, (of, _, _))| (name, of)));
    names
}
