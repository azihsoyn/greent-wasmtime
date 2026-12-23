//! `switch`, `for...of` and labels.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{leaves, strings::LoopReads, strip, Compiler, Func, Label, Slot, R, Ty};

/// The variable that holds what a `switch` compares; no program can name it.
const SWITCH: &str = "%switch";

/// What `for (var x of xs)` stores in an `x` that is there already.
const FOR_OF: &str = "%of";

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

fn binary(op: ast::BinaryOp, left: ast::Expr, right: ast::Expr, span: Span) -> ast::Expr {
    ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(left), right: Box::new(right) })
}

/// Whether there is any `break`, and any `continue`, in `s`.
pub(super) fn jumps(s: &ast::Stmt) -> (bool, bool) {
    #[derive(Default)]
    struct Jumps(bool, bool);
    impl Visit for Jumps {
        fn visit_break_stmt(&mut self, _: &ast::BreakStmt) {
            self.0 = true;
        }
        fn visit_continue_stmt(&mut self, _: &ast::ContinueStmt) {
            self.1 = true;
        }
    }
    let mut j = Jumps::default();
    s.visit_with(&mut j);
    (j.0, j.1)
}

/// The scope of a function's `var`s: its body's, under every block's.
fn var_scope(func: &Func) -> usize {
    if func.name == "_start" { 0 } else { 1 }
}

impl<'a> Compiler<'a> {
    /// Whether a `var` names a variable that is there already: another
    /// `var`, a parameter, or a top-level one.
    pub(super) fn var_declared(&self, func: &Func, name: &str) -> bool {
        func.scopes[..=var_scope(func)].iter().any(|s| s.contains_key(name))
            || (func.name == "_start" && self.globals.contains_key(name))
    }

