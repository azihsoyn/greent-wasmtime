//! `throw`, `try`, `catch` and `finally`. A thrown value is an `eqref`, as
//! a union holds it, thrown with the tag `$exc`; a `catch` variable is a
//! union of what can be thrown, narrowed with `instanceof` or `typeof`.
//! `finally` is compiled once: what leaves the `try` (its end, a throw,
//! `return`, `break` or `continue`) is noted, and goes on after `finally`.

use std::collections::{BTreeSet, HashMap};

use swc_common::Spanned;
use swc_ecma_ast as ast;

use super::resume::suspends;
use super::{unions, Compiler, Func, Label, R, Ty};

/// A `try` with `finally` being compiled. Whatever leaves the `try` or its
/// `catch` first notes how in `how`, then runs `finally`, which goes on with it.
pub(super) struct Finally {
    /// The local with one of the `BY_*` below, 0 when the end was reached.
    how: String,
    /// The local with the value of a `return`.
    value: String,
    /// The jumps that leave it, as `BY_*`.
    jumps: BTreeSet<i32>,
}

const BY_THROW: i32 = 1;
const BY_RETURN: i32 = 2;
const BY_BREAK: i32 = 3;
const BY_CONTINUE: i32 = 4;
/// `break` to label number `n` is `BY_LABEL + 2n`, `continue` one more.
const BY_LABEL: i32 = 5;

