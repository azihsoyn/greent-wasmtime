//! A class that is declared, and made with a function and its prototype, to
//! control what old compilers give:
//!
//! ```ts
//! declare class Signal<T> { _value: unknown; constructor(value?: T); peek(): T; get value(): T; }
//! function Signal(this: Signal, value?: unknown) { this._value = value; }
//! Signal.prototype.peek = function () { return this._value; };
//! Object.defineProperty(Signal.prototype, "value", { get(this: Signal) { return this._value; } });
//! ```
//!
//! It becomes a class with these bodies and the types of the declaration.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::{objects::prop_name, prototypes::Super, strip};

/// What the file stores in the prototype of a class.
#[derive(Default)]
struct Made {
    make: Option<ast::Function>,
    methods: HashMap<String, ast::Function>,
    getters: HashMap<String, ast::Function>,
    setters: HashMap<String, ast::Function>,
    values: Vec<(String, Box<ast::Expr>)>,
}

/// `C` of `C.prototype`.
fn prototype(e: &ast::Expr) -> Option<String> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(e) else { return None };
    obj.as_ident().filter(|_| &*p.sym == "prototype").map(|c| c.sym.to_string())
}

/// Adds what `s` says of a prototype; `None` if that is something else.
fn store(s: &ast::Stmt, all: &mut HashMap<String, Made>, parents: &HashMap<String, Option<String>>) -> Option<()> {
    let ast::Stmt::Expr(s) = s else { return None };
    match &*s.expr {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
            let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)) = &a.left else { return None };
            if let Some(c) = prototype(&to.obj) {
                let (made, ast::MemberProp::Ident(p)) = (all.get_mut(&c)?, &to.prop) else { return None };
                let name = p.sym.to_string();
                match strip(&a.right) {
                    ast::Expr::Fn(f) if !f.function.is_generator => made.methods.insert(name, (*f.function).clone()).map_or(Some(()), |_| None),
                    ast::Expr::Fn(_) | ast::Expr::Arrow(_) => None,
                    _ => Some(made.values.push((name, a.right.clone()))),
                }
            } else {
                // `Computed.prototype = new Signal() as Computed`
                let c = prototype(&ast::Expr::Member(to.clone()))?;
                let made = if let ast::Expr::TsAs(a) = strip(&a.right) { &a.expr } else { &a.right };
                let ast::Expr::New(n) = strip(made) else { return None };
                let parent = parents.get(&c)?.as_ref()?;
                n.callee.is_ident_ref_to(&**parent).then_some(())
            }
        }
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperty") => {
            let [of, name, about] = &c.args[..] else { return None };
            let made = all.get_mut(&prototype(&of.expr)?)?;
            let (ast::Expr::Lit(ast::Lit::Str(name)), ast::Expr::Object(o)) = (strip(&name.expr), strip(&about.expr)) else { return None };
            let name = name.value.to_string_lossy().into_owned();
            for p in &o.props {
                let ast::PropOrSpread::Prop(p) = p else { return None };
                let ast::Prop::Method(m) = &**p else { return None };
                match &*prop_name(&m.key)? {
                    "get" => made.getters.insert(name.clone(), (*m.function).clone()),
                    "set" => made.setters.insert(name.clone(), (*m.function).clone()),
                    _ => return None,
                };
            }
            Some(())
        }
        _ => None,
    }
}

/// `return e` as `return e as T`: in the function, `this` is a `Signal<any>`.
struct Returns<'t>(&'t ast::TsType);

impl VisitMut for Returns<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        if let Some(e) = &mut r.arg {
            let span = e.span();
            *e = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: e.clone(), type_ann: Box::new(self.0.clone()) }));
        }
    }
}

/// `Parent.call(this, x)` as `super(x)`.
struct Calls<'p>(&'p str);

impl VisitMut for Calls<'_> {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
        if obj.is_ident_ref_to(self.0) && &*p.sym == "call" && c.args.first().is_some_and(|a| a.expr.is_this()) {
            c.callee = ast::Callee::Super(ast::Super { span: c.span });
            c.args.remove(0);
        }
    }
}

fn pat_type(p: &mut ast::Pat) -> Option<&mut Option<Box<ast::TsTypeAnn>>> {
    match p {
        ast::Pat::Ident(b) => Some(&mut b.type_ann),
        ast::Pat::Array(a) => Some(&mut a.type_ann),
        ast::Pat::Object(o) => Some(&mut o.type_ann),
        ast::Pat::Rest(r) => Some(&mut r.type_ann),
        _ => None,
    }
}

fn is_this(p: &ast::Pat) -> bool {
    matches!(p, ast::Pat::Ident(b) if &*b.id.sym == "this")
}

