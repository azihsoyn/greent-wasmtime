//! Generic functions as values: `interface Box { get<T>(key: Key<T>): T }`,
//! `type Id = <T>(x: T) => T` and `return <T>(x: T): T => x`.
//!
//! An object type with a generic method has a field for each way in which the
//! program calls it, `get__g0`, `get__g1`, each with a plain function. The
//! instances have the numbers of `Spec::method_instances`, under the name `%`,
//! so all types with a `get` have the same ones, and values go from one type
//! to another by the names of their fields. A class has versions of its
//! generic methods for them too.
//!
//! A generic function is an object whose method is `%call`.

use std::collections::{BTreeSet, HashMap};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::{prop_name, Object, ObjectDecl, CALL};
use super::{Compiler, Func, Ty, R};

/// More instances of generic methods than this are taken for one that calls
/// itself with ever larger types.
const MAX_METHOD_INSTANCES: usize = 500;

/// The class that instances are kept under.
pub(super) const ANY_CLASS: &str = "%";

/// The type of what a generic function that is a value gives, if it does not
/// say so: `%YR12<T, U>`, with all type parameters that it can use.
pub(super) const RESULT: &str = "%YR";

/// The same for one that is not generic (`name_results`): what is not known
/// of it yet may be the reason of an error.
const NAMED: &str = "%YRN";

/// The same where a type parameter says which member the function reads.
pub(super) const BY_KEY: &str = "%YRK";

/// Type argument `i` of instance `n` of the generic methods: `%g3.0`.
const GIVEN: &str = "%g";

/// Whether there is a `T[K]` or an `x[k]` for these type parameters `K` and
/// parameters `k: K`.
struct ByKey<'p> {
    types: &'p [&'p str],
    values: Vec<&'p str>,
    found: bool,
}

impl Visit for ByKey<'_> {
    fn visit_ts_indexed_access_type(&mut self, a: &ast::TsIndexedAccessType) {
        self.found |= self.types.iter().any(|k| super::type_maps::is_name(&a.index_type, k));
        a.visit_children_with(self);
    }
    fn visit_member_prop(&mut self, p: &ast::MemberProp) {
        if let ast::MemberProp::Computed(c) = p {
            self.found |= matches!(super::strip(&c.expr), ast::Expr::Ident(i) if self.values.contains(&&*i.sym));
        }
        p.visit_children_with(self);
    }
    // `get(o, k)` can give what is there by this key.
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let key = |a: &ast::ExprOrSpread| a.spread.is_none() && matches!(super::strip(&a.expr), ast::Expr::Ident(i) if self.values.contains(&&*i.sym));
        self.found |= matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) && c.args.iter().any(key);
        c.visit_children_with(self);
    }
}

/// Whether what the function gives depends on a key that it takes.
fn by_key<'p>(params: &[&'p ast::Pat], own: &'p ast::TsTypeParamDecl, body: impl FnOnce(&mut ByKey)) -> bool {
    let types: Vec<&str> = own.params.iter().filter(|p| p.constraint.is_some()).map(|p| &*p.name.sym).collect();
    let is_key = |p: &&'p ast::Pat| match p {
        ast::Pat::Ident(b) if b.type_ann.as_ref().is_some_and(|t| types.iter().any(|k| super::type_maps::is_name(&t.type_ann, k))) => Some(&*b.id.sym),
        _ => None,
    };
    let values: Vec<&str> = params.iter().filter_map(is_key).collect();
    if values.is_empty() {
        return false;
    }
    let mut v = ByKey { types: &types, values, found: false };
    body(&mut v);
    v.found
}

/// `value` with the type arguments of instance `n` as the defaults of its type
/// parameters.
fn with_given(mut value: ast::Expr, n: &str) -> ast::Expr {
    let own = match &mut value {
        ast::Expr::Arrow(a) => &mut a.type_params,
        ast::Expr::Fn(f) => &mut f.function.type_params,
        _ => return value,
    };
    for (i, p) in own.iter_mut().flat_map(|t| &mut t.params).enumerate() {
        p.default = Some(Box::new(super::library::type_named(&format!("{GIVEN}{n}.{i}"), p.span)));
    }
    value
}

type Params = Option<Box<ast::TsTypeParamDecl>>;

/// The name of the type of the function expression at `span`.
pub(super) fn type_of(span: Span) -> String {
    format!("%G{}", span.lo.0)
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn method(name: &str, span: Span, params: Vec<ast::TsFnParam>, type_params: Params, ret: Option<Box<ast::TsTypeAnn>>) -> ast::TsTypeElement {
    let key = Box::new(ast::Expr::Ident(ident(name, span)));
    ast::TsTypeElement::TsMethodSignature(ast::TsMethodSignature { span, key, computed: false, optional: false, params, type_ann: ret, type_params })
}

/// `() => { throw null; }`
fn nothing(span: Span) -> ast::Expr {
    let arg = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
    let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Throw(ast::ThrowStmt { span, arg })], ..Default::default() };
    ast::Expr::Arrow(ast::ArrowExpr { span, body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), ..Default::default() })
}

/// The names in a type.
#[derive(Default)]
pub(super) struct Used(pub(super) BTreeSet<String>);

impl Visit for Used {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
}

/// Gives generic functions in types, and those that are values, types with a
/// name.
#[derive(Default)]
struct Lift {
    /// The type parameters around.
    scope: Vec<String>,
    made: Vec<ast::ModuleItem>,
    names: BTreeSet<String>,
}

