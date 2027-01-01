//! Classes and types declared in functions and blocks go to the top level of their
//! file, where all classes are, if they use nothing of the functions around
//! them. Before that `const C = class { ... }` becomes `class C { ... }`.
//! `(function () { ... })()`, a whole file in a function that is called once,
//! is taken apart if classes in it use its variables. So is
//! `var a = (function (b) { ...; return c; })(d)`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::modules::declared;

/// The names that a function or block declares, but not those of functions
/// inside.
#[derive(Default)]
pub(super) struct Bound(HashSet<String>);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
        i.type_ann.visit_with(self);
    }
    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.0.insert(p.name.sym.to_string());
    }
    fn visit_decl(&mut self, d: &ast::Decl) {
        declared(d, &mut self.0);
        if matches!(d, ast::Decl::Var(_)) {
            d.visit_children_with(self);
        }
    }
    // What gets a value is declared elsewhere.
    fn visit_assign_target(&mut self, _: &ast::AssignTarget) {}
    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if !matches!(h, ast::ForHead::Pat(_)) {
            h.visit_children_with(self);
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

pub(super) fn bound(n: &impl VisitWith<Bound>) -> HashSet<String> {
    let mut b = Bound::default();
    n.visit_children_with(&mut b);
    b.0
}

/// The names that something uses and does not declare itself.
#[derive(Default)]
pub(super) struct Free {
    bound: Vec<HashSet<String>>,
    pub(super) names: HashSet<String>,
}

impl Free {
    fn within(&mut self, names: HashSet<String>, n: &impl VisitWith<Self>) {
        self.bound.push(names);
        n.visit_children_with(self);
        self.bound.pop();
    }
}

impl Visit for Free {
    fn visit_ident(&mut self, i: &ast::Ident) {
        if !self.bound.iter().any(|b| b.contains(&*i.sym)) {
            self.names.insert(i.sym.to_string());
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.within(bound(f), f);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.within(bound(f), f);
    }
    fn visit_constructor(&mut self, c: &ast::Constructor) {
        self.within(bound(c), c);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.within(f.ident.iter().map(|i| i.sym.to_string()).collect(), f);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        self.within(c.ident.iter().map(|i| i.sym.to_string()).collect(), c);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        let mut own = Bound::default();
        c.type_params.visit_with(&mut own);
        self.within(own.0, c);
    }
    // The names of members and of parameters in types name nothing.
    fn visit_ts_property_signature(&mut self, p: &ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_with(self);
        }
        p.type_ann.visit_with(self);
    }
    fn visit_ts_getter_signature(&mut self, g: &ast::TsGetterSignature) {
        if g.computed {
            g.key.visit_with(self);
        }
        g.type_ann.visit_with(self);
    }
    fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
        let mut own = Bound::default();
        m.type_params.visit_with(&mut own);
        m.params.visit_with(&mut own);
        self.bound.push(own.0);
        if m.computed {
            m.key.visit_with(self);
        }
        m.params.visit_with(self);
        m.type_params.visit_with(self);
        m.type_ann.visit_with(self);
        self.bound.pop();
    }
    fn visit_ts_index_signature(&mut self, i: &ast::TsIndexSignature) {
        let mut own = Bound::default();
        i.params.visit_with(&mut own);
        self.within(own.0, i);
    }
    fn visit_ts_fn_type(&mut self, f: &ast::TsFnType) {
        let mut own = Bound::default();
        f.type_params.visit_with(&mut own);
        f.params.visit_with(&mut own);
        self.within(own.0, f);
    }
}

/// Gives a name another everywhere. A local that hides it is renamed along
/// with it, which changes nothing.
pub(super) struct Rename<'n>(pub(super) &'n str, pub(super) &'n str);

impl VisitMut for Rename<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if &*i.sym == self.0 {
            i.sym = self.1.into();
        }
    }
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_mut_with(self);
        }
        p.type_ann.visit_mut_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if &*i.sym == self.0 {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                let value = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(self.1.into(), i.span)));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_object_pat_prop(&mut self, p: &mut ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            if &*a.key.id.sym == self.0 {
                a.value.visit_mut_with(self);
                let key = ast::PropName::Ident(ast::IdentName::new(self.0.into(), a.span));
                let mut to = a.key.clone();
                to.id.sym = self.1.into();
                let to = ast::Pat::Ident(to);
                let value = Box::new(match a.value.take() {
                    Some(right) => ast::Pat::Assign(ast::AssignPat { span: a.span, left: Box::new(to), right }),
                    None => to,
                });
                *p = ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key, value });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
}

/// Gives names of the top level others, and leaves the locals that hide them.
pub(super) struct Global<'n> {
    /// Usually only one.
    one: Option<(&'n str, &'n str)>,
    names: HashMap<&'n str, &'n str>,
    hidden: HashSet<&'n str>,
}

/// The names that parameters, a `catch` or the head of a loop declare, and
/// type parameters.
#[derive(Default)]
pub(super) struct Heads(pub(super) HashSet<String>);

impl Visit for Heads {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.insert(b.id.sym.to_string());
    }
    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.0.insert(p.name.sym.to_string());
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_ts_type_ann(&mut self, _: &ast::TsTypeAnn) {}
}

/// The `var`s of a function, also those in blocks.
#[derive(Default)]
pub(super) struct Vars(pub(super) Heads);

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            v.decls.iter().for_each(|d| d.name.visit_with(&mut self.0));
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The names that a block with these statements has for itself: a `var` is one
/// of the function around, or of the file.
fn of_block<'s>(stmts: impl IntoIterator<Item = &'s ast::Stmt>) -> HashSet<String> {
    direct(stmts.into_iter().filter(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind == ast::VarDeclKind::Var)))
}

/// The names that these statements themselves declare.
pub(super) fn direct<'s>(stmts: impl IntoIterator<Item = &'s ast::Stmt>) -> HashSet<String> {
    let mut names = Heads::default();
    for s in stmts {
        let ast::Stmt::Decl(d) = s else { continue };
        match d {
            ast::Decl::Var(v) => v.decls.iter().for_each(|d| d.name.visit_with(&mut names)),
            ast::Decl::Fn(f) => _ = names.0.insert(f.ident.sym.to_string()),
            ast::Decl::Class(c) => _ = names.0.insert(c.ident.sym.to_string()),
            ast::Decl::TsInterface(i) => _ = names.0.insert(i.id.sym.to_string()),
            ast::Decl::TsTypeAlias(a) => _ = names.0.insert(a.id.sym.to_string()),
            ast::Decl::TsEnum(e) => _ = names.0.insert(e.id.sym.to_string()),
            _ => {}
        }
    }
    names.0
}

pub(super) fn heads(n: &impl VisitWith<Heads>) -> HashSet<String> {
    let mut names = Heads::default();
    n.visit_with(&mut names);
    names.0
}

impl<'n> Global<'n> {
    pub(super) fn one(name: &'n str, new: &'n str) -> Self {
        Self { one: Some((name, new)), names: HashMap::new(), hidden: HashSet::new() }
    }