    pub(super) fn assign_var(&mut self, func: &mut Func, span: Span, name: &str, value: ast::Expr) -> R<()> {
        let left = ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(name.into(), span).into());
        let right = Box::new(value);
        let a = ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(left), right };
        self.effect(func, &ast::Expr::Assign(a))
    }

    /// Declares a `var`, for the whole function, with the value on the stack.
    /// Running the declaration again keeps the variable, so closures share
    /// it, and its value if the declaration has none (`set`).
    pub(super) fn bind_var(&self, func: &mut Func, name: &str, ty: Ty, set: bool) {
        func.scopes.push(HashMap::new());
        if func.captured.contains(name) {
            let b = self.box_type(ty);
            let cell = format!("$x{}_{name}", func.raw_locals.len());
            func.raw_locals.push((cell.clone(), format!("(ref null $B{b})")));
            func.scopes.last_mut().unwrap().insert(name.to_string(), (cell.clone(), ty, Slot::Boxed(b)));
            func.emit(&format!("local.get {cell}\nref.is_null\nif\n{}\nstruct.new $B{b}\nlocal.set {cell}\nend", self.zero(ty)));
            if set {
                self.set_boxed(func, &cell, b, false);
            } else {
                func.emit("drop");
            }
        } else if set {
            self.bind_local(func, name, ty);
        } else {
            func.declare(name, ty);
            func.emit("drop");
        }
        let vars = func.scopes.pop().unwrap();
        let at = var_scope(func);
        func.scopes[at].extend(vars);
    }

    pub(super) fn switch(&mut self, func: &mut Func, s: &ast::SwitchStmt) -> R<()> {
        let bounds = func.bounds.len();
        func.scopes.push(HashMap::new());
        // `switch (x)` and `switch (typeof x)` narrow `x`.
        let narrows = match strip(&s.discriminant) {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf => matches!(strip(&u.arg), ast::Expr::Ident(_)),
            // `switch (x.kind)` narrows `x`.
            ast::Expr::Ident(_) | ast::Expr::Member(_) => true,
            _ => false,
        };
        let subject = (*s.discriminant).clone();
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(SWITCH.into(), s.span).into());
        let var = ast::VarDeclarator { span: s.span, name, init: Some(s.discriminant.clone()), definite: false };
        let decl = ast::VarDecl { span: s.span, kind: ast::VarDeclKind::Const, decls: vec![var], ..Default::default() };
        self.stmt(func, &ast::Stmt::Decl(ast::Decl::Var(Box::new(decl))))?;

        let n = s.cases.len();
        let default = s.cases.iter().position(|c| c.test.is_none());
        func.emit("block");
        func.labels.push(Label::Break);
        for _ in &s.cases {
            func.emit("block");
            func.labels.push(Label::Other);
        }
        // Case `i`'s body starts at the end of the `i`th block from inside.
        if !self.switch_table(func, s, default) {
            for (i, c) in s.cases.iter().enumerate() {
                let Some(test) = &c.test else { continue };
                let same = binary(ast::BinaryOp::EqEqEq, ident(SWITCH, test.span()), (**test).clone(), test.span());
                self.cond(func, &same)?;
                func.emit(&format!("br_if {i}"));
            }
            func.emit(&format!("br {}", default.unwrap_or(n)));
        }
        self.forget_assigned(func, &s.cases);
        let before = func.narrow.clone();
        // The tests that lead to the body being compiled, once nothing falls
        // into it.
        let mut tests: Vec<ast::Expr> = Vec::new();
        let mut falls = false;
        for c in &s.cases {
            func.labels.pop();
            func.emit("end");
            if let Some(test) = &c.test {
                tests.push(binary(ast::BinaryOp::EqEqEq, subject.clone(), (**test).clone(), test.span()));
            }
            let or = |tests: Vec<ast::Expr>| tests.into_iter().reduce(|a, b| binary(ast::BinaryOp::LogicalOr, a, b, c.span));
            if c.cons.is_empty() {
                // `case a: case b:`; a default among them is anything.
                falls |= c.test.is_none();
                continue;
            }
            if narrows && !falls {
                let known = match &c.test {
                    Some(_) => or(tests.clone()).map(|t| self.narrowings(func, &t, false)),
                    None if tests.is_empty() => {
                        let all = s.cases.iter().filter_map(|c| c.test.as_deref());
                        let all = all.map(|t| binary(ast::BinaryOp::EqEqEq, subject.clone(), t.clone(), t.span())).collect();
                        or(all).map(|t| self.narrowings(func, &t, true))
                    }
                    None => None,
                };
                func.narrow_to(known.unwrap_or_default());
            }
            for s in &c.cons {
                self.stmt(func, s)?;
            }
            func.bounds.truncate(bounds);
            func.narrow = before.clone();
            falls = !c.cons.last().is_some_and(leaves);
            tests.clear();
        }
        func.scopes.pop();
        func.labels.pop();
        func.emit("end");
        Ok(())
    }

    /// Picks the case with one jump when every case is an integer and they
    /// are close together.
    fn switch_table(&mut self, func: &mut Func, s: &ast::SwitchStmt, default: Option<usize>) -> bool {
        let Some((x, ty @ (Ty::Num | Ty::Int), _)) = func.local(SWITCH) else { return false };
        let mut cases = Vec::new();
        for (i, c) in s.cases.iter().enumerate() {
            let Some(test) = &c.test else { continue };
            match self.const_value(func, test) {
                Some(v) if v.fract() == 0.0 && v.abs() < 1e9 => cases.push((v as i64, i)),
                _ => return false,
            }
        }
        let (Some(min), Some(max)) = (cases.iter().map(|c| c.0).min(), cases.iter().map(|c| c.0).max()) else { return false };
        if cases.len() < 4 || max - min >= 4 * cases.len() as i64 {
            return false;
        }
        let other = default.unwrap_or(s.cases.len());
        if ty == Ty::Num {
            // Not an integer: no case.
            let i = func.temp(Ty::Int);
            func.emit(&format!(
                "local.get {x}\ni32.trunc_sat_f64_s\nlocal.tee {i}\nf64.convert_i32_s\nlocal.get {x}\nf64.ne\nbr_if {other}\nlocal.get {i}"
            ));
        } else {
            func.emit(&format!("local.get {x}"));
        }
        func.emit(&format!("i32.const {min}\ni32.sub"));
        let targets: Vec<String> = (min..=max)
            // The first of equal cases.
            .map(|v| cases.iter().find(|c| c.0 == v).map_or(other, |c| c.1).to_string())
            .collect();
        func.emit(&format!("br_table {} {other}", targets.join(" ")));
        true
    }

    /// `for (const x of xs)` over an array or a string.
    /// What iterating a value of type `ty` gives, for one with `__iterate`
    /// (library.ts).
    pub(super) fn iterated(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        let Ty::Obj(it) = self.classes[c].methods.get("__iterate")?.0.ret else { return None };
        Some(self.classes[it].methods.get("__value")?.0.ret)
    }

    /// `for...of` over the value on the stack, of type `ty`:
    /// `while (it.__more()) { const x = it.__value(); ... }`.
    fn for_of_iterator(&mut self, func: &mut Func, f: &ast::ForOfStmt, ty: Ty) -> R<()> {
        let span = f.span;
        func.scopes.push(HashMap::new());
        let it = format!("%it{}", func.label_ids);
        func.label_ids += 1;
        let got = self.accessor(func, span, ty, "__iterate", Vec::new())?;
        self.bind_local(func, &it, got);
        let method = |name: &str| {
            let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
            let callee = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(&it, span)), prop });
            Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), ..Default::default() }))
        };
        let ast::ForHead::VarDecl(v) = &f.left else { unreachable!("checked by for_of") };
        let mut v = v.clone();
        v.decls[0].init = Some(method("__value"));
        let stmts = vec![ast::Stmt::Decl(ast::Decl::Var(v)), (*f.body).clone()];
        let body = Box::new(ast::Stmt::Block(ast::BlockStmt { span, stmts, ..Default::default() }));
        let r = self.stmt(func, &ast::Stmt::While(ast::WhileStmt { span, test: method("__more"), body }));
        func.scopes.pop();
        r
    }

    pub(super) fn for_of(&mut self, func: &mut Func, f: &ast::ForOfStmt) -> R<()> {
        if f.is_await {
            return self.err(f.span, "`for await` is not supported yet");
        }
        let ast::ForHead::VarDecl(v) = &f.left else {
            return self.err(f.left.span(), "`for...of` needs a `const` or `let` here");
        };
        let [d] = v.decls.as_slice() else {
            return self.err(v.span, "`for...of` declares one variable");
        };
        let (name, ann) = self.binding(&d.name)?;
        if ann.is_some() {
            return self.err(d.span, "the variable of `for...of` cannot have a type");
        }
        let ty = self.expr(func, &f.right)?;
        let elem = match ty {
            Ty::Arr(k) => self.elem(k),
            Ty::Str => Ty::Str,
            t if self.iterated(t).is_some() => return self.for_of_iterator(func, f, t),
            t => return self.err(f.right.span(), format!("{} cannot be iterated yet", self.tn(t))),
        };
        let (xs, i) = (func.temp(ty), func.temp(Ty::Int));
        let next = (ty == Ty::Str).then(|| func.temp(Ty::Int));
        func.emit(&format!("local.set {xs}\ni32.const 0\nlocal.set {i}"));
        self.forget_assigned(func, &f.body);
        let before = func.narrow.clone();
        let at = func.code.len();
        func.loops.push(LoopReads { at, reads: Vec::new(), counter: None, test: None });
        let named = func.loop_label.take();
        func.emit("block");
        func.labels.push(Label::Break);
        func.emit("loop");
        func.labels.push(Label::Other);
        // The length is read in each pass: the body may change it.
        func.emit(&format!("local.get {i}\nlocal.get {xs}"));
        match ty {
            Ty::Str => func.emit("struct.get $S 0"),
            Ty::Arr(k) if self.grows(k) => func.emit(&format!("struct.get $V{k} 1")),
            _ => func.emit("array.len"),
        }
        func.emit("i32.ge_u\nbr_if 1");
        self.begin_continue(func, named);
        func.scopes.push(HashMap::new());
        func.emit(&format!("local.get {xs}"));
        match (ty, &next) {
            // A code point at a time.
            (_, Some(next)) => {
                func.emit(&format!("local.get {i}\nlocal.get {xs}\nlocal.get {i}"));
                self.call_str_fn(func, "$str_next");
                func.emit(&format!("local.tee {next}"));
                self.call_str_fn(func, "$str_sub");
            }
            (Ty::Arr(k), _) if self.grows(k) => {
                func.emit(&format!("struct.get $V{k} 0\nlocal.get {i}\narray.get $A{k}"));
            }
            (Ty::Arr(k), _) => func.emit(&format!("local.get {i}\narray.get $A{k}")),
            _ => unreachable!(),
        }
        if v.kind != ast::VarDeclKind::Var {
            self.bind_local(func, &name, elem);
        } else if self.var_declared(func, &name) {
            self.bind_local(func, FOR_OF, elem);
            self.assign_var(func, d.span, &name, ident(FOR_OF, d.span))?;
        } else {
            self.bind_var(func, &name, elem, true);
        }
        self.stmt(func, &f.body)?;
        func.scopes.pop();
        self.end_continue(func, named);
        match next {
            Some(next) => func.emit(&format!("local.get {next}\nlocal.set {i}")),
            None => func.emit(&format!("local.get {i}\ni32.const 1\ni32.add\nlocal.set {i}")),
        }
        func.emit("br 0");
        func.labels.pop();
        func.emit("end");
        func.labels.pop();
        func.emit("end");
        let reads = func.loops.pop().expect("pushed above");
        self.hoist_string_reads(func, reads);
        func.narrow = before;
        Ok(())
    }

    /// The block around a loop's body that `continue` leaves. `named` is the
    /// loop's label.
    pub(super) fn begin_continue(&self, func: &mut Func, named: Option<usize>) {
        func.emit("block");
        func.labels.push(Label::Continue);
        if let Some(n) = named {
            func.emit("block");
            func.labels.push(Label::ContinueTo(n));
        }
    }

    pub(super) fn end_continue(&self, func: &mut Func, named: Option<usize>) {
        for _ in 0..1 + named.is_some() as usize {
            func.labels.pop();
            func.emit("end");
        }
    }

    pub(super) fn labeled(&mut self, func: &mut Func, l: &ast::LabeledStmt) -> R<()> {
        let name = l.label.sym.to_string();
        if func.names.iter().any(|(n, _)| *n == name) {
            return self.err(l.label.span, format!("the label `{name}` is already used here"));
        }
        let id = func.label_ids;
        func.label_ids += 1;
        func.names.push((name, id));
        if matches!(&*l.body, ast::Stmt::For(_) | ast::Stmt::ForOf(_) | ast::Stmt::While(_) | ast::Stmt::DoWhile(_)) {
            func.loop_label = Some(id);
        }
        func.emit("block");
        func.labels.push(Label::BreakTo(id));
        let before = func.narrow.clone();
        self.stmt(func, &l.body)?;
        func.narrow = before;
        self.forget_assigned(func, &l.body);
        func.labels.pop();
        func.emit("end");
        func.names.pop();
        Ok(())
    }

    /// `break` or `continue`, with or without a label.
    pub(super) fn break_or_continue(&mut self, func: &mut Func, span: Span, label: Option<&ast::Ident>, brk: bool) -> R<()> {
        let to = match label {
            None if brk => Label::Break,
            None => Label::Continue,
            Some(l) => match func.names.iter().find(|(n, _)| **n == *l.sym) {
                Some(&(_, id)) if brk => Label::BreakTo(id),
                Some(&(_, id)) => Label::ContinueTo(id),
                None => return self.err(l.span, format!("there is no label `{}` around this", l.sym)),
            },
        };
        if Self::jump(func, to) {
            return Ok(());
        }
        match (label, brk) {
            (Some(l), _) => self.err(span, format!("`{}` is not the label of a loop", l.sym)),
            (None, true) => self.err(span, "`break` outside a loop or `switch`"),
            (None, false) => self.err(span, "`continue` outside a loop"),
        }
    }
}