impl Lift {
    fn within<N>(&mut self, params: &Params, n: &mut N, visit: impl FnOnce(&mut Self, &mut N)) {
        let len = self.scope.len();
        self.scope.extend(params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
        visit(self, n);
        self.scope.truncate(len);
    }

    /// Declares an interface with these members; the type that names it.
    fn declare(&mut self, name: String, span: Span, members: Vec<ast::TsTypeElement>) -> ast::TsType {
        let mut used = Used::default();
        members.visit_with(&mut used);
        let free: BTreeSet<&String> = self.scope.iter().filter(|p| used.0.contains(*p)).collect();
        let param = |p: &&String| ast::TsTypeParam { span, name: ident(p, span), is_in: false, is_out: false, is_const: false, constraint: None, default: None };
        let type_params = (!free.is_empty()).then(|| Box::new(ast::TsTypeParamDecl { span, params: free.iter().map(param).collect() }));
        let of = |p: &&String| Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ident(p, span)), type_params: None }));
        let args = (!free.is_empty()).then(|| Box::new(ast::TsTypeParamInstantiation { span, params: free.iter().map(of).collect() }));
        let id = ident(&name, span);
        if self.names.insert(name) {
            let body = ast::TsInterfaceBody { span, body: members };
            let i = ast::TsInterfaceDecl { span, id: id.clone(), declare: false, type_params, extends: Vec::new(), body };
            self.made.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(Box::new(i)))));
        }
        ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id), type_params: args })
    }

    /// The type of a generic function expression, if its parameters have types.
    fn function(&mut self, span: Span, params: Vec<&ast::Pat>, type_params: &Params, ret: &Option<Box<ast::TsTypeAnn>>, body: impl FnOnce(&mut ByKey)) {
        let Some(own) = type_params else { return };
        let prefix = if own.params.is_empty() { NAMED } else if ret.is_none() && by_key(&params, own, body) { BY_KEY } else { RESULT };
        let ret = ret.clone().or_else(|| {
            // What it gives for these types is found in `found_result`.
            let own = own.params.iter().map(|p| p.name.sym.to_string());
            let all: BTreeSet<String> = self.scope.iter().cloned().chain(own).collect();
            let params = all.iter().map(|p| Box::new(super::library::type_named(p, span))).collect();
            let mut of = super::library::type_named(&format!("{prefix}{}", span.lo.0), span);
            if let ast::TsType::TsTypeRef(r) = &mut of {
                r.type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params }));
            }
            Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(of) }))
        });
        let of = |p: &&ast::Pat| match p {
            ast::Pat::Ident(b) if b.type_ann.is_some() => Some(ast::TsFnParam::Ident(b.clone())),
            ast::Pat::Rest(r) if r.type_ann.is_some() => Some(ast::TsFnParam::Rest(r.clone())),
            // `x: T = d`
            ast::Pat::Assign(a) => match &*a.left {
                ast::Pat::Ident(b) if b.type_ann.is_some() => {
                    let mut b = b.clone();
                    b.id.optional = true;
                    Some(ast::TsFnParam::Ident(b))
                }
                _ => None,
            },
            _ => None,
        };
        let Some(params) = params.iter().map(of).collect::<Option<Vec<_>>>() else { return };
        let m = method(CALL, span, params, type_params.clone(), ret.clone());
        self.declare(type_of(span), span, vec![m]);
    }
}

fn is_generic(m: &ast::TsTypeElement) -> bool {
    matches!(m, ast::TsTypeElement::TsMethodSignature(m) if m.type_params.is_some())
}

/// Generic members of an object type as methods.
fn as_methods(members: &mut [ast::TsTypeElement]) {
    for m in members {
        let new = match m {
            ast::TsTypeElement::TsCallSignatureDecl(s) if s.type_params.is_some() => method(CALL, s.span, s.params.clone(), s.type_params.clone(), s.type_ann.clone()),
            // `get: <T>(key: Key<T>) => T`
            ast::TsTypeElement::TsPropertySignature(p) if !p.optional && !p.computed => {
                let Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f))) = p.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)) else { continue };
                let (true, ast::Expr::Ident(k)) = (f.type_params.is_some(), &*p.key) else { continue };
                method(&k.sym, p.span, f.params.clone(), f.type_params.clone(), Some(f.type_ann.clone()))
            }
            _ => continue,
        };
        *m = new;
    }
}

impl VisitMut for Lift {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(&f.type_params.clone(), f, |v, f| f.visit_mut_children_with(v));
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        self.within(&c.type_params.clone(), c, |v, c| c.visit_mut_children_with(v));
    }
    fn visit_mut_ts_interface_decl(&mut self, i: &mut ast::TsInterfaceDecl) {
        as_methods(&mut i.body.body);
        self.within(&i.type_params.clone(), i, |v, i| i.visit_mut_children_with(v));
    }
    fn visit_mut_ts_type_alias_decl(&mut self, t: &mut ast::TsTypeAliasDecl) {
        self.within(&t.type_params.clone(), t, |v, t| match &mut *t.type_ann {
            // It has a name.
            ast::TsType::TsTypeLit(l) => {
                as_methods(&mut l.members);
                l.members.visit_mut_with(v);
            }
            t => t.visit_mut_with(v),
        });
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        self.within(&m.type_params.clone(), m, |v, m| m.visit_mut_children_with(v));
    }
    fn visit_mut_ts_fn_type(&mut self, f: &mut ast::TsFnType) {
        self.within(&f.type_params.clone(), f, |v, f| f.visit_mut_children_with(v));
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsTypeLit(l) = t {
            as_methods(&mut l.members);
        }
        t.visit_mut_children_with(self);
        match t {
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) if f.type_params.is_some() => {
                let m = method(CALL, f.span, std::mem::take(&mut f.params), f.type_params.take(), Some(f.type_ann.clone()));
                *t = self.declare(format!("%F{}", f.span.lo.0), f.span, vec![m]);
            }
            ast::TsType::TsTypeLit(l) if l.members.iter().any(is_generic) => {
                *t = self.declare(format!("%L{}", l.span.lo.0), l.span, std::mem::take(&mut l.members));
            }
            _ => {}
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Method(m) = p {
            let mut this = super::objects::ThisUsed::default();
            m.function.body.visit_with(&mut this);
            if m.function.type_params.is_some() && !this.0 {
                let value = Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() }));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: m.key.clone(), value });
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        self.within(&a.type_params.clone(), a, |v, a| a.visit_mut_children_with(v));
        self.function(a.span, a.params.iter().collect(), &a.type_params, &a.return_type, |v| a.body.visit_with(v));
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        f.visit_mut_children_with(self);
        let f = &f.function;
        self.function(f.span, f.params.iter().map(|p| &p.pat).collect(), &f.type_params, &f.return_type, |v| f.body.visit_with(v));
    }
}

