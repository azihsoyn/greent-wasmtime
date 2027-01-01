//! Stores in a `const`, or in the name that a class has inside itself, in
//! JavaScript. They throw when they run:
//!
//! ```js
//! const c = 1;
//! c = f(); // f runs, then a TypeError
//! ```
//!
//! So do those in the name that a function expression has inside itself, but
//! only in strict code: elsewhere they do nothing.

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Variable,
    Constant,
    /// The name of a function in itself.
    Itself,
}
use Kind::{Constant, Itself, Variable};

/// The names of a scope.
type Names = HashMap<String, Kind>;

/// All names that are constants somewhere, and all that something stores in.
#[derive(Default)]
struct Found {
    constants: HashSet<String>,
    stored: HashSet<String>,
}

/// The names that a pattern stores in or binds.
#[derive(Default)]
struct Targets(Vec<String>);

impl Visit for Targets {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.push(i.id.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.push(p.key.id.sym.to_string());
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.0.push(i.sym.to_string());
        }
    }
    fn visit_assign_pat(&mut self, p: &ast::AssignPat) {
        p.left.visit_with(self);
    }
    fn visit_prop_name(&mut self, _: &ast::PropName) {}
}

fn names(p: &impl VisitWith<Targets>) -> Vec<String> {
    let mut found = Targets::default();
    p.visit_with(&mut found);
    found.0
}

impl Visit for Found {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Const {
            v.decls.iter().for_each(|d| self.constants.extend(names(&d.name)));
        }
        v.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.constants.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.constants.extend(f.ident.iter().map(|i| i.sym.to_string()));
        f.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        self.constants.extend(c.ident.iter().map(|i| i.sym.to_string()));
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.stored.extend(names(&a.left));
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.stored.extend(names(&u.arg));
        u.visit_children_with(self);
    }
    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if let ast::ForHead::Pat(p) = h {
            self.stored.extend(names(p));
        }
        h.visit_children_with(self);
    }
}

/// `var`s and functions of a function, but not those of functions inside.
struct Hoisted<'n>(&'n mut Names);

impl Visit for Hoisted<'_> {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            v.decls.iter().for_each(|d| self.0.extend(names(&d.name).into_iter().map(|n| (n, Variable))));
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn declared(d: &ast::Decl, to: &mut Names) {
    match d {
        ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Var => v.decls.iter().for_each(|d| to.extend(names(&d.name).into_iter().map(|n| (n, if v.kind == ast::VarDeclKind::Const { Constant } else { Variable })))),
        ast::Decl::Class(c) => _ = to.insert(c.ident.sym.to_string(), Variable),
        ast::Decl::Fn(f) => _ = to.insert(f.ident.sym.to_string(), Variable),
        _ => {}
    }
}

fn block<'s>(stmts: impl Iterator<Item = &'s ast::Stmt>) -> Names {
    let mut own = Names::new();
    stmts.filter_map(|s| s.as_decl()).for_each(|d| declared(d, &mut own));
    own
}

struct Stores {
    scopes: Vec<Names>,
    strict: bool,
}

impl Stores {
    fn kind(&self, name: &str) -> Kind {
        self.scopes.iter().rev().find_map(|s| s.get(name)).copied().unwrap_or(Variable)
    }
    fn is_constant(&self, name: &str) -> bool {
        self.kind(name) == Constant || self.strict && self.kind(name) == Itself
    }
    fn within(&mut self, own: Names, f: impl FnOnce(&mut Self)) {
        self.scopes.push(own);
        f(self);
        self.scopes.pop();
    }
    fn body<'p>(&self, params: impl Iterator<Item = &'p ast::Pat>, stmts: &[ast::Stmt]) -> Names {
        let mut own: Names = params.flat_map(names).map(|n| (n, Variable)).collect();
        stmts.iter().for_each(|s| s.visit_with(&mut Hoisted(&mut own)));
        own.extend(block(stmts.iter()));
        own
    }
}

fn throws(span: Span) -> ast::Expr {
    super::this::call("__constant", Vec::new(), span)
}

/// Something to store in that throws.
fn target(span: Span) -> Box<ast::Expr> {
    let prop = ast::MemberProp::Ident(ast::IdentName::new("x".into(), span));
    Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(throws(span)), prop }))
}