/// The parameters of `own`, with the types of the declared ones.
fn params(own: &[ast::Param], declared: &[ast::Pat]) -> Vec<ast::Param> {
    let mut declared = declared.iter().filter(|p| !is_this(p));
    let mut out = Vec::new();
    for p in own.iter().filter(|p| !is_this(&p.pat)) {
        let mut p = p.clone();
        if let Some(mut d) = declared.next().cloned() {
            if let (Some(to), Some(Some(t))) = (pat_type(&mut p.pat), pat_type(&mut d)) {
                *to = Some(t.clone());
            }
            if let (ast::Pat::Ident(to), ast::Pat::Ident(d)) = (&mut p.pat, &d) {
                to.id.optional |= d.id.optional;
            }
        }
        out.push(p);
    }
    out
}

/// `m?(x: X): Y` as `m?: (x: X) => Y`.
fn optional(m: &ast::ClassMethod) -> Option<ast::ClassProp> {
    let f = &m.function;
    if m.kind != ast::MethodKind::Method || !m.is_optional || m.is_static || f.body.is_some() || f.type_params.is_some() {
        return None;
    }
    let ret = f.return_type.clone()?;
    let mut ty = super::desugar::fn_type(f.params.iter().map(|p| &p.pat), &ret.type_ann, m.span)?;
    if let (Some(this), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t))) = (&f.this_param, &mut ty) {
        let id = ast::Ident::new_no_ctxt("this".into(), this.span);
        t.params.insert(0, ast::TsFnParam::Ident(ast::BindingIdent { id, type_ann: this.type_ann.clone() }));
    }
    let type_ann = Some(Box::new(ast::TsTypeAnn { span: m.span, type_ann: Box::new(ty) }));
    Some(ast::ClassProp { span: m.span, key: m.key.clone(), is_optional: true, type_ann, ..Default::default() })
}

/// The optional methods of the classes that have no bodies, as fields.
struct Optional;

impl VisitMut for Optional {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let names: Vec<_> = c.body.iter().filter_map(|m| if let ast::ClassMember::Method(m) = m { prop_name(&m.key) } else { None }).collect();
        for m in &mut c.body {
            if let ast::ClassMember::Method(k) = m {
                // Another one of the name is the body of an overload.
                let alone = prop_name(&k.key).is_some_and(|n| names.iter().filter(|o| **o == n).count() == 1);
                if let Some(p) = optional(k).filter(|_| alone) {
                    *m = ast::ClassMember::ClassProp(p);
                }
            }
        }
        c.visit_mut_children_with(self);
    }
}

/// The methods that `c` stores and only a class above declares, if the type
/// parameters have the same names there.
fn inherited(c: &ast::ClassDecl, made: &Made, all: &[ast::ClassDecl]) -> Vec<ast::ClassMember> {
    let own = |c: &ast::ClassDecl, name: &str| c.class.body.iter().find(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method && prop_name(&m.key).as_deref() == Some(name))).cloned();
    let mut left: Vec<&String> = made.methods.keys().filter(|n| own(c, n).is_none()).collect();
    left.sort();
    let (mut out, mut at) = (Vec::new(), c);
    for _ in all {
        let Some(name) = at.class.super_class.as_deref().and_then(|p| p.as_ident()) else { break };
        let Some(parent) = all.iter().find(|p| p.ident.sym == name.sym) else { break };
        let names: Vec<_> = parent.class.type_params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.clone()).collect();
        let args: Vec<_> = at.class.super_type_params.iter().flat_map(|p| &p.params).map(|t| match &**t {
            ast::TsType::TsTypeRef(r) => r.type_name.as_ident().map(|i| i.sym.clone()).unwrap_or_default(),
            _ => Default::default(),
        }).collect();
        if names != args {
            break;
        }
        left.retain(|n| own(parent, n).is_none_or(|m| {
            out.push(m);
            false
        }));
        at = parent;
    }
    out
}

