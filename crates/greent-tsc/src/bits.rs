//! Local variables that only bitwise operators read, as the state of a hash
//! often is. Only the low 32 bits of such a variable matter, so what is
//! stored in it can be made an int32: `c = c >>> 1` becomes
//! `c = c >>> 1 | 0`, and the variable an i32 instead of an f64.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{bitwise, strip, to_int32};

/// What becomes of the value of an expression.
#[derive(Clone, Default, PartialEq)]
enum To {
    #[default]
    Any,
    Nothing,
    Bits,
    /// It is stored in this variable.
    Var(String),
}

#[derive(Default)]
struct Uses {
    to: To,
    declared: HashMap<String, usize>,
    /// Variables that something else than a bitwise operator reads.
    other: HashSet<String>,
    /// Which variables are stored in which.
    into: Vec<(String, String)>,
}

/// All names in some code.
struct Names<'a>(&'a mut HashSet<String>);

impl Visit for Names<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
}

/// The operator of `op`, if it is bitwise.
fn bitwise_assign(op: ast::AssignOp) -> Option<ast::BinaryOp> {
    op.to_update().filter(|op| bitwise(*op))
}

fn target(a: &ast::AssignExpr) -> Option<&ast::Ident> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => Some(&i.id),
        _ => None,
    }
}

fn is_imul(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Call(c) if super::is_member(&c.callee, "Math", "imul"))
}

/// Whether `e` is surely a number.
fn number(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Num(_)) | ast::Expr::Ident(_) => true,
        ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Tilde | ast::UnaryOp::Minus) && number(&u.arg),
        ast::Expr::Bin(b) => bitwise(b.op),
        ast::Expr::Cond(c) => number(&c.cons) && number(&c.alt),
        e => is_imul(e),
    }
}

/// Whether `e`, of which `number` holds, is an int32 as it is.
fn int32(e: &ast::Expr, vars: &HashSet<String>) -> bool {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Num(n)) => f64::from(to_int32(n.value)) == n.value,
        ast::Expr::Ident(i) => vars.contains(&*i.sym),
        ast::Expr::Unary(u) => u.op == ast::UnaryOp::Tilde || matches!(strip(&u.arg), ast::Expr::Lit(ast::Lit::Num(n)) if n.value != 0.0 && f64::from(to_int32(n.value)) == n.value),
        ast::Expr::Bin(b) => b.op != ast::BinaryOp::ZeroFillRShift,
        ast::Expr::Cond(c) => int32(&c.cons, vars) && int32(&c.alt, vars),
        _ => true,
    }
}

impl Uses {
    fn read(&mut self, name: &str, to: To) {
        match to {
            To::Any => _ = self.other.insert(name.into()),
            To::Nothing | To::Bits => {}
            To::Var(v) => self.into.push((name.into(), v)),
        }
    }

    fn walk(&mut self, e: &ast::Expr, to: To) {
        self.to = to;
        e.visit_with(self);
        self.to = To::Any;
    }

    /// The variables that can be int32s.
    fn found(mut self) -> HashSet<String> {
        loop {
            let before = self.other.len();
            // Both or neither: what is stored must be known to be a number.
            for (from, to) in &self.into {
                let out = |n: &String| self.other.contains(n) || self.declared.get(n) != Some(&1);
                if out(from) || out(to) {
                    self.other.extend([from.clone(), to.clone()]);
                }
            }
            if self.other.len() == before {
                break;
            }
        }
        self.declared.into_iter().filter(|(n, times)| *times == 1 && !self.other.contains(n)).map(|(n, _)| n).collect()
    }
}