impl VisitMut for Stores {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let own = self.body(f.params.iter().map(|p| &p.pat), f.body.as_ref().map_or(&[][..], |b| &b.stmts));
        self.within(own, |s| f.visit_mut_children_with(s));
    }
    fn visit_mut_constructor(&mut self, k: &mut ast::Constructor) {
        let params = k.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&p.pat) } else { None });
        let own = self.body(params, k.body.as_ref().map_or(&[][..], |b| &b.stmts));
        self.within(own, |s| k.visit_mut_children_with(s));
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let stmts = if let ast::ArrowFunctionBody::FunctionBody(b) = &*f.body { &b.stmts[..] } else { &[] };
        let own = self.body(f.params.iter(), stmts);
        self.within(own, |s| f.visit_mut_children_with(s));
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        let own = f.ident.iter().map(|i| (i.sym.to_string(), Itself)).collect();
        self.within(own, |s| f.visit_mut_children_with(s));
    }
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        self.within(Names::from([(c.ident.sym.to_string(), Constant)]), |s| c.class.visit_mut_with(s));
    }
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        let own = c.ident.iter().map(|i| (i.sym.to_string(), Constant)).collect();
        self.within(own, |s| c.class.visit_mut_with(s));
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.within(block(b.stmts.iter()), |s| b.visit_mut_children_with(s));
    }
    fn visit_mut_switch_stmt(&mut self, w: &mut ast::SwitchStmt) {
        self.within(block(w.cases.iter().flat_map(|c| &c.cons)), |s| w.visit_mut_children_with(s));
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        let own = c.param.iter().flat_map(names).map(|n| (n, Variable)).collect();
        self.within(own, |s| c.visit_mut_children_with(s));
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        let mut own = Names::new();
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            declared(&ast::Decl::Var(v.clone()), &mut own);
        }
        self.within(own, |s| f.visit_mut_children_with(s));
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        self.within(head(&f.left), |s| f.visit_mut_children_with(s));
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        self.within(head(&f.left), |s| f.visit_mut_children_with(s));
    }

    fn visit_mut_for_head(&mut self, h: &mut ast::ForHead) {
        match h {
            ast::ForHead::Pat(p) => p.visit_mut_with(&mut Pattern(self)),
            h => h.visit_mut_children_with(self),
        }
    }
    fn visit_mut_assign_target_pat(&mut self, p: &mut ast::AssignTargetPat) {
        p.visit_mut_children_with(&mut Pattern(self));
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        match e {
            // It keeps its value, and the store has that of the right side.
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && !self.strict && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if self.kind(&i.id.sym) == Itself) => {
                *e = ast::Expr::Paren(ast::ParenExpr { span: a.span, expr: a.right.clone() });
            }
            ast::Expr::Update(u) if matches!(super::strip(&u.arg), ast::Expr::Ident(i) if self.is_constant(&i.sym)) => *e = throws(u.span),
            ast::Expr::Assign(a) => {
                let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left else { return };
                if !self.is_constant(&i.id.sym) {
                    return;
                }
                let (span, name) = (a.span, ast::Expr::Ident(i.id.clone()));
                let throw = ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![a.right.clone(), Box::new(throws(span))] });
                let only_if = match a.op {
                    ast::AssignOp::AndAssign => ast::BinaryOp::LogicalAnd,
                    ast::AssignOp::OrAssign => ast::BinaryOp::LogicalOr,
                    ast::AssignOp::NullishAssign => ast::BinaryOp::NullishCoalescing,
                    _ => return *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(throw) }),
                };
                *e = ast::Expr::Bin(ast::BinExpr { span, op: only_if, left: Box::new(name), right: Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(throw) })) });
            }
            _ => {}
        }
    }
}

fn head(h: &ast::ForHead) -> Names {
    let mut own = Names::new();
    if let ast::ForHead::VarDecl(v) = h {
        declared(&ast::Decl::Var(v.clone()), &mut own);
    }
    own
}

/// The names in a pattern that stores.
struct Pattern<'s>(&'s mut Stores);

impl VisitMut for Pattern<'_> {
    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        match p {
            ast::Pat::Ident(i) if self.0.is_constant(&i.id.sym) => *p = ast::Pat::Expr(target(i.id.span)),
            p => p.visit_mut_children_with(self),
        }
    }
    fn visit_mut_object_pat_prop(&mut self, p: &mut ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            if self.0.is_constant(&a.key.id.sym) {
                let key = ast::PropName::Ident(ast::IdentName::new(a.key.id.sym.clone(), a.span));
                *p = ast::ObjectPatProp::KeyValue(ast::KeyValuePatProp { key, value: Box::new(ast::Pat::Expr(target(a.span))) });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_with(self.0);
    }
}

/// How often each name is declared, and the constants whose values are texts
/// that are known.
#[derive(Default)]
struct Texts {
    declared: HashMap<String, usize>,
    known: HashMap<String, String>,
    /// Those of them that are strings.
    strings: HashSet<String>,
}

