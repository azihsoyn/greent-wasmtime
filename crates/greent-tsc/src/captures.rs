//! Classes in functions of JavaScript that use the functions' variables. Each
//! instance gets what the class uses, as private fields that its constructor
//! takes before its own parameters, so that the class can go to the top level
//! (`nested.rs`):
//!
//! ```js
//! function f(k) { class A { m() { return k; } } return new A(); }
//! // class A { #k; constructor(k) { this.#k = k; } m() { const k = this.#k; return k; } }
//! // function f(k) { return new A(k); }
//! ```
//!
//! A variable that changes, or that is declared after the class, is held in an
//! object that all share. A class that is used as a value is a function there
//! that knows the variables, `(...a) => new A(k, ...a)`, to which
//! `class_values.rs` gives the number of the class.
//!
//! In TypeScript the fields and parameters need types. They are those that the
//! variables turn out to have where the instances are made, as with the values
//! of `yield` (`resume.rs`): `#k: %Y..; constructor(k: %Y..)`, and
//! `new A(__learn("%Y..", k))`. The function that a class is as a value has the
//! types of its constructor there, and `instanceof` asks which call of the
//! function around made the class (`maker`). A class whose variables change and
//! are declared in a pattern stays an error.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{direct, heads, Free, Global, Rename, Vars};

/// In the names of variables that classes use, which are unique.
pub(super) const MARK: &str = "%c";

/// In those of TypeScript, whose types are to be learned.
const TYPED: &str = "%ct";

/// Before the type parameters that the types of such variables can depend on.
const OF: &str = "%t";

/// The type parameters that the type of `name` can depend on.
pub(super) fn types_of(name: &str) -> impl Iterator<Item = &str> {
    // What holds it has more in its name.
    name.rsplit_once(OF).into_iter().flat_map(|(_, types)| types.split('%').next().unwrap_or_default().split('.'))
}

/// What the names of the types of such variables start with.
pub(super) const OUTER: &str = "%Yc";

fn annotation(ty: ast::TsType, span: Span) -> Box<ast::TsTypeAnn> {
    Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty) })
}

/// At the end of the name of a variable that `Capture::late` holds and whose
/// type is learned.
const LATE: &str = "%l";

/// `{ v: %Y.. | undefined }`, the type of the object that holds such a variable.
fn late_type(new: &str, written: Option<&ast::TsType>, span: Span) -> ast::TsType {
    let nothing = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword });
    let named = || ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ident(&format!("{OUTER}late%{new}"), span)), type_params: None });
    let types = vec![Box::new(written.cloned().unwrap_or_else(named)), Box::new(nothing)];
    let ty = ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types }));
    let field = ast::TsPropertySignature { span, readonly: false, key: Box::new(read("v", span)), computed: false, optional: false, type_ann: Some(annotation(ty, span)) };
    ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![ast::TsTypeElement::TsPropertySignature(field)] })
}

/// The variable that the object `name` holds, if it is such a one.
fn late_in(name: &str) -> Option<&str> {
    name.strip_suffix("%v").filter(|n| n.ends_with(LATE))
}

/// The type of variable `name` in `class`, if it is one of TypeScript. Another
/// class can be where a test has told more of the variable.
fn type_of(class: &str, name: &str, span: Span) -> Option<Box<ast::TsTypeAnn>> {
    // The class is part of what the variable's own type is made of.
    if let Some(new) = late_in(name) {
        return Some(annotation(late_type(new, None, span), span));
    }
    let of = || ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ident(&format!("{OUTER}{class}%{name}"), span)), type_params: None });
    name.contains(TYPED).then(|| annotation(of(), span))
}

/// `e`, from which the type of `name` is learned if it is one of TypeScript.
fn learned(class: &str, name: &str, e: ast::Expr, span: Span) -> ast::Expr {
    if !name.contains(TYPED) || late_in(name).is_some() {
        return e;
    }
    let args = vec![arg(super::records::text(&format!("{OUTER}{class}%{name}"), span)), arg(e)];
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(read("__learn", span))), args, ..Default::default() })
}

fn typed_pat(class: &str, name: &str, span: Span) -> ast::Pat {
    ast::Pat::Ident(ast::BindingIdent { id: ident(name, span), type_ann: type_of(class, name, span) })
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn read(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ident(name, span))
}

fn arg(e: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(e) }
}

/// The object that holds variable `name`.
fn object(name: &str) -> String {
    format!("{name}%v")
}

/// The name that the source has for the variable that object `name` holds.
pub(super) fn in_object(name: &str) -> Option<&str> {
    name.strip_suffix("%v")?.split(MARK).next()
}

fn held(name: &str, span: Span) -> ast::MemberExpr {
    ast::MemberExpr { span, obj: Box::new(read(&object(name), span)), prop: ast::MemberProp::Ident(ast::IdentName::new("v".into(), span)) }
}

pub(super) fn constant(name: &str, value: ast::Expr, span: Span) -> ast::Stmt {
    let decl = ast::VarDeclarator { span, name: ast::Pat::Ident(ident(name, span).into()), init: Some(Box::new(value)), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() })))
}

fn set(target: ast::MemberExpr, value: ast::Expr) -> ast::Stmt {
    let span = target.span;
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(target));
    let e = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) });
    ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) })
}

/// `{ v: value }`
fn holder(value: ast::Expr, span: Span) -> ast::Expr {
    let key = ast::PropName::Ident(ast::IdentName::new("v".into(), span));
    let prop = ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) })));
    ast::Expr::Object(ast::ObjectLit { span, props: vec![prop] })
}

fn free(n: &impl VisitWith<Free>) -> HashSet<String> {
    let mut f = Free::default();
    n.visit_with(&mut f);
    f.names
}

/// What the classes in something use from outside.
#[derive(Default)]
struct InClasses(HashSet<String>);

impl Visit for InClasses {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.extend(free(c));
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        self.0.extend(free(c));
    }
}

fn in_classes(n: &impl VisitWith<InClasses>) -> HashSet<String> {
    let mut c = InClasses::default();
    n.visit_with(&mut c);
    c.0
}

/// The names of the variables that get a value after they are declared.
#[derive(Default)]
pub(super) struct Assigned(HashSet<String>);

impl Visit for Assigned {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => _ = self.0.insert(i.id.sym.to_string()),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Paren(p)) => {
                if let ast::Expr::Ident(i) = super::strip(&p.expr) {
                    self.0.insert(i.sym.to_string());
                }
            }
            ast::AssignTarget::Pat(p) => self.0.extend(heads(p)),
            _ => {}
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Ident(i) = super::strip(&u.arg) {
            self.0.insert(i.sym.to_string());
        }
        u.visit_children_with(self);
    }
    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if let ast::ForHead::Pat(p) = h {
            self.0.extend(heads(p));
        }
        h.visit_children_with(self);
    }
}

pub(super) fn assigned<N: VisitWith<Assigned> + ?Sized>(n: &N) -> HashSet<String> {
    let mut a = Assigned::default();
    n.visit_with(&mut a);
    a.0
}

/// Uses of variable `.0` as those of the object that holds it, and its
/// declarations as assignments.
struct Held<'n> {
    name: &'n str,
    /// Its type leaves out that it has no value at first.
    sure: bool,
}

impl Held<'_> {
    fn read(&self, span: Span) -> ast::Expr {
        let e = ast::Expr::Member(held(self.name, span));
        if self.sure { ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: Box::new(e) }) } else { e }
    }

    fn declares(&self, s: &ast::Stmt) -> bool {
        matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(|d| heads(&d.name).contains(self.name)))
    }

    fn list(&self, stmts: &mut Vec<ast::Stmt>) {
        let mut out = Vec::with_capacity(stmts.len());
        for s in stmts.drain(..) {
            if !self.declares(&s) {
                out.push(s);
                continue;
            }
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { unreachable!("just checked") };
            for mut d in v.decls {
                let one = |d| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: v.kind, decls: vec![d], ..Default::default() })));
                match (&d.name, d.init.take()) {
                    (ast::Pat::Ident(i), init) if *i.id.sym == *self.name => {
                        // A `var` without a value keeps the one it has.
                        let value = match init {
                            Some(e) => *e,
                            None if v.kind == ast::VarDeclKind::Var => continue,
                            None => read("undefined", d.span),
                        };
                        out.push(set(held(self.name, d.span), value));
                    }
                    (name, init) => {
                        let found = heads(name).contains(self.name);
                        d.init = init;
                        let (span, own) = (d.span, format!("{}%d", self.name));
                        if found {
                            d.name.visit_mut_with(&mut Global::one(self.name, &own));
                        }
                        out.push(one(d));
                        if found {
                            out.push(set(held(self.name, span), read(&own, span)));
                        }
                    }
                }
            }
        }
        *stmts = out;
    }
}

