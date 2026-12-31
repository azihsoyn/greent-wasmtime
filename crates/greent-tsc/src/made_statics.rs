//! Static members of classes in functions of TypeScript that use the
//! functions' variables and are used as values. Each call of the function makes
//! others, so they become variables and functions of the function:
//!
//! ```ts
//! function f(k: number) { class A { static zero = new A(0); static of(n: number) { return new A(n * k); } .. } return A; }
//! // class A { .. } const A%s%zero = new A(0); function A%s%of(n: number) { return new A(n * k); }
//! // A%statics({ zero: A%s%zero, of: A%s%of }); return A;
//! ```
//!
//! `captures.rs` puts what `A%statics` has on the function that the class is as
//! a value. A static field that is assigned to is a getter and a setter of the
//! variable there, and an error if its type cannot be told from its declaration.

use std::collections::HashSet;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{bound, Free, Global, Rename};

/// What the name of the call ends with that has the static members of a class.
pub(super) const STATICS: &str = "%statics";

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

/// The names of members that are assigned to in a file, apart from those of
/// `this` outside static methods.
#[derive(Default)]
struct Changed(HashSet<String>, bool);

impl Changed {
    fn note(&mut self, m: &ast::MemberExpr) {
        if self.1 || !matches!(super::strip(&m.obj), ast::Expr::This(_)) {
            match &m.prop {
                ast::MemberProp::Ident(p) => _ = self.0.insert(p.sym.to_string()),
                ast::MemberProp::Computed(k) => {
                    if let ast::Expr::Lit(ast::Lit::Str(s)) = &*k.expr {
                        self.0.insert(s.value.to_string_lossy().into_owned());
                    }
                }
                ast::MemberProp::PrivateName(p) => _ = self.0.insert(format!("#{}", p.name)),
            }
        }
    }
}

impl Visit for Changed {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            self.note(m);
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(m) = super::strip(&u.arg) {
            self.note(m);
        }
        u.visit_children_with(self);
    }
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = super::strip(e) {
                self.note(m);
            }
        }
        p.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        let before = std::mem::replace(&mut self.1, m.is_static);
        m.visit_children_with(self);
        self.1 = before;
    }
}

/// The names of members that a file assigns to.
pub(super) fn changed(m: &ast::Module) -> HashSet<String> {
    let mut changed = Changed::default();
    m.visit_with(&mut changed);
    changed.0
}

/// `this` of a static member as the class `.0`. `.1` is whether there is
/// something that cannot be moved.
struct Class<'n>(&'n str, bool);

impl VisitMut for Class<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ast::Expr::Ident(ident(self.0, t.span));
            return;
        }
        self.1 |= matches!(e, ast::Expr::MetaProp(_));
        e.visit_mut_children_with(self);
    }
    fn visit_mut_super(&mut self, _: &mut ast::Super) {
        self.1 = true;
    }
    fn visit_mut_ts_this_type(&mut self, _: &mut ast::TsThisType) {
        self.1 = true;
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `A.zero` as `A%s%zero`.
struct Moved<'n>(&'n str, &'n HashSet<String>);

fn moved(class: &str, name: &str) -> String {
    format!("{class}%s%{name}")
}

impl VisitMut for Moved<'_> {
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        t.visit_mut_children_with(self);
        if let ast::SimpleAssignTarget::Member(m) = t {
            let mut e = ast::Expr::Member(m.clone());
            self.visit_mut_expr(&mut e);
            if let ast::Expr::Ident(i) = e {
                *t = ast::SimpleAssignTarget::Ident(i.into());
            }
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Member(m) = e {
            if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (super::strip(&m.obj), &m.prop) {
                if *o.sym == *self.0 && self.1.contains(&*p.sym) {
                    *e = ast::Expr::Ident(ident(&moved(self.0, &p.sym), m.span));
                }
            }
        }
    }
}

fn free(n: &impl VisitWith<Free>) -> HashSet<String> {
    let mut f = Free::default();
    n.visit_with(&mut f);
    f.names
}

fn keyword(kind: ast::TsKeywordTypeKind, span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })
}

/// The type of a static field, where it can be told without compiling.
pub(super) fn type_of(p: &ast::ClassProp) -> Option<ast::TsType> {
    match &p.type_ann {
        Some(t) => Some((*t.type_ann).clone()),
        None => shown(p.value.as_deref()?, p.span),
    }
}