    /// All at once: no new name may be one of the old ones.
    pub(super) fn all(names: impl IntoIterator<Item = (&'n str, &'n str)>) -> Self {
        Self { one: None, names: names.into_iter().collect(), hidden: HashSet::new() }
    }

    /// The old and the new name, if `name` is one and not hidden here.
    fn at(&self, name: &str) -> Option<(&'n str, &'n str)> {
        match self.one {
            Some((old, new)) => (old == name).then_some((old, new)),
            None => self.names.get_key_value(name).map(|(old, new)| (*old, *new)),
        }
        .filter(|(old, _)| self.hidden.is_empty() || !self.hidden.contains(old))
    }

    /// `visit` with these names hidden.
    fn hiding(&mut self, names: HashSet<String>, visit: impl FnOnce(&mut Self)) {
        let more: Vec<&str> = names.iter().filter_map(|n| Some(self.at(n)?.0)).collect();
        // Nothing is left to do.
        if self.one.is_some() && !more.is_empty() {
            return;
        }
        self.hidden.extend(&more);
        visit(self);
        more.iter().for_each(|n| _ = self.hidden.remove(n));
    }

    fn within(&mut self, names: HashSet<String>, n: &mut impl VisitMutWith<Self>) {
        self.hiding(names, |v| n.visit_mut_children_with(v));
    }

    /// A loop whose head may declare names. What it goes through is outside.
    fn each(&mut self, head: &mut ast::ForHead, of: &mut ast::Expr, body: &mut ast::Stmt) {
        of.visit_mut_with(self);
        let own = if matches!(head, ast::ForHead::VarDecl(v) if v.kind != ast::VarDeclKind::Var) { heads(head) } else { HashSet::new() };
        self.hiding(own, |v| {
            head.visit_mut_with(v);
            body.visit_mut_with(v);
        });
    }
}

impl VisitMut for Global<'_> {
    fn visit_mut_object_pat_prop(&mut self, p: &mut ast::ObjectPatProp) {
        match p {
            ast::ObjectPatProp::Assign(a) => {
                a.value.visit_mut_with(self);
                if let Some((old, new)) = self.at(&a.key.id.sym) {
                    Rename(old, new).visit_mut_object_pat_prop(p);
                }
            }
            p => p.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let mut names = heads(&f.params);
        names.extend(heads(&f.type_params));
        self.within(names, f);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let mut names = heads(&f.params);
        names.extend(heads(&f.type_params));
        self.within(names, f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.within(heads(&c.params), c);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        let mut names = direct(&b.stmts);
        let mut vars = Vars::default();
        b.stmts.visit_with(&mut vars);
        names.extend(vars.0 .0);
        self.within(names, b);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.within(of_block(&b.stmts), b);
    }
    fn visit_mut_switch_stmt(&mut self, s: &mut ast::SwitchStmt) {
        s.discriminant.visit_mut_with(self);
        self.hiding(of_block(s.cases.iter().flat_map(|c| &c.cons)), |v| s.cases.visit_mut_with(v));
    }
    fn visit_mut_for_stmt(&mut self, s: &mut ast::ForStmt) {
        let names = match &s.init {
            Some(ast::VarDeclOrExpr::VarDecl(v)) if v.kind != ast::VarDeclKind::Var => v.decls.iter().flat_map(|d| heads(&d.name)).collect(),
            _ => HashSet::new(),
        };
        self.within(names, s);
    }
    fn visit_mut_for_of_stmt(&mut self, s: &mut ast::ForOfStmt) {
        self.each(&mut s.left, &mut s.right, &mut s.body);
    }
    fn visit_mut_for_in_stmt(&mut self, s: &mut ast::ForInStmt) {
        self.each(&mut s.left, &mut s.right, &mut s.body);
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        self.within(heads(&c.param), c);
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        self.within(f.ident.iter().map(|i| i.sym.to_string()).collect(), f);
    }
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        self.within(c.ident.iter().map(|i| i.sym.to_string()).collect(), c);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        self.within(heads(&c.type_params), c);
    }
    fn visit_mut_ts_interface_decl(&mut self, i: &mut ast::TsInterfaceDecl) {
        self.within(heads(&i.type_params), i);
    }
    fn visit_mut_ts_type_alias_decl(&mut self, a: &mut ast::TsTypeAliasDecl) {
        self.within(heads(&a.type_params), a);
    }
    fn visit_mut_ts_mapped_type(&mut self, m: &mut ast::TsMappedType) {
        self.within(HashSet::from([m.type_param.name.sym.to_string()]), m);
    }
    fn visit_mut_ts_fn_type(&mut self, f: &mut ast::TsFnType) {
        self.within(heads(&f.type_params), f);
    }
    fn visit_mut_ts_constructor_type(&mut self, f: &mut ast::TsConstructorType) {
        self.within(heads(&f.type_params), f);
    }
    // The names of members in types are identifiers, but use nothing.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_mut_with(self);
        }
        p.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if m.computed {
            m.key.visit_mut_with(self);
        }
        self.hiding(heads(&m.type_params), |v| {
            m.type_params.visit_mut_with(v);
            m.params.visit_mut_with(v);
            m.type_ann.visit_mut_with(v);
        });
    }
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some((old, new)) = self.at(&i.sym) {
            Rename(old, new).visit_mut_ident(i);
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) => {
                if let Some((old, new)) = self.at(&i.sym) {
                    Rename(old, new).visit_mut_prop(p);
                }
            }
            p => p.visit_mut_children_with(self),
        }
    }
}

/// The names of members that are stored in.
#[derive(Default)]
struct Stored(HashSet<String>);

impl Stored {
    fn target(&mut self, m: &ast::MemberExpr) {
        self.0.insert(match &m.prop {
            ast::MemberProp::Ident(i) => i.sym.to_string(),
            ast::MemberProp::PrivateName(n) => n.name.to_string(),
            ast::MemberProp::Computed(_) => String::new(),
        });
    }
}

impl Visit for Stored {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.target(m);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(m) = &*u.arg {
            self.target(m);
        }
        u.visit_children_with(self);
    }
}

/// Whether the parent is a name, or a member of one: `events.EventEmitter`.
fn known_parent(c: &ast::Class) -> bool {
    match c.super_class.as_deref() {
        None | Some(ast::Expr::Ident(_)) => true,
        Some(ast::Expr::Member(m)) => m.obj.is_ident() && m.prop.is_ident(),
        _ => false,
    }
}

/// Whether making the class once is the same as making it each time.
fn once(c: &ast::Class, stored: &HashSet<String>) -> bool {
    let constant = |value: Option<&ast::Expr>, name: Option<String>| matches!(value, Some(ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_))) && name.is_some_and(|n| !stored.contains(&n));
    known_parent(c)
        && c.body.iter().all(|m| match m {
            ast::ClassMember::ClassProp(p) if p.is_static => constant(p.value.as_deref(), super::objects::prop_name(&p.key)),
            ast::ClassMember::PrivateProp(p) if p.is_static => constant(p.value.as_deref(), Some(p.key.name.to_string())),
            ast::ClassMember::StaticBlock(_) => false,
            _ => true,
        })
}