impl VisitMut for Held<'_> {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.list(stmts);
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) if *i.sym == *self.name => *e = self.read(i.span),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        match &*u.arg {
            ast::Expr::Ident(i) if *i.sym == *self.name => *u.arg = ast::Expr::Member(held(self.name, i.span)),
            _ => u.visit_mut_children_with(self),
        }
    }
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Ident(i) if *i.id.sym == *self.name => *t = ast::SimpleAssignTarget::Member(held(self.name, i.id.span)),
            t => t.visit_mut_children_with(self),
        }
    }
    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        match p {
            ast::Pat::Ident(i) if *i.id.sym == *self.name => *p = ast::Pat::Expr(Box::new(ast::Expr::Member(held(self.name, i.id.span)))),
            p => p.visit_mut_children_with(self),
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.name {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(self.read(i.span)) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

/// A `var` in the head of a loop, which is not a statement of its own.
#[derive(Default)]
struct InHeads(HashSet<String>);

impl Visit for InHeads {
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            v.decls.iter().for_each(|d| self.0.extend(heads(&d.name)));
        }
        f.visit_children_with(self);
    }
    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if let ast::ForHead::VarDecl(v) = h {
            v.decls.iter().for_each(|d| self.0.extend(heads(&d.name)));
        }
    }
}

/// What a variable of type `t` can hold until it gets its value, which
/// TypeScript makes sure of.
fn first_value(t: &ast::TsType, span: Span) -> Option<ast::Expr> {
    let ast::TsType::TsKeywordType(k) = t else { return None };
    Some(ast::Expr::Lit(match k.kind {
        ast::TsKeywordTypeKind::TsNumberKeyword => ast::Lit::Num(ast::Number { span, value: 0.0, raw: None }),
        ast::TsKeywordTypeKind::TsBooleanKeyword => ast::Lit::Bool(ast::Bool { span, value: false }),
        ast::TsKeywordTypeKind::TsStringKeyword => return Some(super::records::text("", span)),
        _ => return None,
    }))
}

/// Whether a variable of type `t` can hold `undefined` by what `t` says.
fn takes_nothing(t: &ast::TsType) -> bool {
    match t {
        ast::TsType::TsKeywordType(k) => matches!(k.kind, ast::TsKeywordTypeKind::TsUndefinedKeyword | ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword),
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().any(|t| takes_nothing(t)),
        ast::TsType::TsParenthesizedType(p) => takes_nothing(&p.type_ann),
        _ => false,
    }
}

/// Gives the variables that classes in functions use names of their own.
#[derive(Default)]
pub(super) struct Capture {
    /// The new names of functions, and the old ones.
    pub(super) names: Vec<(String, String)>,
    pub(super) made: usize,
    pub(super) typescript: bool,
    /// The type parameters around, in TypeScript.
    pub(super) types: Vec<ast::TsTypeParam>,
}

impl Capture {
    fn new_name(&mut self, name: &str, span: Span) -> String {
        self.made += 1;
        if self.typescript {
            // The types are known by name in all files.
            let types: Vec<&str> = self.types.iter().map(|t| &*t.name.sym).collect();
            let of = if types.is_empty() { String::new() } else { format!("{OF}{}", types.join(".")) };
            return format!("{name}{TYPED}{}_{}{of}", span.lo.0, self.made);
        }
        format!("{name}{MARK}{}", self.made)
    }

    /// Holds variable `n` of TypeScript, which changes, in an object, and calls
    /// it `new`. Leaves it alone if that is not possible.
    fn hold(&mut self, n: &str, given: bool, stmts: &mut Vec<ast::Stmt>, first: &mut Vec<ast::Stmt>, span: Span) {
        let new = self.new_name(n, span);
        let mut sure = false;
        let mut out = stmts.clone();
        if given {
            first.push(constant(&object(&new), holder(read(n, span), span), span));
        } else {
            let Some(at) = stmts.iter().position(|s| direct([s]).contains(n)) else { return };
            // Something before it can still be a function that uses it.
            if stmts[..at].iter().any(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Class(_) | ast::Decl::Fn(_))) && free(s).contains(n)) {
                return;
            }
            let ast::Stmt::Decl(ast::Decl::Var(v)) = &stmts[at] else { return };
            let mut decls = Vec::new();
            for d in &v.decls {
                let one = |d: ast::VarDeclarator| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { decls: vec![d], ..(**v).clone() })));
                let ast::Pat::Ident(i) = &d.name else {
                    if heads(&d.name).contains(n) {
                        return;
                    }
                    decls.push(one(d.clone()));
                    continue;
                };
                if *i.id.sym != *n {
                    decls.push(one(d.clone()));
                    continue;
                }
                let mut ty = i.type_ann.as_ref().map(|t| (*t.type_ann).clone());
                let plain = ty.as_ref().filter(|_| d.init.is_none()).and_then(|t| first_value(t, d.span));
                if d.init.is_none() && plain.is_none() {
                    let Some(t) = &ty else { return };
                    sure = !takes_nothing(t);
                    let nothing = ast::TsType::TsKeywordType(ast::TsKeywordType { span: d.span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword });
                    let types = vec![Box::new(t.clone()), Box::new(nothing)];
                    ty = Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span: d.span, types })));
                }
                let value = d.init.as_deref().cloned().or(plain).unwrap_or_else(|| read("undefined", d.span));
                let type_ann = ty.map(|t| {
                    let key = Box::new(ast::Expr::Ident(ident("v", d.span)));
                    let field = ast::TsPropertySignature { span: d.span, readonly: false, key, computed: false, optional: false, type_ann: Some(annotation(t, d.span)) };
                    annotation(ast::TsType::TsTypeLit(ast::TsTypeLit { span: d.span, members: vec![ast::TsTypeElement::TsPropertySignature(field)] }), d.span)
                });
                let name = ast::Pat::Ident(ast::BindingIdent { id: ident(&object(&new), d.span), type_ann });
                let made = ast::VarDeclarator { span: d.span, name, init: Some(Box::new(holder(value, d.span))), definite: false };
                decls.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: ast::VarDeclKind::Const, decls: vec![made], ..Default::default() }))));
            }
            out.splice(at..=at, decls);
        }
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(n, &new)));
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Held { name: &new, sure }));
        *stmts = out;
    }

    /// Holds variable `n` of TypeScript, which gets its only value at
    /// `stmts[at]`, in an object that is there from the start: an instance is
    /// made before, as for a static field. Its type is learned there.
    ///
    /// ```ts
    /// class A { static zero = new A(); m() { return n.f(); } }
    /// const n = new N(A);
    /// // const n%v: { v: %Y.. | undefined } = { v: undefined }; ..
    /// // n%v.v = __learn("%Y..", new N(A));
    /// ```
    fn late(&mut self, n: &str, at: usize, stmts: &mut Vec<ast::Stmt>, first: &mut Vec<ast::Stmt>) -> bool {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = &stmts[at] else { return false };
        let [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(init), .. }] = &v.decls[..] else { return false };
        let (span, init, written) = (v.span, (**init).clone(), b.type_ann.clone());
        let mut new = self.new_name(n, span);
        if written.is_none() {
            new.push_str(LATE);
        }
        let ty = late_type(&new, written.as_ref().map(|t| &*t.type_ann), span);
        let name = ast::Pat::Ident(ast::BindingIdent { id: ident(&object(&new), span), type_ann: Some(annotation(ty, span)) });
        let made = ast::VarDeclarator { span, name, init: Some(Box::new(holder(read("undefined", span), span))), definite: false };
        first.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![made], ..Default::default() }))));
        let value = if written.is_some() { init } else { learned("late", &new, init, span) };
        stmts[at] = set(held(&new, span), value);
        stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(n, &new)));
        stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Held { name: &new, sure: true }));
        true
    }

    /// Whether something before `stmts[at]` can make an instance of a class
    /// that uses `n`.
    fn made_before(stmts: &[ast::Stmt], n: &str, at: usize) -> bool {
        let all: Vec<(&str, HashSet<String>)> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some((&*c.ident.sym, free(c))) } else { None }).collect();
        let mut uses: HashSet<&str> = all.iter().filter(|c| c.1.contains(n)).map(|c| c.0).collect();
        loop {
            let more: Vec<&str> = all.iter().filter(|c| !uses.contains(c.0) && uses.iter().any(|u| c.1.contains(*u))).map(|c| c.0).collect();
            if more.is_empty() {
                break;
            }
            uses.extend(more);
        }
        let function = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_));
        stmts[..at].iter().any(|s| match s {
            ast::Stmt::Decl(ast::Decl::Class(_) | ast::Decl::Fn(_)) => false,
            ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().all(|d| d.init.as_deref().is_none_or(function)) => false,
            s => {
                let names = free(s);
                uses.iter().any(|u| names.contains(*u))
            }
        })
    }

    /// The statements of a function or block, whose parameters or head
    /// declare `given`.
    fn scope(&mut self, given: HashSet<String>, function: bool, stmts: &mut Vec<ast::Stmt>, span: Span) {
        if !self.typescript {
            super::prototypes::classes(stmts);
        }
        let used = in_classes(&*stmts);
        if used.is_empty() {
            return;
        }
        let mut own = direct(stmts.iter());
        let mut in_heads = InHeads::default();
        if function {
            let mut vars = Vars::default();
            stmts.visit_with(&mut vars);
            own.extend(vars.0 .0);
            stmts.visit_with(&mut in_heads);
        }
        let changed = assigned(&*stmts);
        let not = |s: &ast::Stmt| match s {
            ast::Stmt::Decl(ast::Decl::Class(c)) => Some(c.ident.sym.to_string()),
            ast::Stmt::Decl(ast::Decl::TsInterface(i)) => Some(i.id.sym.to_string()),
            ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) => Some(t.id.sym.to_string()),
            ast::Stmt::Decl(ast::Decl::TsEnum(e)) => Some(e.id.sym.to_string()),
            // `const C = class { ... }`
            ast::Stmt::Decl(ast::Decl::Var(v)) if self.typescript => match &v.decls[..] {
                [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(e), .. }] if e.is_class() => Some(i.id.sym.to_string()),
                _ => None,
            },
            _ => None,
        };
        let classes: HashSet<String> = stmts.iter().filter_map(not).collect();
        let mut names: Vec<&String> = used.iter().filter(|n| (own.contains(*n) || given.contains(*n)) && !classes.contains(*n)).collect();
        names.sort();
        let mut first = Vec::new();
        for n in names {
            if in_heads.0.contains(n) {
                continue;
            }
            if self.typescript && changed.contains(n) {
                self.hold(n, given.contains(n) && !own.contains(n), stmts, &mut first, span);
                continue;
            }
            if let (true, false, Some(at)) = (self.typescript, given.contains(n), stmts.iter().position(|s| direct([s]).contains(n))) {
                if Self::made_before(stmts, n, at) && self.late(n, at, stmts, &mut first) {
                    continue;
                }
            }
            let new = self.new_name(n, span);
            let is_fn = stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(f)) if f.ident.sym == **n));
            let class_at = stmts.iter().position(|s| in_classes(s).contains(n)).expect("some class uses it");
            let declares = |s: &ast::Stmt| direct([s]).contains(n);
            let at = stmts.iter().position(declares);
            let holds = changed.contains(n) || (!self.typescript && !is_fn && !given.contains(n) && at.is_none_or(|at| at > class_at));
            if is_fn && holds {
                continue;
            }
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(n, &new)));
            if is_fn {
                self.names.push((new, n.clone()));
                continue;
            }
            if !holds {
                if !own.contains(n) {
                    first.push(constant(&new, read(n, span), span));
                }
                continue;
            }
            // `let n = 0` that nothing before uses makes the object.
            let before = at.is_some_and(|at| !stmts[..at].iter().any(|s| free(s).contains(&new)));
            let plain = at.filter(|_| before && !given.contains(n)).filter(|at| match &stmts[*at] {
                ast::Stmt::Decl(ast::Decl::Var(v)) => matches!(&v.decls[..], [d] if matches!(d.name, ast::Pat::Ident(_)) && d.init.is_some()),
                _ => false,
            });
            if let Some(at) = plain {
                let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut stmts[at] else { unreachable!("just checked") };
                let init = *v.decls[0].init.take().expect("just checked");
                stmts[at] = constant(&object(&new), holder(init, span), span);
            }
            let mut held = Held { name: &new, sure: false };
            held.list(stmts);
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut held));
            if plain.is_none() {
                let value = read(if given.contains(n) { n } else { "undefined" }, span);
                first.push(constant(&object(&new), holder(value, span), span));
            }
        }
        stmts.splice(0..0, first);
    }

    /// The body of a loop or `catch` whose head declares `given`.
    fn body(&mut self, given: HashSet<String>, body: &mut ast::Stmt) {
        if let ast::Stmt::Block(b) = body {
            let changed = assigned(&*b);
            let given = given.into_iter().filter(|n| !changed.contains(n)).collect();
            self.scope(given, false, &mut b.stmts, b.span);
        }
    }
}

