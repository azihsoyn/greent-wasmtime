//! Loop counters and indexes as integers, in functions of every kind.
//!
//! `i++` may leave int32, so a variable with it is an f64. But a counter that
//! the loop's test compares with an int32 can stay an i32: once it is past
//! int32 the test is false, so the loop ends there and then.

use swc_common::Spanned;
use swc_ecma_ast as ast;

use super::{int_literal, strip, Compiler, Func, Kind, Slot, Ty, R};

/// The counter of a `for` loop.
#[derive(Clone)]
pub(super) struct IntCounter {
    /// The local.
    pub(super) var: String,
    /// Whether it goes up.
    up: bool,
    /// Whether the test is false for the last int32 on that side, so that a
    /// step of 1 cannot leave int32.
    pub(super) safe: bool,
}

fn conjunct(test: &ast::Expr) -> &ast::Expr {
    match strip(test) {
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => conjunct(&b.left),
        e => e,
    }
}

/// `x` in `x` and `x * x`.
fn counted(e: &ast::Expr) -> Option<(&str, bool)> {
    match strip(e) {
        ast::Expr::Ident(i) => Some((&i.sym, false)),
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::Mul => match (counted(&b.left)?, counted(&b.right)?) {
            ((a, false), (b, false)) if a == b => Some((a, true)),
            _ => None,
        },
        _ => None,
    }
}

/// The variable that the test bounds, whether from above, whether it is false
/// at the end of int32, and by what.
fn bounded(test: &ast::Expr) -> Option<(&str, bool, bool, &ast::Expr)> {
    use ast::BinaryOp as B;
    let ast::Expr::Bin(b) = conjunct(test) else { return None };
    let (x, limit, up) = match (b.op, counted(&b.left), counted(&b.right)) {
        (B::Lt | B::LtEq, Some(x), _) => (x, &*b.right, true),
        (B::Gt | B::GtEq, Some(x), _) => (x, &*b.right, false),
        (B::Lt | B::LtEq, None, Some(x)) => (x, &*b.left, false),
        (B::Gt | B::GtEq, None, Some(x)) => (x, &*b.left, true),
        _ => return None,
    };
    // A square is bounded from above only.
    let strict = matches!(b.op, B::Lt | B::Gt) || x.1 || int_literal(limit).is_some_and(|c| c.abs() < i32::MAX as i64);
    (up || !x.1).then_some((x.0, up, strict, limit))
}

