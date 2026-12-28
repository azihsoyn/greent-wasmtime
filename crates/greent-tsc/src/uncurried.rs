//! `Function.prototype.call.bind(C.prototype.m) as (c: T, x: number) => R`: a
//! method as a function that takes its `this` first. It becomes a function
//! with the body of the method, as the `T` need not be a `C`:
//!
//! ```ts
//! (self: T, x: number): R => { ... self.n ... }
//! ```
//!
//! That of a method of the language calls it: `(o: object, k: string):
//! boolean => Object.prototype.hasOwnProperty.call(o, k)`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::strip;

/// The parameter for `this`.
const SELF: &str = "%self";

fn member<'e>(e: &'e ast::Expr, name: Option<&str>) -> Option<(&'e ast::Expr, &'e str)> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if name.is_none_or(|n| *p.sym == *n) => Some((obj, &p.sym)),
        ast::Expr::TsAs(a) => member(&a.expr, name),
        _ => None,
    }
}

fn named(e: &ast::Expr) -> Option<&str> {
    match strip(e) {
        ast::Expr::Ident(i) => Some(&i.sym),
        ast::Expr::TsAs(a) => named(&a.expr),
        _ => None,
    }
}

/// `f` in `Function.prototype.call.bind(f)`.
fn bound(e: &ast::Expr) -> Option<&ast::Expr> {
    let ast::Expr::Call(c) = strip(e) else { return None };
    let (ast::Callee::Expr(f), [ast::ExprOrSpread { spread: None, expr }]) = (&c.callee, &c.args[..]) else { return None };
    let (call, _) = member(f, Some("bind"))?;
    let (proto, _) = member(call, Some("call"))?;
    let (function, _) = member(proto, Some("prototype"))?;
    (named(function) == Some("Function")).then_some(&**expr)
}

/// The names in a function: those that it declares, and all.
#[derive(Default)]
struct Names {
    own: HashSet<String>,
    all: HashSet<String>,
    /// Whether it has something that only a method can.
    bound: bool,
}

impl Visit for Names {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.all.insert(i.sym.to_string());
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.own.insert(i.id.sym.to_string());
        i.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.own.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_super(&mut self, _: &ast::Super) {
        self.bound = true;
    }
    fn visit_private_name(&mut self, _: &ast::PrivateName) {
        self.bound = true;
    }
}

struct Itself;

impl VisitMut for Itself {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => *e = ident(SELF, t.span),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Uncurried {
    classes: HashMap<String, ast::Class>,
    /// What the statement at the top that is being visited declares.
    around: HashSet<String>,
}

fn param(name: &str, t: Option<Box<ast::TsTypeAnn>>, span: Span) -> ast::Pat {
    ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(name.into(), span), type_ann: t })
}

impl Uncurried {
    fn method(&self, f: &ast::Expr) -> Option<&ast::Function> {
        let (proto, name) = member(f, None)?;
        let (class, _) = member(proto, Some("prototype"))?;
        let method = self.classes.get(named(class)?)?.body.iter().find_map(|m| match m {
            ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method && matches!(&m.key, ast::PropName::Ident(k) if *k.sym == *name) => Some(&*m.function),
            _ => None,
        });
        method.filter(|f| f.body.is_some() && !f.is_async && !f.is_generator)
    }

    /// The function for `f`, which is taken to be a `t`.
    fn made(&self, f: &ast::Expr, t: &ast::TsFnType, span: Span) -> Option<ast::ArrowExpr> {
        let [first, rest @ ..] = &t.params[..] else { return None };
        let ann = |p: &ast::TsFnParam| if let ast::TsFnParam::Ident(i) = p { Some(i.clone()) } else { None };
        let (first, rest) = (ann(first)?, rest.iter().map(ann).collect::<Option<Vec<_>>>()?);
        let return_type = Some(t.type_ann.clone());
        if let Some(m) = self.method(f) {
            let mut names = Names::default();
            m.visit_with(&mut names);
            // What it uses from around its class has other names there.
            if names.bound || names.all.iter().any(|n| !names.own.contains(n) && self.around.contains(n)) {
                return None;
            }
            let mut body = m.body.clone()?;
            body.visit_mut_with(&mut Itself);
            let mut params = vec![param(SELF, first.type_ann, span)];
            params.extend(m.params.iter().map(|p| p.pat.clone()));
            return Some(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), return_type, ..Default::default() });
        }
        let (proto, _) = member(f, None)?;
        let (class, _) = member(proto, Some("prototype"))?;
        if self.classes.contains_key(named(class)?) {
            return None;
        }
        let all: Vec<ast::BindingIdent> = std::iter::once(first).chain(rest).collect();
        let args = all.iter().map(|p| arg(ast::Expr::Ident(p.id.clone()))).collect();
        let call = ast::MemberExpr { span, obj: Box::new(f.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new("call".into(), span)) };
        let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(call))), args, ..Default::default() };
        let params = all.into_iter().map(ast::Pat::Ident).collect();
        Some(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(call)))), return_type, ..Default::default() })
    }
}

/// `(o: object, k: string) => boolean`, for `hasOwnProperty` without a type.
fn asks_own(f: &ast::Expr, span: Span) -> Option<ast::TsFnType> {
    let (proto, _) = member(f, Some("hasOwnProperty"))?;
    let (object, _) = member(proto, Some("prototype"))?;
    if named(object) != Some("Object") {
        return None;
    }
    let plain = |kind| Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })) });
    let one = |name: &str, kind| ast::TsFnParam::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(name.into(), span), type_ann: Some(plain(kind)) });
    use ast::TsKeywordTypeKind as K;
    Some(ast::TsFnType { span, params: vec![one("o", K::TsObjectKeyword), one("k", K::TsStringKeyword)], type_params: None, type_ann: plain(K::TsBooleanKeyword) })
}

impl VisitMut for Uncurried {
    fn visit_mut_module_item(&mut self, i: &mut ast::ModuleItem) {
        let mut names = Names::default();
        i.visit_with(&mut names);
        self.around = names.own;
        i.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let made = match &*e {
            ast::Expr::TsAs(a) => match (bound(&a.expr), &*a.type_ann) {
                (Some(f), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t))) => self.made(f, t, a.span),
                _ => None,
            },
            e => bound(e).and_then(|f| self.made(f, &asks_own(f, e.span())?, e.span())),
        };
        match made {
            Some(f) => *e = ast::Expr::Paren(ast::ParenExpr { span: f.span, expr: Box::new(ast::Expr::Arrow(f)) }),
            None => e.visit_mut_children_with(self),
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    /// Whether something is `x.bind`.
    struct Binds(bool);
    impl Visit for Binds {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= matches!(&c.callee, ast::Callee::Expr(f) if member(f, Some("bind")).and_then(|(call, _)| member(call, Some("call"))).is_some());
            c.visit_children_with(self);
        }
    }
    let mut binds = Binds(false);
    m.visit_with(&mut binds);
    if !binds.0 {
        return;
    }
    let mut classes = HashMap::new();
    for i in &m.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. })) = i {
            classes.insert(c.ident.sym.to_string(), (*c.class).clone());
        }
    }
    m.visit_mut_with(&mut Uncurried { classes, around: HashSet::new() });
}
