//! `throw`, `try`, `catch` and `finally`. A thrown value is an `anyref`, as
//! a union holds it, thrown with the tag `$exc`; a `catch` variable is a
//! union of what can be thrown, narrowed with `instanceof` or `typeof`.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{unions, Compiler, Func, Label, R, Ty};

/// `Error`, for programs that use it without declaring it.
pub(super) const ERROR_CLASS: &str = "\nclass Error {\n  message: string;\n  constructor(message: string) {\n    this.message = message;\n  }\n}\n";

/// Whether a block jumps out of itself with `return`, `break` or `continue`.
#[derive(Default)]
struct Jumps {
    found: bool,
    loops: usize,
}

impl Visit for Jumps {
    fn visit_return_stmt(&mut self, _: &ast::ReturnStmt) {
        self.found = true;
    }

    fn visit_break_stmt(&mut self, _: &ast::BreakStmt) {
        if self.loops == 0 {
            self.found = true;
        }
    }

    fn visit_continue_stmt(&mut self, _: &ast::ContinueStmt) {
        if self.loops == 0 {
            self.found = true;
        }
    }

    fn visit_for_stmt(&mut self, s: &ast::ForStmt) {
        self.loops += 1;
        s.visit_children_with(self);
        self.loops -= 1;
    }

    fn visit_while_stmt(&mut self, s: &ast::WhileStmt) {
        self.loops += 1;
        s.visit_children_with(self);
        self.loops -= 1;
    }

    fn visit_do_while_stmt(&mut self, s: &ast::DoWhileStmt) {
        self.loops += 1;
        s.visit_children_with(self);
        self.loops -= 1;
    }

    fn visit_function(&mut self, _: &ast::Function) {}

    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
}

impl<'a> Compiler<'a> {
    pub(super) fn throw(&mut self, func: &mut Func, t: &ast::ThrowStmt) -> R<()> {
        let ty = self.expr(func, &t.arg)?;
        if ty == Ty::Void {
            return self.err(t.arg.span(), "a void value cannot be thrown");
        }
        func.code.push_str(unions::to_union_code(ty));
        func.emit("throw $exc");
        Ok(())
    }

    /// The type of a `catch` variable: anything a program can throw but
    /// arrays and functions.
    fn caught_type(&self) -> Ty {
        let mut members = vec![Ty::Null, Ty::Bool, Ty::Num, Ty::Str];
        members.extend((0..self.classes.len()).map(Ty::Obj));
        self.union_of(members)
    }

    pub(super) fn try_stmt(&mut self, func: &mut Func, t: &ast::TryStmt) -> R<()> {
        // A function that catches could run its catch twice if an integer
        // version fell back.
        self.impure(func);
        let Some(fin) = &t.finalizer else {
            return self.try_catch(func, t);
        };
        let mut jumps = Jumps::default();
        t.block.visit_with(&mut jumps);
        if let Some(h) = &t.handler {
            h.body.visit_with(&mut jumps);
        }
        if jumps.found {
            return self.err(t.span, "`return`, `break` or `continue` inside a `try` with `finally` is not supported yet");
        }
        // Run `finally` on the way out, and on the way out of a throw, then
        // throw again.
        let x = format!("$exn{}", func.raw_locals.len());
        func.raw_locals.push((x.clone(), "exnref".into()));
        func.emit("block $fin_done\nblock $fin_throw (result exnref)\ntry_table (catch_all_ref $fin_throw)");
        func.labels.extend([Label::Other, Label::Other, Label::Other]);
        self.try_catch(func, t)?;
        func.labels.truncate(func.labels.len() - 3);
        func.emit("end");
        func.labels.extend([Label::Other, Label::Other]);
        self.block(func, &fin.stmts)?;
        func.emit("br $fin_done\nend");
        func.labels.pop();
        func.emit(&format!("local.set {x}"));
        self.block(func, &fin.stmts)?;
        func.emit(&format!("local.get {x}\nthrow_ref\nend"));
        func.labels.pop();
        Ok(())
    }

    /// `try { ... } catch (e) { ... }`, or the `try` alone.
    fn try_catch(&mut self, func: &mut Func, t: &ast::TryStmt) -> R<()> {
        let Some(h) = &t.handler else {
            return self.block(func, &t.block.stmts);
        };
        func.emit("block $try_done\nblock $caught (result anyref)\ntry_table (catch $exc $caught)");
        func.labels.extend([Label::Other, Label::Other, Label::Other]);
        self.block(func, &t.block.stmts)?;
        func.labels.truncate(func.labels.len() - 3);
        func.emit("end\nbr $try_done\nend");
        func.labels.push(Label::Other);
        func.scopes.push(HashMap::new());
        match &h.param {
            Some(p) => {
                let (name, ann) = self.binding(p)?;
                if ann.is_some() {
                    return self.err(p.span(), "a `catch` variable cannot have a type");
                }
                let ty = self.caught_type();
                self.bind_local(func, &name, ty);
            }
            None => func.emit("drop"),
        }
        self.block(func, &h.body.stmts)?;
        func.scopes.pop();
        func.labels.pop();
        func.emit("end");
        Ok(())
    }

    /// The statements of a block, in a scope of their own.
    fn block(&mut self, func: &mut Func, stmts: &[ast::Stmt]) -> R<()> {
        func.scopes.push(HashMap::new());
        let bounds = func.bounds.len();
        let narrow = func.narrow.len();
        for s in stmts {
            self.stmt(func, s)?;
        }
        func.bounds.truncate(bounds);
        func.narrow.truncate(narrow);
        func.scopes.pop();
        Ok(())
    }
}