impl Visit for Uses {
    fn visit_function(&mut self, f: &ast::Function) {
        f.visit_with(&mut Names(&mut self.other));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        f.visit_with(&mut Names(&mut self.other));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        c.visit_with(&mut Names(&mut self.other));
    }
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        // It can have getters and setters.
        o.visit_with(&mut Names(&mut self.other));
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.other.insert(i.sym.to_string());
    }
    fn visit_expr_stmt(&mut self, s: &ast::ExprStmt) {
        self.walk(&s.expr, To::Nothing);
    }
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        f.init.visit_with(self);
        f.test.visit_with(self);
        if let Some(e) = &f.update {
            self.walk(e, To::Nothing);
        }
        f.body.visit_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) else { return d.visit_children_with(self) };
        let name = i.id.sym.to_string();
        *self.declared.entry(name.clone()).or_default() += 1;
        let typed = i.type_ann.as_ref().is_none_or(|t| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword));
        if !typed || !number(init) {
            self.other.insert(name.clone());
        }
        self.walk(init, To::Var(name));
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        let to = std::mem::take(&mut self.to);
        match e {
            ast::Expr::Paren(p) => self.walk(&p.expr, to),
            ast::Expr::Ident(i) => self.read(&i.sym, to),
            ast::Expr::Bin(b) if bitwise(b.op) => {
                self.walk(&b.left, To::Bits);
                self.walk(&b.right, To::Bits);
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde => self.walk(&u.arg, To::Bits),
            ast::Expr::Cond(c) => {
                self.walk(&c.test, To::Any);
                self.walk(&c.cons, to.clone());
                self.walk(&c.alt, to);
            }
            ast::Expr::Assign(a) if target(a).is_some() => {
                let name = target(a).expect("just checked").sym.to_string();
                self.read(&name, to);
                if a.op == ast::AssignOp::Assign {
                    if !number(&a.right) {
                        self.other.insert(name.clone());
                    }
                    self.walk(&a.right, To::Var(name));
                } else if bitwise_assign(a.op).is_some() {
                    self.walk(&a.right, To::Bits);
                } else {
                    self.other.insert(name);
                    self.walk(&a.right, To::Any);
                }
            }
            e => e.visit_children_with(self),
        }
    }
}

/// Makes what is stored in these variables int32s.
struct Store(HashSet<String>);

impl Store {
    fn or_zero(&self, e: &mut Box<ast::Expr>) {
        if int32(e, &self.0) {
            return;
        }
        let span = e.span();
        let zero = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None })));
        let left = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: e.clone() }));
        **e = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::BitOr, left, right: zero });
    }
}

impl VisitMut for Store {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &mut d.init) {
            if self.0.contains(&*i.id.sym) {
                self.or_zero(init);
            }
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        let Some(name) = target(a).filter(|i| self.0.contains(&*i.sym)).cloned() else { return };
        if a.op == ast::AssignOp::ZeroFillRShiftAssign {
            a.op = ast::AssignOp::Assign;
            a.right = Box::new(ast::Expr::Bin(ast::BinExpr { span: a.span, op: ast::BinaryOp::ZeroFillRShift, left: Box::new(ast::Expr::Ident(name)), right: a.right.clone() }));
        }
        if a.op == ast::AssignOp::Assign {
            self.or_zero(&mut a.right);
        }
    }
}

/// Rewrites the functions of a program without BigInts.
pub(super) struct Functions;

impl VisitMut for Functions {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let Some(body) = &mut f.body else { return };
        let mut uses = Uses::default();
        f.params.iter().for_each(|p| p.visit_with(&mut Names(&mut uses.other)));
        body.stmts.visit_with(&mut uses);
        let found = uses.found();
        if !found.is_empty() {
            body.stmts.visit_mut_with(&mut Store(found));
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        let ast::ArrowFunctionBody::FunctionBody(body) = &mut *f.body else { return };
        let mut uses = Uses::default();
        f.params.iter().for_each(|p| p.visit_with(&mut Names(&mut uses.other)));
        body.stmts.visit_with(&mut uses);
        let found = uses.found();
        if !found.is_empty() {
            body.stmts.visit_mut_with(&mut Store(found));
        }
    }
}