/// Whether a class whose block runs once, at the top level, can be made
/// before that: what its static fields begin with does nothing else.
fn once_here(c: &ast::Class, name: &str) -> bool {
    struct Does(bool);
    impl Visit for Does {
        fn visit_call_expr(&mut self, _: &ast::CallExpr) {
            self.0 = true;
        }
        fn visit_tagged_tpl(&mut self, _: &ast::TaggedTpl) {
            self.0 = true;
        }
        fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
            self.0 = true;
        }
        fn visit_new_expr(&mut self, n: &ast::NewExpr) {
            self.0 |= !matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "WeakSet" | "Array"));
            n.visit_children_with(self);
        }
    }
    // `static readonly zero = new Vec(0, 0)`, if the constructor only stores.
    let plain = !c.body.iter().any(|m| match m {
        ast::ClassMember::Constructor(k) => {
            let mut does = Does(false);
            k.visit_with(&mut does);
            does.0
        }
        ast::ClassMember::ClassProp(p) if !p.is_static => {
            let mut does = Does(false);
            p.value.visit_with(&mut does);
            does.0
        }
        ast::ClassMember::PrivateProp(p) if !p.is_static => {
            let mut does = Does(false);
            p.value.visit_with(&mut does);
            does.0
        }
        _ => false,
    });
    let quiet = |value: Option<&ast::Expr>| {
        let of_own = matches!(value, Some(ast::Expr::New(n)) if plain && c.super_class.is_none() && matches!(&*n.callee, ast::Expr::Ident(i) if *i.sym == *name) && n.args.iter().flatten().all(|a| matches!(&*a.expr, ast::Expr::Lit(_))));
        let mut does = Does(false);
        value.into_iter().for_each(|v| v.visit_with(&mut does));
        of_own || !does.0
    };
    known_parent(c)
        && c.body.iter().all(|m| match m {
            ast::ClassMember::ClassProp(p) if p.is_static => quiet(p.value.as_deref()),
            ast::ClassMember::PrivateProp(p) if p.is_static => quiet(p.value.as_deref()),
            ast::ClassMember::StaticBlock(_) => false,
            _ => true,
        })
}

/// `const C = class { ... }` as the class.
pub(super) fn declaration(v: &ast::VarDecl) -> Option<ast::ClassDecl> {
    let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Class(c) = &**init else { return None };
    let same = c.ident.as_ref().is_none_or(|own| own.sym == i.id.sym);
    (same && i.type_ann.is_none() && v.kind != ast::VarDeclKind::Let).then(|| ast::ClassDecl { ident: i.id.clone(), declare: false, class: c.class.clone() })
}

/// `const f = (x) => ...` that statements before it use becomes a function
/// declaration, which is there from the start, and so do those that it uses.
fn later(stmts: &mut [ast::Stmt]) {
    let mut early = Used::default();
    while declare(stmts, &mut early) {}
}

fn declare(stmts: &mut [ast::Stmt], early: &mut Used) -> bool {
    let mut any = false;
    let mut before = Used::default();
    for i in 0..stmts.len() {
        let mut new = None;
        if let ast::Stmt::Decl(ast::Decl::Var(v)) = &stmts[i] {
            if let (ast::VarDeclKind::Const, [ast::VarDeclarator { name: ast::Pat::Ident(id), init: Some(init), .. }]) = (v.kind, &v.decls[..]) {
                if let ast::Expr::Arrow(a) = &**init {
                    let mut own = This(false);
                    a.visit_with(&mut own);
                    if (before.0.contains(&*id.id.sym) || early.0.contains(&*id.id.sym)) && !own.0 {
                        let body = match &*a.body {
                            ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
                            ast::ArrowFunctionBody::Expr(e) => {
                                let mut b = ast::FunctionBody::default();
                                b.span = a.span;
                                b.stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span: a.span, arg: Some(e.clone()) })];
                                b
                            }
                        };
                        let params = a.params.iter().map(|p| ast::Param { span: a.span, decorators: Vec::new(), pat: p.clone() }).collect();
                        let function = Box::new(ast::Function { params, span: a.span, body: Some(body), is_async: a.is_async, ..Default::default() });
                        new = Some(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: id.id.clone(), declare: false, function })));
                    }
                }
            }
        }
        if let Some(new) = new {
            new.visit_with(early);
            stmts[i] = new;
            any = true;
        }
        stmts[i].visit_with(&mut before);
    }
    any
}

/// `this` or `arguments`, but not those of functions inside.
struct This(bool);

impl Visit for This {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The same for a function of TypeScript with type parameters: a value has one
/// type, so only the top level can have those.
fn generic(d: &ast::Decl, javascript: bool) -> Option<(String, u32)> {
    let ast::Decl::Fn(f) = d else { return None };
    let mut this = This(false);
    f.function.visit_children_with(&mut this);
    (!javascript && f.function.type_params.is_some() && !this.0).then(|| (f.ident.sym.to_string(), f.function.span.lo.0))
}

/// `const f = <T>(x: T) => ...` as `function f<T>(x: T) { ... }`.
fn function(v: &ast::VarDecl) -> Option<ast::FnDecl> {
    let [ast::VarDeclarator { name: ast::Pat::Ident(name), init: Some(e), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Arrow(a) = super::strip(e) else { return None };
    if v.kind != ast::VarDeclKind::Const || name.type_ann.is_some() || a.type_params.is_none() {
        return None;
    }
    let body = match &*a.body {
        ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
        ast::ArrowFunctionBody::Expr(e) => {
            let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span: a.span, arg: Some(e.clone()) })];
            ast::FunctionBody { span: a.span, stmts, ..Default::default() }
        }
    };
    let function = ast::Function {
        params: a.params.iter().map(|p| ast::Param { span: p.span(), decorators: Vec::new(), pat: p.clone() }).collect(),
        span: a.span,
        body: Some(body),
        is_async: a.is_async,
        is_generator: a.is_generator,
        type_params: a.type_params.clone(),
        return_type: a.return_type.clone(),
        ..Default::default()
    };
    let mut this = This(false);
    function.visit_children_with(&mut this);
    (!this.0).then(|| ast::FnDecl { ident: name.id.clone(), declare: false, function: Box::new(function) })
}

/// The name of a class, interface or type alias, and where it is.
fn type_of(d: &ast::Decl) -> Option<(String, u32)> {
    match d {
        ast::Decl::Class(c) => Some((c.ident.sym.to_string(), c.class.span.lo.0)),
        ast::Decl::TsInterface(i) => Some((i.id.sym.to_string(), i.span.lo.0)),
        ast::Decl::TsTypeAlias(t) => Some((t.id.sym.to_string(), t.span.lo.0)),
        _ => None,
    }
}

/// Classes that are values in an expression. Those in functions are found
/// with the statements of the function.
#[derive(Default)]
struct Expressions {
    /// What the value is stored in.
    name: String,
    classes: Vec<ast::ClassDecl>,
    names: Vec<(String, String)>,
}