/// Runs the program; the library's function `uncaught` prints an exception
/// that nothing catches, and ends it.
pub(super) fn start(uncaught: &str) -> String {
    format!(
        "
(func $_start (export \"_start\")
  (block $caught (result eqref)
    (try_table (catch $exc $caught) (call $main))
    (return))
  (call $f_{uncaught}))
"
    )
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
    pub(super) fn caught_type(&self) -> Ty {
        let mut members = vec![Ty::Null, Ty::Undef, Ty::Bool, Ty::Num, Ty::Str];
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
        let n = func.raw_locals.len();
        let (x, how, value) = (format!("$exn{n}"), format!("$how{n}"), format!("$ret{n}"));
        // An async function keeps `x` in an object, and one that threads share
        // cannot hold an `exnref`. Then it is what was thrown.
        let shared = self.threaded();
        let (kept, clause, again) = if shared { ("eqref", "catch $exc", "throw $exc") } else { ("exnref", "catch_all_ref", "throw_ref") };
        func.raw_locals.push((x.clone(), kept.into()));
        func.raw_locals.push((how.clone(), "i32".into()));
        let guarded = Self::suspending(func, t);
        if guarded {
            Self::guard(func);
        }
        func.emit(&format!("i32.const 0\nlocal.set {how}"));
        if guarded {
            Self::unguard(func);
        }
        func.emit("block $finally");
        Self::resume_at(func, suspends(&t.block) + suspends(&t.handler), suspends(fin), "$finally");
        func.emit(&format!("block $thrown (result {kept})\ntry_table ({clause} $thrown)"));
        func.finally.push(Finally { how: how.clone(), value: value.clone(), jumps: BTreeSet::new() });
        func.labels.extend([Label::Finally, Label::Other, Label::Other]);
        let before = func.narrow.clone();
        self.try_catch(func, t)?;
        // `finally` runs whatever happened before it.
        let after = std::mem::replace(&mut func.narrow, before);
        self.forget_assigned(func, &t.block);
        self.forget_assigned(func, &t.handler);
        func.labels.truncate(func.labels.len() - 3);
        let jumps = func.finally.pop().expect("pushed above").jumps;
        func.emit(&format!("end\nbr $finally\nend\nlocal.set {x}\ni32.const {BY_THROW}\nlocal.set {how}\nend"));
        self.block(func, &fin.stmts)?;
        func.narrow = after;
        self.forget_assigned(func, fin);
        func.emit(&format!("local.get {how}\ni32.const {BY_THROW}\ni32.eq\nif\nlocal.get {x}\n{again}\nend"));
        for by in jumps {
            func.emit(&format!("local.get {how}\ni32.const {by}\ni32.eq\nif"));
            func.labels.push(Label::Other);
            match by {
                BY_RETURN => {
                    if func.ret != Ty::Void {
                        func.raw_locals.push((value.clone(), self.wt(func.ret)));
                        func.emit(&format!("local.get {value}"));
                    }
                    Self::leave(func);
                }
                BY_BREAK => _ = Self::jump(func, Label::Break),
                BY_CONTINUE => _ = Self::jump(func, Label::Continue),
                by => {
                    let n = (by - BY_LABEL) as usize;
                    Self::jump(func, if n % 2 == 0 { Label::BreakTo(n / 2) } else { Label::ContinueTo(n / 2) });
                }
            }
            func.labels.pop();
            func.emit("end");
        }
        Ok(())
    }

    /// Returns, with the value on the stack if the function has one, by way
    /// of the innermost `finally` around.
    pub(super) fn leave(func: &mut Func) {
        match func.br_depth(Label::Finally) {
            Some(depth) => {
                if func.ret != Ty::Void {
                    let value = func.finally.last().expect("has a label").value.clone();
                    func.emit(&format!("local.set {value}"));
                }
                Self::to_finally(func, BY_RETURN, depth);
            }
            None => func.emit("return"),
        }
    }

    /// Goes to `to`, by way of the innermost `finally` it leaves;
    /// false if `to` is not around.
    pub(super) fn jump(func: &mut Func, to: Label) -> bool {
        let by = match to {
            Label::Break => BY_BREAK,
            Label::BreakTo(n) => BY_LABEL + 2 * n as i32,
            Label::ContinueTo(n) => BY_LABEL + 2 * n as i32 + 1,
            _ => BY_CONTINUE,
        };
        let Some(depth) = func.br_depth(to) else { return false };
        match func.br_depth(Label::Finally) {
            Some(finally) if finally < depth => Self::to_finally(func, by, finally),
            _ => func.emit(&format!("br {depth}")),
        }
        true
    }

    fn to_finally(func: &mut Func, by: i32, depth: usize) {
        let f = func.finally.last_mut().expect("has a label");
        f.jumps.insert(by);
        let how = f.how.clone();
        func.emit(&format!("i32.const {by}\nlocal.set {how}\nbr {depth}"));
    }

    /// `try { ... } catch (e) { ... }`, or the `try` alone.
    fn try_catch(&mut self, func: &mut Func, t: &ast::TryStmt) -> R<()> {
        let Some(h) = &t.handler else {
            return self.block(func, &t.block.stmts);
        };
        func.emit("block $try_done\nblock $caught (result eqref)");
        let in_handler = if func.resume.is_some() { suspends(h) } else { 0 };
        if in_handler > 0 {
            func.emit("ref.null none");
            Self::resume_at(func, suspends(&t.block), in_handler, "$caught");
            func.emit("drop");
        }
        func.emit("try_table (catch $exc $caught)");
        func.labels.extend([Label::Other, Label::Other, Label::Other]);
        let before = func.narrow.clone();
        self.block(func, &t.block.stmts)?;
        let after = std::mem::replace(&mut func.narrow, before);
        self.forget_assigned(func, &t.block);
        func.labels.truncate(func.labels.len() - 3);
        func.emit("end\nbr $try_done\nend");
        func.labels.push(Label::Other);
        func.scopes.push(HashMap::new());
        match &h.param {
            Some(p) => {
                let (name, ann) = self.binding(p)?;
                if ann.is_some_and(|t| !self.is_unknown(t)) {
                    return self.err(p.span(), "a `catch` variable cannot have a type");
                }
                let mut ty = self.caught_type();
                if let Some(t) = ann {
                    self.coerce(func, p.span(), t, ty)?;
                    ty = t;
                }
                if in_handler > 0 {
                    let x = func.temp(ty);
                    func.emit(&format!("local.set {x}"));
                    Self::guard(func);
                    func.emit(&format!("local.get {x}"));
                    self.bind_local(func, &name, ty);
                    Self::unguard(func);
                } else {
                    self.bind_local(func, &name, ty);
                }
            }
            None => func.emit("drop"),
        }
        self.block(func, &h.body.stmts)?;
        let leaves = |b: &ast::BlockStmt| b.stmts.last().is_some_and(|s| func.leaves(s));
        let (body, block) = (leaves(&h.body), leaves(&t.block));
        if body {
            func.narrow = after;
        } else if !block {
            func.narrow = self.merged(after, std::mem::take(&mut func.narrow));
        }
        func.scopes.pop();
        func.labels.pop();
        func.emit("end");
        Ok(())
    }

    /// The statements of a block, in a scope of their own.
    fn block(&mut self, func: &mut Func, stmts: &[ast::Stmt]) -> R<()> {
        func.scopes.push(HashMap::new());
        let bounds = func.bounds.len();
        self.stmts(func, stmts)?;
        func.bounds.truncate(bounds);
        func.scopes.pop();
        Ok(())
    }
}
