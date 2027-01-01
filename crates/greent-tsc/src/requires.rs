//! Forms of CommonJS that are written in another way first:
//!
//! - `var load = require; load("./a")` as `require("./a")`, which hides the
//!   call from tools that collect files. What the name holds is not needed.
//! - `Object.defineProperty(exports, "a", { value: b })` as `exports.a = b`.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::commonjs::{all_exports, is_name};

/// The names that are given `require`, and those that are more than that.
#[derive(Default)]
struct Names {
    given: HashSet<String>,
    others: HashSet<String>,
    declared: HashMap<String, usize>,
}

impl Visit for Names {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let ast::Pat::Ident(i) = &d.name {
            *self.declared.entry(i.id.sym.to_string()).or_default() += 1;
            match d.init.as_deref() {
                Some(e) if is_name(e, "require") => drop(self.given.insert(i.id.sym.to_string())),
                Some(e) => {
                    self.others.insert(i.id.sym.to_string());
                    e.visit_with(self);
                }
                None => {}
            }
            return;
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let (Some(i), true, true) = (a.left.as_ident(), a.op == ast::AssignOp::Assign, is_name(&a.right, "require")) {
            self.given.insert(i.id.sym.to_string());
            return;
        }
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // A call of it is what is wanted.
        if !matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) {
            c.callee.visit_with(self);
        }
        c.args.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.others.insert(i.sym.to_string());
    }
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.others.insert(b.id.sym.to_string());
    }
}

struct Forms {
    names: HashSet<String>,
}

impl Forms {
    fn is(&self, i: &ast::Ident) -> bool {
        self.names.contains(&*i.sym)
    }
}

impl VisitMut for Forms {
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if matches!(&d.name, ast::Pat::Ident(i) if self.is(&i.id)) {
            d.init = None;
        }
        d.visit_mut_children_with(self);
    }
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        if v.kind == ast::VarDeclKind::Const && v.decls.iter().any(|d| d.init.is_none()) {
            v.kind = ast::VarDeclKind::Let;
        }
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if let ast::Callee::Expr(f) = &mut c.callee {
            if let ast::Expr::Ident(i) = &mut **f {
                if self.is(i) {
                    i.sym = "require".into();
                }
            }
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        if matches!(e, ast::Expr::Assign(a) if a.left.as_ident().is_some_and(|i| self.is(&i.id))) {
            *e = super::records::ident("undefined", span);
            return;
        }
        let ast::Expr::Call(c) = e else { return };
        let [to, name, about] = &c.args[..] else { return };
        let (ast::Expr::Lit(ast::Lit::Str(name)), ast::Expr::Object(o)) = (&*name.expr, &*about.expr) else { return };
        if !super::is_member(&c.callee, "Object", "defineProperty") || !all_exports(&to.expr) || &*name.value.to_string_lossy() == "__esModule" {
            return;
        }
        let part = |p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Prop(p) => match &**p {
                ast::Prop::KeyValue(kv) => Some((super::objects::prop_name(&kv.key)?, Some(kv.value.clone()))),
                ast::Prop::Shorthand(i) => Some((i.sym.to_string(), Some(Box::new(ast::Expr::Ident(i.clone()))))),
                p => p.as_method().and_then(|m| Some((super::objects::prop_name(&m.key)?, None))),
            },
            ast::PropOrSpread::Spread(_) => None,
        };
        let Some(parts) = o.props.iter().map(part).collect::<Option<Vec<_>>>() else { return };
        if parts.iter().any(|p| !matches!(&*p.0, "value" | "enumerable" | "writable" | "configurable")) {
            return;
        }
        let Some(value) = parts.into_iter().find(|p| p.0 == "value").and_then(|p| p.1) else { return };
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.value.to_string_lossy().as_ref().into(), name.span));
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { span, obj: to.expr.clone(), prop }));
        *e = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value });
    }
}

/// `declared` has the names of the file, of which `require` is none.
pub(super) fn rewrite(stmts: &mut Vec<ast::Stmt>) {
    let mut names = Names::default();
    stmts.visit_with(&mut names);
    let Names { given, others, declared } = names;
    let names = given.into_iter().filter(|n| !others.contains(n) && declared.get(n) == Some(&1)).collect();
    stmts.visit_mut_with(&mut Forms { names });
}