/// The type of a value, where it can be told without compiling.
pub(super) fn shown(e: &ast::Expr, span: Span) -> Option<ast::TsType> {
    use ast::TsKeywordTypeKind as K;
    match super::strip(e) {
        ast::Expr::Lit(ast::Lit::Num(_)) => Some(keyword(K::TsNumberKeyword, span)),
        ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_) => Some(keyword(K::TsStringKeyword, span)),
        ast::Expr::Lit(ast::Lit::Bool(_)) => Some(keyword(K::TsBooleanKeyword, span)),
        ast::Expr::New(n) => {
            let ast::Expr::Ident(c) = &*n.callee else { return None };
            Some(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(c.clone()), type_params: n.type_args.clone() }))
        }
        _ => None,
    }
}

fn var(kind: ast::VarDeclKind, name: ast::BindingIdent, init: Option<Box<ast::Expr>>, span: Span) -> ast::Stmt {
    let decl = ast::VarDeclarator { span, name: ast::Pat::Ident(name), init, definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind, decls: vec![decl], ..Default::default() })))
}

/// `get key() { return own; }, set key(v: T) { own = v; }`
fn accessors(key: &str, own: &str, ty: &ast::TsType, span: Span) -> [ast::PropOrSpread; 2] {
    let key = ast::PropName::Ident(ast::IdentName::new(key.into(), span));
    let type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty.clone()) }));
    let value = ident("%value", span);
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(own, span).into()));
    let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::Ident(value.clone())) });
    let get = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Ident(ident(own, span)))) });
    let param = ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id: value, type_ann: type_ann.clone() }) };
    let function = |params, return_type, s| Box::new(ast::Function { span, params, return_type, body: Some(ast::FunctionBody { span, stmts: vec![s], ..Default::default() }), ..Default::default() });
    let getter = ast::GetterProp { span, key: key.clone(), function: function(Vec::new(), type_ann, get) };
    let setter = ast::SetterProp { span, key, function: function(vec![param], None, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(set) })) };
    [ast::Prop::Getter(getter), ast::Prop::Setter(setter)].map(|p| ast::PropOrSpread::Prop(Box::new(p)))
}

/// The private static members of a class as others, `#n` with the `#` in the
/// name. The class has no accessors for them (`Statics::take`).
fn unhidden(c: &mut ast::Class) {
    struct Named<'n>(&'n HashSet<String>);
    impl VisitMut for Named<'_> {
        fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
            m.visit_mut_children_with(self);
            if let ast::MemberProp::PrivateName(p) = &m.prop {
                if self.0.contains(&*p.name) {
                    m.prop = ast::MemberProp::Ident(ast::IdentName::new(format!("#{}", p.name).into(), p.span));
                }
            }
        }
    }
    let key = |k: &ast::PrivateName| ast::PropName::Ident(ast::IdentName::new(format!("#{}", k.name).into(), k.span));
    let mut names = HashSet::new();
    for m in &mut c.body {
        match m {
            ast::ClassMember::PrivateProp(p) if p.is_static => {
                names.insert(p.key.name.to_string());
                let (span, value, type_ann) = (p.span, p.value.take(), p.type_ann.take());
                *m = ast::ClassMember::ClassProp(ast::ClassProp { span, key: key(&p.key), value, type_ann, is_static: true, readonly: p.readonly, ..Default::default() });
            }
            ast::ClassMember::PrivateMethod(p) if p.is_static && p.kind == ast::MethodKind::Method => {
                names.insert(p.key.name.to_string());
                *m = ast::ClassMember::Method(ast::ClassMethod { span: p.span, key: key(&p.key), function: p.function.clone(), kind: p.kind, is_static: true, ..Default::default() });
            }
            _ => {}
        }
    }
    if !names.is_empty() {
        c.visit_mut_children_with(&mut Named(&names));
    }
}

fn is_static(m: &ast::ClassMember) -> bool {
    match m {
        ast::ClassMember::Method(m) => m.is_static,
        ast::ClassMember::PrivateMethod(m) => m.is_static,
        ast::ClassMember::ClassProp(p) => p.is_static,
        ast::ClassMember::PrivateProp(p) => p.is_static,
        ast::ClassMember::StaticBlock(_) => true,
        _ => false,
    }
}

