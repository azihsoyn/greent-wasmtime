//! What stores in an object that `Object.freeze`, `seal` or
//! `preventExtensions` was called with.
//!
//! ```js
//! o.a = v;      // (__mayPut(o, "a", true), o.a = v)
//! delete o.a;   // (__mayDrop(o, "a", true), delete o.a)
//! xs.push(v);   // (__mayChange(xs, "push", 1), xs.push(v))
//! ```
//!
//! These throw where V8 does. Code that is not strict goes on without
//! storing, for which the statement becomes a condition; where the value of
//! such an expression is used, the program ends with a message instead.
//!
//! Only programs that fix an object ask, and only for types of which one can
//! be fixed (`may_be_fixed`).

use std::collections::HashSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{ident, text};
use super::{strip, Compiler, Func, Ty, R};

/// Whether these fix an object, and whether that is one in its constructor.
#[derive(Default)]
pub(super) struct Fixes {
    pub(super) any: bool,
    this: bool,
    /// The names that have a setter.
    setters: HashSet<String>,
    /// The classes, which are not values everywhere, and what else is fixed
    /// by its name.
    classes: HashSet<String>,
    names: HashSet<String>,
}

const FIXES: [&str; 3] = ["freeze", "seal", "preventExtensions"];

impl Visit for Fixes {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let fixes = FIXES.iter().any(|n| super::is_member(&c.callee, "Object", n));
        if !fixes {
            return c.visit_children_with(self);
        }
        c.args.visit_with(self);
        if let (true, [x, ..]) = (fixes, &c.args[..]) {
            // Nothing else has a literal without parts, or a prototype.
            let nothing = match strip(&x.expr) {
                ast::Expr::Lit(_) => true,
                ast::Expr::Member(m) => matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"),
                _ => false,
            };
            self.any |= !nothing;
            self.this |= strip(&x.expr).is_this();
            if let ast::Expr::Ident(i) = strip(&x.expr) {
                self.names.insert(i.sym.to_string());
            }
        }
    }
    /// `[1, 2].forEach(Object.freeze)`
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        m.visit_children_with(self);
        let of = matches!(strip(&m.obj), ast::Expr::Ident(i) if matches!(&*i.sym, "Object" | "Reflect"));
        self.any |= of && match &m.prop {
            ast::MemberProp::Ident(p) => FIXES.contains(&&*p.sym),
            // `Object[name](x)`
            ast::MemberProp::Computed(k) => !matches!(strip(&k.expr), ast::Expr::Lit(ast::Lit::Str(s)) if !s.value.as_str().is_some_and(|s| FIXES.contains(&s))),
            _ => false,
        };
    }
    /// `const { freeze } = Object;`
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.visit_children_with(self);
        let of = d.init.as_deref().is_some_and(|e| matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "Object"));
        self.any |= of && d.name.is_object();
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.classes.insert(c.ident.sym.to_string());
        c.class.visit_with(self);
    }
    fn visit_ts_enum_decl(&mut self, e: &ast::TsEnumDecl) {
        self.classes.insert(e.id.sym.to_string());
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        // As `desugar.rs` writes them.
        self.setters.extend(super::objects::prop_name(&m.key).and_then(|k| Some(k.strip_prefix("set.")?.to_string())));
        m.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        if m.kind == ast::MethodKind::Setter {
            self.setters.extend(super::objects::prop_name(&m.key));
        }
        m.visit_children_with(self);
    }
    fn visit_setter_prop(&mut self, p: &ast::SetterProp) {
        self.setters.extend(super::objects::prop_name(&p.key));
        p.visit_children_with(self);
    }
}

struct Stores<'a> {
    strict: bool,
    /// Whether the code is that of a constructor whose object nobody fixes.
    making: bool,
    fixes: &'a Fixes,
    /// Whether the file at this place is strict.
    is_strict: &'a dyn Fn(Span) -> bool,
}

/// Whether to evaluate `e` twice does and costs nothing.
fn simple(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Ident(_) | ast::Expr::This(_) => true,
        ast::Expr::Member(m) => simple(&m.obj) && match &m.prop {
            ast::MemberProp::Ident(_) => true,
            ast::MemberProp::Computed(c) => simple_key(&c.expr),
            ast::MemberProp::PrivateName(_) => true,
        },
        _ => false,
    }
}

