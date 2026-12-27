//! `function f({ times = 3, log } = { log: true })` without a type: the one
//! that the default values say, `{ times?: number; log: boolean }`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::desugar::{fn_type, shown_type};

/// The type of a default value, as far as its text tells.
fn of(e: &ast::Expr) -> Option<ast::TsType> {
    if let Some(t) = shown_type(e) {
        return Some(t);
    }
    match super::strip(e) {
        // `(x: unknown) => true`
        ast::Expr::Arrow(a) if !a.is_async && !a.is_generator && a.type_params.is_none() => {
            let ast::ArrowFunctionBody::Expr(b) = &*a.body else { return None };
            // `(x: string) => x`
            let own = a.params.iter().find_map(|p| match (p, super::strip(b)) {
                (ast::Pat::Ident(p), ast::Expr::Ident(b)) if p.id.sym == b.sym => p.type_ann.as_ref().map(|t| (*t.type_ann).clone()),
                _ => None,
            });
            fn_type(a.params.iter(), &own.or_else(|| of(b))?, a.span)
        }
        ast::Expr::Object(o) => {
            let field = |p: &ast::PropOrSpread| {
                let ast::PropOrSpread::Prop(p) = p else { return None };
                let ast::Prop::KeyValue(kv) = &**p else { return None };
                Some(signature(super::objects::prop_name(&kv.key)?, of(&kv.value)?, false, kv.key.span()))
            };
            let members = o.props.iter().map(field).collect::<Option<Vec<_>>>()?;
            Some(ast::TsType::TsTypeLit(ast::TsTypeLit { span: o.span, members }))
        }
        _ => None,
    }
}

fn signature(name: String, t: ast::TsType, optional: bool, span: Span) -> ast::TsTypeElement {
    ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature {
        span,
        readonly: false,
        key: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))),
        computed: false,
        optional,
        type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })),
    })
}

/// The type of the parameter `{ a = 1, b } = { b: 2 }`.
fn give(p: &mut ast::Pat) {
    let ast::Pat::Assign(a) = p else { return };
    let (ast::Pat::Object(o), ast::Expr::Object(all)) = (&mut *a.left, super::strip(&a.right)) else { return };
    if o.type_ann.is_some() {
        return;
    }
    let Some(ast::TsType::TsTypeLit(all)) = of(&ast::Expr::Object(all.clone())) else { return };
    let given = |name: &str| all.members.iter().find(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if matches!(&*p.key, ast::Expr::Ident(i) if &*i.sym == name))).cloned();
    let mut members = Vec::new();
    for p in &o.props {
        let (name, default, span) = match p {
            ast::ObjectPatProp::Assign(p) => (p.key.sym.to_string(), p.value.as_deref(), p.span),
            ast::ObjectPatProp::KeyValue(kv) => {
                let Some(name) = super::objects::prop_name(&kv.key) else { return };
                let default = if let ast::Pat::Assign(a) = &*kv.value { Some(&*a.right) } else { None };
                (name, default, kv.key.span())
            }
            ast::ObjectPatProp::Rest(_) => return,
        };
        members.push(match (default, given(&name)) {
            (Some(d), _) => match of(d) {
                Some(t) => signature(name, t, true, span),
                None => return,
            },
            (None, Some(m)) => m,
            (None, None) => return,
        });
    }
    let span = o.span;
    o.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsTypeLit(ast::TsTypeLit { span, members })) }));
}

/// The type of `r.source`, for parameters before it with types.
fn of_earlier(e: &ast::Expr, before: &[(String, ast::TsType)]) -> Option<ast::TsType> {
    match super::strip(e) {
        ast::Expr::Ident(i) => before.iter().find(|(n, _)| **n == *i.sym).map(|(_, t)| t.clone()),
        ast::Expr::Member(m) => {
            let ast::MemberProp::Ident(p) = &m.prop else { return None };
            let of = of_earlier(&m.obj, before)?;
            let lit = ast::TsLit::Str(ast::Str { span: p.span, value: p.sym.as_str().into(), raw: None });
            let index_type = Box::new(ast::TsType::TsLitType(ast::TsLitType { span: p.span, lit }));
            Some(ast::TsType::TsIndexedAccessType(ast::TsIndexedAccessType { span: m.span, readonly: false, obj_type: Box::new(of), index_type }))
        }
        _ => None,
    }
}