impl VisitMut for Capture {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let before = self.types.clone();
        super::around_types::join(&mut self.types, &c.type_params);
        c.visit_mut_children_with(self);
        self.types = before;
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = self.types.clone();
        super::around_types::join(&mut self.types, &f.type_params);
        if let Some(b) = &mut f.body {
            self.scope(heads(&f.params), true, &mut b.stmts, b.span);
        }
        f.visit_mut_children_with(self);
        self.types = before;
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        if let Some(b) = &mut c.body {
            self.scope(heads(&c.params), true, &mut b.stmts, b.span);
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let before = self.types.clone();
        super::around_types::join(&mut self.types, &f.type_params);
        if let ast::ArrowFunctionBody::Expr(e) = &*f.body {
            if !in_classes(e).is_empty() {
                let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) })];
                *f.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: f.span, stmts, ..Default::default() });
            }
        }
        if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
            self.scope(heads(&f.params), true, &mut b.stmts, b.span);
        }
        f.visit_mut_children_with(self);
        self.types = before;
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        if let ast::ForHead::VarDecl(v) = &f.left {
            self.body(heads(&**v), &mut f.body);
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        // Each round has its own, which only changes in the body.
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            if v.kind == ast::VarDeclKind::Let {
                self.body(heads(&**v), &mut f.body);
            }
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        if let ast::ForHead::VarDecl(v) = &f.left {
            self.body(heads(&**v), &mut f.body);
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        self.scope(heads(&c.param), false, &mut c.body.stmts, c.span);
        c.visit_mut_children_with(self);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.scope(HashSet::new(), false, &mut b.stmts, b.span);
        b.visit_mut_children_with(self);
    }
}

/// How a class is used outside its own declaration, apart from `new C(...)`,
/// `x instanceof C`, `extends C` and `C.m(...)`.
struct Values<'n> {
    class: &'n str,
    /// Static methods that need the variables.
    with: &'n HashSet<String>,
    found: bool,
}

impl Visit for Values<'_> {
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        if !matches!(&*n.callee, ast::Expr::Ident(i) if *i.sym == *self.class) {
            n.callee.visit_with(self);
        }
        n.args.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if !(b.op == ast::BinaryOp::InstanceOf && (matches!(&*b.right, ast::Expr::Ident(i) if *i.sym == *self.class) || asked(&b.right).is_some_and(|a| *a.0.sym == *self.class))) {
            b.right.visit_with(self);
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if static_call(c, self.class).is_none() {
            c.callee.visit_with(self);
        }
        c.args.visit_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match (&*m.obj, &m.prop) {
            (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) if *i.sym == *self.class => self.found |= self.with.contains(&*p.sym),
            _ => m.visit_children_with(self),
        }
    }
    fn visit_class(&mut self, c: &ast::Class) {
        if !matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if *i.sym == *self.class) {
            c.super_class.visit_with(self);
        }
        c.body.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= *i.sym == *self.class;
    }
    fn visit_ts_entity_name(&mut self, _: &ast::TsEntityName) {}
}

/// What the name of a class ends with where it is a function that knows the
/// variables.
pub(super) const BOUND: &str = "%bound";

/// The variable for the object that holds the function that a class, which
/// starts at `at`, is as a value: `instanceof` asks for it, as each call of the
/// function around makes another class.
fn maker(at: u32, javascript: bool) -> String {
    if javascript { format!("%of{at}{MARK}{at}") } else { format!("%of{at}{TYPED}{at}_0") }
}

/// The method that gives this object, in JavaScript.
pub(super) fn made_by(at: u32) -> String {
    format!("__madeBy{at}$")
}

/// The same method of class `c`, if it has one.
pub(super) fn made_by_of(c: &ast::Class) -> Option<String> {
    let name = made_by(c.span.lo.0);
    c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if matches!(&m.key, ast::PropName::Ident(i) if *i.sym == *name))).then_some(name)
}

/// What the name of its field starts with.
pub(super) fn maker_field(at: u32) -> String {
    format!("#%of{at}{TYPED}")
}

/// The name of a class as the program has it.
pub(super) fn plain_name(name: &str) -> &str {
    name.split(['%', '$']).next().unwrap_or(name)
}