fn simple_key(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Lit(_) => true,
        ast::Expr::Bin(b) => simple_key(&b.left) && simple_key(&b.right),
        e => simple(e),
    }
}

/// Whether `e` surely makes a new object or list.
fn fresh(e: &ast::Expr) -> bool {
    const LISTS: [&str; 18] = [
        "concat", "entries", "filter", "flat", "flatMap", "from", "getOwnPropertyNames", "keys", "map", "match", "of", "slice", "splice", "split", "toReversed", "toSorted", "toSpliced", "values",
    ];
    match super::desugar::uncast(e) {
        ast::Expr::Array(_) | ast::Expr::New(_) | ast::Expr::Object(_) | ast::Expr::Lit(_) | ast::Expr::Tpl(_) => true,
        // It is asked itself.
        ast::Expr::Call(c) => match &c.callee {
            ast::Callee::Expr(f) => match strip(f) {
                ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => LISTS.contains(&&*p.sym) || CHANGES.contains(&&*p.sym),
                ast::Expr::Ident(i) => i.sym.starts_with("__"),
                _ => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// What a statement stores in.
fn receiver(e: &mut ast::Expr) -> Option<&mut Box<ast::Expr>> {
    match e {
        ast::Expr::Paren(p) => receiver(&mut p.expr),
        ast::Expr::Assign(a) => match &mut a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if !m.prop.is_private_name() => Some(&mut m.obj),
            _ => None,
        },
        ast::Expr::Update(u) => match &mut *u.arg {
            ast::Expr::Member(m) if !m.prop.is_private_name() => Some(&mut m.obj),
            _ => None,
        },
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Delete => match &mut *u.arg {
            ast::Expr::Member(m) => Some(&mut m.obj),
            _ => None,
        },
        ast::Expr::Call(c) => match &mut c.callee {
            ast::Callee::Expr(f) => match &mut **f {
                ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if CHANGES.contains(&&*p.sym)) => Some(&mut m.obj),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// The key of a member as a value, or `None` if it would run twice.
fn key(p: &ast::MemberProp, span: Span) -> Option<ast::Expr> {
    match p {
        ast::MemberProp::Ident(i) => Some(text(&i.sym, span)),
        ast::MemberProp::Computed(c) if simple_key(&c.expr) => Some((*c.expr).clone()),
        ast::MemberProp::Computed(_) => Some(ident("undefined", span)),
        ast::MemberProp::PrivateName(_) => None,
    }
}

fn flag(value: bool, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value }))
}

const CHANGES: &[&str] = &["push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"];

impl Stores<'_> {
    fn ask(&self, name: &str, m: &ast::MemberExpr, strict: bool) -> Option<ast::Expr> {
        if !simple(&m.obj) || (self.making && strip(&m.obj).is_this()) {
            return None;
        }
        // The compiler's own.
        if matches!(strip(&m.obj), ast::Expr::Ident(i) if i.sym.starts_with("__") || (i.sym.contains('%') && !i.sym.starts_with("%fixed") && &*i.sym != "%this")) {
            return None;
        }
        let class = |e: &ast::Expr| matches!(strip(e), ast::Expr::Ident(i) if self.fixes.classes.contains(&*i.sym) && !self.fixes.names.contains(&*i.sym));
        if class(&m.obj) || matches!(strip(&m.obj), ast::Expr::Member(o) if class(&o.obj) && matches!(&o.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) {
            return None;
        }
        let k = key(&m.prop, m.span)?;
        let sets = matches!(strip(&k), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str().is_some_and(|s| self.fixes.setters.contains(s)));
        let mut args = vec![(*m.obj).clone(), k, flag(strict, m.span)];
        if name == "__mayPut" {
            args.push(flag(sets, m.span));
        }
        Some(super::this::call(name, args, m.span))
    }

    /// The question for `e`, if it stores.
    fn question(&self, e: &ast::Expr, strict: bool) -> Option<ast::Expr> {
        match e {
            ast::Expr::Assign(a) => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.ask("__mayPut", m, strict),
                // `[o.a] = x`
                ast::AssignTarget::Pat(p) => {
                    let mut targets = Targets::default();
                    p.visit_with(&mut targets);
                    let all: Vec<Box<ast::Expr>> = targets.0.iter().filter_map(|m| self.ask("__mayPut", m, true)).map(Box::new).collect();
                    (!all.is_empty()).then(|| ast::Expr::Seq(ast::SeqExpr { span: a.span, exprs: all }))
                }
                _ => None,
            },
            ast::Expr::Update(u) => match strip(&u.arg) {
                ast::Expr::Member(m) => self.ask("__mayPut", m, strict),
                _ => None,
            },
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Delete => match strip(&u.arg) {
                ast::Expr::Member(m) => self.ask("__mayDrop", m, strict),
                _ => None,
            },
            ast::Expr::Call(c) => self.method(c),
            _ => None,
        }
    }

    fn method(&self, c: &ast::CallExpr) -> Option<ast::Expr> {
        let ast::Callee::Expr(f) = &c.callee else { return None };
        let ast::Expr::Member(m) = strip(f) else { return None };
        // `xs[name](...)`
        if let ast::MemberProp::Computed(k) = &m.prop {
            let of = match strip(&m.obj) {
                ast::Expr::Ident(i) => !i.sym.starts_with("__") && !i.sym.contains('%') && &*i.sym != "console" && !(i.sym.starts_with(|c: char| c.is_uppercase()) && (&*i.sym == "JSON" || i.sym.contains(|c: char| c.is_lowercase()))),
                e => simple(e),
            };
            if !of || !simple_key(&k.expr) || matches!(strip(&k.expr), ast::Expr::Lit(ast::Lit::Num(_))) {
                return None;
            }
            let count = c.args.iter().map(|a| if a.spread.is_some() { 0.5 } else { 1.0 }).sum();
            return Some(super::this::call("__mayCall", vec![(*m.obj).clone(), (*k.expr).clone(), super::library::number(count, c.span)], c.span));
        }
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        let count = || super::library::number(c.args.iter().map(|a| if a.spread.is_some() { 0.5 } else { 1.0 }).sum(), c.span);
        if CHANGES.contains(&&*p.sym) {
            if !simple(&m.obj) {
                return None;
            }
            let least = if &*p.sym == "splice" { match &c.args[..] {
                [_] => 0.0,
                [_, n, ..] => match strip(&n.expr) {
                    // Whether something goes, and how much comes.
                    ast::Expr::Lit(ast::Lit::Num(n)) => c.args.len() as f64 - 2.0 - n.value,
                    _ => -1.0,
                },
                [] => 0.0,
            } } else { 0.0 };
            let args = vec![(*m.obj).clone(), text(&p.sym, c.span), count(), super::library::number(least, c.span)];
            return Some(super::this::call("__mayChange", args, c.span));
        }
        if !matches!(strip(&m.obj), ast::Expr::Ident(i) if &*i.sym == "Object") {
            return None;
        }
        match (&*p.sym, &c.args[..]) {
            ("assign", [to, from @ ..]) if simple(&to.expr) && from.iter().all(|x| x.spread.is_none() && (simple(&x.expr) || strip(&x.expr).is_object())) => {
                let one = |x: &ast::ExprOrSpread| match strip(&x.expr) {
                    // Its values run once.
                    ast::Expr::Object(o) => {
                        let names = o.props.iter().map(|p| match p {
                            ast::PropOrSpread::Prop(p) => match &**p {
                                ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                                ast::Prop::KeyValue(p) => super::objects::prop_name(&p.key),
                                ast::Prop::Method(p) => super::objects::prop_name(&p.key),
                                _ => None,
                            },
                            _ => None,
                        });
                        let first = names.flatten().next().map_or_else(|| ident("undefined", c.span), |n| text(&n, c.span));
                        super::this::call("__mayPut", vec![(*to.expr).clone(), first, flag(true, c.span), flag(false, c.span)], c.span)
                    }
                    e => super::this::call("__mayAssign", vec![(*to.expr).clone(), e.clone()], c.span),
                };
                let empty = |x: &&ast::ExprOrSpread| !matches!(strip(&x.expr), ast::Expr::Object(o) if o.props.is_empty());
                let all: Vec<Box<ast::Expr>> = from.iter().filter(empty).map(|x| Box::new(one(x))).collect();
                (!all.is_empty()).then(|| ast::Expr::Seq(ast::SeqExpr { span: c.span, exprs: all }))
            }
            ("defineProperty", [to, k, _]) if simple(&to.expr) && simple_key(&k.expr) => Some(super::this::call("__mayDefine", vec![(*to.expr).clone(), (*k.expr).clone()], c.span)),
            ("setPrototypeOf", [to, _]) if simple(&to.expr) => Some(super::this::call("__mayGetPrototype", vec![(*to.expr).clone()], c.span)),
            _ => None,
        }
    }

    /// `f().push(x)` as `__toChange(f(), "push", 1).push(x)`, where the value
    /// is used: what `f` gives has no name to ask about.
    fn receive(&self, e: &mut ast::Expr) {
        let span = e.span();
        let (name, more) = match &*e {
            ast::Expr::Call(c) => {
                let ast::Callee::Expr(f) = &c.callee else { return };
                let ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
                let count = c.args.iter().map(|a| if a.spread.is_some() { 0.5 } else { 1.0 }).sum();
                ("__toChange", vec![text(&p.sym, span), super::library::number(count, span)])
            }
            ast::Expr::Assign(ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) => match key(&m.prop, span) {
                Some(k) => ("__toPut", vec![k, flag(self.strict, span)]),
                None => return,
            },
            ast::Expr::Update(u) => match strip(&u.arg) {
                ast::Expr::Member(m) => match key(&m.prop, span) {
                    Some(k) => ("__toPut", vec![k, flag(self.strict, span)]),
                    None => return,
                },
                _ => return,
            },
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Delete => match strip(&u.arg) {
                ast::Expr::Member(m) => match key(&m.prop, span) {
                    Some(k) => ("__toDrop", vec![k, flag(self.strict, span)]),
                    None => return,
                },
                _ => return,
            },
            _ => return,
        };
        let Some(of) = receiver(e).filter(|of| !simple(of) && !fresh(of)) else { return };
        let mut args = vec![(**of).clone()];
        args.extend(more);
        **of = super::this::call(name, args, span);
    }

    fn function(&mut self, body: Option<&[ast::Stmt]>, at: Span, making: bool, f: impl FnOnce(&mut Self)) {
        let before = (self.strict, self.making);
        let says = body.is_some_and(|b| b.iter().map_while(|s| s.as_expr()?.expr.as_lit()?.as_str()).any(|s| s.value == *"use strict"));
        self.strict |= says || (self.is_strict)(at);
        self.making = making;
        f(self);
        (self.strict, self.making) = before;
    }
}

impl VisitMut for Stores<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let body = f.body.as_ref().map(|b| b.stmts.clone().into_iter().take(3).collect::<Vec<_>>());
        self.function(body.as_deref(), f.span, false, |me| f.visit_mut_children_with(me));
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let making = self.making;
        self.function(None, a.span, making, |me| a.visit_mut_children_with(me));
    }
    fn visit_mut_constructor(&mut self, k: &mut ast::Constructor) {
        let making = !self.fixes.this;
        self.function(None, k.span, making, |me| k.visit_mut_children_with(me));
    }
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        let span = s.span();
        let before = self.strict;
        self.strict |= (self.is_strict)(span);
        let strict = self.strict;
        // `f().a = v;` as `const x = f(); x.a = v;`
        let mut first = None;
        if let ast::Stmt::Expr(e) = s {
            if let Some(of) = receiver(&mut e.expr).filter(|of| !simple(of)) {
                let name = ast::Ident::new_no_ctxt(format!("%fixed{}", span.lo.0).into(), Span::new(of.span().lo, of.span().lo));
                let init = Some(std::mem::replace(of, Box::new(ast::Expr::Ident(name.clone()))));
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(name.into()), init, definite: false };
                first = Some(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))));
            }
        }
        if let Some(mut first) = first {
            first.visit_mut_children_with(self);
            self.visit_mut_stmt(s);
            let does = std::mem::replace(s, ast::Stmt::Empty(ast::EmptyStmt { span }));
            *s = ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![first, does], ..Default::default() });
            self.strict = before;
            return;
        }
        if let ast::Stmt::Expr(e) = s {
            let e = &mut e.expr;
            if let Some(q) = self.question(strip(e), strict) {
                e.visit_mut_children_with(self);
                let does = std::mem::replace(s, ast::Stmt::Empty(ast::EmptyStmt { span }));
                let method = matches!(&does, ast::Stmt::Expr(e) if strip(&e.expr).is_call());
                *s = if strict || method {
                    let asks = ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(q) });
                    ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![asks, does], ..Default::default() })
                } else {
                    // What is not stored still runs.
                    let ast::Stmt::Expr(e) = &does else { unreachable!() };
                    let alt = match strip(&e.expr) {
                        ast::Expr::Assign(a) if !matches!(strip(&a.right), ast::Expr::Lit(_) | ast::Expr::Ident(_) | ast::Expr::Fn(_) | ast::Expr::Arrow(_)) => {
                            let mut has = HasFunction(false);
                            a.right.visit_with(&mut has);
                            if has.0 {
                                let no = super::this::call("__notStored", vec![], span);
                                Some(Box::new(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(no) })))
                            } else {
                                Some(Box::new(ast::Stmt::Expr(ast::ExprStmt { span, expr: a.right.clone() })))
                            }
                        }
                        _ => None,
                    };
                    ast::Stmt::If(ast::IfStmt { span, test: Box::new(q), cons: Box::new(does), alt })
                };
                self.strict = before;
                return;
            }
        }
        s.visit_mut_children_with(self);
        self.strict = before;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Call(c) = e {
            let name = [("set", "__mayPut", 3), ("deleteProperty", "__mayDrop", 2)].iter().find(|(n, _, args)| super::is_member(&c.callee, "Reflect", n) && c.args.len() == *args);
            if let Some((_, ask, _)) = name.filter(|_| simple(&c.args[0].expr) && simple_key(&c.args[1].expr)) {
                let span = c.span;
                let mut args = vec![(*c.args[0].expr).clone(), (*c.args[1].expr).clone(), flag(false, span)];
                if *ask == "__mayPut" {
                    args.push(flag(!self.fixes.setters.is_empty(), span));
                }
                let q = super::this::call(ask, args, span);
                e.visit_mut_children_with(self);
                let does = std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span }));
                let both = ast::BinExpr { span, op: ast::BinaryOp::LogicalAnd, left: Box::new(q), right: Box::new(does) };
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Bin(both)) });
                return;
            }
        }
        let q = self.question(e, self.strict);
        e.visit_mut_children_with(self);
        let Some(q) = q else { return self.receive(e) };
        let span = e.span();
        let method = e.is_call();
        let q = if self.strict || method {
            q
        } else {
            let no = super::this::call("__notStored", vec![], span);
            ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: Box::new(q), right: Box::new(no) })
        };
        let does = std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span }));
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(q), Box::new(does)] })) });
    }
    /// The target of a store, or what `delete` takes, stays.
    fn visit_mut_assign_target(&mut self, t: &mut ast::AssignTarget) {
        t.visit_mut_children_with(self);
    }
}