impl Expressions {
    fn stored(&mut self, name: String, value: &mut ast::Expr) {
        let old = std::mem::replace(&mut self.name, name);
        value.visit_mut_with(self);
        self.name = old;
    }
}

impl VisitMut for Expressions {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let ast::Expr::Class(c) = e else {
            if !matches!(e, ast::Expr::Paren(_)) {
                let old = std::mem::take(&mut self.name);
                e.visit_mut_children_with(self);
                self.name = old;
                return;
            }
            return e.visit_mut_children_with(self);
        };
        let at = c.class.span.lo.0;
        let own = c.ident.as_ref().map(|i| i.sym.to_string());
        let new = format!("{}%{at}", own.as_deref().unwrap_or("class"));
        if let Some(own) = &own {
            c.class.visit_mut_with(&mut Global::one(own, &new));
        }
        self.names.push((new.clone(), own.unwrap_or_else(|| self.name.clone())));
        let ident = ast::Ident::new_no_ctxt(new.into(), c.class.span);
        self.classes.push(ast::ClassDecl { ident: ident.clone(), declare: false, class: c.class.clone() });
        *e = ast::Expr::Ident(ident);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        let name = if let ast::Pat::Ident(i) = &d.name { i.id.sym.to_string() } else { String::new() };
        // `const C%c1%v = { v: class { ... } }`, where other classes use `C`
        if let (Some(c), Some(ast::Expr::Object(o))) = (super::captures::in_object(&name), d.init.as_deref_mut()) {
            for p in &mut o.props {
                match p {
                    ast::PropOrSpread::Prop(p) if p.is_key_value() => self.stored(c.into(), &mut p.as_mut_key_value().expect("just checked").value),
                    p => p.visit_mut_with(self),
                }
            }
            return;
        }
        if let Some(e) = &mut d.init {
            self.stored(name, e);
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        let name = match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => i.id.sym.to_string(),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => m.obj.as_ident().and_then(|o| super::captures::in_object(&o.sym)).unwrap_or_default().into(),
            _ => String::new(),
        };
        self.stored(name, &mut a.right);
    }
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        // `new (class { ... })()`
        if let ast::Expr::Ident(i) = super::strip(&n.callee) {
            *n.callee = ast::Expr::Ident(i.clone());
        }
    }
    fn visit_mut_key_value_prop(&mut self, p: &mut ast::KeyValueProp) {
        self.stored(super::objects::prop_name(&p.key).unwrap_or_default(), &mut p.value);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_block_stmt(&mut self, _: &mut ast::BlockStmt) {}
}

/// Gives loops and `if` a block around a body that is one statement with a
/// class in it, which then has a place to be declared.
struct Blocks;

impl VisitMut for Blocks {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        let bodies: Vec<&mut Box<ast::Stmt>> = match s {
            ast::Stmt::For(f) => vec![&mut f.body],
            ast::Stmt::ForOf(f) => vec![&mut f.body],
            ast::Stmt::ForIn(f) => vec![&mut f.body],
            ast::Stmt::While(w) => vec![&mut w.body],
            ast::Stmt::DoWhile(w) => vec![&mut w.body],
            ast::Stmt::If(i) => std::iter::once(&mut i.cons).chain(&mut i.alt).collect(),
            _ => return,
        };
        for b in bodies {
            let mut found = Expressions::default();
            if !matches!(&**b, ast::Stmt::Block(_)) {
                b.clone().visit_mut_with(&mut found);
            }
            if !found.classes.is_empty() {
                let span = b.span();
                let stmts = vec![std::mem::replace(&mut **b, ast::Stmt::Empty(ast::EmptyStmt { span }))];
                **b = ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() });
            }
        }
    }
}

/// Declares the classes that are values before the statement they are in, and
/// adds their new names to `names`.
fn expressions(stmts: &mut Vec<ast::Stmt>, names: &mut Vec<(String, String)>) {
    let mut at = 0;
    while at < stmts.len() {
        let mut found = Expressions::default();
        stmts[at].visit_mut_with(&mut found);
        let n = found.classes.len();
        stmts.splice(at..at, found.classes.into_iter().map(|c| ast::Stmt::Decl(ast::Decl::Class(c))));
        names.append(&mut found.names);
        at += n + 1;
    }
}

/// The same for the statements of a function of TypeScript, where
/// `const C = class { ... }` is declared as `C`.
pub(super) fn values_declared(stmts: &mut Vec<ast::Stmt>, names: &mut Vec<(String, String)>) {
    for s in stmts.iter_mut() {
        if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
            if let Some(c) = declaration(v) {
                *s = ast::Stmt::Decl(ast::Decl::Class(c));
            }
        }
    }
    expressions(stmts, names);
}

/// `() => class { ... }` with statements, where the class can be declared.
pub(super) fn returned(f: &mut ast::ArrowExpr, names: &mut Vec<(String, String)>) {
    let ast::ArrowFunctionBody::Expr(e) = &mut *f.body else { return };
    let mut found = Expressions::default();
    e.visit_mut_with(&mut found);
    if !found.classes.is_empty() {
        let mut stmts: Vec<ast::Stmt> = found.classes.into_iter().map(|c| ast::Stmt::Decl(ast::Decl::Class(c))).collect();
        stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) }));
        names.append(&mut found.names);
        *f.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: f.span, stmts, ..Default::default() });
    }
}

struct Lift {
    javascript: bool,
    /// What the functions and blocks around declare.
    around: Vec<HashSet<String>>,
    lifted: Vec<ast::Stmt>,
    /// The new names, and the old ones.
    names: Vec<(String, String)>,
    /// The variables that lifted classes take (`captures.rs`).
    needs: super::captures::Needs,
    /// The names that are assigned to in a TypeScript file.
    changed: HashSet<String>,
    /// The classes at the top level of a TypeScript file.
    tops: HashMap<String, ast::Class>,
    /// Whether what is visited can run more than once.
    again: bool,
    /// Whether the file has proxies.
    proxies: bool,
}

impl Lift {
    fn within(&mut self, names: HashSet<String>, n: &mut impl VisitMutWith<Self>) {
        self.around.push(names);
        self.repeated(n);
        self.around.pop();
    }

    fn repeated(&mut self, n: &mut impl VisitMutWith<Self>) {
        let before = std::mem::replace(&mut self.again, true);
        n.visit_mut_children_with(self);
        self.again = before;
    }

    /// Declares the classes that are values before the statement they are in.
    fn expressions(&mut self, stmts: &mut Vec<ast::Stmt>) {
        expressions(stmts, &mut self.names);
    }

