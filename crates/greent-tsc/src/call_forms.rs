//! Constants that can be called in several ways, by a type with more than one
//! call signature, become functions with overloads:
//!
//! ```ts
//! const f: { <A>(a: A): A; <A, B>(a: A, g: (a: A) => B): B } = (a: any, ...fs: any[]) => ..;
//! // function f<A>(a: A): A;
//! // function f<A, B>(a: A, g: (a: A) => B): B;
//! // function f(a: any, ...fs: any[]) { return ..; }
//! ```
//!
//! This is for constants that a file only calls or exports.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// How a type can be called, if that is all it says and there is a choice.
fn forms(t: &ast::TsType, named: &HashMap<String, Vec<ast::TsTypeElement>>) -> Option<Vec<ast::TsCallSignatureDecl>> {
    let members = match t {
        ast::TsType::TsTypeLit(l) => &l.members,
        ast::TsType::TsTypeRef(r) if r.type_params.is_none() => named.get(&*r.type_name.as_ident()?.sym)?,
        _ => return None,
    };
    let all: Option<Vec<_>> = members.iter().map(|m| if let ast::TsTypeElement::TsCallSignatureDecl(s) = m { s.type_ann.is_some().then(|| s.clone()) } else { None }).collect();
    all.filter(|a| a.len() > 1)
}

/// The names that are used apart from calls, and types that are named more
/// than once.
#[derive(Default)]
struct Uses {
    values: HashSet<String>,
    types: HashMap<String, usize>,
}

impl Visit for Uses {
    fn visit_callee(&mut self, c: &ast::Callee) {
        if !matches!(c, ast::Callee::Expr(e) if e.is_ident()) {
            c.visit_children_with(self);
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.values.insert(i.sym.to_string());
        }
        e.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.values.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
    fn visit_ts_type_query(&mut self, q: &ast::TsTypeQuery) {
        if let ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) = &q.expr_name {
            self.values.insert(i.sym.to_string());
        }
    }
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        if let ast::TsEntityName::Ident(i) = &r.type_name {
            *self.types.entry(i.sym.to_string()).or_default() += 1;
        }
        r.visit_children_with(self);
    }
}

/// `this` or `arguments`, which a function would have for itself.
struct Own(bool);

impl Visit for Own {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_super(&mut self, _: &ast::Super) {
        self.0 = true;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
}

struct Forms {
    uses: Uses,
    named: HashMap<String, Vec<ast::TsTypeElement>>,
    /// The types of functions that were made.
    used: RefCell<HashSet<String>>,
}

fn param(p: &ast::TsFnParam) -> ast::Param {
    let pat = match p.clone() {
        ast::TsFnParam::Ident(i) => ast::Pat::Ident(i),
        ast::TsFnParam::Array(a) => ast::Pat::Array(a),
        ast::TsFnParam::Rest(r) => ast::Pat::Rest(r),
        ast::TsFnParam::Object(o) => ast::Pat::Object(o),
    };
    ast::Param { span: Span::default(), decorators: Vec::new(), pat }
}

impl Forms {
    fn functions(&self, d: &ast::Decl) -> Option<Vec<ast::FnDecl>> {
        let ast::Decl::Var(v) = d else { return None };
        let (ast::VarDeclKind::Const, [d]) = (v.kind, &v.decls[..]) else { return None };
        let ast::Pat::Ident(name) = &d.name else { return None };
        let forms = forms(&name.type_ann.as_ref()?.type_ann, &self.named)?;
        let ast::Expr::Arrow(f) = super::strip(d.init.as_deref()?) else { return None };
        let mut own = Own(false);
        f.visit_with(&mut own);
        if own.0 || self.uses.values.contains(&*name.id.sym) {
            return None;
        }
        let ident = ast::Ident { optional: false, ..name.id.clone() };
        let mut out: Vec<ast::FnDecl> = forms
            .iter()
            .map(|s| {
                let function = ast::Function { span: s.span, params: s.params.iter().map(param).collect(), type_params: s.type_params.clone(), return_type: s.type_ann.clone(), ..Default::default() };
                ast::FnDecl { ident: ident.clone(), declare: false, function: Box::new(function) }
            })
            .collect();
        // The types say nothing of the parameters here: they are `any`.
        let any = |span| Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })) }));
        let mut params = Vec::new();
        for p in &f.params {
            let mut pat = p.clone();
            match &mut pat {
                ast::Pat::Ident(i) if i.type_ann.is_none() => i.type_ann = any(i.id.span),
                ast::Pat::Ident(_) => {}
                ast::Pat::Rest(r) if r.type_ann.is_some() => {}
                ast::Pat::Rest(r) => {
                    let elem = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: r.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                    r.type_ann = Some(Box::new(ast::TsTypeAnn { span: r.span, type_ann: Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span: r.span, elem_type: elem })) }));
                }
                _ => return None,
            }
            params.push(ast::Param { span: f.span, decorators: Vec::new(), pat });
        }
        let body = match &*f.body {
            ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
            ast::ArrowFunctionBody::Expr(e) => ast::FunctionBody { span: f.span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) })], ..Default::default() },
        };
        let function = ast::Function { span: f.span, params, body: Some(body), type_params: f.type_params.clone(), return_type: f.return_type.clone(), is_async: f.is_async, ..Default::default() };
        out.push(ast::FnDecl { ident, declare: false, function: Box::new(function) });
        if let Some(ast::TsType::TsTypeRef(r)) = name.type_ann.as_ref().map(|t| &*t.type_ann) {
            self.used.borrow_mut().extend(r.type_name.as_ident().map(|i| i.sym.to_string()));
        }
        Some(out)
    }
}