/// The members that a pattern stores in.
#[derive(Default)]
struct Targets(Vec<ast::MemberExpr>);

impl Visit for Targets {
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = strip(e) {
                self.0.push(m.clone());
            }
            return;
        }
        p.visit_children_with(self);
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

struct HasFunction(bool);

impl Visit for HasFunction {
    fn visit_function(&mut self, _: &ast::Function) {
        self.0 = true;
    }
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {
        self.0 = true;
    }
    fn visit_class(&mut self, _: &ast::Class) {
        self.0 = true;
    }
}

pub(super) fn rewrite(stmts: &mut Vec<ast::Stmt>, fixes: &Fixes, is_strict: &dyn Fn(Span) -> bool) {
    stmts.visit_mut_with(&mut Stores { strict: false, making: false, fixes, is_strict });
}

/// Whether a file says that all of it is strict.
pub(super) fn strict(m: &ast::Module) -> bool {
    super::hoist::strict(m) || m.body.iter().any(|i| i.is_module_decl())
}

/// Whether it is one of the functions that ask if an object can be changed.
pub(super) fn asks(name: &str) -> bool {
    matches!(name, "__mayPut" | "__mayDrop" | "__mayChange" | "__mayCall" | "__mayAssign" | "__mayDefine" | "__mayGetPrototype")
}