/// The names that are more than called.
#[derive(Default)]
struct Values(BTreeSet<String>);

impl Visit for Values {
    fn visit_callee(&mut self, c: &ast::Callee) {
        if !matches!(c, ast::Callee::Expr(f) if f.is_ident()) {
            c.visit_children_with(self);
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.0.insert(i.sym.to_string());
        }
        e.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
}

/// Whether something calls `name`.
struct Calls<'n>(&'n str, bool);

impl Visit for Calls<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.1 |= matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if *i.sym == *self.0));
        c.visit_children_with(self);
    }
}

/// The object literal that a function gives, if there is one `return` for it.
fn given(body: &[ast::Stmt]) -> Option<&ast::ObjectLit> {
    let (ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. }), before) = body.split_last()? else { return None };
    let ast::Expr::Object(o) = super::strip(e) else { return None };
    before.iter().all(|s| matches!(s, ast::Stmt::Decl(_) | ast::Stmt::Expr(_))).then_some(o)
}

impl Lift {
    /// `lazy` of `const lazy = <T,>(xs: T[]) => ({ map: <U,>(f: (x: T) => U) =>
    /// lazy(xs.map(f)), ... })` gives an interface that names itself. What its
    /// methods give is found as for generic functions that are values.
    fn names_itself(&mut self, name: &str, types: &Params, params: &[&ast::Pat], o: &ast::ObjectLit) -> Option<Box<ast::TsTypeAnn>> {
        let mut calls = Calls(name, false);
        o.visit_with(&mut calls);
        if !calls.1 {
            return None;
        }
        let len = self.scope.len();
        self.scope.extend(types.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
        let members = self.functions_of(params, o);
        let ty = members.map(|m| self.declare(format!("%O{}", o.span.lo.0), o.span, m));
        self.scope.truncate(len);
        Some(Box::new(ast::TsTypeAnn { span: o.span, type_ann: Box::new(ty?) }))
    }

    fn functions_of(&mut self, around: &[&ast::Pat], o: &ast::ObjectLit) -> Option<Vec<ast::TsTypeElement>> {
        let mut members = Vec::new();
        let mut generic = false;
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let (key, value) = match &**p {
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key)?, super::strip(&kv.value).clone()),
                ast::Prop::Method(m) => (prop_name(&m.key)?, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i.clone())),
                _ => return None,
            };
            let (span, params, own, ret): (_, Vec<&ast::Pat>, _, _) = match &value {
                ast::Expr::Arrow(a) if !a.is_async => (a.span, a.params.iter().collect(), &a.type_params, &a.return_type),
                ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator => (f.function.span, f.function.params.iter().map(|p| &p.pat).collect(), &f.function.type_params, &f.function.return_type),
                // A parameter of the function around.
                ast::Expr::Ident(i) => {
                    let type_ann = around.iter().find_map(|p| if let ast::Pat::Ident(b) = p { (b.id.sym == i.sym && !b.id.optional).then(|| b.type_ann.clone())? } else { None })?;
                    let key = Box::new(ast::Expr::Ident(ident(&key, i.span)));
                    members.push(ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { span: i.span, readonly: false, key, computed: false, optional: false, type_ann: Some(type_ann) }));
                    continue;
                }
                _ => return None,
            };
            generic |= own.is_some();
            let none = Some(Box::new(ast::TsTypeParamDecl { span, params: Vec::new() }));
            let len = self.scope.len();
            self.scope.extend(own.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
            let before = self.made.len();
            let body = |v: &mut ByKey| value.visit_with(v);
            self.function(span, params, if own.is_some() { own } else { &none }, ret, body);
            self.scope.truncate(len);
            // The type of the function, as a member.
            let Some(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(i)))) = self.made.get_mut(before) else { return None };
            let ast::TsTypeElement::TsMethodSignature(m) = i.body.body.first_mut()? else { return None };
            if own.is_none() {
                m.type_params = None;
            }
            let mut m = m.clone();
            m.key = Box::new(ast::Expr::Ident(ident(&key, span)));
            members.push(ast::TsTypeElement::TsMethodSignature(m));
        }
        generic.then_some(members)
    }
}

/// The object literal that arrow function `a` gives.
fn given_by(a: &ast::ArrowExpr) -> Option<&ast::ObjectLit> {
    match &*a.body {
        ast::ArrowFunctionBody::Expr(e) => if let ast::Expr::Object(o) = super::strip(e) { Some(o) } else { None },
        ast::ArrowFunctionBody::FunctionBody(b) => given(&b.stmts),
    }
}

/// Gives functions whose results name themselves a return type.
#[derive(Default)]
struct Named(Lift);

impl VisitMut for Named {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let len = self.0.scope.len();
        self.0.scope.extend(f.type_params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
        f.visit_mut_children_with(self);
        self.0.scope.truncate(len);
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let len = self.0.scope.len();
        self.0.scope.extend(a.type_params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
        a.visit_mut_children_with(self);
        self.0.scope.truncate(len);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let len = self.0.scope.len();
        self.0.scope.extend(c.type_params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()));
        c.visit_mut_children_with(self);
        self.0.scope.truncate(len);
    }
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.visit_mut_children_with(self);
        if f.function.return_type.is_some() || f.function.is_async || f.function.is_generator {
            return;
        }
        let Some(o) = f.function.body.as_ref().and_then(|b| given(&b.stmts)) else { return };
        let params: Vec<&ast::Pat> = f.function.params.iter().map(|p| &p.pat).collect();
        f.function.return_type = self.0.kept(|l| l.names_itself(&f.ident.sym, &f.function.type_params, &params, o));
    }
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        for d in v.decls.iter_mut().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (ast::Pat::Ident(name), Some(ast::Expr::Arrow(a))) = (&d.name, d.init.as_deref_mut()) else { continue };
            if a.return_type.is_some() || a.is_async || name.type_ann.is_some() {
                continue;
            }
            let Some(o) = given_by(a) else { continue };
            let params: Vec<&ast::Pat> = a.params.iter().collect();
            a.return_type = self.0.kept(|l| l.names_itself(&name.id.sym, &a.type_params, &params, o));
        }
    }
}