/// `class A { m() { return f(A); } }` as `class A { m() { return f(A%self); } }
/// const A%self = A;`: what a class uses itself as is a variable like others.
fn of_itself(stmts: &[ast::Stmt], at: usize) -> Option<Vec<ast::Stmt>> {
    let ast::Stmt::Decl(ast::Decl::Class(c)) = &stmts[at] else { return None };
    if c.class.type_params.is_some() {
        return None;
    }
    let (name, span) = (c.ident.sym.to_string(), c.class.span);
    let (marked, itself) = (format!("{name}%own"), format!("{name}%self"));
    let mut class = c.clone();
    class.class.body.iter_mut().for_each(|m| m.visit_mut_with(&mut Global::one(&name, &marked)));
    // Static members have been moved, if they can be.
    if !super::captures::is_value(&[ast::Stmt::Decl(ast::Decl::Class(class.clone()))], &marked, &HashSet::new()) || class.class.body.iter().any(is_static) {
        return None;
    }
    super::captures::bind_values(&mut class.class, &marked, &itself);
    class.class.body.iter_mut().for_each(|m| m.visit_mut_with(&mut Rename(&marked, &name)));
    let mut out = stmts.to_vec();
    out[at] = ast::Stmt::Decl(ast::Decl::Class(class));
    // After the static members.
    let after = out.iter().position(|s| of(s, &name).is_some()).unwrap_or(at);
    out.insert(after + 1, super::captures::constant(&itself, ast::Expr::Ident(ident(&name, span)), span));
    Some(out)
}

#[derive(Default)]
struct Statics {
    changed: HashSet<String>,
    /// What the functions and blocks around declare.
    around: Vec<HashSet<String>>,
    /// The new names of classes, and the old ones.
    names: Vec<(String, String)>,
    /// Whether some members were moved.
    taken: bool,
}