impl<'a> Compiler<'a> {
    /// The counter of `f`, whose variables are in scope.
    pub(super) fn int_counter(&mut self, func: &mut Func, f: &ast::ForStmt) -> R<Option<IntCounter>> {
        let Some((name, up, safe, limit)) = f.test.as_deref().and_then(bounded) else { return Ok(None) };
        if func.kind == Kind::Int || !matches!(&f.init, Some(ast::VarDeclOrExpr::VarDecl(v)) if v.kind == ast::VarDeclKind::Let && v.decls.iter().any(|d| matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == *name))) {
            return Ok(None);
        }
        let Some((var, Ty::Int, Slot::Local)) = func.local(name) else { return Ok(None) };
        let small = match strip(limit) {
            e if int_literal(e).is_some_and(|c| i32::try_from(c).is_ok()) => true,
            e @ (ast::Expr::Ident(_) | ast::Expr::Member(_)) => self.aside(func, e)?.0 == Ty::Int,
            _ => false,
        };
        Ok(small.then_some(IntCounter { var, up, safe }))
    }

    /// `let j = i * 2` of a loop: the counter starts as an i32, and the loop
    /// is left out if that is too large. Gives the local that tells whether
    /// it is not, or `None` if this is not such a loop.
    pub(super) fn counter_start(&mut self, func: &mut Func, f: &ast::ForStmt) -> R<Option<String>> {
        let Some((name, true, _, _)) = f.test.as_deref().and_then(bounded) else { return Ok(None) };
        let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init else { return Ok(None) };
        let [ast::VarDeclarator { name: ast::Pat::Ident(id), init: Some(init), .. }] = &v.decls[..] else { return Ok(None) };
        let arith = matches!(strip(init), ast::Expr::Bin(_));
        if func.kind == Kind::Int || v.kind != ast::VarDeclKind::Let || *id.id.sym != *name || func.captured.contains(name) || !arith || self.is_int32(func, init) {
            return Ok(None);
        }
        let Some((code, _)) = self.int64(func, init, false)? else { return Ok(None) };
        let (wide, fits) = (Self::wide(func), func.temp(Ty::Int));
        if self.guess_ty(func, name, Ty::Int) != Ty::Int {
            return Ok(None);
        }
        // Below int32 it would pass the test; no index is there.
        func.emit(&format!(
            "{code}local.tee {wide}\ni64.const -2147483648\ni64.lt_s\nif\nunreachable\nend\n\
             local.get {wide}\ni64.const 2147483647\ni64.le_s\nlocal.set {fits}\nlocal.get {wide}\ni32.wrap_i64"
        ));
        self.bind_local(func, name, Ty::Int);
        Ok(Some(fits))
    }

    fn wide(func: &mut Func) -> String {
        const WIDE: &str = "$wide";
        if !func.raw_locals.iter().any(|(l, _)| l == WIDE) {
            func.raw_locals.push((WIDE.into(), "i64".into()));
        }
        WIDE.into()
    }

    /// The update of a loop with counter `c`, right inside the loop.
    pub(super) fn count(&mut self, func: &mut Func, u: &ast::Expr, c: &IntCounter) -> R<()> {
        if let ast::Expr::Seq(s) = strip(u) {
            return s.exprs.iter().try_for_each(|e| self.count(func, e, c));
        }
        let (target, add, step) = match strip(u) {
            ast::Expr::Update(u) => (strip(&u.arg), u.op == ast::UpdateOp::PlusPlus, None),
            ast::Expr::Assign(a) if matches!(a.op, ast::AssignOp::AddAssign | ast::AssignOp::SubAssign) => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => {
                    let target = ast::Expr::Ident(i.id.clone());
                    return self.count_by(func, u, &target, a.op == ast::AssignOp::AddAssign, Some(&a.right), c);
                }
                _ => return self.effect(func, u),
            },
            _ => return self.effect(func, u),
        };
        self.count_by(func, u, target, add, step, c)
    }

    fn count_by(&mut self, func: &mut Func, u: &ast::Expr, target: &ast::Expr, add: bool, step: Option<&ast::Expr>, c: &IntCounter) -> R<()> {
        let ast::Expr::Ident(i) = target else { return self.effect(func, u) };
        if func.local(&i.sym).is_none_or(|l| l.0 != c.var) {
            return self.effect(func, u);
        }
        let (var, up) = (&c.var, c.up);
        let known = match step {
            None => Some(1),
            Some(s) => int_literal(s),
        };
        if known.is_some_and(|c| c < 0 || add != up) {
            return self.effect(func, u);
        }
        if known == Some(1) && c.safe {
            func.emit(&format!("local.get {var}\ni32.const 1\n{}\nlocal.set {var}", if up { "i32.add" } else { "i32.sub" }));
            return Ok(());
        }
        let step = match step {
            None => "i64.const 1\n".to_string(),
            Some(s) => match self.int64(func, s, true)? {
                Some((code, _)) => code,
                None => return self.effect(func, u),
            },
        };
        let wide = Self::wide(func);
        func.emit(&format!("local.get {var}\ni64.extend_i32_s\n{step}{}\nlocal.tee {wide}", if add { "i64.add" } else { "i64.sub" }));
        func.emit(&format!("i32.wrap_i64\nlocal.tee {var}\ni64.extend_i32_s\nlocal.get {wide}\ni64.ne"));
        if known.is_none() {
            // On the side where the test holds, the loop would go on.
            func.emit(&format!("if\nlocal.get {wide}\ni64.const 0\n{}\nif\nunreachable\nend\nbr 2\nend", if up { "i64.lt_s" } else { "i64.gt_s" }));
        } else {
            func.emit("br_if 1");
        }
        Ok(())
    }

    /// Code for the exact value of an expression of `+`, `-` and `*` on
    /// int32s, as an i64, and how many bits it may have; `None` for any other.
    /// With `index`, 0 may stand for -0.
    pub(super) fn int64(&mut self, func: &mut Func, e: &ast::Expr, index: bool) -> R<Option<(String, u32)>> {
        use ast::BinaryOp as B;
        let e = strip(e);
        if let Some(c) = int_literal(e) {
            return Ok(i32::try_from(c).is_ok().then(|| (format!("i64.const {c}\n"), 64 - c.unsigned_abs().leading_zeros())));
        }
        if let ast::Expr::Bin(b) = e {
            if matches!(b.op, B::Add | B::Sub | B::Mul) {
                let sum = b.op != B::Mul;
                let Some((mut l, mut m)) = self.int64(func, &b.left, index || sum)? else { return Ok(None) };
                let Some((mut r, mut n)) = self.int64(func, &b.right, index || sum)? else { return Ok(None) };
                if index && !sum {
                    // `(y * w + x) * 4`: with more than 34 bits it is no index.
                    for (code, bits, by) in [(&mut l, &mut m, &b.right), (&mut r, &mut n, &b.left)] {
                        if *bits > 34 && int_literal(by).is_some_and(|c| c > 0) {
                            let wide = Self::wide(func);
                            code.push_str(&format!(
                                "local.tee {wide}\ni64.const 0x200000000\ni64.add\ni64.const 0x400000000\ni64.ge_u\nif\nunreachable\nend\nlocal.get {wide}\n"
                            ));
                            *bits = 34;
                        }
                    }
                }
                let bits = if sum { m.max(n) + 1 } else { m + n };
                // From 2^53 a sum in f64 rounds; that stays far from any int32
                // only while what is added is small.
                if bits > 63 || (sum && m.max(n) > 52 && m.min(n) > 34) || (!sum && m.max(n) > 34) {
                    return Ok(None);
                }
                let same = matches!((strip(&b.left), strip(&b.right)), (ast::Expr::Ident(x), ast::Expr::Ident(y)) if x.sym == y.sym);
                if !sum && !index && !same && ![&b.left, &b.right].iter().any(|e| int_literal(e).is_some_and(|c| c > 0)) {
                    return Ok(None);
                }
                let op = match b.op {
                    B::Add => "i64.add",
                    B::Sub => "i64.sub",
                    _ => "i64.mul",
                };
                return Ok(Some((format!("{l}{r}{op}\n"), bits)));
            }
        }
        if !matches!(e, ast::Expr::Ident(_) | ast::Expr::Member(_)) && !self.is_int32(func, e) {
            return Ok(None);
        }
        if self.is_int32(func, e) {
            let before = std::mem::take(&mut func.code);
            let done = self.operand32(func, e);
            let code = std::mem::replace(&mut func.code, before);
            done?;
            return Ok(Some((format!("{code}i64.extend_i32_s\n"), 31)));
        }
        let (ty, code) = self.aside(func, e)?;
        Ok((ty == Ty::Int).then(|| (format!("{code}i64.extend_i32_s\n"), 31)))
    }

    /// How many bits the value of `e` may have, if it is made with `+`, `-` and
    /// `*` by a constant from int32s, `Math.imul` and codes of characters, and no
    /// step can round it in f64. Its low 32 bits are then those of the same
    /// operations on i32s. Only a code past the end makes it NaN.
    pub(super) fn sum_bits(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<u32>> {
        use ast::BinaryOp as B;
        let e = strip(e);
        let bits = match e {
            ast::Expr::Bin(b) if b.op == B::Mul => {
                let (of, by) = if int_literal(&b.right).is_some() { (&b.left, &b.right) } else { (&b.right, &b.left) };
                let Some(by) = int_literal(by) else { return Ok(None) };
                self.sum_bits(func, of)?.map(|m| m + 64 - by.unsigned_abs().leading_zeros())
            }
            ast::Expr::Bin(b) if matches!(b.op, B::Add | B::Sub) => {
                let Some(m) = self.sum_bits(func, &b.left)? else { return Ok(None) };
                self.sum_bits(func, &b.right)?.map(|n| m.max(n) + 1)
            }
            ast::Expr::Call(c) if super::is_member(&c.callee, "Math", "imul") && c.args.len() == 2 => Some(32),
            e if code_of(e).is_some() => (self.type_aside(func, code_of(e).expect("just checked")) == Ok(Ty::Str)).then_some(21),
            e => self.int_value(func, e).then_some(32),
        };
        Ok(bits.filter(|b| *b <= 53))
    }

    /// The low 32 bits of an `e` that has `sum_bits`: 0 if it is NaN.
    pub(super) fn low_bits(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        let nan = func.temp(Ty::Int);
        let at = func.code.len();
        if !self.low_part(func, e, &nan)? {
            return Ok(());
        }
        func.code.insert_str(at, &format!("i32.const 0\nlocal.set {nan}\n"));
        func.emit(&format!("i32.const 0\nlocal.get {nan}\ni32.eqz\nselect"));
        Ok(())
    }

    /// The same without that; whether `nan` may be set.
    fn low_part(&mut self, func: &mut Func, e: &ast::Expr, nan: &str) -> R<bool> {
        match strip(e) {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub | ast::BinaryOp::Mul) => {
                let l = self.low_part(func, &b.left, nan)?;
                let r = self.low_part(func, &b.right, nan)?;
                func.emit(match b.op {
                    ast::BinaryOp::Add => "i32.add",
                    ast::BinaryOp::Sub => "i32.sub",
                    _ => "i32.mul",
                });
                Ok(l || r)
            }
            e if code_of(e).is_some() => {
                let got = self.expr_opt(func, super::opt::sure(e))?;
                if !matches!(got, Ty::Num | Ty::Opt) {
                    self.coerce(func, e.span(), Ty::Opt, got)?;
                }
                let x = func.temp(Ty::Num);
                func.emit(&format!("local.tee {x}\nlocal.get {x}\nf64.ne\nlocal.get {nan}\ni32.or\nlocal.set {nan}\nlocal.get {x}\ni32.trunc_sat_f64_u"));
                Ok(true)
            }
            e => self.operand32(func, e).map(|()| false),
        }
    }

    /// An index such as `y * w + x`, computed in integers; `false` if it is
    /// not made of them.
    pub(super) fn int_index(&mut self, func: &mut Func, e: &ast::Expr) -> R<bool> {
        if func.kind == Kind::Int {
            return Ok(false);
        }
        // One below 0 is past every end as an unsigned number.
        if self.is_int32(func, e) {
            self.operand32(func, e)?;
            return Ok(true);
        }
        if !matches!(strip(e), ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub | ast::BinaryOp::Mul)) {
            return Ok(false);
        }
        let Some((code, _)) = self.int64(func, e, true)? else { return Ok(false) };
        let wide = Self::wide(func);
        func.emit(&format!("{code}local.tee {wide}\ni64.const 0xFFFFFFFF\ni64.gt_u\nif\nunreachable\nend\nlocal.get {wide}\ni32.wrap_i64"));
        Ok(true)
    }
}

/// `s` of `s.charCodeAt(i)` and `s.codePointAt(i)!`.
fn code_of(e: &ast::Expr) -> Option<&ast::Expr> {
    let ast::Expr::Call(c) = super::opt::sure(e) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(f) else { return None };
    (matches!(&*p.sym, "charCodeAt" | "codePointAt") && c.args.len() == 1 && c.args[0].spread.is_none()).then_some(obj)
}