/// Before functions leave the blocks they are in: that needs their types.
pub(super) fn name_results(body: &mut Vec<ast::ModuleItem>) {
    let mut named = Named::default();
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut named));
    body.append(&mut named.0.made);
}

impl Lift {
    /// What `f` finds; if that is nothing, it has declared nothing.
    fn kept<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let (made, names) = (self.made.len(), self.names.clone());
        let got = f(self);
        if got.is_none() {
            self.made.truncate(made);
            self.names = names;
        }
        got
    }
}

pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) {
    let mut lift = Lift::default();
    // Those of `name_results`.
    for i in body.iter() {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(i))) = i {
            if i.id.sym.starts_with("%G") {
                lift.names.insert(i.id.sym.to_string());
            }
        }
    }
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut lift));
    let mut values: Option<Values> = None;
    for i in body.iter() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i else { continue };
        if f.function.type_params.is_none() || f.ident.sym.starts_with("__") {
            continue;
        }
        let used = values.get_or_insert_with(|| {
            let mut v = Values::default();
            body.iter().for_each(|i| i.visit_with(&mut v));
            v
        });
        if used.0.contains(&*f.ident.sym) {
            let f = &f.function;
            lift.function(f.span, f.params.iter().map(|p| &p.pat).collect(), &f.type_params, &f.return_type, |v| f.body.visit_with(v));
        }
    }
    body.append(&mut lift.made);
}

/// The generic methods of object types as functions, by their places.
pub(super) type Functions = HashMap<u32, ast::Function>;

pub(super) fn functions(m: &ast::Module) -> Functions {
    #[derive(Default)]
    struct Methods(Functions);
    impl Visit for Methods {
        fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
            if m.type_params.is_none() {
                return;
            }
            let of = |p: &ast::TsFnParam| match p {
                ast::TsFnParam::Ident(b) => ast::Pat::Ident(b.clone()),
                ast::TsFnParam::Array(a) => ast::Pat::Array(a.clone()),
                ast::TsFnParam::Rest(r) => ast::Pat::Rest(r.clone()),
                ast::TsFnParam::Object(o) => ast::Pat::Object(o.clone()),
            };
            let params = m.params.iter().map(|p| ast::Param { span: p.span(), decorators: Vec::new(), pat: of(p) }).collect();
            let f = ast::Function { span: m.span, params, type_params: m.type_params.clone(), return_type: m.type_ann.clone(), ..Default::default() };
            self.0.insert(m.span.lo.0, f);
        }
    }
    let mut found = Methods::default();
    m.visit_with(&mut found);
    found.0
}

impl<'a> Compiler<'a> {
    /// The fields for generic method `m` of an object type.
    pub(super) fn member_versions(&self, m: &ast::TsMethodSignature, name: &str) -> R<Vec<(String, Ty)>> {
        let Some(ret) = &m.type_ann else { return self.err(m.span, "a method needs a return type") };
        let tps = Self::type_param_names(&m.type_params);
        let mut out = Vec::new();
        for (i, (c, n, keys)) in self.spec.method_instances.iter().enumerate() {
            if c != ANY_CLASS || n != name || keys.len() != tps.len() {
                continue;
            }
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.extend(tps.iter().cloned().zip(keys.iter().map(|k| self.key_ty(k))));
            if !self.names_fit(m.type_params.as_deref(), &env) || !self.lists_fit(m.type_params.as_deref(), &env) {
                continue;
            }
            self.type_env.borrow_mut().push(env);
            let ty = self.ts_signature(&m.params, &ret.type_ann);
            self.type_env.borrow_mut().pop();
            out.push((format!("{name}__g{i}"), ty?));
        }
        Ok(out)
    }

    /// Whether what stands for an `A extends unknown[]` is a list. The
    /// functions of an object share their instances, so that of another one
    /// can come here.
    fn lists_fit(&self, params: Option<&ast::TsTypeParamDecl>, env: &HashMap<String, Ty>) -> bool {
        fn list(t: &ast::TsType) -> bool {
            match super::strip_ts(t) {
                ast::TsType::TsArrayType(_) | ast::TsType::TsTupleType(_) => true,
                ast::TsType::TsTypeOperator(o) => o.op == ast::TsTypeOperatorOp::ReadOnly && list(&o.type_ann),
                ast::TsType::TsTypeRef(r) => r.type_name.as_ident().is_some_and(|i| matches!(&*i.sym, "Array" | "ReadonlyArray")),
                _ => false,
            }
        }
        params.iter().flat_map(|p| &p.params).filter(|p| p.constraint.as_ref().is_some_and(|c| list(c))).all(|p| match env.get(&*p.name.sym) {
            Some(Ty::Arr(_)) | None => true,
            Some(Ty::Obj(c)) => self.is_tuple(*c) || self.list_of(Ty::Obj(*c)).is_some(),
            Some(t) => self.is_unknown(*t),
        })
    }

    /// Generic method `name` of object type `c`, and what the type parameters
    /// around it stand for.
    pub(super) fn generic_member(&self, c: usize, name: &str) -> Option<(&'a ast::Function, HashMap<String, Ty>)> {
        let Some(Object::Decl(d)) = &self.classes[c].object else { return None };
        self.member_in(d, &self.classes[c].env, name, 0)
    }