    /// Takes the classes out of the statements of a function or block.
    fn list(&mut self, stmts: &mut Vec<ast::Stmt>) {
        for s in stmts.iter_mut() {
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                if let Some(c) = declaration(v) {
                    *s = ast::Stmt::Decl(ast::Decl::Class(c));
                } else if let Some(f) = function(v).filter(|_| !self.javascript) {
                    *s = ast::Stmt::Decl(ast::Decl::Fn(f));
                }
            }
        }
        self.expressions(stmts);
        if self.javascript {
            super::prototypes::classes(stmts);
            later(stmts);
            if self.again {
                super::js_statics::take_out(stmts, super::captures::MARK);
            }
        }
        let needs = super::captures::close(stmts, &self.needs, &self.tops, self.again && !self.javascript, (self.again && self.javascript).then_some(self.proxies));
        if !self.javascript {
            super::closed::close(stmts, &self.around, &self.changed);
        }
        let mut found: Vec<(String, u32, HashSet<String>)> = Vec::new();
        let mut stored = Stored::default();
        // The functions with signatures of their own go out with these.
        let over: HashSet<String> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f) } else { None }).filter(|f| !self.javascript && f.function.body.is_none()).map(|f| f.ident.sym.to_string()).collect();
        let javascript = self.javascript;
        let function = |d: &ast::Decl| match d {
            ast::Decl::Fn(f) if over.contains(&*f.ident.sym) => {
                let mut this = This(false);
                f.function.visit_children_with(&mut this);
                (!this.0).then(|| (f.ident.sym.to_string(), f.function.span.lo.0))
            }
            d => generic(d, javascript),
        };
        for s in stmts.iter() {
            let ast::Stmt::Decl(d) = s else { continue };
            let Some((name, at)) = type_of(d).or_else(|| function(d)) else { continue };
            if found.is_empty() {
                stmts.visit_with(&mut stored);
            }
            if !matches!(d, ast::Decl::Class(c) if !once(&c.class, &stored.0) && (self.again || self.javascript || !once_here(&c.class, &c.ident.sym))) {
                let mut own = Bound::default();
                match d {
                    ast::Decl::TsInterface(i) => i.type_params.visit_with(&mut own),
                    ast::Decl::TsTypeAlias(t) => t.type_params.visit_with(&mut own),
                    _ => {}
                }
                let mut free = Free::default();
                free.within(own.0, d);
                found.push((name, at, free.names));
            }
        }
        loop {
            let all: HashSet<String> = found.iter().map(|f| f.0.clone()).collect();
            let before = found.len();
            found.retain(|(_, _, uses)| !uses.iter().any(|n| !all.contains(n) && self.around.iter().any(|a| a.contains(n))));
            let whole = |n: &String| !over.contains(n) || stmts.iter().filter(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if *f.ident.sym == **n)).count() == found.iter().filter(|f| f.0 == *n).count();
            let broken: HashSet<String> = all.iter().filter(|n| !whole(n)).cloned().collect();
            found.retain(|f| !broken.contains(&f.0));
            if found.len() == before {
                break;
            }
        }
        // `type V = typeof m extends Map<any, infer X> ? X : never` of a
        // variable `m` of the function: the type itself, wherever it is named.
        for i in 0..stmts.len() {
            let ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) = &stmts[i] else { continue };
            let name = t.id.sym.to_string();
            let mut free = Free::default();
            t.type_ann.visit_with(&mut free);
            if self.javascript || t.type_params.is_some() || free.names.contains(&name) || found.iter().any(|f| f.1 == t.id.span.lo.0 || f.0 == name) {
                continue;
            }
            let (span, body) = (t.span, t.type_ann.clone());
            stmts[i] = ast::Stmt::Empty(ast::EmptyStmt { span });
            stmts.visit_mut_with(&mut super::type_maps::Put([(name, &*body)].into()));
        }
        for (name, at, _) in &found {
            let new = format!("{name}%{at}");
            if let Some(n) = needs.get(name) {
                self.needs.insert(new.clone(), n.clone());
            }
            stmts.visit_mut_with(&mut Rename(name, &new));
            self.names.push((new, name.clone()));
        }
        let mut classes = Vec::new();
        stmts.retain(|s| {
            let out = matches!(s, ast::Stmt::Decl(d) if {
                // Its name is another one by now.
                let at = if let ast::Decl::Fn(f) = d { Some(f.function.span.lo.0) } else { type_of(d).map(|t| t.1) };
                found.iter().any(|f| Some(f.1) == at)
            });
            if out {
                classes.push(s.clone());
            }
            // One that uses the variables around it is only called as it is.
            !out && !matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if f.function.body.is_none() && !javascript)
        });
        // They can have classes in their methods.
        let around = std::mem::take(&mut self.around);
        for mut c in classes {
            let at = self.lifted.len();
            c.visit_mut_children_with(self);
            self.lifted.insert(at, c);
        }
        self.around = around;
    }
}

impl VisitMut for Lift {
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        self.repeated(f);
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        self.repeated(f);
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        self.repeated(f);
    }
    fn visit_mut_while_stmt(&mut self, w: &mut ast::WhileStmt) {
        self.repeated(w);
    }
    fn visit_mut_do_while_stmt(&mut self, w: &mut ast::DoWhileStmt) {
        self.repeated(w);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(bound(f), f);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        returned(f, &mut self.names);
        self.within(bound(f), f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.within(bound(c), c);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        self.list(&mut b.stmts);
        b.visit_mut_children_with(self);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.around.push(bound(b));
        self.list(&mut b.stmts);
        b.visit_mut_children_with(self);
        self.around.pop();
    }
}

/// What a function called on the spot must not have, if its statements are
/// to stand alone.
#[derive(Default)]
struct Own(bool);

impl Visit for Own {
    fn visit_return_stmt(&mut self, _: &ast::ReturnStmt) {
        self.0 = true;
    }
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        // Its `return` is not one of the function around, but its `this` is.
        let mut inside = OwnThis(false);
        a.visit_children_with(&mut inside);
        self.0 |= inside.0;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `this` and `arguments`, but not those of functions inside.
struct OwnThis(bool);

impl Visit for OwnThis {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `arguments`, but not that of functions inside.
#[derive(Default)]
pub(super) struct Arguments(pub(super) bool);

impl Visit for Arguments {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "arguments";
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_constructor(&mut self, _: &ast::Constructor) {}
}

/// `(function (p) { ...; return x; })(a)`, called on the spot.
struct Once {
    span: Span,
    params: Vec<ast::Pat>,
    args: Vec<ast::Expr>,
    stmts: Vec<ast::Stmt>,
    value: Option<ast::Expr>,
}

fn open(e: &mut ast::Expr) -> &mut ast::Expr {
    if matches!(e, ast::Expr::Paren(_)) || matches!(e, ast::Expr::Unary(u) if matches!(u.op, ast::UnaryOp::Bang | ast::UnaryOp::Void)) {
        return match e {
            ast::Expr::Paren(p) => open(&mut p.expr),
            ast::Expr::Unary(u) => open(&mut u.arg),
            _ => unreachable!(),
        };
    }
    e
}

fn closed(e: &mut ast::Expr) -> &mut ast::Expr {
    match e {
        ast::Expr::Paren(p) => closed(&mut p.expr),
        e => e,
    }
}

/// The value of a statement, or what it stores, and whether it stores it.
fn on_the_spot(s: &mut ast::Stmt) -> Option<(&mut ast::Expr, bool)> {
    Some(match s {
        ast::Stmt::Expr(e) => {
            if matches!(&*e.expr, ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign) {
                (closed(&mut e.expr.as_mut_assign().expect("just seen").right), true)
            } else {
                (open(&mut e.expr), false)
            }
        }
        ast::Stmt::Decl(ast::Decl::Var(v)) => match &mut v.decls[..] {
            [ast::VarDeclarator { init: Some(init), .. }] => (closed(init), true),
            _ => return None,
        },
        _ => return None,
    })
}

/// Between the names in one that stands for `m.A` (`Members`).
const OF: &str = "%of%";

/// `m.A` as a name, for passes that know classes only by their names.
fn member_name(e: &ast::Expr) -> Option<String> {
    match e {
        ast::Expr::Paren(p) => member_name(&p.expr),
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => obj.as_ident().map(|o| format!("{}{OF}{}", o.sym, p.sym)),
        _ => None,
    }
}

/// `m.A` again.
pub(super) struct Members;

impl VisitMut for Members {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if let Some((of, name)) = i.sym.split_once(OF) {
                let obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(of.into(), i.span)));
                *e = ast::Expr::Member(ast::MemberExpr { span: i.span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), i.span)) });
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// Whether there is an `__extends(...)`.
struct Extends(bool);