/// `C` and the maker of `x instanceof (%of.., C)`, as `Asked` leaves it.
pub(super) fn asked(e: &ast::Expr) -> Option<(&ast::Ident, &ast::Ident)> {
    let ast::Expr::Seq(s) = e else { return None };
    match &s.exprs[..] {
        [maker, class] => match (&**maker, &**class) {
            (ast::Expr::Ident(m), ast::Expr::Ident(c)) if m.sym.starts_with("%of") => Some((c, m)),
            _ => None,
        },
        _ => None,
    }
}

/// `x instanceof C` in the function that makes `C`, or in `C`: each call of
/// the function makes another class, so it asks for the maker as well.
struct Asked<'n> {
    class: &'n str,
    maker: Option<&'n str>,
    /// In JavaScript, the method that gives the maker.
    by: Option<String>,
    /// Whether the file has proxies, which do not have the method.
    proxies: bool,
    found: bool,
}

/// Uses of the prototype of class `.0` that are uses of the class as a value:
/// the variable for it, or in classes what the object `.1` has.
struct Prototype<'n>(&'n str, &'n str, bool);

impl VisitMut for Prototype<'_> {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let before = std::mem::replace(&mut self.2, true);
        c.visit_mut_children_with(self);
        self.2 = before;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let of = |m: &ast::MemberExpr| matches!((&*m.obj, &m.prop), (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) if *i.sym == *self.0 && &*p.sym == "prototype");
        if let ast::Expr::Member(m) = e {
            if let ast::Expr::Member(inner) = &*m.obj {
                if of(inner) {
                    if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") {
                        *e = read(self.0, m.span);
                    }
                    return;
                }
            }
            if of(m) {
                if !self.2 {
                    *m.obj = read(&format!("{}{BOUND}", self.0), m.span);
                    return;
                }
                *m.obj = ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(read(self.1, m.span)), prop: ast::MemberProp::Ident(ast::IdentName::new("f".into(), m.span)) });
                return;
            }
        }
        e.visit_mut_children_with(self);
    }
}

/// `x instanceof C && x.by() === maker`
fn made_here(b: &ast::BinExpr, maker: &str, by: &str) -> ast::Expr {
    let span = b.span;
    let bin = |op, left, right| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(left), right: Box::new(right) });
    let test = |x: &ast::Expr| {
        let f = ast::MemberExpr { span, obj: Box::new(x.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(by.into(), span)) };
        let own = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), ..Default::default() });
        let same = bin(ast::BinaryOp::EqEqEq, own, read(maker, span));
        let all = bin(ast::BinaryOp::LogicalAnd, bin(ast::BinaryOp::InstanceOf, x.clone(), (*b.right).clone()), same);
        ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(all) })
    };
    if matches!(super::strip(&b.left), ast::Expr::Ident(_) | ast::Expr::This(_)) {
        return test(&b.left);
    }
    let f = ast::ArrowExpr { span, params: vec![ast::Pat::Ident(ident("%x", span).into())], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(test(&read("%x", span))))), ..Default::default() };
    let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) });
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![arg((*b.left).clone())], ..Default::default() })
}

impl VisitMut for Asked<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let (ast::Expr::Bin(b), Some(by), Some(maker)) = (&*e, &self.by, self.maker) {
            if b.op == ast::BinaryOp::InstanceOf && matches!(&*b.right, ast::Expr::Ident(i) if *i.sym == *self.class) {
                self.found = true;
                *e = if self.proxies {
                    // The class as a value is asked.
                    let right = ast::Expr::Paren(ast::ParenExpr { span: b.span, expr: b.right.clone() });
                    ast::Expr::Bin(ast::BinExpr { right: Box::new(right), ..b.clone() })
                } else {
                    made_here(b, maker, by)
                };
            }
        }
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        b.visit_mut_children_with(self);
        if self.by.is_some() || b.op != ast::BinaryOp::InstanceOf || !matches!(&*b.right, ast::Expr::Ident(i) if *i.sym == *self.class) {
            return;
        }
        self.found = true;
        if let Some(maker) = self.maker {
            let span = b.right.span();
            let class = std::mem::replace(&mut b.right, Box::new(read("undefined", span)));
            *b.right = ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(read(maker, span)), class] });
        }
    }
}

/// `const name: { f: unknown } = { f: undefined }`
fn declared_maker(name: &str, javascript: bool, span: Span) -> ast::Stmt {
    let unknown = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
    let key = Box::new(ast::Expr::Ident(ident("f", span)));
    let field = ast::TsPropertySignature { span, readonly: false, key, computed: false, optional: false, type_ann: Some(annotation(unknown, span)) };
    let ty = ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![ast::TsTypeElement::TsPropertySignature(field)] });
    // With a number in it, its type in JavaScript is `any`: a function whose type
    // is known has no properties of its own.
    let none = if javascript { ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None })) } else { read("undefined", span) };
    let prop = ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new("f".into(), span)), value: Box::new(none) };
    let value = ast::Expr::Object(ast::ObjectLit { span, props: vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(prop)))] });
    let name = ast::Pat::Ident(ast::BindingIdent { id: ident(name, span), type_ann: (!javascript).then(|| annotation(ty, span)) });
    let decl = ast::VarDeclarator { span, name, init: Some(Box::new(value)), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() })))
}

/// Whether class `name` is used as a value in `stmts`, apart from where it is
/// declared.
pub(super) fn is_value(stmts: &[ast::Stmt], name: &str, with: &HashSet<String>) -> bool {
    let mut others = Values { class: name, with, found: false };
    for s in stmts {
        match s {
            ast::Stmt::Decl(ast::Decl::Class(c)) => c.class.visit_with(&mut others),
            s => s.visit_with(&mut others),
        }
    }
    others.found
}

/// Whether something stores in `C.prototype[k]`: each class that the function
/// makes has its own methods then.
fn puts_by_key(stmts: &[ast::Stmt], name: &str) -> bool {
    struct Puts<'n>(&'n str, bool);
    impl Visit for Puts<'_> {
        fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
            if let ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(k), .. }) = t {
                self.1 |= !super::strip(&k.expr).is_lit() && super::prototypes::prototype(obj) == Some(self.0);
            }
            t.visit_children_with(self);
        }
    }
    let mut puts = Puts(name, false);
    stmts.visit_with(&mut puts);
    puts.1
}

/// Replaces the uses that `Values` finds.
struct Bind<'n>(&'n str, &'n str);

impl Bind<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0)
    }
}

impl VisitMut for Bind<'_> {
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        if !self.is(&n.callee) {
            n.callee.visit_mut_with(self);
        }
        n.args.visit_mut_with(self);
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        b.left.visit_mut_with(self);
        if !(b.op == ast::BinaryOp::InstanceOf && (self.is(&b.right) || asked(&b.right).is_some_and(|a| *a.0.sym == *self.0))) {
            b.right.visit_mut_with(self);
        }
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        if !(self.is(&m.obj) && matches!(m.prop, ast::MemberProp::Ident(_))) {
            m.visit_mut_children_with(self);
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.0 {
                let key = ast::PropName::Ident(ast::IdentName::new(self.0.trim_end_matches(OWN).into(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(read(self.1, i.span)) });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_ts_entity_name(&mut self, _: &mut ast::TsEntityName) {}
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if *i.sym == *self.0 {
            i.sym = self.1.into();
        }
    }
}

/// Puts `C%bound` with its class in `bound`, if `s` declares it.
pub(super) fn bound_in(s: &ast::Stmt, bound: &mut HashMap<String, String>) {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return };
    for d in &v.decls {
        let (Some(id), Some(ast::Expr::Arrow(a))) = (d.name.as_ident(), d.init.as_deref()) else { continue };
        let ast::ArrowFunctionBody::Expr(e) = &*a.body else { continue };
        let ast::Expr::New(n) = &**e else { continue };
        if let Some(c) = n.callee.as_ident().filter(|_| id.id.sym.ends_with(BOUND)) {
            bound.insert(id.id.sym.to_string(), c.sym.to_string());
        }
    }
}

/// `C%bound` and its class, if `s` is `%of.f = C%bound`.
pub(super) fn given(s: &ast::Stmt, bound: &HashMap<String, String>) -> Option<(ast::Ident, String)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let a = e.expr.as_assign()?;
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
    m.obj.as_ident().filter(|m| m.sym.starts_with("%of"))?;
    let f = a.right.as_ident()?;
    Some((f.clone(), bound.get(&*f.sym)?.clone()))
}

/// The uses of class `name` as a value in the members of `c`, as `new`.
pub(super) fn bind_values(c: &mut ast::Class, name: &str, new: &str) {
    c.body.visit_mut_with(&mut Bind(name, new));
}