/// `(r: RegExp, want = r.source)`: `want` has the type of what it reads.
fn after<'p>(params: impl Iterator<Item = &'p mut ast::Pat>) {
    let mut before: Vec<(String, ast::TsType)> = Vec::new();
    for p in params {
        let b = match p {
            ast::Pat::Ident(b) => b,
            ast::Pat::Assign(a) => {
                let ast::Pat::Ident(b) = &mut *a.left else { continue };
                if b.type_ann.is_none() {
                    let Some(t) = shown_type(&a.right).or_else(|| of_earlier(&a.right, &before)) else { continue };
                    b.type_ann = Some(super::desugar::guessed(t));
                }
                b
            }
            _ => continue,
        };
        if let (Some(t), false) = (&b.type_ann, b.id.optional) {
            before.push((b.id.sym.to_string(), (*t.type_ann).clone()));
        }
    }
}

/// The functions whose parameters nothing else gives a type.
pub(super) struct Defaults;

impl VisitMut for Defaults {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        after(f.params.iter_mut().map(|p| &mut p.pat));
        f.visit_mut_children_with(self);
    }

    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        after(a.params.iter_mut());
        a.visit_mut_children_with(self);
    }

    // `((x: number, { y } = { y: 2 }) => x + y)(1)`
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        if let ast::Callee::Expr(f) = &mut c.callee {
            let mut f = &mut **f;
            while let ast::Expr::Paren(p) = f {
                f = &mut p.expr;
            }
            match f {
                ast::Expr::Arrow(a) => a.params.iter_mut().for_each(give),
                ast::Expr::Fn(f) => f.function.params.iter_mut().for_each(|p| give(&mut p.pat)),
                _ => {}
            }
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.function.params.iter_mut().for_each(|p| give(&mut p.pat));
        f.visit_mut_children_with(self);
    }

    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.function.params.iter_mut().for_each(|p| give(&mut p.pat));
        m.visit_mut_children_with(self);
    }

    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        after(c.params.iter_mut().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&mut p.pat) } else { None }));
        for p in &mut c.params {
            if let ast::ParamOrTsParamProp::Param(p) = p {
                give(&mut p.pat);
            }
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let ast::Pat::Ident(ast::BindingIdent { type_ann: None, .. }) = &d.name {
            match d.init.as_deref_mut() {
                Some(ast::Expr::Arrow(a)) => a.params.iter_mut().for_each(give),
                Some(ast::Expr::Fn(f)) => f.function.params.iter_mut().for_each(|p| give(&mut p.pat)),
                _ => {}
            }
        }
        d.visit_mut_children_with(self);
    }
}

/// The names that a file declares, how often, and those that it declares
/// outside of its functions.
#[derive(Default)]
struct Names {
    times: HashMap<String, usize>,
    top: HashSet<String>,
}

impl Visit for Names {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.times.entry(b.id.sym.to_string()).or_default() += 1;
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
        f.function.visit_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
        c.class.visit_with(self);
    }
    // The names of parameters in types.
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

/// Whether an expression has the same type outside of the function that it is
/// in: it only names what is declared once, and at the top.
struct Free<'n> {
    names: &'n Names,
    bound: bool,
}

impl Visit for Free<'_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                let times = self.names.times.get(&*i.sym).copied().unwrap_or(0);
                self.bound |= times > 1 || times == 1 && !self.names.top.contains(&*i.sym);
            }
            ast::Expr::This(_) | ast::Expr::Await(_) | ast::Expr::Yield(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Class(_) | ast::Expr::SuperProp(_) => self.bound = true,
            // An empty one does not say what it holds.
            ast::Expr::Array(a) if a.elems.is_empty() => self.bound = true,
            ast::Expr::Object(_) | ast::Expr::Lit(ast::Lit::Null(_)) => self.bound = true,
            e => e.visit_children_with(self),
        }
    }
    // It could name a type parameter.
    fn visit_ts_type(&mut self, _: &ast::TsType) {
        self.bound = true;
    }
}

struct Computed<'n> {
    names: &'n Names,
    made: Vec<ast::ModuleItem>,
}