impl Visit for Extends {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.0 |= matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(f) if &*f.sym == "__extends"));
        c.visit_children_with(self);
    }
}

/// Whether there is an `__extends(B, p)`.
fn extended(stmts: &[ast::Stmt], p: &str) -> bool {
    stmts.iter().any(|s| match s {
        ast::Stmt::Expr(e) => match &*e.expr {
            ast::Expr::Call(c) => {
                matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(f) if &*f.sym == "__extends")) && matches!(&c.args[..], [_, q] if matches!(&*q.expr, ast::Expr::Ident(q) if &*q.sym == p))
            }
            _ => false,
        },
        _ => false,
    })
}

/// Whether it is `function f() { ... f ... }`, which can run again with other
/// arguments.
pub(super) fn names_itself(f: &ast::FnExpr) -> bool {
    let mut names = Used::default();
    f.function.body.visit_with(&mut names);
    f.ident.as_ref().is_some_and(|i| names.0.contains(&*i.sym))
}

/// `(function (a) { ... })(b)` with `b` in the place of `a`, so that a class in
/// it can extend `b`.
fn another_name(s: &mut ast::Stmt, assigned: &HashSet<String>) {
    let Some((ast::Expr::Call(c), _)) = on_the_spot(s) else { return };
    let ast::Callee::Expr(f) = &mut c.callee else { return };
    let ast::Expr::Fn(f) = open(f) else { return };
    let itself = names_itself(f);
    let Some(body) = &mut f.function.body else { return };
    let mut names = Used::default();
    body.visit_with(&mut names);
    let mut own = Arguments::default();
    body.visit_with(&mut own);
    if own.0 || c.args.iter().any(|a| a.spread.is_some()) || itself {
        return;
    }
    let mut at = 0;
    while at < f.function.params.len().min(c.args.len()) {
        if let (ast::Pat::Ident(p), ast::Expr::Ident(v)) = (&f.function.params[at].pat, &*c.args[at].expr) {
            let (p, v) = (p.id.sym.to_string(), v.sym.to_string());
            if (p == v || !names.0.contains(&v)) && !assigned.contains(&p) && !assigned.contains(&v) {
                body.visit_mut_with(&mut Global::one(&p, &v));
                f.function.params.remove(at);
                c.args.remove(at);
                continue;
            }
        }
        // `(function (_super) { __extends(B, _super); ... })(m.A)`
        if let (ast::Pat::Ident(p), Some(v)) = (&f.function.params[at].pat, member_name(&c.args[at].expr)) {
            let p = p.id.sym.to_string();
            if extended(&body.stmts, &p) && !assigned.contains(&p) {
                body.visit_mut_with(&mut Global::one(&p, &v));
                f.function.params.remove(at);
                c.args.remove(at);
                continue;
            }
        }
        at += 1;
    }
}

/// The function that is called on the spot as a statement, or whose value a
/// statement stores, if it has a class and its statements can stand alone.
/// Leaves its value there, or `undefined`.
fn called(s: &mut ast::Stmt, javascript: bool) -> Option<Once> {
    let (e, stores) = on_the_spot(s)?;
    let ast::Expr::Call(c) = &mut *e else { return None };
    let ast::Callee::Expr(f) = &mut c.callee else { return None };
    let (params, body): (Vec<&ast::Pat>, _) = match open(f) {
        ast::Expr::Fn(f) if f.ident.is_none() && !f.function.is_async && !f.function.is_generator => (f.function.params.iter().map(|p| &p.pat).collect(), f.function.body.as_mut()?),
        ast::Expr::Arrow(a) if !a.is_async => match &mut *a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => (a.params.iter().collect(), b),
            _ => return None,
        },
        _ => return None,
    };
    if c.args.iter().any(|a| a.spread.is_some()) || params.iter().any(|p| !matches!(p, ast::Pat::Ident(_))) {
        return None;
    }
    if javascript {
        super::prototypes::classes(&mut body.stmts);
    }
    let (last, rest) = match body.stmts.split_last() {
        Some((ast::Stmt::Return(r), rest)) => (r.arg.as_deref(), rest),
        _ => (None, &body.stmts[..]),
    };
    let mut own = Own::default();
    rest.visit_with(&mut own);
    last.iter().for_each(|e| e.visit_with(&mut own));
    let mut names = Used::default();
    rest.visit_with(&mut names);
    if own.0 || !names.0.contains("exports") && !rest.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Class(_)))) {
        return None;
    }
    let once = Once {
        span: body.span,
        params: params.into_iter().cloned().collect(),
        args: c.args.iter().map(|a| (*a.expr).clone()).collect(),
        stmts: rest.to_vec(),
        value: last.cloned().filter(|_| stores),
    };
    *e = nothing(once.span);
    Some(once)
}

/// Puts the statements of functions with classes that other functions call on
/// the spot in the place of the calls: `var A = (function () { function B() {}
/// B.prototype.m = ...; return B; })()` in a function declares the class.
#[derive(Default)]
struct Inside {
    /// New names, each with the old one.
    names: Vec<(String, String)>,
}