impl Visit for Texts {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.declared.entry(i.id.sym.to_string()).or_default() += 1;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        *self.declared.entry(p.key.id.sym.to_string()).or_default() += 1;
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.declared.entry(f.ident.sym.to_string()).or_default() += 1;
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.declared.entry(c.ident.sym.to_string()).or_default() += 1;
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        f.ident.iter().for_each(|i| *self.declared.entry(i.sym.to_string()).or_default() += 1);
        f.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        c.ident.iter().for_each(|i| *self.declared.entry(i.sym.to_string()).or_default() += 1);
        c.visit_children_with(self);
    }
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        v.visit_children_with(self);
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            if let (ast::Pat::Ident(i), Some(text)) = (&d.name, d.init.as_deref().and_then(|e| self.text(e))) {
                if d.init.as_deref().is_some_and(|e| self.is_text(e)) {
                    self.strings.insert(i.id.sym.to_string());
                }
                self.known.insert(i.id.sym.to_string(), text);
            }
        }
    }
}

impl Texts {
    /// The text that `e` is as the name of a property.
    fn text(&self, e: &ast::Expr) -> Option<String> {
        match super::strip(e) {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.as_str()?.to_string()),
            ast::Expr::Lit(ast::Lit::Num(n)) if n.value.fract() == 0.0 && (0.0..1e15).contains(&n.value) => Some(format!("{}", n.value)),
            ast::Expr::Ident(i) => self.known.get(&*i.sym).cloned(),
            // Not the sum of two numbers.
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add && (self.is_text(&b.left) || self.is_text(&b.right)) => Some(self.text(&b.left)? + &self.text(&b.right)?),
            ast::Expr::Tpl(t) => {
                let mut out = String::new();
                for (i, q) in t.quasis.iter().enumerate() {
                    out.push_str(q.cooked.as_ref()?.as_str()?);
                    if let Some(e) = t.exprs.get(i) {
                        out.push_str(&self.text(e)?);
                    }
                }
                Some(out)
            }
            _ => None,
        }
    }
    fn is_text(&self, e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_) => true,
            ast::Expr::Ident(i) => self.strings.contains(&*i.sym),
            ast::Expr::Bin(b) => b.op == ast::BinaryOp::Add && (self.is_text(&b.left) || self.is_text(&b.right)),
            _ => false,
        }
    }
}

/// `class A { [NAME]() {} }` whose name is known: as `class A { name() {} }`.
struct Named(Texts);

impl VisitMut for Named {
    fn visit_mut_class_member(&mut self, m: &mut ast::ClassMember) {
        m.visit_mut_children_with(self);
        let key = match m {
            ast::ClassMember::Method(m) => &mut m.key,
            ast::ClassMember::ClassProp(p) => &mut p.key,
            _ => return,
        };
        let ast::PropName::Computed(c) = key else { return };
        let Some(text) = self.0.text(&c.expr) else { return };
        // These two would mean something else.
        if matches!(&*text, "constructor" | "prototype" | "__proto__") {
            return;
        }
        *key = if ast::Ident::verify_symbol(&text).is_ok() {
            ast::PropName::Ident(ast::IdentName::new(text.into(), c.span))
        } else {
            ast::PropName::Str(ast::Str { span: c.span, value: text.into(), raw: None })
        };
    }
}

#[derive(Default)]
struct Computed(bool);

impl Visit for Computed {
    fn visit_class_member(&mut self, m: &ast::ClassMember) {
        self.0 |= matches!(m, ast::ClassMember::Method(ast::ClassMethod { key: ast::PropName::Computed(_), .. }) | ast::ClassMember::ClassProp(ast::ClassProp { key: ast::PropName::Computed(_), .. }));
        m.visit_children_with(self);
    }
}

/// `(() => typeof Symbol === "function" && Symbol.observable || "@@observable")()`
/// and the like, which packages name members with, as what it gives.
struct Symbolic {
    /// What the constants of the file say about globals:
    /// `const doIter = global._NO_ITERATORS_ !== "1"`.
    holds: HashSet<String>,
}

/// `global._NO_ITERATORS_ !== "1"`, where the names of the kind are for the
/// one who runs the program: nothing sets them here.
fn unset_global(e: &ast::Expr) -> bool {
    let ast::Expr::Bin(b) = super::strip(e) else { return false };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(&b.left) else { return false };
    b.op == ast::BinaryOp::NotEqEq && b.right.is_lit() && (obj.is_ident_ref_to("global") || obj.is_ident_ref_to("globalThis")) && p.sym.starts_with('_')
}