impl Computed<'_> {
    fn give(&mut self, p: &mut ast::Pat) {
        let ast::Pat::Assign(a) = p else { return };
        let ast::Pat::Ident(b) = &mut *a.left else { return };
        if b.type_ann.is_some() || matches!(super::strip(&a.right), ast::Expr::Ident(i) if &*i.sym == "undefined") {
            return;
        }
        let mut free = Free { names: self.names, bound: false };
        a.right.visit_with(&mut free);
        if free.bound {
            return;
        }
        let span = a.right.span();
        let ident = ast::Ident::new_no_ctxt(format!("%default{}", span.lo.0).into(), span);
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(a.right.clone()) })], ..Default::default() };
        let function = Box::new(ast::Function { span, body: Some(body), ..Default::default() });
        self.made.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: ident.clone(), declare: false, function }))));
        let of = ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(ident)), type_args: None });
        let type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![Box::new(of)] }));
        let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("ReturnType".into(), span));
        let t = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params });
        b.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) }));
    }
}

impl VisitMut for Computed<'_> {
    // `((v = start()) => ...)()`
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        if let ast::Callee::Expr(e) = c {
            if let ast::Expr::Paren(p) = &mut **e {
                if let ast::Expr::Arrow(a) = &mut *p.expr {
                    a.params.iter_mut().for_each(|p| self.give(p));
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.function.params.iter_mut().for_each(|p| self.give(&mut p.pat));
        f.visit_mut_children_with(self);
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.function.params.iter_mut().for_each(|p| self.give(&mut p.pat));
        m.visit_mut_children_with(self);
    }
    fn visit_mut_private_method(&mut self, m: &mut ast::PrivateMethod) {
        m.function.params.iter_mut().for_each(|p| self.give(&mut p.pat));
        m.visit_mut_children_with(self);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        for p in &mut c.params {
            if let ast::ParamOrTsParamProp::Param(p) = p {
                self.give(&mut p.pat);
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let ast::Pat::Ident(ast::BindingIdent { type_ann: None, .. }) = &d.name {
            match d.init.as_deref_mut() {
                Some(ast::Expr::Arrow(a)) => a.params.iter_mut().for_each(|p| self.give(p)),
                Some(ast::Expr::Fn(f)) => f.function.params.iter_mut().for_each(|p| self.give(&mut p.pat)),
                _ => {}
            }
        }
        d.visit_mut_children_with(self);
    }
}

/// `function f(v = start())` without a type for `v`: what a function gives
/// that returns the default value. Nothing calls that function.
pub(super) fn computed(m: &mut ast::Module) {
    let mut names = Names::default();
    m.visit_with(&mut names);
    for i in &m.body {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            _ => continue,
        };
        match d {
            ast::Decl::Var(v) => names.top.extend(v.decls.iter().filter_map(|d| if let ast::Pat::Ident(b) = &d.name { Some(b.id.sym.to_string()) } else { None })),
            ast::Decl::Fn(f) => _ = names.top.insert(f.ident.sym.to_string()),
            ast::Decl::Class(c) => _ = names.top.insert(c.ident.sym.to_string()),
            _ => {}
        }
    }
    let mut computed = Computed { names: &names, made: Vec::new() };
    m.visit_mut_with(&mut computed);
    m.body.append(&mut computed.made);
}

/// `AsyncIterator<T, undefined>` as `AsyncIterator<T, any>`, what it is
/// without the second type: a promise of one is not a promise of the other
/// here.
pub(super) fn iterators(m: &mut ast::Module) {
    struct Named(bool);
    impl Visit for Named {
        fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
            self.0 |= matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "AsyncIterator" | "AsyncIterable"));
            r.visit_children_with(self);
        }
    }
    struct Any;
    impl VisitMut for Any {
        fn visit_mut_ts_type_ref(&mut self, r: &mut ast::TsTypeRef) {
            r.visit_mut_children_with(self);
            let ours = matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "AsyncIterator" | "AsyncIterable" | "IteratorResult"));
            let Some(second) = r.type_params.as_mut().filter(|_| ours).and_then(|t| t.params.get_mut(1)) else { return };
            use ast::TsKeywordTypeKind as K;
            if let ast::TsType::TsKeywordType(k) = &mut **second {
                if matches!(k.kind, K::TsUndefinedKeyword | K::TsVoidKeyword) {
                    k.kind = K::TsAnyKeyword;
                }
            }
        }
    }
    let mut named = Named(false);
    m.visit_with(&mut named);
    if named.0 {
        m.visit_mut_with(&mut Any);
    }
}
