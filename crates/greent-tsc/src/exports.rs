//! Files of CommonJS that use their exports as an object: `exports` is passed
//! on, gets names in statements, or is spread. `exports` becomes a variable,
//! which is all that `require` gives. What is set once at the top level is
//! also exported by its name, so that `require("m").C` is still the class.
//!
//! ```js
//! exports = module.exports = {};     // let %exports = {};
//! exports.f = () => 1;               // const %f = () => 1; %exports.f = %f;
//! names.forEach((n) => { exports[n] = 1; });  // ... %exports[n] = 1 ...
//! ```

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::commonjs::{all_exports, exported, holds, is_name, is_undefined, own, settle, target};

/// The object, `exports` if `module.exports` can become something else, and
/// `module` if the file uses it as a value.
const ALL: &str = "%exports";
const FIRST: &str = "%own";
const MODULE: &str = "%module";

/// The `void 0` in `exports.a = exports.b = void 0`.
fn last(mut e: &ast::Expr) -> &ast::Expr {
    while let ast::Expr::Assign(a) = super::strip(e) {
        e = &a.right;
    }
    e
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

fn name(n: &str, span: Span) -> Box<ast::Expr> {
    Box::new(ast::Expr::Ident(ident(n, span)))
}

fn var(kind: ast::VarDeclKind, n: &str, value: Box<ast::Expr>, span: Span) -> ast::Stmt {
    let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ident(n, span).into()), init: Some(value), definite: false };
    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind, decls: vec![d], ..Default::default() })))
}

fn empty(span: Span) -> Box<ast::Expr> {
    Box::new(ast::Expr::Object(ast::ObjectLit { span, props: Vec::new() }))
}

/// How a file uses its exports.
#[derive(Default)]
struct Uses {
    /// How often each name is set.
    sets: HashMap<String, usize>,
    /// How often `module.exports` is set, and whether `exports` ever is.
    wholes: usize,
    renewed: bool,
    /// `exports` itself.
    plain: bool,
    /// `module` itself.
    module: bool,
}

impl Visit for Uses {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        let to = target(a);
        match &to {
            Some(t) if is_name(t, "exports") => self.renewed = true,
            Some(t) if all_exports(t) => self.wholes += 1,
            _ => {
                let mut value = &*a.right;
                while let ast::Expr::Assign(b) = value {
                    value = &b.right;
                }
                match to.as_ref().and_then(exported) {
                    Some(_) if is_undefined(value) => {}
                    Some(k) => *self.sets.entry(own(&k.sym).into()).or_default() += 1,
                    None => {}
                }
                a.left.visit_with(self);
            }
        }
        a.right.visit_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        let known = u.op == ast::UnaryOp::TypeOf && (is_name(&u.arg, "module") || all_exports(&u.arg));
        if !known {
            u.visit_children_with(self);
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if is_name(e, "exports") {
            self.plain = true;
        } else if is_name(e, "module") {
            self.module = true;
        } else if !all_exports(e) {
            e.visit_children_with(self);
        }
    }
    // `require.main === module`
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if !(is_name(&b.right, "module") && matches!(&*b.left, ast::Expr::Member(m) if is_name(&m.obj, "require"))) {
            b.right.visit_with(self);
        }
    }
}

/// Puts the variables in the place of `exports`, `module.exports` and
/// `module`.
struct Object {
    all: Box<ast::Expr>,
    first: Box<ast::Expr>,
}

impl VisitMut for Object {
    fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
        settle(&mut i.test, &holds);
        i.visit_mut_children_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if matches!(&*i.sym, "exports" | "module") {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(i.clone())) });
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        let span = a.span;
        if target(a).as_ref().is_some_and(all_exports) {
            // `exports = module.exports = value`
            while let ast::Expr::Assign(b) = &mut *a.right {
                if !target(b).as_ref().is_some_and(all_exports) {
                    break;
                }
                a.right = std::mem::replace(&mut b.right, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
            }
            a.left = match &*self.all {
                ast::Expr::Member(m) => ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m.clone())),
                _ => ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(ALL, span).into())),
            };
            a.right.visit_mut_with(self);
            return;
        }
        a.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => settle(&mut b.left, &holds),
            ast::Expr::Cond(c) => settle(&mut c.test, &holds),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && (is_name(&u.arg, "module") || all_exports(&u.arg)) => {
                *e = super::records::text("object", u.span);
                return;
            }
            ast::Expr::Bin(b) if is_name(&b.right, "module") && matches!(&*b.left, ast::Expr::Member(m) if is_name(&m.obj, "require")) => return,
            _ => {}
        }
        if is_name(e, "exports") {
            *e = (*self.first).clone();
        } else if all_exports(e) {
            *e = (*self.all).clone();
        } else if is_name(e, "module") {
            *e = *name(MODULE, e.span());
        } else {
            e.visit_mut_children_with(self);
        }
    }
}

