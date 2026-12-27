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

use super::generics::MAX_CLASS_INSTANCES;
use super::objects::{prop_name, Object, ObjectDecl, CALL};
use super::{Compiler, Func, Ty, R};

/// The class that instances are kept under.
pub(super) const ANY_CLASS: &str = "%";

type Params = Option<Box<ast::TsTypeParamDecl>>;

/// The name of the type of the function expression at `span`.
fn type_of(span: Span) -> String {
    format!("%G{}", span.lo.0)
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn method(name: &str, span: Span, params: Vec<ast::TsFnParam>, type_params: Params, ret: Option<Box<ast::TsTypeAnn>>) -> ast::TsTypeElement {
    let key = Box::new(ast::Expr::Ident(ident(name, span)));
    ast::TsTypeElement::TsMethodSignature(ast::TsMethodSignature { span, key, computed: false, optional: false, params, type_ann: ret, type_params })
}

/// The names in a type.
#[derive(Default)]
struct Used(BTreeSet<String>);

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

    /// The type of a generic function expression, if its parameters and its
    /// result have types.
    fn function(&mut self, span: Span, params: Vec<&ast::Pat>, type_params: &Params, ret: &Option<Box<ast::TsTypeAnn>>) {
        if type_params.is_none() || ret.is_none() {
            return;
        }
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
        self.function(a.span, a.params.iter().collect(), &a.type_params, &a.return_type);
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        f.visit_mut_children_with(self);
        let f = &f.function;
        self.function(f.span, f.params.iter().map(|p| &p.pat).collect(), &f.type_params, &f.return_type);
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

pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) {
    let mut lift = Lift::default();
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
            lift.function(f.span, f.params.iter().map(|p| &p.pat).collect(), &f.type_params, &f.return_type);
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
            self.type_env.borrow_mut().push(env);
            let ty = self.ts_signature(&m.params, &ret.type_ann);
            self.type_env.borrow_mut().pop();
            out.push((format!("{name}__g{i}"), ty?));
        }
        Ok(out)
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
        let args = self.type_args(func, c, f, name, span, env)?;
        let key = (ANY_CLASS.to_string(), name.to_string(), args.iter().map(|t| self.ty_key(*t)).collect::<Vec<_>>());
        if let Some(i) = self.spec.method_instances.iter().position(|k| *k == key) {
            return Ok(Some(format!("{name}__g{i}")));
        }
        if self.spec.method_instances.len() >= MAX_CLASS_INSTANCES {
            return self.err(span, format!("`{name}` needs more than {MAX_CLASS_INSTANCES} instances of generic methods"));
        }
        let mut new = self.new_methods.borrow_mut();
        if !new.contains(&key) {
            new.push(key);
        }
        self.err(span, format!("a new instance of `{name}`"))
    }

    /// `f(x)` of a generic function as a call of its method.
    pub(super) fn generic_call(&mut self, func: &mut Func, c: &ast::CallExpr, f: &ast::Expr) -> R<Ty> {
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
        if let (ast::Expr::Ident(i), Some(Ty::Fn(f))) = (e, hint) {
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
                    return self.err(span, "a generic function that is a value needs types for its parameters and its result");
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
        self.fn_value(func, &made)
    }

    /// The literal `o` of type `id` with a property for each version of its
    /// generic methods, if the type has any.
    pub(super) fn with_versions(&self, o: &ast::ObjectLit, id: usize) -> R<Option<ast::ObjectLit>> {
        let named = |p: &ast::PropOrSpread| {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key)?, super::strip(&kv.value).clone()),
                ast::Prop::Method(m) => (prop_name(&m.key)?, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                _ => return None,
            };
            self.generic_member(id, &name).map(|_| (name, value))
        };
        if !o.props.iter().any(|p| named(p).is_some()) {
            return Ok(None);
        }
        let mut props = Vec::new();
        for p in &o.props {
            let Some((name, value)) = named(p) else {
                props.push(p.clone());
                continue;
            };
            if !matches!(value, ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Ident(_)) {
                return self.err(value.span(), format!("`{name}` is generic, so it must be a function that is written here or has a name"));
            }
            for (field, _) in self.classes[id].fields.iter().filter(|(f, _)| self.method_base(f) == name) {
                let key = ast::PropName::Ident(ast::IdentName::new(field.as_str().into(), value.span()));
                props.push(ast::PropOrSpread::Prop(Box::new(match &value {
                    ast::Expr::Fn(f) => ast::Prop::Method(ast::MethodProp { key, function: f.function.clone() }),
                    v => ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(v.clone()) }),
                })));
            }
        }
        Ok(Some(ast::ObjectLit { span: o.span, props }))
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
        for (p, t) in params.into_iter().zip(&sig.params) {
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
        for p in tps {
            let ty = found.get(&p).copied().unwrap_or_else(|| self.unknown());
            env.insert(p, ty);
        }
        Some(env)
    }
}