impl Statics {
    /// The statements that class `at` of `stmts` becomes with the others.
    fn take(&self, stmts: &[ast::Stmt], at: usize) -> Option<Vec<ast::Stmt>> {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = &stmts[at] else { return None };
        if !c.class.body.iter().any(is_static) || c.class.type_params.is_some() {
            return None;
        }
        let mut stmts = stmts.to_vec();
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = &mut stmts[at] {
            unhidden(&mut c.class);
        }
        let stmts = &stmts[..];
        let ast::Stmt::Decl(ast::Decl::Class(c)) = &stmts[at] else { return None };
        let name = c.ident.sym.to_string();
        let class = |s: &ast::Stmt, n: &str| matches!(s, ast::Stmt::Decl(ast::Decl::Class(c)) if *c.ident.sym == *n);
        let uses = free(&*c.class);
        // Each class that a call of the function makes has fields of its own.
        let literal = |e: &Option<Box<ast::Expr>>| e.as_deref().is_some_and(|e| matches!(super::strip(e), ast::Expr::Lit(_)));
        let own_state = c.class.body.iter().any(|m| match m {
            ast::ClassMember::ClassProp(p) if p.is_static => !literal(&p.value) || !p.readonly && super::objects::prop_name(&p.key).is_none_or(|k| self.changed.contains(&k)),
            _ => false,
        });
        if !own_state && !uses.iter().any(|n| *n != name && self.around.iter().any(|a| a.contains(n)) && !stmts.iter().any(|s| class(s, n))) {
            return None;
        }
        let marked = format!("{name}%own");
        let mut out = stmts.to_vec();
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(&name, &marked)));
        let is_value = super::captures::is_value(&out, &marked, &HashSet::new());
        if !is_value && !own_state {
            return None;
        }
        let ast::Stmt::Decl(ast::Decl::Class(c)) = &mut out[at] else { unreachable!("just matched") };
        let (statics, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut c.class.body).into_iter().partition(is_static);
        c.class.body = rest;
        let span = c.class.span;
        let of_static = |m: &ast::ClassMember| match m {
            ast::ClassMember::Method(m) => super::objects::prop_name(&m.key),
            ast::ClassMember::ClassProp(p) => super::objects::prop_name(&p.key),
            _ => None,
        };
        let all: HashSet<String> = statics.iter().map(of_static).collect::<Option<_>>()?;
        // Those of the parent would be there, too.
        struct Extends<'n>(&'n str, bool);
        impl Visit for Extends<'_> {
            fn visit_class(&mut self, c: &ast::Class) {
                self.1 |= matches!(c.super_class.as_deref().map(super::strip), Some(ast::Expr::Ident(i)) if *i.sym == *self.0);
                c.visit_children_with(self);
            }
        }
        let mut extends = Extends(&marked, false);
        out.iter().for_each(|s| s.visit_with(&mut extends));
        if extends.1 {
            return None;
        }
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Moved(&marked, &all)));
        let in_class = free(&out[at]);
        let mut before = Vec::new();
        let mut accessed: HashSet<String> = out.iter().flat_map(free).collect();
        for m in &statics {
            let mut m = m.clone();
            m.visit_mut_children_with(&mut Class(&marked, false));
            m.visit_mut_with(&mut Moved(&marked, &all));
            struct Names<'n>(&'n mut HashSet<String>);
            impl Visit for Names<'_> {
                fn visit_ident(&mut self, i: &ast::Ident) {
                    self.0.insert(i.sym.to_string());
                }
            }
            m.visit_with(&mut Names(&mut accessed));
        }
        let (mut new, mut props) = (Vec::new(), Vec::new());
        // The variables that the class uses come first: an object that one
        // static field holds can use a later one, once that is there.
        let mut held = Vec::new();
        for mut m in statics {
            let key = of_static(&m)?;
            let own = moved(&marked, &key);
            let mut this = Class(&marked, false);
            match &mut m {
                ast::ClassMember::Method(m) => {
                    m.function.visit_mut_children_with(&mut this);
                    m.function.visit_mut_with(&mut Moved(&marked, &all));
                    if m.kind != ast::MethodKind::Method {
                        // It has no variable that could be read instead.
                        if this.1 || accessed.contains(&own) {
                            return None;
                        }
                        let (key, function) = (ast::PropName::Ident(ast::IdentName::new(key.into(), span)), m.function.clone());
                        props.push(ast::PropOrSpread::Prop(Box::new(match m.kind {
                            ast::MethodKind::Getter => ast::Prop::Getter(ast::GetterProp { span, key, function }),
                            _ => ast::Prop::Setter(ast::SetterProp { span, key, function }),
                        })));
                        continue;
                    }
                    new.push(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: ident(&own, m.span), declare: false, function: m.function.clone() })));
                }
                ast::ClassMember::ClassProp(p) => {
                    p.value.visit_mut_with(&mut this);
                    p.value.visit_mut_with(&mut Moved(&marked, &all));
                    let value = p.value.clone()?;
                    // The function that the class is as a value is not there yet.
                    if super::captures::is_value(&[ast::Stmt::Expr(ast::ExprStmt { span, expr: value.clone() })], &marked, &HashSet::new()) {
                        return None;
                    }
                    let typed = |t| ast::BindingIdent { id: ident(&own, p.span), type_ann: Some(Box::new(ast::TsTypeAnn { span: p.span, type_ann: Box::new(t) })) };
                    // One that does not use the class can come before it.
                    let of_value = free(&value);
                    let alone = !of_value.contains(&marked) && !all.iter().any(|n| of_value.contains(&moved(&marked, n)));
                    let (changes, hidden) = (self.changed.contains(&key), key.starts_with('#'));
                    if changes && alone && type_of(p).is_none() {
                        // It has the type of its value.
                        let of_own = ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(ident(&own, span)));
                        if !hidden {
                            props.extend(accessors(&key, &own, &ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: of_own, type_args: None }), span));
                        }
                        before.push(var(ast::VarDeclKind::Let, ident(&own, p.span).into(), Some(value), p.span));
                        continue;
                    }
                    if changes {
                        let ty = type_of(p)?;
                        if !hidden {
                            props.extend(accessors(&key, &own, &ty, span));
                        }
                        if alone {
                            before.push(var(ast::VarDeclKind::Let, typed(ty), Some(value), p.span));
                            continue;
                        }
                    }
                    if (changes || in_class.contains(&own)) && !alone {
                        held.push(var(ast::VarDeclKind::Let, typed(type_of(p)?), None, p.span));
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(&own, p.span).into()));
                        let set = ast::Expr::Assign(ast::AssignExpr { span: p.span, op: ast::AssignOp::Assign, left, right: value });
                        new.push(ast::Stmt::Expr(ast::ExprStmt { span: p.span, expr: Box::new(set) }));
                        if changes {
                            continue;
                        }
                    } else {
                        let name = p.type_ann.as_ref().map_or_else(|| ident(&own, p.span).into(), |t| typed((*t.type_ann).clone()));
                        if alone { &mut before } else { &mut new }.push(var(ast::VarDeclKind::Const, name, Some(value), p.span));
                    }
                }
                _ => return None,
            }
            if this.1 {
                return None;
            }
            if key.starts_with('#') {
                continue;
            }
            let key = ast::PropName::Ident(ast::IdentName::new(key.into(), span));
            props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(ident(&own, span))) }))));
        }
        let object = ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Object(ast::ObjectLit { span, props })) };
        let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ident(&format!("{name}{STATICS}"), span))));
        if is_value {
            new.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(ast::CallExpr { span, callee, args: vec![object], ..Default::default() })) }));
        }
        out.splice(at + 1..at + 1, held.into_iter().chain(new));
        out.splice(at..at, before);
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Rename(&marked, &name)));
        Some(out)
    }

    fn list(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut at = 0;
        while at < stmts.len() {
            // `return class { .. }` and `const C = class { .. }`
            let mut found = None;
            match &mut stmts[at] {
                ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. }) => {
                    if let ast::Expr::Class(c) = super::strip(e) {
                        if c.class.body.iter().any(is_static) {
                            let (own, class) = (c.ident.as_ref().map(|i| i.sym.to_string()), c.class.clone());
                            let name = own.clone().unwrap_or_else(|| format!("class%{}", class.span.lo.0));
                            // Something else can have its name.
                            if own.as_ref().is_none_or(|n| !self.around.last().is_some_and(|a| a.contains(n))) {
                                if own.is_none() {
                                    self.names.push((name.clone(), String::new()));
                                }
                                let id = ident(&name, class.span);
                                **e = ast::Expr::Ident(id.clone());
                                found = Some(ast::ClassDecl { ident: id, declare: false, class });
                            }
                        }
                    }
                }
                s @ ast::Stmt::Decl(ast::Decl::Var(_)) => {
                    let ast::Stmt::Decl(ast::Decl::Var(v)) = &*s else { unreachable!("just matched") };
                    if let Some(c) = super::nested::declaration(v).filter(|c| c.class.body.iter().any(is_static)) {
                        *s = ast::Stmt::Decl(ast::Decl::Class(c));
                    }
                }
                _ => {}
            }
            if let Some(c) = found {
                stmts.insert(at, ast::Stmt::Decl(ast::Decl::Class(c)));
            }
            if let Some(new) = self.take(stmts, at) {
                self.taken = true;
                *stmts = new;
            }
            if let Some(new) = of_itself(stmts, at) {
                self.taken = true;
                *stmts = new;
            }
            at += 1;
        }
    }
}

