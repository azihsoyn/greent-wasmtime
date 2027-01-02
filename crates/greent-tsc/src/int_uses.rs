//! Variables of functions that are only read as int32s: as the operands of
//! `|`, `&`, `^`, `~` and shifts, and as arguments of `Math.imul`. Those
//! turn any number into an int32 first, so the variable can hold that int32
//! from the start, and needs no conversion at each read:
//!
//!     function next(x: number) { for (…) x = (Math.imul(x, 5) + 1) | 0; … }
//!
//! becomes
//!
//!     function next(x%n: number) { let x = x%n | 0; for (…) … }
//!
//! Only for what is surely a number, in TypeScript files: a `bigint` is no
//! int32, and the conversion of an object can run code.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, SyntaxContext, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_mut_type, noop_visit_type, Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

#[derive(Default)]
struct Var {
    bound: u32,
    /// Read or changed in another way.
    other: bool,
    written: bool,
    in_loop: bool,
}

/// What one function does with its variables.
#[derive(Default)]
struct Uses {
    vars: HashMap<String, Var>,
    /// In how many functions inside of it.
    inside: u32,
    loops: u32,
    arguments: bool,
}

fn takes_int32s(op: ast::BinaryOp) -> bool {
    use ast::BinaryOp::{BitAnd, BitOr, BitXor, LShift, RShift, ZeroFillRShift};
    matches!(op, BitAnd | BitOr | BitXor | LShift | RShift | ZeroFillRShift)
}

fn is_imul(c: &ast::CallExpr) -> bool {
    super::is_member(&c.callee, "Math", "imul") && c.args.iter().all(|a| a.spread.is_none())
}

/// Whether `e` gives an int32 as it is.
fn is_int32(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Bin(b) => takes_int32s(b.op) && b.op != ast::BinaryOp::ZeroFillRShift,
        ast::Expr::Unary(u) => u.op == ast::UnaryOp::Tilde,
        ast::Expr::Call(c) => is_imul(c),
        _ => false,
    }
}

impl Uses {
    fn var(&mut self, name: &str) -> &mut Var {
        self.vars.entry(name.to_string()).or_default()
    }

    fn other(&mut self, name: &str) {
        self.arguments |= name == "arguments";
        self.var(name).other = true;
    }

    /// `e`, which is read as an int32.
    fn int32(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Ident(i) if self.inside == 0 => {
                let looped = self.loops > 0;
                self.var(&i.sym).in_loop |= looped;
            }
            e => e.visit_with(self),
        }
    }

    /// `e`, whose value nobody reads.
    fn effect(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Seq(s) => s.exprs.iter().for_each(|e| self.effect(e)),
            ast::Expr::Assign(a) => self.assign(a, true),
            e => e.visit_with(self),
        }
    }

    fn assign(&mut self, a: &ast::AssignExpr, alone: bool) {
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(x)) = &a.left else {
            a.left.visit_with(self);
            a.right.visit_with(self);
            return;
        };
        let bits = a.op.to_update().is_some_and(takes_int32s);
        // `x >>>= 1` gives what may be no int32.
        let gives = bits && a.op != ast::AssignOp::ZeroFillRShiftAssign;
        if self.inside > 0 || !(alone && (bits || a.op == ast::AssignOp::Assign) || gives) {
            self.other(&x.id.sym);
        } else {
            self.var(&x.id.sym).written = true;
        }
        if bits { self.int32(&a.right) } else { a.right.visit_with(self) }
    }

    fn looped(&mut self, f: impl FnOnce(&mut Self)) {
        self.loops += 1;
        f(self);
        self.loops -= 1;
    }

    fn function(&mut self, f: impl FnOnce(&mut Self)) {
        self.inside += 1;
        f(self);
        self.inside -= 1;
    }
}

impl Visit for Uses {
    noop_visit_type!();

    fn visit_ident(&mut self, i: &ast::Ident) {
        self.other(&i.sym);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.var(&i.id.sym).bound += 1;
    }
    fn visit_assign_target_pat(&mut self, p: &ast::AssignTargetPat) {
        for id in stored_names(p) {
            self.other(&id);
        }
        p.visit_children_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Bin(b) if takes_int32s(b.op) => {
                self.int32(&b.left);
                self.int32(&b.right);
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde => self.int32(&u.arg),
            ast::Expr::Call(c) if is_imul(c) => c.args.iter().for_each(|a| self.int32(&a.expr)),
            ast::Expr::Assign(a) => self.assign(a, false),
            e => e.visit_children_with(self),
        }
    }
    fn visit_expr_stmt(&mut self, s: &ast::ExprStmt) {
        self.effect(&s.expr);
    }
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        match &f.init {
            Some(ast::VarDeclOrExpr::Expr(e)) => self.effect(e),
            init => init.visit_with(self),
        }
        self.looped(|me| {
            f.test.visit_with(me);
            if let Some(e) = &f.update {
                me.effect(e);
            }
            f.body.visit_with(me);
        });
    }
    fn visit_while_stmt(&mut self, w: &ast::WhileStmt) {
        self.looped(|me| w.visit_children_with(me));
    }
    fn visit_do_while_stmt(&mut self, w: &ast::DoWhileStmt) {
        self.looped(|me| w.visit_children_with(me));
    }
    fn visit_for_of_stmt(&mut self, w: &ast::ForOfStmt) {
        self.looped(|me| w.visit_children_with(me));
    }
    fn visit_for_in_stmt(&mut self, w: &ast::ForInStmt) {
        self.looped(|me| w.visit_children_with(me));
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.function(|me| f.visit_children_with(me));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.function(|me| f.visit_children_with(me));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.function(|me| c.visit_children_with(me));
    }
}