/// What the name of a class ends with while its uses are looked at.
const OWN: &str = "%own";

/// Whether type parameter `p` of class `c` is its own, not one of the functions
/// around (`around_types.rs`).
fn own_type(c: &ast::Class, p: &ast::TsTypeParam) -> bool {
    c.span.lo <= p.name.span.lo && p.name.span.lo < c.span.hi
}

/// `Bind` in classes, with `maker.f` for the class.
struct BindInClasses<'n>(&'n str, &'n str);

impl VisitMut for BindInClasses<'_> {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        c.body.visit_mut_with(&mut Bind(self.0, HERE));
        c.body.visit_mut_with(&mut FromMaker(self.1));
    }
}

/// What stands for the class in between.
const HERE: &str = "%here";

struct FromMaker<'n>(&'n str);

impl VisitMut for FromMaker<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Ident(i) = e {
            if *i.sym == *HERE {
                let span = i.span;
                *e = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(read(self.0, span)), prop: ast::MemberProp::Ident(ast::IdentName::new("f".into(), span)) });
            }
        }
    }
}

/// Declares class `name`, whose constructor has `params` parameters, as a
/// function after it in `stmts`, for its uses as a value. `None` if one of
/// those is in a class.
///
/// In TypeScript `typed` has those parameters, and the object `made_by` gets
/// the function.
fn bind(stmts: &mut Vec<ast::Stmt>, name: &str, with: &HashSet<String>, params: Option<usize>, typed: Option<Vec<ast::Pat>>, made_by: Option<&str>) -> Option<()> {
    // A static method would need the variables, too.
    if !with.is_empty() {
        return None;
    }
    let (marked, bound) = (format!("{name}{OWN}"), format!("{name}{BOUND}"));
    let mut out = stmts.clone();
    // Locals can hide it.
    out.iter_mut().for_each(|s| s.visit_mut_with(&mut Global::one(name, &marked)));
    if typed.is_none() && made_by.is_some() {
        // The class hides its own name in itself.
        for s in &mut out {
            if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
                if *c.ident.sym == *name || *c.ident.sym == *marked {
                    c.class.body.iter_mut().for_each(|m| m.visit_mut_with(&mut Global::one(name, &marked)));
                }
            }
        }
    }
    struct InClasses<'v, 'n>(&'v mut Values<'n>);
    impl Visit for InClasses<'_, '_> {
        fn visit_class(&mut self, c: &ast::Class) {
            c.visit_with(self.0);
        }
    }
    let mut values = Values { class: &marked, with, found: false };
    out.iter().for_each(|s| s.visit_with(&mut InClasses(&mut values)));
    // In JavaScript those ask for what the maker has.
    let asks = made_by.filter(|_| typed.is_none());
    if values.found && asks.is_none() {
        return None;
    }
    if let (true, Some(maker)) = (values.found, asks) {
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut BindInClasses(&marked, maker)));
    }
    out.iter_mut().filter(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Class(_)))).for_each(|s| s.visit_mut_with(&mut Bind(&marked, &bound)));
    out.iter_mut().for_each(|s| s.visit_mut_with(&mut Rename(&marked, name)));
    let at = out.iter().position(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Class(c)) if *c.ident.sym == *name))?;
    let ast::Stmt::Decl(ast::Decl::Class(c)) = out[at].clone() else { return None };
    // Types and functions are known by where they start: these are places in
    // the word `class` or `function`, where nothing else does.
    let place = |n: u32| Span::new(c.class.span.lo + swc_common::BytePos(n), c.class.span.hi);
    // `Give` adds the variables.
    let mut args: Vec<ast::ExprOrSpread> = Vec::new();
    let mut takes = Vec::new();
    let typescript = typed.is_some();
    match (typed, params) {
        (Some(typed), _) => {
            for (i, mut p) in typed.into_iter().enumerate() {
                let id = ident(&format!("%a{i}"), place(2));
                match &mut p {
                    ast::Pat::Ident(b) => {
                        b.id = ast::Ident { optional: b.id.optional, ..id.clone() };
                        args.push(arg(ast::Expr::Ident(id)));
                    }
                    ast::Pat::Rest(r) => {
                        *r.arg = ast::Pat::Ident(id.clone().into());
                        args.push(ast::ExprOrSpread { spread: Some(place(2)), expr: Box::new(ast::Expr::Ident(id)) });
                    }
                    _ => return None,
                }
                takes.push(p);
            }
        }
        (None, Some(n)) => {
            for i in 0..n {
                takes.push(ast::Pat::Ident(ident(&format!("%a{i}"), place(2)).into()));
                args.push(arg(read(&format!("%a{i}"), place(2))));
            }
        }
        (None, None) => {
            takes.push(ast::Pat::Rest(ast::RestPat { span: place(2), dot3_token: place(2), arg: Box::new(ast::Pat::Ident(ident("%a", place(2)).into())), type_ann: None }));
            args.push(ast::ExprOrSpread { spread: Some(place(2)), expr: Box::new(read("%a", place(2))) });
        }
    }
    // Those of the functions around are what they are there.
    let type_args = c.class.type_params.as_ref().filter(|_| typescript).map(|t| {
        let of = |p: &ast::TsTypeParam| {
            let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span: place(4), kind: ast::TsKeywordTypeKind::TsAnyKeyword });
            let same = ast::TsType::TsTypeRef(ast::TsTypeRef { span: place(4), type_name: ast::TsEntityName::Ident(ident(&p.name.sym, place(4))), type_params: None });
            Box::new(if own_type(&c.class, p) { any } else { same })
        };
        Box::new(ast::TsTypeParamInstantiation { span: place(4), params: t.params.iter().map(of).collect() })
    });
    let of_class = |type_params| ast::TsType::TsTypeRef(ast::TsTypeRef { span: place(4), type_name: ast::TsEntityName::Ident(ident(name, place(4))), type_params });
    let return_type = typescript.then(|| annotation(of_class(type_args.clone()), place(4)));
    let new = ast::Expr::New(ast::NewExpr { span: place(3), callee: Box::new(read(name, place(3))), args: Some(args), type_args, ..Default::default() });
    let made = ast::ArrowExpr { span: place(1), return_type, params: takes, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(new))), ..Default::default() };
    // With its static members (`made_statics.rs`).
    let statics = out.iter().position(|s| super::made_statics::of(s, name).is_some());
    let mut made = ast::Expr::Arrow(made);
    if let Some(all) = statics.and_then(|i| super::made_statics::of(&out[i], name)) {
        let assign = ast::MemberExpr { span: place(5), obj: Box::new(read("Object", place(5))), prop: ast::MemberProp::Ident(ast::IdentName::new("assign".into(), place(5))) };
        let accessor = |p: &ast::PropOrSpread| matches!(p, ast::PropOrSpread::Prop(p) if matches!(**p, ast::Prop::Getter(_)));
        made = match &*all.expr {
            // `Object.assign` would only take what a getter gives now.
            ast::Expr::Object(o) if o.props.iter().any(accessor) => {
                let key = ast::PropName::Ident(ast::IdentName::new(super::objects::CALL.into(), place(5)));
                let mut o = o.clone();
                o.props.insert(0, ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(made) }))));
                ast::Expr::Object(o)
            }
            _ => ast::Expr::Call(ast::CallExpr { span: place(5), callee: ast::Callee::Expr(Box::new(ast::Expr::Member(assign))), args: vec![arg(made), all.clone()], ..Default::default() }),
        };
    }
    let after = constant(&bound, made, place(3));
    let at = match statics {
        Some(i) => {
            out[i] = ast::Stmt::Empty(ast::EmptyStmt { span: place(5) });
            i
        }
        None => at,
    };
    // A function is there from the start, and so is what stands for it.
    let mut early = super::nested::Used::default();
    out[..at].iter().filter(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_)))).for_each(|s| s.visit_with(&mut early));
    if !typescript && statics.is_none() && early.0.contains(&bound) {
        let declares = |s: &ast::Stmt| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(|d| matches!(&d.name, ast::Pat::Ident(i) if Some(&*i.id.sym) == made_by)));
        let start = match made_by {
            Some(_) => out.iter().position(declares).map(|i| i + 1),
            None => Some(0),
        };
        if let Some(start) = start {
            if let Some(made) = made_by {
                let f = ast::MemberExpr { span: place(5), obj: Box::new(read(made, place(5))), prop: ast::MemberProp::Ident(ast::IdentName::new("f".into(), place(5))) };
                out.insert(start, set(f, read(&bound, place(5))));
            }
            out.insert(start, after);
            *stmts = out;
            return Some(());
        }
    }
    if let Some(made) = made_by {
        let f = ast::MemberExpr { span: place(5), obj: Box::new(read(made, place(5))), prop: ast::MemberProp::Ident(ast::IdentName::new("f".into(), place(5))) };
        out.insert(at + 1, set(f, read(&bound, place(5))));
    }
    out.insert(at + 1, after);
    *stmts = out;
    Some(())
}