impl VisitMut for Statics {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.around.push(bound(f));
        f.visit_mut_children_with(self);
        self.around.pop();
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        if let ast::ArrowFunctionBody::Expr(e) = &*f.body {
            if matches!(super::strip(e), ast::Expr::Class(c) if c.class.body.iter().any(is_static)) {
                let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) })];
                *f.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: f.span, stmts, ..Default::default() });
            }
        }
        self.around.push(bound(f));
        f.visit_mut_children_with(self);
        self.around.pop();
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        self.list(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.around.push(bound(b));
        if self.around.len() > 1 {
            self.list(&mut b.stmts);
        }
        b.visit_mut_children_with(self);
        self.around.pop();
    }
}

/// Moves the static members in a file. Gives the new names of classes, each
/// with the old one, or `None` if there are no such members.
pub(super) fn take(m: &mut ast::Module) -> Option<Vec<(String, String)>> {
    let mut statics = Statics { changed: changed(m), ..Default::default() };
    m.visit_mut_with(&mut statics);
    statics.taken.then_some(statics.names)
}

/// The members in `s`, if it has those of class `name`.
pub(super) fn of<'s>(s: &'s ast::Stmt, name: &str) -> Option<&'s ast::ExprOrSpread> {
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return None };
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = &**expr else { return None };
    matches!(&**f, ast::Expr::Ident(i) if i.sym.strip_suffix(STATICS) == Some(name)).then(|| args.first()).flatten()
}

/// Whether some members are left that `captures.rs` did not take.
pub(super) fn left(m: &ast::Module) -> bool {
    struct Left(bool);
    impl Visit for Left {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 |= i.sym.ends_with(STATICS);
        }
    }
    let mut left = Left(false);
    m.visit_with(&mut left);
    left.0
}