/// `__numbered(x)`
fn numbered(x: &ast::ExprOrSpread, span: Span) -> ast::CallExpr {
    match super::this::call("__numbered", vec![(*x.expr).clone()], span) {
        ast::Expr::Call(c) => c,
        _ => unreachable!(),
    }
}

/// What `Spec::fixed` has for an object of any type.
const ANY: &str = "?";
const OBJECT: &str = "{}";
/// For an object literal that is written where it is fixed: no instance of a
/// class can be it.
const LITERAL: &str = "{l}";
const ARRAY: &str = "[]";

impl Compiler<'_> {
    /// `Object.freeze(x)` with an `x` of this type.
    pub(super) fn fixes(&mut self, x: &ast::Expr, ty: Ty) {
        let name = match ty {
            Ty::Int | Ty::Num | Ty::Bool | Ty::Str | Ty::Undef | Ty::Null | Ty::Void => return,
            Ty::Obj(c) if self.classes[c].object.is_none() => self.classes[c].name.clone(),
            Ty::Obj(_) if strip(super::desugar::uncast(x)).is_object() => LITERAL.into(),
            Ty::Obj(_) => OBJECT.into(),
            Ty::Arr(_) => ARRAY.into(),
            _ => ANY.into(),
        };
        self.spec.fixed.insert(name);
    }

    /// Whether an object of this type can be one of those.
    fn may_be_fixed(&self, ty: Ty) -> bool {
        let fixed = &self.spec.fixed;
        if fixed.is_empty() || fixed.contains(ANY) {
            return !fixed.is_empty() && !matches!(ty, Ty::Int | Ty::Num | Ty::Bool | Ty::Str);
        }
        let above = |mut c: usize, name: &str| loop {
            if self.classes[c].name == name {
                return true;
            }
            match self.classes[c].parent {
                Some(p) => c = p,
                None => return false,
            }
        };
        match ty {
            Ty::Int | Ty::Num | Ty::Bool | Ty::Str => false,
            Ty::Arr(_) => fixed.contains(ARRAY),
            Ty::Obj(c) if self.classes[c].object.is_none() => {
                let own = &self.classes[c].name;
                fixed.contains(OBJECT) || fixed.iter().any(|f| above(c, f) || self.classes.iter().position(|k| k.name == *f).is_some_and(|k| above(k, own)))
            }
            Ty::Obj(_) => fixed.iter().any(|f| f != ARRAY),
            _ => true,
        }
    }

    /// `__mayPut(x, ...)` and the others, if `x` can surely be changed.
    pub(super) fn surely_free(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let (ast::Callee::Expr(f), [x, ..]) = (&c.callee, &c.args[..]) else { return Ok(None) };
        let ast::Expr::Ident(i) = &**f else { return Ok(None) };
        // These give what they are asked about.
        if matches!(&*i.sym, "__toChange" | "__toPut" | "__toDrop") {
            let ty = self.type_aside(func, &x.expr)?;
            return if self.may_be_fixed(ty) { Ok(None) } else { self.expr(func, &x.expr).map(Some) };
        }
        if !asks(&i.sym) {
            return Ok(None);
        }
        let ty = self.type_aside(func, &x.expr)?;
        if self.may_be_fixed(ty) {
            if self.making_method {
                return Ok(None);
            }
            // The question itself does not change the object.
            self.making_method = true;
            // An object that never was a key is not fixed.
            let r = (|| {
                if matches!(ty, Ty::Obj(_)) && self.spec.identity && !self.is_bigint(ty) {
                    self.expr(func, &x.expr)?;
                    func.emit("call $numbered_obj");
                } else {
                    self.view_call(func, &numbered(x, c.span), "__numbered")?;
                }
                func.emit("if (result i32)");
                self.call(func, c)?;
                func.emit("else\ni32.const 1\nend");
                Ok(Ty::Bool)
            })();
            self.making_method = false;
            return r.map(Some);
        }
        func.emit("i32.const 1");
        Ok(Some(Ty::Bool))
    }
}