/// The method that `class.m(...)` calls.
fn static_call<'c>(c: &'c ast::CallExpr, class: &str) -> Option<&'c str> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match &**f {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&**obj, ast::Expr::Ident(i) if *i.sym == *class) => Some(&p.sym),
        _ => None,
    }
}

/// `new C(x)` as `new C(k, x)`, and calls of static methods in the same way.
struct Give<'n> {
    class: &'n str,
    with: &'n HashSet<String>,
    env: &'n [String],
}

impl Give<'_> {
    fn args(&self, span: Span) -> impl Iterator<Item = ast::ExprOrSpread> + '_ {
        self.env.iter().map(move |n| arg(learned(self.class, n, read(n, span), span)))
    }
}

impl VisitMut for Give<'_> {
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        if matches!(&*n.callee, ast::Expr::Ident(i) if *i.sym == *self.class) {
            n.args.get_or_insert_default().splice(0..0, self.args(n.span));
        }
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if static_call(c, self.class).is_some_and(|m| self.with.contains(m)) {
            c.args.splice(0..0, self.args(c.span));
        }
    }
}

/// What a class must not have if its constructor takes more than it says. In
/// JavaScript, `new x.C()` calls the function that the class is as a value.
#[derive(Default)]
struct Odd {
    found: bool,
    javascript: bool,
}

impl Visit for Odd {
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.found |= !self.javascript && matches!(&*n.callee, ast::Expr::Member(_)) || matches!(&*n.callee, ast::Expr::MetaProp(_));
        n.visit_children_with(self);
    }
}

/// `this` or `super`, or the function's `arguments`.
#[derive(Default)]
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

/// `super(...)` with `env` first, and statements before and after it.
struct WithSuper<'n> {
    parent: &'n str,
    env: &'n [String],
    first: Vec<ast::Stmt>,
    then: Vec<ast::Stmt>,
}

impl WithSuper<'_> {
    fn is_super(s: &ast::Stmt) -> bool {
        matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_))))
    }
    /// Whether `super(...)` was a statement of the constructor itself.
    fn put(&mut self, stmts: &mut Vec<ast::Stmt>) -> bool {
        let Some(at) = stmts.iter().position(Self::is_super) else { return false };
        if let ast::Stmt::Expr(e) = &mut stmts[at] {
            if let ast::Expr::Call(c) = &mut *e.expr {
                let span = c.span;
                c.args.splice(0..0, self.env.iter().map(|n| arg(learned(self.parent, n, read(n, span), span))));
            }
        }
        // The parent can call methods of this class.
        stmts.splice(at + 1..at + 1, std::mem::take(&mut self.then));
        stmts.splice(at..at, std::mem::take(&mut self.first));
        true
    }
}

fn param(class: &str, name: &str, span: Span) -> ast::ParamOrTsParamProp {
    ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat: typed_pat(class, name, span) })
}

fn private(name: &str, span: Span) -> ast::MemberExpr {
    let prop = ast::MemberProp::PrivateName(ast::PrivateName { span, name: name.into() });
    ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop }
}

/// The variables that classes need, by the names the classes have at the top
/// level.
pub(super) type Needs = BTreeMap<String, Vec<String>>;

/// What the constructor of a class takes by itself: the number of its
/// parameters, if it says so.
fn takes(c: &ast::Class) -> Option<usize> {
    c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k.params.len()) } else { None })
}

/// How many variables the constructor of a class takes because of `give`.
pub(super) fn taken(c: &ast::Class) -> usize {
    let given = |p: &&ast::ParamOrTsParamProp| matches!(p, ast::ParamOrTsParamProp::Param(p) if matches!(&p.pat, ast::Pat::Ident(i) if i.id.sym.contains(MARK)));
    c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k.params.iter().take_while(given).count()) } else { None }).unwrap_or(0)
}

fn has_rest(c: &ast::Class) -> bool {
    c.body.iter().any(|m| matches!(m, ast::ClassMember::Constructor(k) if matches!(k.params.last(), Some(ast::ParamOrTsParamProp::Param(p)) if matches!(p.pat, ast::Pat::Rest(_)))))
}

/// The variables `env` in the defaults of a method's parameters, as fields.
struct InDefaults<'n> {
    env: &'n [String],
    /// Whether some cannot be.
    wrong: bool,
}

impl VisitMut for InDefaults<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Ident(i) = e {
            if self.env.iter().any(|n| *n == *i.sym) {
                *e = ast::Expr::Member(private(&i.sym, i.span));
            }
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        self.wrong |= matches!(p, ast::Prop::Shorthand(i) if self.env.iter().any(|n| *n == *i.sym));
        p.visit_mut_children_with(self);
    }
    // They have a `this` of their own.
    fn visit_mut_function(&mut self, _: &mut ast::Function) {
        self.wrong = true;
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {
        self.wrong = true;
    }
}