impl VisitMut for Inside {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        *stmts = std::mem::take(stmts).into_iter().flat_map(one_by_one).collect();
        let extends = |s: &ast::Stmt| {
            let mut extends = Extends(false);
            s.visit_with(&mut extends);
            extends.0
        };
        if stmts.iter().any(extends) {
            let assigned = super::captures::assigned(stmts);
            stmts.iter_mut().for_each(|s| another_name(s, &assigned));
        }
        let (mut at, mut any) = (0, false);
        while at < stmts.len() {
            let before = stmts[at].clone();
            let Some(mut once) = called(&mut stmts[at], true) else {
                at += 1;
                continue;
            };
            // The functions as they were: statements after this one can add
            // methods to them.
            if let Some(mut stmts) = spot_body(before) {
                if matches!(stmts.last(), Some(ast::Stmt::Return(_))) {
                    stmts.pop();
                }
                once.stmts = stmts;
            }
            any = true;
            let names = ast::ArrayPat { span: once.span, elems: once.params.iter().cloned().map(Some).collect(), optional: false, type_ann: None };
            let mut own = bound(&ast::BlockStmt { span: once.span, stmts: once.stmts.clone(), ..Default::default() });
            own.extend(heads(&names));
            let mut own: Vec<String> = own.into_iter().collect();
            own.sort();
            let is_class = |stmts: &[ast::Stmt], name: &str| {
                stmts.iter().any(|s| match s {
                    ast::Stmt::Decl(ast::Decl::Class(c)) => *c.ident.sym == *name,
                    ast::Stmt::Decl(ast::Decl::Fn(f)) => *f.ident.sym == *name,
                    _ => false,
                })
            };
            for name in own {
                let new = format!("{name}%{}", once.span.lo.0);
                once.stmts.visit_mut_with(&mut Rename(&name, &new));
                once.params.visit_mut_with(&mut Rename(&name, &new));
                once.value.iter_mut().for_each(|v| v.visit_mut_with(&mut Rename(&name, &new)));
                self.names.push((new, name));
            }
            let mut args = once.args.into_iter();
            let mut new = Vec::new();
            for p in once.params {
                let value = args.next().unwrap_or_else(|| nothing(once.span));
                new.push(variable(p, value, once.span));
            }
            new.extend(args.map(|a| ast::Stmt::Expr(ast::ExprStmt { span: once.span, expr: Box::new(a) })));
            new.append(&mut once.stmts);
            let class = match &once.value {
                Some(ast::Expr::Ident(i)) if is_class(&new, &i.sym) => Some(i.sym.to_string()),
                _ => None,
            };
            let to = holds(&stmts[at]).map(|i| i.sym.to_string()).filter(|_| class.is_some());
            let mut s = std::mem::replace(&mut stmts[at], ast::Stmt::Empty(ast::EmptyStmt { span: once.span }));
            let to = to.filter(|n| !changes(stmts, n));
            match (to, class) {
                // The variable is another name of the class.
                (Some(to), Some(class)) => stmts.visit_mut_with(&mut Global::one(&to, &class)),
                _ => {
                    if let (Some(value), Some((e, true))) = (once.value, on_the_spot(&mut s)) {
                        *e = value;
                    }
                    new.push(s);
                }
            }
            let n = new.len();
            stmts.splice(at..=at, new);
            at += n;
        }
        if any {
            super::prototypes::classes(stmts);
        }
    }
}

/// Whether variable `name` of these statements gets a value after it is
/// declared. Locals can have the same name.
pub(super) fn changes(stmts: &Vec<ast::Stmt>, name: &str) -> bool {
    if !super::captures::assigned(stmts).contains(name) {
        return false;
    }
    let mut stmts = stmts.clone();
    let own = format!("{name}%here");
    stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(name, &own)));
    super::captures::assigned(&stmts).contains(&own)
}

/// `var a = 1, B = (function () { ... })();` as a statement for each.
fn one_by_one(s: ast::Stmt) -> Vec<ast::Stmt> {
    // `var a = F.b = c;` as `F.b = c; var a = F.b;`.
    if let ast::Stmt::Decl(ast::Decl::Var(v)) = &s {
        if let [ast::VarDeclarator { name: ast::Pat::Ident(_), init: Some(init), .. }] = &v.decls[..] {
            if let ast::Expr::Assign(a) = super::strip(init) {
                let to = match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign && m.obj.is_ident() && m.prop.is_ident() => Some(ast::Expr::Member(m.clone())),
                    _ => None,
                };
                if let Some(to) = to {
                    let first = ast::Stmt::Expr(ast::ExprStmt { span: a.span, expr: Box::new(ast::Expr::Assign(a.clone())) });
                    let mut v = v.clone();
                    v.decls[0].init = Some(Box::new(to));
                    return vec![first, ast::Stmt::Decl(ast::Decl::Var(v))];
                }
            }
        }
    }
    let called = |d: &ast::VarDeclarator| match d.init.as_deref().map(super::strip) {
        Some(ast::Expr::Call(c)) => matches!(&c.callee, ast::Callee::Expr(f) if matches!(super::strip(f), ast::Expr::Fn(_) | ast::Expr::Arrow(_))),
        _ => false,
    };
    match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.len() > 1 && v.decls.iter().any(called) => {
            let decl = |d: ast::VarDeclarator| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind: v.kind, decls: vec![d], ..Default::default() })));
            v.decls.iter().cloned().map(decl).collect()
        }
        s => vec![s],
    }
}

/// The statements of the function that `s` calls on the spot.
fn spot_body(mut s: ast::Stmt) -> Option<Vec<ast::Stmt>> {
    let (e, _) = on_the_spot(&mut s)?;
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &mut c.callee else { return None };
    match open(f) {
        ast::Expr::Fn(f) => Some(std::mem::take(&mut f.function.body.as_mut()?.stmts)),
        ast::Expr::Arrow(a) => match &mut *a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => Some(std::mem::take(&mut b.stmts)),
            _ => None,
        },
        _ => None,
    }
}

fn nothing(span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span))
}

fn variable(name: ast::Pat, value: ast::Expr, span: Span) -> ast::Stmt {
    let decls = vec![ast::VarDeclarator { span, name, init: Some(Box::new(value)), definite: false }];
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() })))
}

/// The variable that `s` declares, if it takes the value of `Once`.
fn holds(s: &ast::Stmt) -> Option<&ast::Ident> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    match &v.decls[..] {
        [ast::VarDeclarator { name: ast::Pat::Ident(i), .. }] => Some(&i.id),
        _ => None,
    }
}

/// Every name that is used.
#[derive(Default)]
pub(super) struct Used(pub(super) HashSet<String>);

impl Visit for Used {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
}

