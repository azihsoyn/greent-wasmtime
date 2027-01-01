//! The holes of arrays: `[1, , 3]`, `new Array(3)`, `delete a[1]`, and what is
//! between the end of `a` and a store in `a[9]`.
//!
//! A hole is a second `undefined`, which nothing can tell from the first but
//! `__isHole(x)`. The functions of the library that treat holes in another way
//! than `undefined` ask for it. What a program stores in an array, or pushes,
//! is never a hole: there the value becomes the usual `undefined`.
//!
//! Without anything that makes holes (`Spec::gaps`), nothing asks.

use swc_ecma_ast as ast;

use super::{Compiler, Func, R, Ty};

/// The hole among numbers that can be `undefined` (`opt.rs`).
const NUMBER: &str = "f64.const nan:0x8000000000002";
const BITS: &str = "i64.const 0x7ff8000000000002";

pub(super) const GLOBAL: &str = "(global $hole (ref $Und) (struct.new $Und))\n";

impl Compiler<'_> {
    /// The code for a hole of an array of these elements, if it can have one.
    pub(super) fn hole(&self, elem: Ty) -> Option<&'static str> {
        match elem {
            Ty::Opt => Some(NUMBER),
            _ if self.is_unknown(elem) || self.takes_undefined(elem) => Some("global.get $hole"),
            _ => None,
        }
    }

    /// The element on the stack, which the program stores in an array.
    pub(super) fn solid(&self, func: &mut Func, elem: Ty) {
        if !self.spec.gaps || self.hole(elem).is_none() || elem == Ty::Undef {
            return;
        }
        let x = func.temp(elem);
        if elem == Ty::Opt {
            func.emit(&format!("local.tee {x}\n{}\nlocal.get {x}\ni64.reinterpret_f64\n{BITS}\ni64.ne\nselect", super::opt::UNDEFINED));
        } else {
            func.emit(&format!("local.tee {x}\nglobal.get $undef\nlocal.get {x}\nglobal.get $hole\nref.eq\ni32.eqz\nselect (result eqref)"));
        }
    }

    /// `__isHole(x)`, and `__makeHole(a, i)`, which makes element `i` one.
    /// `__emptyAt(a, i)` makes it `undefined`, if it can be.
    pub(super) fn gap_call(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str) -> R<Option<Ty>> {
        match name {
            "__hole" => {
                self.spec.gaps = true;
                func.emit("global.get $hole");
                Ok(Some(self.unknown()))
            }
            "__isHole" => {
                let ty = self.expr_opt(func, &c.args[0].expr)?;
                match self.hole(ty).filter(|_| self.spec.gaps) {
                    Some(_) if ty == Ty::Opt => func.emit(&format!("i64.reinterpret_f64\n{BITS}\ni64.eq")),
                    Some(_) => func.emit("global.get $hole\nref.eq"),
                    None => func.emit("drop\ni32.const 0"),
                }
                Ok(Some(Ty::Bool))
            }
            // Itself, or `undefined` for a hole.
            "__unhole" => {
                let ty = self.expr_opt(func, &c.args[0].expr)?;
                self.solid(func, ty);
                Ok(Some(ty))
            }
            "__makeHole" | "__emptyAt" => {
                self.impure(func);
                let Ty::Arr(k) = self.expr(func, &c.args[0].expr)? else { return self.err(c.span, "only an array has holes") };
                if self.grows(k) {
                    func.emit(&format!("struct.get $V{k} 0"));
                }
                self.operand32(func, &c.args[1].expr)?;
                let elem = self.elem(k);
                let value = match self.hole(elem) {
                    Some(hole) if name == "__makeHole" => Some(hole).filter(|_| self.spec.gaps),
                    Some(_) if elem == Ty::Opt => Some(super::opt::UNDEFINED),
                    Some(_) => Some("global.get $undef"),
                    // What nothing was stored in yet is null.
                    None if name == "__emptyAt" && self.wt(elem).starts_with("(ref null") => Some("ref.null none"),
                    None => None,
                };
                match value {
                    Some(value) => func.emit(&format!("{value}\narray.set $A{k}")),
                    None => func.emit("drop\ndrop"),
                }
                Ok(Some(Ty::Void))
            }
            _ => Ok(None),
        }
    }
}