/// Gives class `c` the variables `env`, of which its parent takes `up`. `None`
/// if that is not possible.
fn give(class: &str, c: &ast::Class, env: &[String], up: &[String], parent: Option<usize>, above: Option<&ast::Constructor>, with: &HashSet<String>, javascript: bool) -> Option<ast::Class> {
    let mut c = c.clone();
    let span = c.span;
    let mut odd = Odd { found: false, javascript };
    c.visit_with(&mut odd);
    if odd.found {
        return None;
    }
    let uses = |names: &HashSet<String>| -> Vec<String> { env.iter().filter(|n| names.contains(*n)).cloned().collect() };
    let sets = |span| env.iter().map(move |n| set(private(n, span), read(n, span)));
    let first: Vec<ast::Stmt> = sets(span).collect();
    let mut then: Vec<ast::Stmt> = Vec::new();
    let typescript = env.iter().any(|n| n.contains(TYPED));
    // Fields whose values need the variables get them after those.
    let value = |m: &ast::ClassMember| match m {
        ast::ClassMember::ClassProp(p) if !p.is_static => p.value.clone(),
        ast::ClassMember::PrivateProp(p) if !p.is_static => p.value.clone(),
        _ => None,
    };
    if c.body.iter().filter_map(value).any(|v| !uses(&free(&v)).is_empty()) {
        let mut names = HashSet::new();
        let mut body = Vec::new();
        for mut m in std::mem::take(&mut c.body) {
            let Some(v) = value(&m) else {
                body.push(m);
                continue;
            };
            names.extend(free(&v));
            // The type of one that does not say it is learned from its value.
            let typed = |name: &str, ann: &mut Option<Box<ast::TsTypeAnn>>, v: ast::Expr| {
                if !typescript || ann.is_some() {
                    return v;
                }
                // Of a variable or a literal it is known before the constructor
                // is compiled.
                use ast::TsKeywordTypeKind as K;
                let plain = match &v {
                    ast::Expr::Ident(i) if env.iter().any(|n| *n == *i.sym) => type_of(class, &i.sym, span),
                    ast::Expr::Lit(ast::Lit::Num(_)) => Some(annotation(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: K::TsNumberKeyword }), span)),
                    ast::Expr::Lit(ast::Lit::Str(_)) => Some(annotation(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: K::TsStringKeyword }), span)),
                    ast::Expr::Lit(ast::Lit::Bool(_)) => Some(annotation(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: K::TsBooleanKeyword }), span)),
                    // `new Set<string>()`
                    ast::Expr::New(ast::NewExpr { callee, type_args: Some(args), .. }) => match &**callee {
                        ast::Expr::Ident(c) => Some(annotation(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(c.clone()), type_params: Some(args.clone()) }), span)),
                        _ => None,
                    },
                    _ => None,
                };
                if plain.is_some() {
                    *ann = plain;
                    return v;
                }
                let of = env.iter().find_map(|n| n.split_once(OF)).map_or(String::new(), |(_, t)| format!("{OF}{}", t.split('%').next().unwrap_or_default()));
                let name = format!("{name}{TYPED}{}{of}", span.lo.0);
                *ann = type_of(class, &name, span);
                learned(class, &name, v, span)
            };
            let mut v = *v;
            let target = match &mut m {
                ast::ClassMember::PrivateProp(p) => {
                    p.value = None;
                    v = typed(&format!("#{}", p.key.name), &mut p.type_ann, v);
                    private(&p.key.name, p.span)
                }
                ast::ClassMember::ClassProp(p) => {
                    let ast::PropName::Ident(k) = &p.key else { return None };
                    if typescript {
                        p.value = None;
                        p.readonly = false;
                        v = typed(&k.sym, &mut p.type_ann, v);
                    }
                    ast::MemberExpr { span: p.span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: p.span })), prop: ast::MemberProp::Ident(k.clone()) }
                }
                _ => unreachable!("only fields have values"),
            };
            if typescript || matches!(m, ast::ClassMember::PrivateProp(_)) {
                body.push(m);
            }
            then.push(set(target, v));
        }
        c.body = body;
        // They must not see the constructor's own variables.
        for m in &c.body {
            if let ast::ClassMember::Constructor(k) = m {
                let mut own = heads(&k.params);
                k.body.iter().for_each(|b| own.extend(direct(&b.stmts)));
                if names.iter().any(|n| own.contains(n)) {
                    return None;
                }
            }
        }
    }
    for m in &mut c.body {
        let (f, is_static, key) = match m {
            ast::ClassMember::Method(m) => {
                if let ast::PropName::Computed(k) = &m.key {
                    if !uses(&free(&*k.expr)).is_empty() {
                        return None;
                    }
                }
                (&mut m.function, m.is_static, super::objects::prop_name(&m.key))
            }
            ast::ClassMember::PrivateMethod(m) if !m.is_static => (&mut m.function, false, None),
            ast::ClassMember::ClassProp(p) if !p.is_static => continue,
            ast::ClassMember::PrivateProp(p) if !p.is_static => continue,
            ast::ClassMember::Constructor(_) => continue,
            m => {
                if !uses(&free(&*m)).is_empty() {
                    return None;
                }
                continue;
            }
        };
        let used = uses(&free(&**f));
        if used.is_empty() {
            continue;
        }
        if is_static {
            let mut own = Own::default();
            f.body.visit_with(&mut own);
            if own.0 || !key.is_some_and(|k| with.contains(&k)) {
                return None;
            }
            f.params.splice(0..0, env.iter().map(|n| ast::Param { span: f.span, decorators: Vec::new(), pat: typed_pat(class, n, f.span) }));
            continue;
        }
        // `m(x = k)`
        let given = |p: &ast::Param| !uses(&free(p)).is_empty();
        if f.params.iter().any(given) {
            let mut put = InDefaults { env, wrong: false };
            f.params.iter_mut().filter(|p| given(p)).for_each(|p| p.visit_mut_with(&mut put));
            if put.wrong {
                return None;
            }
        }
        let body = f.body.as_mut()?;
        body.stmts.splice(0..0, used.iter().map(|n| constant(n, ast::Expr::Member(private(n, span)), span)));
    }
    let own = c.body.iter_mut().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None });
    let extends = c.super_class.is_some();
    let parent_name = if let Some(ast::Expr::Ident(p)) = c.super_class.as_deref() { p.sym.to_string() } else { String::new() };
    match own {
        Some(k) => {
            let body = k.body.as_mut()?;
            let mut own = Own::default();
            k.params.visit_with(&mut own);
            // `this` is fine in the body.
            struct Arguments(bool);
            impl Visit for Arguments {
                fn visit_ident(&mut self, i: &ast::Ident) {
                    self.0 |= &*i.sym == "arguments";
                }
                fn visit_function(&mut self, _: &ast::Function) {}
            }
            let mut arguments = Arguments(false);
            body.visit_with(&mut arguments);
            if own.0 || arguments.0 {
                return None;
            }
            if extends {
                if !(WithSuper { parent: &parent_name, env: up, first, then }).put(&mut body.stmts) {
                    return None;
                }
            } else {
                body.stmts.splice(0..0, first.into_iter().chain(then));
            }
            k.params.splice(0..0, env.iter().map(|n| param(class, n, span)));
        }
        None => {
            let mut params: Vec<_> = env.iter().map(|n| param(class, n, span)).collect();
            let mut stmts = Vec::new();
            if extends {
                let mut args: Vec<_> = up.iter().map(|n| arg(learned(&parent_name, n, read(n, span), span))).collect();
                match parent {
                    // Those of TypeScript have types.
                    Some(_) if typescript && above.is_some() => {
                        for (i, p) in above.expect("just checked").params.iter().enumerate() {
                            let ast::ParamOrTsParamProp::Param(p) = p else { return None };
                            let name = ident(&format!("%a{i}"), span);
                            let (optional, ty) = match &p.pat {
                                ast::Pat::Ident(b) => (b.id.optional, b.type_ann.clone()?),
                                ast::Pat::Assign(a) => (true, a.left.as_ident()?.type_ann.clone()?),
                                _ => return None,
                            };
                            let id = ast::BindingIdent { id: ast::Ident { optional, ..name.clone() }, type_ann: Some(ty) };
                            params.push(ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(id) }));
                            args.push(arg(ast::Expr::Ident(name)));
                        }
                    }
                    // `extends Error`
                    Some(2) if typescript => {
                        let string = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsStringKeyword });
                        let options = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ident("ErrorOptions", span)), type_params: None });
                        for (i, t) in [string, options].into_iter().enumerate() {
                            let id = ast::Ident { optional: true, ..ident(&format!("%a{i}"), span) };
                            args.push(arg(ast::Expr::Ident(id.clone())));
                            let pat = ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(annotation(t, span)) });
                            params.push(ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat }));
                        }
                    }
                    None if typescript => return None,
                    Some(n) => {
                        for i in 0..n {
                            params.push(param(class, &format!("%a{i}"), span));
                            args.push(arg(read(&format!("%a{i}"), span)));
                        }
                    }
                    None => {
                        let pat = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(ident("%a", span).into())), type_ann: None });
                        params.push(ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat }));
                        args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(read("%a", span)) });
                    }
                }
                let call = ast::CallExpr { span, callee: ast::Callee::Super(ast::Super { span }), args, ..Default::default() };
                stmts.extend(first);
                stmts.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(call)) }));
            } else {
                stmts.extend(first);
            }
            stmts.append(&mut then);
            let body = Some(ast::FunctionBody { span, stmts, ..Default::default() });
            let key = ast::PropName::Ident(ast::IdentName::new("constructor".into(), span));
            c.body.push(ast::ClassMember::Constructor(ast::Constructor { span, key, params, body, ..Default::default() }));
        }
    }
    let fields = env.iter().map(|n| ast::ClassMember::PrivateProp(ast::PrivateProp { span, key: ast::PrivateName { span, name: n.as_str().into() }, type_ann: type_of(class, n, span), ..Default::default() }));
    c.body.splice(0..0, fields);
    let own = maker(span.lo.0, true);
    if env.contains(&own) {
        // `infer.rs` knows functions by where they start.
        let there = Span::new(span.lo + swc_common::BytePos(6), span.hi);
        let any = || Some(annotation(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }), span));
        for m in &mut c.body {
            if let ast::ClassMember::PrivateProp(p) = m {
                if *p.key.name == *own {
                    p.type_ann = any();
                }
            }
        }
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Member(private(&own, span)))) })], ..Default::default() };
        let key = ast::PropName::Ident(ast::IdentName::new(made_by(span.lo.0).into(), span));
        c.body.push(ast::ClassMember::Method(ast::ClassMethod { span, key, function: Box::new(ast::Function { span: there, body: Some(body), return_type: any(), ..Default::default() }), kind: ast::MethodKind::Method, ..Default::default() }));
    }
    Some(c)
}

/// `constructor(a) { ... arguments ... }` as
/// `constructor(...%all) { var a = %all[0]; ... %all ... }`, as the variables
/// become parameters, too.
fn listed(c: &mut ast::Class) {
    struct All(bool);
    impl VisitMut for All {
        fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
            if &*i.sym == "arguments" {
                i.sym = "%all".into();
                self.0 = true;
            }
        }
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    }
    let span = c.span;
    let Some(k) = c.body.iter_mut().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None }) else { return };
    let names: Option<Vec<ast::Ident>> = k.params.iter().map(|p| if let ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Ident(i), .. }) = p { Some(i.id.clone()) } else { None }).collect();
    let (Some(names), Some(body)) = (names, &mut k.body) else { return };
    let mut all = All(false);
    body.visit_mut_with(&mut all);
    if !all.0 {
        return;
    }
    let of = |i: usize| ast::MemberExpr { span, obj: Box::new(read("%all", span)), prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::library::number(i as f64, span)) }) };
    let first = names.into_iter().enumerate().map(|(i, n)| {
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(n.into()), init: Some(Box::new(ast::Expr::Member(of(i)))), definite: false };
        ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls: vec![d], ..Default::default() })))
    });
    body.stmts.splice(0..0, first);
    let rest = ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(ident("%all", span).into())), type_ann: None };
    k.params = vec![ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Rest(rest) })];
}