impl Symbolic {
    /// What `e` gives, of which only this is known: `Some(None)` for
    /// `undefined`, and a part of `e` otherwise.
    fn value<'e>(&self, e: &'e ast::Expr) -> Option<Option<&'e ast::Expr>> {
        let e = super::strip(e);
        match e {
            ast::Expr::Lit(ast::Lit::Str(s)) => (!s.value.is_empty()).then_some(Some(e)),
            ast::Expr::Member(m) if m.obj.is_ident_ref_to("Symbol") => match &m.prop {
                ast::MemberProp::Ident(p) if &*p.sym == "observable" => Some(None),
                ast::MemberProp::Ident(p) if matches!(&*p.sym, "iterator" | "asyncIterator" | "toStringTag" | "toPrimitive" | "hasInstance") => Some(Some(e)),
                _ => None,
            },
            ast::Expr::Bin(b) => match b.op {
                ast::BinaryOp::LogicalAnd if self.holds(&b.left) => self.value(&b.right),
                ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing => match self.value(&b.left)? {
                    None => self.value(&b.right),
                    left => Some(left),
                },
                _ => None,
            },
            ast::Expr::Cond(c) if self.holds(&c.test) => self.value(&c.cons),
            ast::Expr::Call(c) if c.args.is_empty() => {
                let ast::Callee::Expr(f) = &c.callee else { return None };
                let body = match super::strip(f) {
                    ast::Expr::Arrow(a) if a.params.is_empty() && !a.is_async => match &*a.body {
                        ast::ArrowFunctionBody::Expr(e) => return self.value(e),
                        ast::ArrowFunctionBody::FunctionBody(b) => &b.stmts,
                    },
                    ast::Expr::Fn(f) if f.function.params.is_empty() && !f.function.is_async && !f.function.is_generator => &f.function.body.as_ref()?.stmts,
                    _ => return None,
                };
                match &body[..] {
                    [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] => self.value(e),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    /// `typeof Symbol === "function"`, also with `Symbol.x` after it.
    fn holds(&self, e: &ast::Expr) -> bool {
        if matches!(super::strip(e), ast::Expr::Ident(i) if self.holds.contains(&*i.sym)) {
            return true;
        }
        let ast::Expr::Bin(b) = super::strip(e) else { return matches!(self.value(e), Some(Some(_))) };
        match b.op {
            ast::BinaryOp::LogicalAnd => self.holds(&b.left) && self.holds(&b.right),
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => [(&b.left, &b.right), (&b.right, &b.left)].iter().any(|(of, is)| {
                matches!(super::strip(of), ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && u.arg.is_ident_ref_to("Symbol")) && matches!(super::strip(is), ast::Expr::Lit(ast::Lit::Str(s)) if &*s.value.to_string_lossy() == "function")
            }),
            ast::BinaryOp::NotEqEq => unset_global(e),
            _ => false,
        }
    }
    fn settle(&self, e: &mut Box<ast::Expr>) {
        if matches!(super::strip(e), ast::Expr::Bin(_) | ast::Expr::Call(_) | ast::Expr::Cond(_)) {
            if let Some(Some(v)) = self.value(e) {
                *e = Box::new(v.clone());
            }
        }
    }
}

impl VisitMut for Symbolic {
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        d.init.iter_mut().for_each(|e| self.settle(e));
    }
    fn visit_mut_computed_prop_name(&mut self, c: &mut ast::ComputedPropName) {
        c.visit_mut_children_with(self);
        self.settle(&mut c.expr);
    }
}

/// Whether something is stored in `Symbol.observable`, or `Symbol` is another.
struct Observable(bool);

impl Visit for Observable {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.0 |= matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if m.obj.is_ident_ref_to("Symbol"));
        a.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0 |= &*i.id.sym == "Symbol";
    }
}

fn names_of_members(m: &mut ast::Module) {
    let mut computed = Computed::default();
    m.visit_with(&mut computed);
    if !computed.0 {
        return;
    }
    let mut observable = Observable(false);
    m.visit_with(&mut observable);
    if !observable.0 {
        let consts = m.body.iter().filter_map(|i| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i { Some(v) } else { None }).filter(|v| v.kind == ast::VarDeclKind::Const);
        let holds = consts.flat_map(|v| &v.decls).filter(|d| d.init.as_deref().is_some_and(unset_global)).filter_map(|d| Some(d.name.as_ident()?.id.sym.to_string())).collect();
        m.visit_mut_with(&mut Symbolic { holds });
    }
    let mut texts = Texts::default();
    m.visit_with(&mut texts);
    let declared = std::mem::take(&mut texts.declared);
    texts.known.retain(|n, _| declared.get(n) == Some(&1));
    m.visit_mut_with(&mut Named(texts));
}

pub(super) fn rewrite(m: &mut ast::Module, strict: bool) {
    names_of_members(m);
    let mut found = Found::default();
    m.visit_with(&mut found);
    if found.constants.is_disjoint(&found.stored) {
        return;
    }
    let mut own = Names::new();
    m.body.iter().for_each(|i| i.visit_with(&mut Hoisted(&mut own)));
    for i in &m.body {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => declared(d, &mut own),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => declared(&e.decl, &mut own),
            // What is imported cannot be stored in; `modules.rs` says so.
            _ => {}
        }
    }
    m.visit_mut_children_with(&mut Stores { scopes: vec![own], strict });
}