/// How often each name is declared.
#[derive(Default)]
struct Declared(HashMap<String, usize>);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.0.entry(b.id.sym.to_string()).or_default() += 1;
    }
    // `x = 1` declares nothing.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
            t.visit_children_with(self);
        }
    }
}

/// The names that get a value after they are declared. One that is declared
/// twice is left out: it can be the other that gets it.
pub(super) fn changed(stmts: &Vec<ast::Stmt>) -> HashSet<String> {
    let mut declared = Declared::default();
    stmts.visit_with(&mut declared);
    super::captures::assigned(stmts).into_iter().filter(|n| declared.0.get(n) == Some(&1)).collect()
}

/// `var events = require("node:events")` in a function, as a constant of the
/// file: the modules of Node do nothing when they are loaded, and bundlers put
/// each module of a program in a function. `known` tells those of Node.
pub(super) fn outside(m: &mut ast::Module, known: &dyn Fn(&str) -> bool) {
    struct Outside<'k> {
        known: &'k dyn Fn(&str) -> bool,
        /// Whether a function around has a `require` of its own.
        hidden: bool,
        found: Vec<ast::Stmt>,
    }
    impl Outside<'_> {
        fn body(&mut self, params: std::collections::HashSet<String>, body: &mut ast::FunctionBody) {
            let one = |d: &ast::VarDeclarator| match (d.name.as_ident(), d.init.as_deref().map(super::strip)) {
                (Some(_), Some(ast::Expr::Call(c))) => {
                    let of = matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("require"));
                    of && matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str().is_some_and(self.known)))
                }
                _ => false,
            };
            if !body.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(one))) {
                return;
            }
            let mut stored = super::symbols::Stored::default();
            body.stmts.visit_with(&mut stored);
            let mut names = Vec::new();
            let mut found = Vec::new();
            for s in &mut body.stmts {
                let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
                for mut d in std::mem::take(&mut v.decls) {
                    let name = d.name.as_ident().map(|i| i.id.sym.to_string()).unwrap_or_default();
                    if !one(&d) || params.contains(&name) || !stored.once(&name) {
                        v.decls.push(d);
                        continue;
                    }
                    let new = format!("{name}%out{}", d.span.lo.0);
                    if let ast::Pat::Ident(i) = &mut d.name {
                        i.id.sym = new.as_str().into();
                    }
                    found.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))));
                    names.push((name, new));
                }
            }
            if names.is_empty() {
                return;
            }
            self.found.extend(found);
            body.stmts.retain(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.is_empty()));
            let mut rename = super::nested::Global::all(names.iter().map(|(a, b)| (&**a, &**b)));
            body.stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut rename));
        }
        fn within(&mut self, params: std::collections::HashSet<String>, body: Option<&mut ast::FunctionBody>, visit: impl FnOnce(&mut Self)) {
            let own = params.contains("require") || body.as_ref().is_some_and(|b| super::nested::direct(b.stmts.iter()).contains("require"));
            let old = self.hidden;
            self.hidden |= own;
            if let (false, Some(b)) = (self.hidden, body) {
                self.body(params, b);
            }
            visit(self);
            self.hidden = old;
        }
    }
    impl VisitMut for Outside<'_> {
        fn visit_mut_function(&mut self, f: &mut ast::Function) {
            let params = super::nested::heads(&f.params);
            let mut body = f.body.take();
            self.within(params, body.as_mut(), |_| {});
            f.body = body;
            let own = super::nested::heads(&f.params);
            self.within(own, None, |v| f.visit_mut_children_with(v));
        }
        fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
            let params = super::nested::heads(&f.params);
            if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
                self.within(params.clone(), Some(b), |_| {});
            }
            self.within(params, None, |v| f.visit_mut_children_with(v));
        }
    }
    let hidden = super::nested::direct(m.body.iter().filter_map(|i| i.as_stmt())).contains("require");
    if hidden || m.body.iter().any(|i| i.is_module_decl()) {
        return;
    }
    let mut out = Outside { known, hidden: false, found: Vec::new() };
    m.visit_mut_with(&mut out);
    // After `"use strict"`.
    let at = m.body.iter().position(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))))).unwrap_or(m.body.len());
    m.body.splice(at..at, out.found.into_iter().map(ast::ModuleItem::Stmt));
}