/// Gives the classes declared in `stmts` the variables that they use, and says
/// which (by their names in `stmts`). `needs` has those of the classes around,
/// and `tops` the classes of a TypeScript file. `javascript` is whether a file
/// of JavaScript has proxies.
pub(super) fn close(stmts: &mut Vec<ast::Stmt>, needs: &Needs, tops: &HashMap<String, ast::Class>, again: bool, javascript: Option<bool>) -> Needs {
    let (javascript, proxies) = (javascript.is_some(), javascript == Some(true));
    let mut asks = HashMap::new();
    let before = javascript.then(|| stmts.clone());
    if javascript {
        stmts.iter_mut().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(&mut c.class) } else { None }).for_each(|c| listed(c));
    }
    if again || javascript {
        let names: Vec<(String, u32)> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some((c.ident.sym.to_string(), c.class.span.lo.0)) } else { None }).collect();
        for (name, at) in names {
            let maker = maker(at, javascript);
            if javascript && is_value(stmts, &name, &HashSet::new()) {
                stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Prototype(&name, &maker, false)));
            }
            let mut asked = Asked { class: &name, maker: Some(&maker), by: javascript.then(|| made_by(at)), proxies, found: false };
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut asked));
            if asked.found {
                asks.insert(name, maker);
            }
        }
    }
    // A class can be a value only once another one is made, so the order can
    // matter. Where neither is possible, `instance_of` finds no maker, and
    // says so.
    let closed = close_all(stmts, needs, tops, &asks, javascript, false).or_else(|| close_all(stmts, needs, tops, &asks, javascript, true));
    match (closed, before) {
        (Some(closed), before) => {
            if let (true, Some(before)) = (closed.is_empty(), before) {
                *stmts = before;
            }
            closed
        }
        (None, Some(before)) => {
            *stmts = before;
            close_all(stmts, needs, tops, &HashMap::new(), false, false).unwrap_or_default()
        }
        (None, None) => Needs::new(),
    }
}

/// The same, where `x instanceof C` asks for the makers of the classes `asks`.
/// `None` if some class cannot get what it needs; `stmts` are as they were then.
fn close_all(stmts: &mut Vec<ast::Stmt>, needs: &Needs, tops: &HashMap<String, ast::Class>, asks: &HashMap<String, String>, javascript: bool, backwards: bool) -> Option<Needs> {
    let classes: Vec<ast::ClassDecl> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c.clone()) } else { None }).collect();
    let mut env: HashMap<String, (BTreeSet<String>, HashSet<String>)> = HashMap::new();
    for c in &classes {
        let names = free(c);
        let mut marked: BTreeSet<String> = names.iter().filter(|n| n.contains(MARK)).cloned().collect();
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            marked.extend(needs.get(&*p.sym).into_iter().flatten().cloned());
        }
        env.insert(c.ident.sym.to_string(), (marked, names));
    }
    // A class also needs what those that it uses need.
    let spread = |env: &mut HashMap<String, (BTreeSet<String>, HashSet<String>)>| loop {
        let before: usize = env.values().map(|e| e.0.len()).sum();
        let all: HashMap<String, BTreeSet<String>> = env.iter().map(|(n, e)| (n.clone(), e.0.clone())).collect();
        for (marked, names) in env.values_mut() {
            names.iter().filter_map(|n| all.get(n)).for_each(|e| marked.extend(e.iter().cloned()));
        }
        if env.values().map(|e| e.0.len()).sum::<usize>() == before {
            break;
        }
    };
    spread(&mut env);
    let mut makers = Vec::new();
    for c in &classes {
        let marked = &mut env.get_mut(&*c.ident.sym).expect("just put in").0;
        // The static members alone can use them.
        let statics = stmts.iter().any(|s| super::made_statics::of(s, &c.ident.sym).is_some());
        if asks.contains_key(&*c.ident.sym) || (javascript || statics || marked.iter().any(|n| n.contains(TYPED))) && is_value(stmts, &c.ident.sym, &HashSet::new()) || javascript && puts_by_key(stmts, &c.ident.sym) {
            let name = maker(c.class.span.lo.0, javascript);
            marked.insert(name.clone());
            makers.push(declared_maker(&name, javascript, c.class.span));
        }
    }
    if !makers.is_empty() {
        spread(&mut env);
    }
    let env: Needs = env.into_iter().filter(|(_, e)| !e.0.is_empty()).map(|(n, e)| (n, e.0.into_iter().collect())).collect();
    if env.is_empty() {
        return Some(env);
    }
    let mut with: HashMap<String, HashSet<String>> = HashMap::new();
    let mut new: HashMap<String, ast::Class> = HashMap::new();
    for c in classes.iter().filter(|c| env.contains_key(&*c.ident.sym)) {
        let name = c.ident.sym.to_string();
        let own = &env[&name];
        let statics = (c.class.body.iter()).filter_map(|m| match m {
            ast::ClassMember::Method(m) if m.is_static && m.kind == ast::MethodKind::Method => {
                let names = free(&*m.function);
                let needs = names.iter().any(|n| own.contains(n) || env.contains_key(n));
                needs.then(|| super::objects::prop_name(&m.key)).flatten()
            }
            _ => None,
        });
        with.insert(name, statics.collect());
    }
    // What a class makes comes first: it uses the variables, too.
    let mut out = makers;
    out.extend(stmts.iter().cloned());
    // In the order of the source, so that the same program always gives the same.
    let mut order: Vec<&String> = classes.iter().filter_map(|c| env.get_key_value(&*c.ident.sym)).map(|e| e.0).collect();
    if backwards {
        order.reverse();
    }
    for (name, own) in order.into_iter().map(|n| (n, &env[n])) {
        let mut values = Values { class: name, with: &with[name], found: false };
        out.iter().for_each(|s| s.visit_with(&mut values));
        // The class's own name is where it is declared.
        if values.found {
            if is_value(&out, name, &with[name]) {
                let class = &classes.iter().find(|c| *c.ident.sym == **name).expect("it is one of them").class;
                let params = match (takes(class), &class.super_class) {
                    _ if has_rest(class) => None,
                    (None, None) => Some(0),
                    (n, _) => n,
                };
                let typed = if own.iter().any(|n| n.contains(TYPED)) {
                    let mut all = tops.clone();
                    all.extend(classes.iter().map(|c| (c.ident.sym.to_string(), (*c.class).clone())));
                    // What is on the class itself is not on the function.
                    let on_class = class.body.iter().any(|m| matches!(m, ast::ClassMember::Method(ast::ClassMethod { is_static: true, .. }) | ast::ClassMember::ClassProp(ast::ClassProp { is_static: true, .. })));
                    let mut own = (**class).clone();
                    if let Some(t) = &mut own.type_params {
                        t.params.retain(|p| own_type(class, p));
                    }
                    match super::ctors::params(&all, &own) {
                        Some(p) if !on_class => Some(p),
                        _ => return None,
                    }
                } else {
                    None
                };
                let maker = maker(class.span.lo.0, javascript);
                if bind(&mut out, name, &with[name], params, typed, own.contains(&maker).then_some(&*maker)).is_none() {
                    return None;
                }
            }
        }
        out.iter_mut().for_each(|s| s.visit_mut_with(&mut Give { class: name, with: &with[name], env: own }));
    }
    for s in &out {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let name = c.ident.sym.to_string();
        let Some(own) = env.get(&name) else { continue };
        let parent = if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() { Some(p.sym.to_string()) } else { None };
        let up = parent.as_ref().and_then(|p| env.get(p).or_else(|| needs.get(p))).cloned().unwrap_or_default();
        // How many arguments the first constructor above takes.
        let (mut at, mut n, mut above) = (parent, None, None);
        for _ in 0..classes.len() + 1 {
            let Some(p) = &at else { break };
            let class = classes.iter().find(|c| *c.ident.sym == **p).map(|c| &*c.class).or_else(|| tops.get(p));
            let Some(c) = class else {
                n = p.ends_with("Error").then_some(2);
                break;
            };
            n = takes(c);
            above = c.body.iter().find_map(|m| m.as_constructor());
            at = if let Some(ast::Expr::Ident(p)) = c.super_class.as_deref() { Some(p.sym.to_string()) } else { None };
            if n.is_some() {
                break;
            }
            if at.is_none() {
                n = Some(0);
            }
        }
        let Some(c) = give(&name, &c.class, own, &up, n, above, &with[&name], javascript) else { return None };
        new.insert(name, c);
    }
    for s in &mut out {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            if let Some(n) = new.remove(&*c.ident.sym) {
                *c.class = n;
            }
        }
    }
    *stmts = out;
    Some(env)
}