impl VisitMut for Forms {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let each = |s: ast::Stmt| match &s {
            ast::Stmt::Decl(d) => self.functions(d).map_or_else(|| vec![s.clone()], |f| f.into_iter().map(|f| ast::Stmt::Decl(ast::Decl::Fn(f))).collect()),
            _ => vec![s],
        };
        *stmts = std::mem::take(stmts).into_iter().flat_map(each).collect();
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut named: HashMap<String, Vec<ast::TsTypeElement>> = HashMap::new();
    for i in &m.body {
        let (ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: d, .. }))) = i else { continue };
        match d {
            ast::Decl::TsInterface(t) if t.type_params.is_none() && t.extends.is_empty() => named.entry(t.id.sym.to_string()).or_default().extend(t.body.body.clone()),
            ast::Decl::TsTypeAlias(t) if t.type_params.is_none() => {
                if let ast::TsType::TsTypeLit(l) = &*t.type_ann {
                    named.insert(t.id.sym.to_string(), l.members.clone());
                }
            }
            _ => {}
        }
    }
    let mut uses = Uses::default();
    m.visit_with(&mut uses);
    // Two functions must not share the types that they are known by.
    named.retain(|n, _| uses.types.get(n) == Some(&1));
    let mut forms = Forms { uses, named, used: RefCell::new(HashSet::new()) };
    m.visit_mut_with(&mut forms);
    let mut body = Vec::new();
    for i in std::mem::take(&mut m.body) {
        match &i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => {
                if let Some(all) = forms.functions(d) {
                    body.extend(all.into_iter().map(|f| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f)))));
                    continue;
                }
            }
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => {
                if let Some(all) = forms.functions(&e.decl) {
                    body.extend(all.into_iter().map(|f| ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { span: e.span, decl: ast::Decl::Fn(f) }))));
                    continue;
                }
            }
            _ => {}
        }
        body.push(i);
    }
    // Nothing else names their types.
    let used = forms.used.take();
    body.retain(|i| {
        let (ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: d, .. }))) = i else { return true };
        match d {
            ast::Decl::TsInterface(t) => !used.contains(&*t.id.sym),
            ast::Decl::TsTypeAlias(t) => !used.contains(&*t.id.sym),
            _ => true,
        }
    });
    m.body = body;
}