    fn member_in(&self, d: &ObjectDecl<'a>, env: &HashMap<String, Ty>, name: &str, depth: usize) -> Option<(&'a ast::Function, HashMap<String, Ty>)> {
        for m in d.members {
            let ast::TsTypeElement::TsMethodSignature(m) = m else { continue };
            if m.type_params.is_some() && matches!(&*m.key, ast::Expr::Ident(k) if &*k.sym == name) {
                return Some((self.members.get(&m.span.lo.0)?, env.clone()));
            }
        }
        // One that extends itself is an error elsewhere.
        for e in d.extends.iter().filter(|_| depth < 100) {
            let ast::Expr::Ident(i) = &*e.expr else { continue };
            self.type_env.borrow_mut().push(env.clone());
            let of = self.alias(i, e.type_args.as_deref()).unwrap_or_else(|| self.class_named(i, e.type_args.as_deref()).map(Ty::Obj));
            self.type_env.borrow_mut().pop();
            let Ok(Ty::Obj(c)) = of else { continue };
            let Some(Object::Decl(d)) = &self.classes[c].object else { continue };
            if let Some(found) = self.member_in(d, &self.classes[c].env, name, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    /// The name in the source of a field for a generic method of object type
    /// `c`, and whether it is the first of them, which stands for them all
    /// where the fields are listed.
    pub(super) fn version<'n>(&'n self, c: usize, field: &'n str) -> Option<(&'n str, bool)> {
        if let Some(name) = field.strip_suffix(super::heirs::STORED) {
            return Some((name, true));
        }
        self.classes[c].object.as_ref()?;
        let base = self.method_base(field);
        (base != field).then(|| (base, self.classes[c].fields.iter().find(|f| self.method_base(&f.0) == base).is_some_and(|f| f.0 == field)))
    }

    /// Whether a value of this type is a function, perhaps with fields.
    pub(super) fn callable(&self, ty: Ty) -> bool {
        self.call_type(ty).is_some() || self.is_generic_fn(ty)
    }

    /// Whether a value of this type is a generic function.
    pub(super) fn is_generic_fn(&self, ty: Ty) -> bool {
        matches!(ty, Ty::Obj(c) if self.generic_member(c, CALL).is_some())
    }

    /// The field that call `c` of generic method `name` calls.
    pub(super) fn member_called(&mut self, func: &mut Func, c: &ast::CallExpr, cid: usize, name: &str, span: Span) -> R<Option<String>> {
        let Some((f, env)) = self.generic_member(cid, name) else { return Ok(None) };
        let own = env.clone();
        let mut args = self.type_args(func, c, f, name, span, env)?;
        self.not_too_deep(&self.generic_name(cid), &mut args);
        let key = (ANY_CLASS.to_string(), name.to_string(), args.iter().map(|t| self.ty_key(*t)).collect::<Vec<_>>());
        if let Some(i) = self.spec.method_instances.iter().position(|k| *k == key) {
            if let Some(ast::TsType::TsTypeRef(r)) = f.return_type.as_ref().map(|t| &*t.type_ann) {
                let mut env = own;
                env.extend(Self::type_param_names(&f.type_params).into_iter().zip(args));
                self.type_env.borrow_mut().push(env);
                let result = self.result_key(r);
                self.type_env.borrow_mut().pop();
                if let Some(key) = result?.filter(|k| !self.spec.guesses.contains_key(k)) {
                    self.unsure.push(key);
                    return self.err(span, format!("what `{name}` gives is in the next compile"));
                }
            }
            return Ok(Some(format!("{name}__g{i}")));
        }
        if self.spec.method_instances.len() >= MAX_METHOD_INSTANCES {
            return self.err(span, format!("`{name}` needs more than {MAX_METHOD_INSTANCES} instances of generic methods"));
        }
        let mut new = self.new_methods.borrow_mut();
        if !new.contains(&key) {
            new.push(key);
        }
        self.err(span, format!("a new instance of `{name}`"))
    }

    /// A generic function that can be an `any`, which the program calls, needs
    /// a version for values of any type. The next compile has it.
    pub(super) fn want_any_versions(&mut self) {
        if super::by_name::goes_without() {
            return;
        }
        let any = self.ty_key(self.unknown());
        for c in 0..self.classes.len() {
            let Some((f, _)) = self.generic_member(c, CALL) else { continue };
            let n = f.type_params.as_ref().map_or(0, |t| t.params.len());
            // `<K extends keyof T>(k: K) => T[K]` has none for a `K` of any type.
            let bound = f.type_params.iter().flat_map(|t| &t.params).any(|p| p.constraint.as_deref().is_some_and(|c| !matches!(super::strip_ts(c), ast::TsType::TsFnOrConstructorType(_))));
            if n == 0 || bound || self.of_library(&self.classes[c].name) || !self.is_in_unknown(c) {
                continue;
            }
            let key = (ANY_CLASS.to_string(), CALL.to_string(), vec![any.clone(); n]);
            let mut new = self.new_methods.borrow_mut();
            if !self.spec.method_instances.contains(&key) && !new.contains(&key) && self.spec.method_instances.len() < MAX_METHOD_INSTANCES {
                new.push(key);
                super::by_name::note_methods();
            }
        }
    }

    /// `f(x)` of a generic function as a call of its method.
    pub(super) fn generic_call(&mut self, func: &mut Func, c: &ast::CallExpr, f: &ast::Expr) -> R<Ty> {
        if let Ok(Ty::Obj(id)) = self.type_aside(func, f) {
            if let Some((of, env)) = self.generic_member(id, CALL) {
                if let Some(each) = self.by_each_key(func, c, of, &env) {
                    return self.expr(func, &each);
                }
            }
        }
        let prop = ast::MemberProp::Ident(ast::IdentName::new(CALL.into(), f.span()));
        let m = ast::MemberExpr { span: f.span(), obj: Box::new(f.clone()), prop };
        self.method_call(func, c, &m)
    }

    /// A function where a generic one is expected, or a generic one with
    /// nothing expected of it.
    pub(super) fn generic_value(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Option<Ty>> {
        if let (ast::Expr::Ident(i), Some(Ty::Fn(_)), false) = (e, hint, self.in_javascript) {
            // `{ show: String }`
            let ours = func.binding(&i.sym).is_some() || self.globals.contains_key(&*i.sym) || self.fns.contains_key(&*i.sym);
            if matches!(&*i.sym, "Number" | "String" | "Boolean") && !ours {
                return self.closure(func, &super::desugar::passing(e), hint).map(Some);
            }
        }
        // `totals(rows, total)`, where `total` reads objects with some of the
        // fields that `rows` have.
        if let (ast::Expr::Ident(i), Some(Ty::Fn(f)), false) = (e, hint, self.in_javascript) {
            // Also one that a `const` of a block holds.
            let named = self.named_functions;
            let own = match func.binding(&i.sym) {
                Some(b) => match b.1 {
                    Ty::Fn(g) if matches!(named.get(&*i.sym), Some(Some(_))) => Some(self.sig_of(g)),
                    _ => None,
                },
                None => self.fns.get(&*i.sym).filter(|_| !i.sym.starts_with("__")).cloned(),
            };
            if let Some(own) = own {
                let given = self.sig_of(f).params;
                let copies = |(want, got): (&Ty, &Ty)| !self.assignable(*want, *got) && self.copies_items((*want, *got));
                if !own.rest && own.params.len() <= given.len() && own.params.iter().zip(&given).any(copies) {
                    return self.closure(func, &super::desugar::passing_all(e, own.params.len()), hint).map(Some);
                }
            }
        }
        // `text: (k: K) => string = String`
        if let (ast::Expr::Ident(i), Some(Ty::Fn(f)), false) = (e, hint, self.in_javascript) {
            let ours = func.binding(&i.sym).is_some() || self.globals.contains_key(&*i.sym) || self.class_ids.contains_key(&*i.sym) || self.fns.contains_key(&*i.sym) || self.generics.contains_key(&*i.sym);
            if let (Some(takes), false) = (super::desugar::global_takes(&i.sym), ours) {
                let given = self.sig_of(f).params.len();
                if given > 0 {
                    return self.closure(func, &super::desugar::passing_all(e, takes.min(given)), hint).map(Some);
                }
            }
        }
        // `same: (a: T, b: T) => boolean = Object.is`
        if let (ast::Expr::Member(m), Some(Ty::Fn(f)), false) = (e, hint, self.in_javascript) {
            if let (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                let ours = func.binding(&of.sym).is_some() || self.globals.contains_key(&*of.sym) || self.class_ids.contains_key(&*of.sym);
                if let (Some(takes), false) = (super::desugar::built_in(&of.sym, &p.sym), ours) {
                    let given = self.sig_of(f).params.len();
                    return self.closure(func, &super::desugar::passing_all(e, takes.min(given)), hint).map(Some);
                }
            }
        }
        // Also for an `f?: (x: A) => B`.
        let one = match hint {
            Some(Ty::Union(_)) if !self.in_javascript && e.is_ident() => hint.map(|h| self.non_nullish(h)),
            h => h,
        };
        if let (ast::Expr::Ident(i), Some(Ty::Fn(f))) = (e, one) {
            if self.is_generic(func, &i.sym) {
                return self.generic_instance(func, i, f).map(Some);
            }
        }
        let (span, own) = match e {
            ast::Expr::Arrow(a) => (a.span, a.type_params.is_some()),
            ast::Expr::Fn(f) => (f.function.span, f.function.type_params.is_some()),
            ast::Expr::Ident(i) => {
                let known = func.binding(&i.sym).is_none() && !self.globals.contains_key(&*i.sym) && (self.generics.contains_key(&*i.sym) || self.fns.contains_key(&*i.sym));
                if !known {
                    return Ok(None);
                }
                match self.generics.get(&*i.sym) {
                    Some(f) => (f.span, true),
                    None => (i.span, false),
                }
            }
            _ => return Ok(None),
        };
        let want = match hint {
            Some(t) if self.is_generic_fn(t) => t,
            Some(Ty::Fn(_)) => return Ok(None),
            _ if own => {
                let name = type_of(span);
                if let Some(&c) = self.class_ids.get(&name) {
                    Ty::Obj(c)
                } else if let Some(d) = self.generic_objects.get(&name) {
                    let env = self.type_env.borrow().last().cloned().unwrap_or_default();
                    let args: Option<Vec<Ty>> = Self::type_param_names(d.type_params).iter().map(|p| env.get(p).copied()).collect();
                    let Some(args) = args else { return Ok(None) };
                    let key = (name, args.iter().map(|t| self.ty_key(*t)).collect());
                    Ty::Obj(self.instance_with(span, "the type of a function", key)?)
                } else {
                    return self.err(span, "a generic function that is a value needs types for its parameters");
                }
            }
            _ => return Ok(None),
        };
        let key = ast::PropName::Ident(ast::IdentName::new(CALL.into(), span));
        let props = vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(e.clone()) })))];
        self.object_lit(func, &ast::ObjectLit { span, props }, Some(want)).map(Some)
    }

    /// The version of generic function `name` that a function of type `f` is.
    fn generic_instance(&mut self, func: &mut Func, name: &ast::Ident, f: usize) -> R<Ty> {
        let of: &'a ast::Function = self.generics[&*name.sym];
        let (tps, sig) = (Self::type_param_names(&of.type_params), self.sig_of(f));
        let mut found = HashMap::new();
        for (p, t) in of.params.iter().zip(&sig.params) {
            let p = if let ast::Pat::Assign(a) = &p.pat { &*a.left } else { &p.pat };
            if let ast::Pat::Ident(ast::BindingIdent { type_ann: Some(ann), .. }) = p {
                self.unify(&ann.type_ann, *t, &tps, &mut found);
            }
        }
        if let Some(r) = of.return_type.as_ref().filter(|_| sig.ret != Ty::Void) {
            self.unify(&r.type_ann, sig.ret, &tps, &mut found);
        }
        let args = tps.iter().map(|p| found.get(p).copied().filter(|t| *t != Ty::Null).unwrap_or_else(|| self.unknown())).collect();
        let made = self.instance_for(&name.sym, args)?;
        if !name.sym.starts_with("__") {
            let own = self.fns[&made].params.clone();
            self.note_changes(of, &own);
        }
        let ty = self.fn_value(func, &made)?;
        if let (Ty::Fn(f), false) = (ty, name.sym.starts_with("__")) {
            self.note_value(of, f);
        }
        Ok(ty)
    }

    /// The literal `o` of type `id` with a property for each version of its
    /// generic methods, if the type has any.
    pub(super) fn with_versions(&mut self, func: &mut Func, o: &ast::ObjectLit, id: usize) -> R<Option<ast::ObjectLit>> {
        let named = |this: &Self, p: &ast::PropOrSpread| {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key)?, super::strip(&kv.value).clone()),
                ast::Prop::Method(m) => (prop_name(&m.key)?, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                _ => return None,
            };
            this.generic_member(id, &name).map(|_| (name, value))
        };
        if !o.props.iter().any(|p| named(self, p).is_some()) {
            return Ok(None);
        }
        let mut props = Vec::new();
        for p in &o.props {
            let Some((name, value)) = named(self, p) else {
                props.push(p.clone());
                continue;
            };
            if !matches!(value, ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Ident(_)) {
                return self.err(value.span(), format!("`{name}` is generic, so it must be a function that is written here or has a name"));
            }
            let fields: Vec<(String, Ty)> = self.classes[id].fields.iter().filter(|(f, _)| self.method_base(f) == name).cloned().collect();
            for (field, ty) in fields {
                let value = with_given(value.clone(), field.rsplit("__g").next().unwrap_or_default());
                let value = if self.never_called(func, id, &name, &field, &value, ty)? { nothing(value.span()) } else { value.clone() };
                let key = ast::PropName::Ident(ast::IdentName::new(field.as_str().into(), value.span()));
                props.push(ast::PropOrSpread::Prop(Box::new(match &value {
                    ast::Expr::Fn(f) => ast::Prop::Method(ast::MethodProp { key, function: f.function.clone() }),
                    v => ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(v.clone()) }),
                })));
            }
        }
        Ok(Some(ast::ObjectLit { span: o.span, props }))
    }

    fn result_key(&self, r: &ast::TsTypeRef) -> R<Option<String>> {
        let ast::TsEntityName::Ident(name) = &r.type_name else { return Ok(None) };
        if !name.sym.starts_with(RESULT) {
            return Ok(None);
        }
        let args = r.type_params.iter().flat_map(|p| &p.params).map(|t| {
            // A type parameter that stands for one string.
            let own = if let ast::TsType::TsTypeRef(r) = &**t { r.type_name.as_ident() } else { None };
            match own.and_then(|i| self.type_env.borrow().last()?.get(&*i.sym).copied()) {
                Some(t @ Ty::Lit(_)) => Ok(self.tn(t)),
                _ => self.ty(t).map(|t| self.tn(t)),
            }
        }).collect::<R<Vec<_>>>()?;
        Ok(Some(format!("{} {}", name.sym, args.join(","))))
    }

    /// The type that `%YR12<number, string>` stands for, as far as is known.
    pub(super) fn result_type(&self, r: &ast::TsTypeRef) -> R<Option<Ty>> {
        let Some(key) = self.result_key(r)? else { return Ok(None) };
        let known = self.spec.guesses.get(&key).cloned();
        if known.is_none() && key.starts_with(NAMED) {
            self.unlearned.set(true);
        }
        Ok(Some(known.map_or(Ty::Undef, |k| self.key_ty(&k))))
    }

    /// For `deepest`: whether `e` is the version of a generic function whose
    /// type parameters stand for what `env` says.
    pub(super) fn value_is_deepest(&self, e: &ast::Expr, env: &HashMap<String, Ty>) -> bool {
        !self.spec.shallow.is_empty() && self.at_the_deepest(&type_of(e.span()), &env.iter().filter(|(k, _)| *k != "this" && !k.starts_with('%')).map(|e| *e.1).collect::<Vec<_>>())
    }

    /// Whether what function expression `e` gives is found by `found_result`,
    /// though it is not generic.
    pub(super) fn gives_named(&self, e: &ast::Expr) -> bool {
        if !matches!(e, ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
            return false;
        }
        matches!(self.type_of_function(e), Some([ast::TsTypeElement::TsMethodSignature(m)]) if m.type_params.as_ref().is_none_or(|t| t.params.is_empty()))
    }

    /// The members of the type that `Lift` declares for function expression
    /// `e`.
    fn type_of_function(&self, e: &ast::Expr) -> Option<&'a [ast::TsTypeElement]> {
        let name = type_of(e.span());
        self.generic_objects.get(&name).map(|d| d.members).or_else(|| match &self.classes[*self.class_ids.get(&name)?].object {
            Some(Object::Decl(d)) => Some(d.members),
            _ => None,
        })
    }

    /// Finds what the generic function `e`, a value, gives as a function of
    /// type `f`, if no compile has found it yet. The type parameters are
    /// bound.
    pub(super) fn found_result(&mut self, func: &mut Func, e: &ast::Expr, f: usize) -> R<()> {
        let Some(d) = self.type_of_function(e) else { return Ok(()) };
        let [ast::TsTypeElement::TsMethodSignature(m)] = d else { return Ok(()) };
        let Some(ast::TsType::TsTypeRef(r)) = m.type_ann.as_ref().map(|t| &*t.type_ann) else { return Ok(()) };
        let Some(key) = self.result_key(r)? else { return Ok(()) };
        // An earlier compile may have found it too early, when it did not know
        // the types of something in the function.
        let known = self.spec.guesses.get(&key).cloned();
        let again = (1..=4).map(|n| format!("{key} again {n}")).find(|k| !self.spec.guesses.contains_key(k));
        if self.sig_of(f).ret != known.as_ref().map_or(Ty::Undef, |k| self.key_ty(k)) || known.is_some() && again.is_none() {
            return Ok(());
        }
        let only = std::mem::replace(&mut self.hint_params_only, true);
        let got = self.aside_hint(func, e, Some(Ty::Fn(f)));
        self.hint_params_only = only;
        if known.is_some() && got.is_err() {
            return Ok(());
        }
        if let Ty::Fn(got) = got?.0 {
            let ret = match self.sig_of(got).ret {
                Ty::Int => Ty::Num,
                Ty::Void => return Ok(()),
                t => t,
            };
            let ret = self.ty_key(ret);
            if known.as_ref() == Some(&ret) {
                return Ok(());
            }
            if let (Some(_), Some(again)) = (&known, again) {
                self.spec.guesses.insert(again, ret.clone());
            }
            self.unsure.push(key.clone());
            self.spec.guesses.insert(key, ret);
        }
        Ok(())
    }

    /// Whether nothing can call the version `field` of generic method `name` of
    /// this type: its type arguments are for another object with such a method
    /// (`Query<Order>`, where this is of a `Query<User>`), and the function
    /// `value` does not compile with them.
    fn never_called(&mut self, func: &mut Func, id: usize, name: &str, field: &str, value: &ast::Expr, ty: Ty) -> R<bool> {
        let Some(at) = field.rsplit("__g").next().and_then(|i| i.parse::<usize>().ok()) else { return Ok(false) };
        let (Some((_, _, keys)), Some((f, mut env))) = (self.spec.method_instances.get(at).cloned(), self.generic_member(id, name)) else { return Ok(false) };
        let args: Vec<Ty> = keys.iter().map(|k| self.key_ty(k)).collect();
        let of: Vec<_> = f.type_params.iter().flat_map(|t| &t.params).collect();
        env.extend(of.iter().map(|p| p.name.sym.to_string()).zip(args.iter().copied()));
        let fits = env.clone();
        self.type_env.borrow_mut().push(env);
        let wants: R<Vec<(Ty, Ty)>> = of.iter().zip(&args).filter_map(|(p, got)| Some(self.ty(p.constraint.as_ref()?).map(|want| (want, *got)))).collect();
        self.type_env.borrow_mut().pop();
        let wants = wants?;
        // The one for an `any` (`want_any_versions`), if there can be none.
        let any = name == CALL && args.iter().all(|t| self.is_unknown(*t));
        if any && !self.in_javascript && self.aside_hint(func, value, Some(ty)).is_err() {
            return Ok(true);
        }
        // A string where an object is wanted. To compile that would make
        // instances of classes that make no sense.
        let object = |t: Ty| matches!(t, Ty::Obj(_));
        let plain = |t: Ty| matches!(t, Ty::Str | Ty::Lit(_) | Ty::Num | Ty::Int | Ty::Bool | Ty::Undef | Ty::Void);
        if wants.iter().any(|&(want, got)| object(want) && plain(got) || plain(want) && (object(got) || matches!(got, Ty::Arr(_)))) {
            return Ok(true);
        }
        // `K extends keyof T`, and `K` is one of the names.
        let keys = f.type_params.is_some() && args.iter().any(|t| matches!(t, Ty::Lit(_))) && self.names_fit(f.type_params.as_deref(), &fits);
        let fit = |want: Ty, got: Ty| self.assignable(want, got) || keys && matches!((want, got), (Ty::Str, Ty::Lit(_)));
        Ok(!wants.iter().all(|&(want, got)| fit(want, got)) && self.aside_hint(func, value, Some(ty)).is_err())
    }

    /// What the type parameters of function expression `e` stand for where a
    /// function of type `f` is expected.
    pub(super) fn own_params(&self, e: &ast::Expr, f: usize) -> Option<HashMap<String, Ty>> {
        let (params, own, ret): (Vec<&ast::Pat>, _, _) = match e {
            ast::Expr::Arrow(a) => (a.params.iter().collect(), &a.type_params, &a.return_type),
            ast::Expr::Fn(f) => (f.function.params.iter().map(|p| &p.pat).collect(), &f.function.type_params, &f.function.return_type),
            _ => return None,
        };
        own.as_ref()?;
        let (tps, sig) = (Self::type_param_names(own), self.sig_of(f));
        let mut found = HashMap::new();
        for (i, (p, t)) in params.into_iter().zip(&sig.params).enumerate() {
            // `...xs: T` of `<T extends unknown[]>`: all that are left.
            if let (ast::Pat::Rest(ast::RestPat { type_ann: Some(ann), .. }), false) = (p, sig.rest) {
                let name = match super::strip_ts(&ann.type_ann) {
                    ast::TsType::TsTypeRef(r) if r.type_params.is_none() => r.type_name.as_ident().map(|n| n.sym.to_string()),
                    _ => None,
                };
                if let Some(name) = name.filter(|n| tps.contains(n)) {
                    if let Ok(all) = self.tuple_of(ann.span, &sig.params[i..]) {
                        found.insert(name, all);
                    }
                    continue;
                }
            }
            let p = if let ast::Pat::Assign(a) = p { &*a.left } else { p };
            let ann = match p {
                ast::Pat::Ident(b) => &b.type_ann,
                ast::Pat::Rest(r) => &r.type_ann,
                ast::Pat::Array(a) => &a.type_ann,
                ast::Pat::Object(o) => &o.type_ann,
                _ => continue,
            };
            if let Some(ann) = ann {
                self.unify(&ann.type_ann, *t, &tps, &mut found);
            }
        }
        if let Some(r) = ret {
            self.unify(&r.type_ann, sig.ret, &tps, &mut found);
        }
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        for (p, of) in tps.into_iter().zip(own.iter().flat_map(|t| &t.params)) {
            // A string that says which member is read: `k: K` is any string.
            let key = of.default.as_deref().and_then(|t| if let ast::TsType::TsTypeRef(r) = t { r.type_name.as_ident() } else { None });
            let key = key.and_then(|i| i.sym.strip_prefix(GIVEN)?.split_once('.')).and_then(|(n, i)| {
                let (_, _, args) = self.spec.method_instances.get(n.parse::<usize>().ok()?)?;
                args.get(i.parse::<usize>().ok()?).filter(|t| matches!(t, super::TyKey::Lit(_)))
            });
            let ty = key.map(|k| self.key_ty(k)).or_else(|| found.get(&p).copied()).unwrap_or_else(|| self.unknown());
            env.insert(p, ty);
        }
        Some(env)
    }
}