/// The statements with variables for the exports, and the exports: the names
/// of variables, and those they are exported with.
pub(super) fn rewrite(stmts: Vec<ast::Stmt>, declared: &HashSet<String>) -> (Vec<ast::Stmt>, Vec<(String, String)>) {
    // `if (typeof module !== "undefined") { ... }`
    let mut flat = Vec::new();
    for s in stmts {
        match s {
            ast::Stmt::If(i) if holds(&i.test) => match *i.cons {
                ast::Stmt::Block(b) if !b.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(_))) => flat.extend(b.stmts),
                s => flat.push(s),
            },
            s => flat.push(s),
        }
    }
    let mut uses = Uses::default();
    flat.visit_with(&mut uses);
    let fixed: HashSet<String> = flat
        .iter()
        .filter_map(|s| match s {
            ast::Stmt::Decl(ast::Decl::Class(c)) => Some(c.ident.sym.to_string()),
            ast::Stmt::Decl(ast::Decl::Fn(f)) => Some(f.ident.sym.to_string()),
            _ => None,
        })
        .collect();
    let span = Span::default();
    let whole = |s: &ast::Stmt| match s {
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Assign(a) if target(a).as_ref().is_some_and(all_exports)),
        _ => false,
    };
    // Nothing is exported before all of the exports are set.
    let about = |s: &ast::Stmt| {
        let mut u = Uses::default();
        if !matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_))) {
            s.visit_with(&mut u);
        }
        u.plain || u.renewed || u.wholes > 0 || !u.sets.is_empty()
    };
    let start = flat.iter().position(about).filter(|i| whole(&flat[*i]) && uses.wholes + usize::from(uses.renewed) <= 2);
    let once = uses.wholes <= 1;
    let names = (uses.wholes == 0 && !uses.renewed) || (once && start.is_some());
    let split = uses.wholes > 0 && !uses.renewed && uses.plain;

    let member = ast::MemberExpr { span, obj: name(MODULE, span), prop: ast::MemberProp::Ident(ast::IdentName::new("exports".into(), span)) };
    let all = if uses.module { Box::new(ast::Expr::Member(member)) } else { name(ALL, span) };
    let first = if split { name(FIRST, span) } else { all.clone() };
    let mut object = Object { all: all.clone(), first };
    let mut out = Vec::new();
    let mut exports = Vec::new();
    if uses.module {
        let key = ast::PropName::Ident(ast::IdentName::new("exports".into(), span));
        let p = ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: empty(span) })));
        out.push(var(ast::VarDeclKind::Const, MODULE, Box::new(ast::Expr::Object(ast::ObjectLit { span, props: vec![p] })), span));
    } else if start.is_none() || split {
        out.push(var(ast::VarDeclKind::Let, ALL, empty(span), span));
    }
    if split {
        out.push(var(ast::VarDeclKind::Const, FIRST, all.clone(), span));
    }
    for (i, mut s) in flat.into_iter().enumerate() {
        let ast::Stmt::Expr(e) = &mut s else {
            s.visit_mut_with(&mut object);
            out.push(s);
            continue;
        };
        if names && Some(i) == start {
            if let ast::Expr::Assign(a) = &*e.expr {
                let mut value = &*a.right;
                while let ast::Expr::Assign(b) = value {
                    value = &b.right;
                }
                if let ast::Expr::Object(o) = value {
                    for p in &o.props {
                        let ast::PropOrSpread::Prop(p) = p else { continue };
                        let (k, i) = match &**p {
                            ast::Prop::Shorthand(i) => (i.sym.to_string(), i),
                            ast::Prop::KeyValue(ast::KeyValueProp { key, value }) => match (super::objects::prop_name(key), &**value) {
                                (Some(k), ast::Expr::Ident(i)) => (k, i),
                                _ => continue,
                            },
                            _ => continue,
                        };
                        if fixed.contains(&*i.sym) && !uses.sets.contains_key(own(&k)) {
                            exports.push((i.sym.to_string(), own(&k).to_string()));
                        }
                    }
                }
            }
        }
        // `exports.a = value`
        if let ast::Expr::Assign(a) = &mut *e.expr {
            if let Some(k) = target(a).as_ref().and_then(exported).map(|k| own(&k.sym).to_string()) {
                if names && uses.sets.get(&k) == Some(&1) && !is_undefined(last(&a.right)) && k != "__esModule" {
                    let local = match &*a.right {
                        ast::Expr::Ident(i) if fixed.contains(&*i.sym) => i.sym.to_string(),
                        _ => {
                            let local = format!("%{k}");
                            let mut value = std::mem::replace(&mut a.right, name(&local, a.span));
                            value.visit_mut_with(&mut object);
                            match *value {
                                ast::Expr::Class(c) => out.push(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident(&local, a.span), declare: false, class: c.class }))),
                                value => out.push(var(ast::VarDeclKind::Const, &local, Box::new(value), a.span)),
                            }
                            local
                        }
                    };
                    if !exports.iter().any(|(_, e)| *e == k) {
                        exports.push((local, k));
                    }
                }
            }
        }
        s.visit_mut_with(&mut object);
        if let (true, false, false, ast::Stmt::Expr(e)) = (Some(i) == start, uses.module, split, &mut s) {
            if let ast::Expr::Assign(a) = &mut *e.expr {
                let value = std::mem::replace(&mut a.right, name(ALL, span));
                s = var(ast::VarDeclKind::Let, ALL, value, e.span);
            }
        }
        out.push(s);
    }
    let shown = if uses.module {
        out.push(var(ast::VarDeclKind::Const, ALL, all, span));
        ALL
    } else {
        ALL
    };
    debug_assert!(!declared.contains(shown));
    exports.push((shown.into(), "default".into()));
    (out, exports)
}
