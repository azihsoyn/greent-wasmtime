//! JavaScript with something that cannot be compiled yet, often in a part that
//! never runs: the statement becomes one that ends the program there. It says
//! why, and nothing can catch it, so that no program goes on with a wrong
//! result.
use super::{records, Compiler, Func, Ty, R};
use std::cell::Cell;
use swc_common::Spanned;
use swc_ecma_ast as ast;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Whether statements that do not compile are replaced.
pub(super) fn on() -> bool {
    ON.with(Cell::get)
}

/// Runs `f` with that.
pub(super) fn with<T>(f: impl FnOnce() -> T) -> T {
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            ON.with(|on| on.set(false));
        }
    }
    ON.with(|on| on.set(true));
    let _off = Off;
    f()
}

/// How deep the parts of a function around a statement are nested.
struct Depths {
    labels: usize,
    finally: usize,
    scopes: usize,
    loops: usize,
    bounds: usize,
    each_of: usize,
    type_env: usize,
}

/// What a statement starts from.
pub(super) struct Start {
    before: String,
    depths: Depths,
}

impl Compiler<'_> {
    /// To be called before a statement; `None` if an error in it is one of the
    /// program.
    pub(super) fn may_stop(&self, func: &mut Func) -> Option<Start> {
        if !self.in_javascript || self.probing > 0 || self.stopping == 0 || self.stopping == 1 && !self.inferring.is_empty() {
            return None;
        }
        let depths = Depths {
            labels: func.labels.len(),
            finally: func.finally.len(),
            scopes: func.scopes.len(),
            loops: func.loops.len(),
            bounds: func.bounds.len(),
            each_of: func.each_of.len(),
            type_env: self.type_env.borrow().len(),
        };
        // An error can leave other code in its place.
        Some(Start { before: std::mem::take(&mut func.code), depths })
    }

    /// The statement `s`, or in its place what ends the program.
    pub(super) fn or_stop(&mut self, func: &mut Func, s: &ast::Stmt, start: Start, r: R<()>) -> R<()> {
        let Start { mut before, depths } = start;
        let Err(e) = r else {
            before.push_str(&func.code);
            func.code = before;
            return Ok(());
        };
        func.code = before;
        func.labels.truncate(depths.labels);
        func.finally.truncate(depths.finally);
        func.scopes.truncate(depths.scopes);
        func.loops.truncate(depths.loops);
        func.bounds.truncate(depths.bounds);
        func.each_of.truncate(depths.each_of);
        self.type_env.borrow_mut().truncate(depths.type_env);
        self.stop(func, s, &e)?;
        self.stops.push(e);
        Ok(())
    }

    fn stop(&mut self, func: &mut Func, s: &ast::Stmt, why: &str) -> R<()> {
        let span = s.span();
        let callee = ast::Callee::Expr(Box::new(records::ident("__unsupported", span)));
        let args = vec![records::arg(records::text(why, span))];
        let ty = self.expr(func, &ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() }))?;
        if ty != Ty::Void {
            func.emit("drop");
        }
        func.emit("unreachable");
        func.dead = true;
        Ok(())
    }
}