/// The class with the bodies, if there is one for each method.
fn class(c: &ast::ClassDecl, made: &Made, all: &[ast::ClassDecl]) -> Option<ast::ClassDecl> {
    let inherited = inherited(c, made, all);
    let mut c = c.clone();
    c.class.body.extend(inherited);
    let parent = match c.class.super_class.as_deref() {
        Some(p) => Some(p.as_ident()?.sym.to_string()),
        None => None,
    };
    let into = |f: &ast::Function| {
        let mut body = f.body.clone();
        if let Some(p) = &parent {
            body.visit_mut_children_with(&mut Super(p));
        }
        body
    };
    let make = made.make.as_ref()?;
    let (mut getters, mut setters, mut methods) = (made.getters.clone(), made.setters.clone(), made.methods.clone());
    let mut out = Vec::new();
    let mut types: HashMap<String, (Span, Option<Box<ast::TsTypeAnn>>)> = HashMap::new();
    let mut built = false;
    for m in std::mem::take(&mut c.class.body) {
        match m {
            ast::ClassMember::Constructor(mut k) if !built => {
                let declared: Vec<ast::Pat> = k.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(p.pat.clone()) } else { None }).collect();
                k.params = params(&make.params, &declared).into_iter().map(ast::ParamOrTsParamProp::Param).collect();
                k.body = into(make);
                if let Some(p) = &parent {
                    k.body.visit_mut_children_with(&mut Calls(p));
                }
                built = true;
                out.push(ast::ClassMember::Constructor(k));
            }
            ast::ClassMember::Method(mut m) if !m.is_static => {
                let name = prop_name(&m.key)?;
                let from = match m.kind {
                    ast::MethodKind::Method => methods.remove(&name),
                    ast::MethodKind::Getter => getters.remove(&name),
                    ast::MethodKind::Setter => setters.remove(&name),
                };
                let Some(f) = from else {
                    // `watched?(): void`, which the constructor stores.
                    out.push(ast::ClassMember::ClassProp(optional(&m)?));
                    continue;
                };
                let declared: Vec<ast::Pat> = m.function.params.iter().map(|p| p.pat.clone()).collect();
                m.function.params = params(&f.params, &declared);
                m.function.body = into(&f);
                m.function.is_async = f.is_async;
                m.is_optional = false;
                if let (Some(t), false) = (&m.function.return_type, f.is_async) {
                    if !matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsVoidKeyword) {
                        m.function.body.visit_mut_children_with(&mut Returns(&t.type_ann));
                    }
                }
                // Functions are known by where they start.
                m.span = f.span;
                m.function.span = f.span;
                out.push(ast::ClassMember::Method(m));
            }
            ast::ClassMember::ClassProp(p) if !p.is_static => {
                let name = prop_name(&p.key)?;
                match made.values.iter().any(|(n, _)| *n == name) {
                    true => drop(types.insert(name, (p.span, p.type_ann))),
                    false => out.push(ast::ClassMember::ClassProp(p)),
                }
            }
            ast::ClassMember::Empty(_) => {}
            _ => return None,
        }
    }
    // Every instance reads the value from the prototype: a getter.
    for (name, value) in &made.values {
        let (span, return_type) = types.remove(name)?;
        let gives = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(value.clone()) });
        let body = Some(ast::FunctionBody { span, stmts: vec![gives], ..Default::default() });
        let function = Box::new(ast::Function { span, body, return_type, ..Default::default() });
        out.push(ast::ClassMember::Method(ast::ClassMethod { span, key: ast::PropName::Ident(ast::IdentName::new(name.as_str().into(), span)), function, kind: ast::MethodKind::Getter, ..Default::default() }));
    }
    c.class.body = out;
    c.declare = false;
    (built && methods.is_empty() && getters.is_empty() && setters.is_empty() && types.is_empty()).then_some(c)
}

pub(super) fn rewrite(m: &mut ast::Module) {
    implemented(m);
    m.visit_mut_with(&mut Optional);
}

fn implemented(m: &mut ast::Module) {
    let declared = |i: &ast::ModuleItem| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) if c.declare => Some(c.clone()),
        _ => None,
    };
    let classes: Vec<ast::ClassDecl> = m.body.iter().filter_map(declared).collect();
    let mut all: HashMap<String, Made> = HashMap::new();
    for i in &m.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i else { continue };
        if f.function.body.is_some() && classes.iter().any(|c| c.ident.sym == f.ident.sym) {
            all.insert(f.ident.sym.to_string(), Made { make: Some((*f.function).clone()), ..Made::default() });
        }
    }
    if all.is_empty() {
        return;
    }
    let parents: HashMap<String, Option<String>> = classes.iter().map(|c| (c.ident.sym.to_string(), c.class.super_class.as_deref().and_then(|p| p.as_ident()).map(|p| p.sym.to_string()))).collect();
    let stored: Vec<bool> = m.body.iter().map(|i| matches!(i, ast::ModuleItem::Stmt(s) if store(s, &mut all, &parents).is_some())).collect();
    let mut done = HashMap::new();
    for c in classes.iter().filter(|c| all.contains_key(&*c.ident.sym)) {
        // An error says what is missing.
        let Some(new) = class(c, &all[&*c.ident.sym], &classes) else { return };
        done.insert(c.ident.sym.to_string(), new);
    }
    let mut stored = stored.into_iter();
    m.body.retain(|i| {
        let ours = stored.next() == Some(true);
        !ours && !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) if done.contains_key(&*f.ident.sym))
    });
    for i in &mut m.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i {
            if let Some(new) = done.remove(&*c.ident.sym) {
                *c = new;
            }
        }
    }
}
