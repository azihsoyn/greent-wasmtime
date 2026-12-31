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