/// The names that a pattern stores to.
fn stored_names(p: &ast::AssignTargetPat) -> Vec<String> {
    struct Ids(Vec<String>);
    impl Visit for Ids {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            self.0.push(i.id.sym.to_string());
        }
        fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
            self.0.push(p.key.id.sym.to_string());
            p.value.visit_with(self);
        }
    }
    let mut ids = Ids(Vec::new());
    p.visit_with(&mut ids);
    ids.0
}

fn is_number(t: &Option<Box<ast::TsTypeAnn>>) -> bool {
    matches!(t.as_ref().map(|t| super::strip_ts(&t.type_ann)), Some(ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword)
}

fn int32_of(e: Box<ast::Expr>, span: Span) -> Box<ast::Expr> {
    if is_int32(&e) {
        return e;
    }
    let zero = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None }));
    Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::BitOr, left: e, right: Box::new(zero) }))
}

/// Finds the local variables that are numbers from the start.
struct Numbers<'u> {
    uses: &'u Uses,
    /// The parameters and variables that are numbers.
    known: HashSet<String>,
    found: HashSet<String>,
}

impl Numbers<'_> {
    fn fits(&self, name: &str) -> bool {
        self.uses.vars.get(name).is_some_and(|v| v.bound == 1 && !v.other && (v.written || v.in_loop))
    }
}

impl Visit for Numbers<'_> {
    noop_visit_type!();

    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.visit_children_with(self);
        let (ast::Pat::Ident(x), Some(e)) = (&d.name, &d.init) else { return };
        let number = is_number(&x.type_ann)
            || x.type_ann.is_none()
                && match strip(e) {
                    ast::Expr::Lit(ast::Lit::Num(_)) => true,
                    ast::Expr::Ident(y) => self.known.contains(&*y.sym),
                    _ => false,
                };
        if !number || self.uses.vars.get(&*x.id.sym).is_none_or(|v| v.bound != 1) {
            return;
        }
        self.known.insert(x.id.sym.to_string());
        if self.fits(&x.id.sym) {
            self.found.insert(x.id.sym.to_string());
        }
    }
}

/// Changes what is stored in them.
struct Stores<'f>(&'f HashSet<String>);

impl VisitMut for Stores<'_> {
    noop_visit_mut_type!();

    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let (ast::Pat::Ident(x), Some(e)) = (&mut d.name, &mut d.init) {
            if self.0.contains(&*x.id.sym) {
                *e = int32_of(e.clone(), d.span);
                x.type_ann = None;
            }
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(x)) = &a.left else { return };
        if !self.0.contains(&*x.id.sym) {
            return;
        }
        if a.op == ast::AssignOp::ZeroFillRShiftAssign {
            let left = Box::new(ast::Expr::Ident(x.id.clone()));
            a.right = Box::new(ast::Expr::Bin(ast::BinExpr { span: a.span, op: ast::BinaryOp::ZeroFillRShift, left, right: a.right.clone() }));
            a.op = ast::AssignOp::Assign;
        }
        if a.op == ast::AssignOp::Assign {
            a.right = int32_of(a.right.clone(), a.span);
        }
    }
}

struct Functions;

impl Functions {
    fn function(&self, params: &mut [&mut ast::Pat], body: &mut ast::FunctionBody) {
        let mut uses = Uses::default();
        params.iter().for_each(|p| p.visit_with(&mut uses));
        body.visit_with(&mut uses);
        let mut numbers = Numbers { uses: &uses, known: HashSet::new(), found: HashSet::new() };
        for p in params.iter() {
            if let ast::Pat::Ident(x) = p {
                if is_number(&x.type_ann) && !x.id.optional && uses.vars[&*x.id.sym].bound == 1 {
                    numbers.known.insert(x.id.sym.to_string());
                }
            }
        }
        let of_params = numbers.known.clone();
        body.visit_with(&mut numbers);
        let mut found = std::mem::take(&mut numbers.found);
        let mut first = Vec::new();
        for p in params {
            let ast::Pat::Ident(x) = p else { continue };
            if uses.arguments || !of_params.contains(&*x.id.sym) || !numbers.fits(&x.id.sym) {
                continue;
            }
            found.insert(x.id.sym.to_string());
            let name = x.id.clone();
            x.id.sym = format!("{}%n", x.id.sym).into();
            let init = int32_of(Box::new(ast::Expr::Ident(x.id.clone())), name.span);
            let d = ast::VarDeclarator { span: name.span, name: ast::Pat::Ident(name.into()), init: Some(init), definite: false };
            first.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: DUMMY_SP, ctxt: SyntaxContext::empty(), kind: ast::VarDeclKind::Let, declare: false, decls: vec![d] }))));
        }
        if !found.is_empty() {
            body.visit_mut_with(&mut Stores(&found));
            body.stmts.splice(0..0, first);
        }
    }
}

impl VisitMut for Functions {
    noop_visit_mut_type!();

    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        if let Some(body) = &mut f.body {
            self.function(&mut f.params.iter_mut().map(|p| &mut p.pat).collect::<Vec<_>>(), body);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        if let ast::ArrowFunctionBody::FunctionBody(body) = &mut *f.body {
            self.function(&mut f.params.iter_mut().collect::<Vec<_>>(), body);
        }
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    module.visit_mut_with(&mut Functions);
}