/// Puts the statements of functions that are called on the spot in the place
/// of the calls. `bare` has the functions that make an instance also without
/// `new`, in JavaScript.
fn take_apart(m: &mut ast::Module, lifted: &[ast::Stmt], bare: Option<&HashSet<String>>, names_of: &mut Vec<(String, String)>) {
    let mut at = 0;
    while at < m.body.len() {
        let mut item = std::mem::replace(&mut m.body[at], ast::ModuleItem::Stmt(ast::Stmt::Empty(ast::EmptyStmt { span: m.span })));
        if let ast::ModuleItem::Stmt(s) = &mut item {
            if let Some(mut once) = called(s, bare.is_some()) {
                let mut others = Used::default();
                m.body.visit_with(&mut others);
                lifted.visit_with(&mut others);
                once.args.iter().for_each(|a| a.visit_with(&mut others));
                // `var A = (function () { class A { ... } return A; })()`
                let class = match &once.value {
                    Some(ast::Expr::Ident(i)) if once.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Class(c)) if c.ident.sym == i.sym)) => Some(i.sym.to_string()),
                    _ => None,
                };
                let mut inside = Used::default();
                once.stmts.visit_with(&mut inside);
                let same = holds(s).map(|i| i.sym.to_string()).filter(|n| {
                    class.is_some() && (class.as_ref() == Some(n) || !inside.0.contains(n)) && !super::captures::assigned(&m.body).contains(n)
                });
                s.visit_with(&mut others);
                if let (Some(new), Some(old)) = (&same, &class) {
                    if bare.is_some_and(|b| b.contains(old)) {
                        super::prototypes::with_new(&mut m.body, new);
                    }
                }
                let names = ast::ArrayPat { span: once.span, elems: once.params.iter().cloned().map(Some).collect(), optional: false, type_ann: None };
                let mut own = bound(&ast::BlockStmt { span: once.span, stmts: once.stmts.clone(), ..Default::default() });
                own.extend(heads(&names));
                let mut own: Vec<String> = own.into_iter().collect();
                own.sort();
                for name in &own {
                    let new = match &same {
                        Some(n) if class.as_ref() == Some(name) => n.clone(),
                        _ if others.0.contains(name) => format!("{name}%{}", once.span.lo.0),
                        _ => continue,
                    };
                    if new == *name {
                        continue;
                    }
                    once.stmts.visit_mut_with(&mut Rename(name, &new));
                    once.params.visit_mut_with(&mut Rename(name, &new));
                    once.value.iter_mut().for_each(|v| v.visit_mut_with(&mut Rename(name, &new)));
                    names_of.push((new, name.clone()));
                }
                let mut args = once.args.into_iter();
                let mut stmts = Vec::new();
                for p in once.params {
                    let value = args.next().unwrap_or_else(|| nothing(once.span));
                    stmts.push(variable(p, value, once.span));
                }
                stmts.extend(args.map(|a| ast::Stmt::Expr(ast::ExprStmt { span: once.span, expr: Box::new(a) })));
                stmts.append(&mut once.stmts);
                if same.is_none() {
                    if let Some(value) = once.value {
                        let place = match s {
                            ast::Stmt::Expr(e) => e.expr.as_mut_assign().map(|a| &mut a.right),
                            ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls[0].init.as_mut(),
                            _ => None,
                        };
                        **place.expect("it stores the value") = value;
                    }
                    if !matches!(s, ast::Stmt::Expr(e) if !e.expr.is_assign()) {
                        stmts.push(s.clone());
                    }
                }
                let n = stmts.len();
                m.body.splice(at..=at, stmts.into_iter().map(ast::ModuleItem::Stmt));
                at += n;
                continue;
            }
        }
        m.body[at] = item;
        at += 1;
    }
}

/// Takes the classes of a file out of its functions. Gives their new names,
/// each with the old one.
pub(super) fn lift(m: &mut ast::Module, javascript: bool) -> Vec<(String, String)> {
    if !javascript {
        let mut with = m.clone();
        if let Some(mut names) = super::made_statics::take(&mut with) {
            names.append(&mut lift_all(&mut with, false));
            if !super::made_statics::left(&with) {
                *m = with;
                return names;
            }
        }
    }
    lift_all(m, javascript)
}

fn lift_all(m: &mut ast::Module, javascript: bool) -> Vec<(String, String)> {
    if javascript {
        m.visit_mut_with(&mut super::private::OfCalls(false));
    }
    m.visit_mut_with(&mut super::private::Outer(Vec::new(), javascript));
    let mut bare = super::prototypes::Bare::default();
    let mut inside = Inside::default();
    if javascript {
        m.visit_with(&mut bare);
        let assigned = super::captures::assigned(m);
        for i in &mut m.body {
            if let ast::ModuleItem::Stmt(s) = i {
                another_name(s, &assigned);
            }
        }
        m.visit_mut_with(&mut inside);
        let split = |i: ast::ModuleItem| match i {
            ast::ModuleItem::Stmt(s) => one_by_one(s).into_iter().map(ast::ModuleItem::Stmt).collect(),
            i => vec![i],
        };
        m.body = std::mem::take(&mut m.body).into_iter().flat_map(split).collect();
    }
    for i in &mut m.body {
        if let (true, ast::ModuleItem::Stmt(s)) = (javascript, &mut *i) {
            if let Some(new) = super::prototypes::unwrapped(s) {
                *s = new;
            }
        }
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &mut e.decl,
            _ => continue,
        };
        if let ast::Decl::Var(v) = d {
            if let Some(c) = declaration(v) {
                *d = ast::Decl::Class(c);
            }
        }
    }
    let mut used = Used::default();
    if javascript {
        m.visit_with(&mut used);
    }
    let proxies = used.0.contains("Proxy");
    let mut lift = Lift { javascript, proxies, around: Vec::new(), lifted: Vec::new(), names: inside.names, needs: Default::default(), tops: HashMap::new(), again: false, changed: if javascript { HashSet::new() } else { super::captures::assigned(m) } };
    if javascript {
        m.visit_mut_with(&mut Blocks);
        let mut body = Vec::new();
        for mut i in std::mem::take(&mut m.body) {
            let mut found = Expressions::default();
            i.visit_mut_with(&mut found);
            body.extend(found.classes.into_iter().map(|c| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c)))));
            body.push(i);
            lift.names.append(&mut found.names);
        }
        m.body = body;
        take_apart(m, &[], Some(&bare.0), &mut lift.names);
        let mut capture = super::captures::Capture::default();
        m.visit_mut_with(&mut capture);
        lift.names.append(&mut capture.names);
    }
    if !javascript {
        m.visit_mut_with(&mut Blocks);
        // Those at the top level; `Lift` finds the others.
        let mut body = Vec::new();
        for mut i in std::mem::take(&mut m.body) {
            let mut found = Expressions::default();
            i.visit_mut_with(&mut found);
            body.extend(found.classes.into_iter().map(|c| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c)))));
            body.push(i);
            lift.names.append(&mut found.names);
        }
        m.body = body;
        let mut around = super::around_types::AroundTypes::default();
        m.visit_mut_with(&mut around);
        lift.names.append(&mut around.renamed);
        let mut capture = super::captures::Capture { typescript: true, ..Default::default() };
        m.visit_mut_with(&mut capture);
        lift.names.append(&mut capture.names);
        for i in &m.body {
            let (ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) | ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: d, .. }))) = i else { continue };
            if let ast::Decl::Class(c) = d {
                lift.tops.insert(c.ident.sym.to_string(), (*c.class).clone());
            }
        }
    }
    m.visit_mut_with(&mut lift);
    take_apart(m, &lift.lifted, javascript.then_some(&bare.0), &mut lift.names);
    m.body.splice(0..0, lift.lifted.into_iter().map(ast::ModuleItem::Stmt));
    // Some got new names twice.
    let olds: HashMap<String, String> = lift.names.iter().cloned().collect();
    for (new, old) in &mut lift.names {
        let mut left = olds.len();
        while let Some(older) = olds.get(old).filter(|o| left > 0 && *o != old && *o != new) {
            *old = older.clone();
            left -= 1;
        }
    }
    lift.names
}
