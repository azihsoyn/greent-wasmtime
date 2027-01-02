//! `Ty::Opt`, a number or `undefined` without a box: an f64 where one NaN
//! stands for `undefined`. JavaScript files get it for elements of arrays and
//! what holds them (`untyped.rs`), where the source never says that a value
//! is there.
//!
//! As a number the value needs no conversion: `undefined` is NaN there. A
//! number that is stored as an `Opt` can be that NaN too, as WebAssembly's
//! operators can hand on the bits of their operands, so it becomes the usual
//! NaN first. Only what asks for it (`Func::opt`) sees the f64; anywhere else
//! the value is boxed as an `unknown`.

use swc_common::Spanned;
use swc_ecma_ast as ast;

use super::{Compiler, Func, R, Ty};

/// The name of the type in the types that `untyped.rs` writes.
pub(super) const NAME: &str = "__Opt";
/// `undefined`.
pub(super) const UNDEFINED: &str = "f64.const nan:0x8000000000001";

const FUNCS: &str = r#"
(func $opt_box (param $x f64) (result eqref)
  (if (i64.eq (i64.reinterpret_f64 (local.get $x)) (i64.const 0x7ff8000000000001)) (then (return (global.get $undef))))
HOLE_BOX  (struct.new $Num (local.get $x)))
(func $opt_of (param $x f64) (result f64)
  (select (local.get $x) (f64.const nan) (f64.eq (local.get $x) (local.get $x))))
(func $opt_take (param $v eqref) (result f64)
HOLE_TAKE  (if (ref.test (ref $Und) (local.get $v)) (then (return (f64.const nan:0x8000000000001))))
  (call $opt_of (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v)))))
;; For a parameter that was only given int32s: others, and -0, trap.
(func $opt_int (param $v eqref) (result i32)
  (local $x f64) (local $i i32)
  (local.set $x (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v))))
  (local.set $i (i32.trunc_sat_f64_s (local.get $x)))
  (if (i64.ne (i64.reinterpret_f64 (f64.convert_i32_s (local.get $i))) (i64.reinterpret_f64 (local.get $x))) (then (unreachable)))
  (local.get $i))
(func $opt_is (param $v eqref) (result i32)
  (i32.or (ref.test (ref $Num) (local.get $v)) (ref.test (ref $Und) (local.get $v))))
(func $opt_same (param $a f64) (param $b f64) (result i32)
  (i32.or (f64.eq (local.get $a) (local.get $b))
    (i32.and (i64.lt_u (i64.sub (i64.reinterpret_f64 (local.get $a)) (i64.const 0x7ff8000000000001)) (i64.const 2))
             (i64.lt_u (i64.sub (i64.reinterpret_f64 (local.get $b)) (i64.const 0x7ff8000000000001)) (i64.const 2)))))
"#;

/// Adds the functions, if they are used.
pub(super) fn add(out: &mut String) {
    if out.contains("call $opt_") {
        let holes = out.contains("global.get $hole") || out.contains("nan:0x8000000000002");
        let line = |s: &'static str| if holes { s } else { "" };
        let funcs = FUNCS
            .replace("HOLE_BOX", line("  (if (i64.eq (i64.reinterpret_f64 (local.get $x)) (i64.const 0x7ff8000000000002)) (then (return (global.get $hole))))\n"))
            .replace("HOLE_TAKE", line("  (if (ref.eq (global.get $hole) (local.get $v)) (then (return (f64.const nan:0x8000000000002))))\n"));
        out.push_str(&funcs);
    }
}

/// Which expression `Func::opt` is about.
pub(super) fn id(e: &ast::Expr) -> usize {
    std::ptr::from_ref(super::strip(e)) as usize
}

/// Which read the member `m` is, for `Func::receiver`.
pub(super) fn of_member(m: &ast::MemberExpr) -> usize {
    std::ptr::from_ref(m) as usize
}

/// For `xs[i].length` and `xs[i].trim()`: the read of `xs[i]`.
pub(super) fn receiver(obj: &ast::Expr) -> usize {
    match super::strip(obj) {
        ast::Expr::Member(m) => of_member(m),
        _ => 0,
    }
}

impl Compiler<'_> {
    /// `e`, which may be left on the stack as an `Opt`.
    pub(super) fn expr_opt(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        func.opt = id(e);
        self.expr(func, e)
    }

    /// Whether `e` is `xs[i]` with an array of numbers, which may be past the
    /// end, next to a number (`beside`): there, `undefined` counts as NaN.
    pub(super) fn as_nan(&mut self, func: &mut Func, e: &ast::Expr, beside: bool) -> bool {
        let ast::Expr::Member(m @ ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) = sure(e) else { return false };
        beside
            && func.missing == super::records::Missing::Trap
            && !self.in_javascript
            && !super::records::in_loop(func, m)
            && !func.name.starts_with("__")
            && matches!(self.type_aside(func, obj), Ok(Ty::Arr(k)) if self.elem(k) == Ty::Num && k >= super::typed::STORES.len())
    }

    /// `m.get(k)` with a `Map<K, number>`, where an `Opt` is asked for: the
    /// number without a box.
    pub(super) fn map_number(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<Ty>> {
        let ast::Expr::Call(c) = e else { return Ok(None) };
        let (ast::Callee::Expr(f), [key @ ast::ExprOrSpread { spread: None, .. }], None) = (&c.callee, &c.args[..], &c.type_args) else { return Ok(None) };
        let ast::Expr::Member(m) = super::strip(f) else { return Ok(None) };
        if !matches!(&m.prop, ast::MemberProp::Ident(i) if &*i.sym == "get") || func.name.starts_with("__") {
            return Ok(None);
        }
        let Ok(Ty::Obj(map)) = self.type_aside(func, &m.obj) else { return Ok(None) };
        let Some((name, of)) = &self.classes[map].generic else { return Ok(None) };
        let (&[k, v], "Map") = (&of[..], name.as_str()) else { return Ok(None) };
        // A class of the program that extends this one can have its own `get`.
        if v != Ty::Num || !matches!(k, Ty::Num | Ty::Str) || self.classes.iter().any(|c| c.parent == Some(map)) {
            return Ok(None);
        }
        let given = self.type_aside(func, &key.expr)?;
        if given != k && !(given == Ty::Int && k == Ty::Num) {
            return Ok(None);
        }
        let helper = if k == Ty::Str { "__textNumberIn" } else { "__numberIn" };
        let args = vec![super::records::arg((*m.obj).clone()), key.clone()];
        let ty = self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(super::records::ident(helper, c.span))), args, ..c.clone() })?;
        Ok(Some(ty))
    }

    pub(super) fn aside_opt(&mut self, func: &mut Func, e: &ast::Expr) -> R<(Ty, String)> {
        func.opt = id(e);
        self.aside(func, e)
    }

    /// Boxes an `Opt`; leaves any other value.
    pub(super) fn boxed(&self, func: &mut Func, ty: Ty) -> Ty {
        if ty != Ty::Opt {
            return ty;
        }
        func.emit("call $opt_box");
        self.unknown()
    }

    /// The code for the `undefined` that a value of type `ty` can be.
    pub(super) fn undefined_of(&self, ty: Ty) -> &'static str {
        if ty == Ty::Opt { UNDEFINED } else { "global.get $undef" }
    }

    /// Turns the number on the stack into an `Opt`.
    pub(super) fn to_opt(func: &mut Func) {
        let x = func.temp(Ty::Num);
        func.emit(&format!("local.tee {x}\nf64.const nan\nlocal.get {x}\nlocal.get {x}\nf64.eq\nselect"));
    }
}

/// Elements of arrays in JavaScript, where any index can be read or stored.
impl Compiler<'_> {
    /// The index `e` in an i32 local: 0xFFFFFFFF, past every end, if it is
    /// no index. With it, the code for the number that it is. `None` if `e`
    /// is not a number.
    pub(super) fn element_index(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<(String, String)>> {
        let i = func.temp(Ty::Int);
        if self.is_int32(func, e) {
            self.operand32(func, e)?;
            func.emit(&format!("local.set {i}"));
            return Ok(Some((i.clone(), format!("local.get {i}\nf64.convert_i32_s\n"))));
        }
        // `i + 1` and `i - 1` wrap around to what is past every end.
        if let ast::Expr::Bin(b) = super::strip(e) {
            let small = matches!(super::strip(&b.right), ast::Expr::Lit(ast::Lit::Num(n)) if n.value.fract() == 0.0 && n.value.abs() < 1e6);
            if small && func.kind != super::Kind::Int && matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub) && (self.is_int32(func, &b.left) || matches!(super::strip(&b.left), ast::Expr::Ident(_)) && self.aside(func, &b.left)?.0 == Ty::Int) {
                let (from, op) = (func.temp(Ty::Int), if b.op == ast::BinaryOp::Add { "add" } else { "sub" });
                self.operand32(func, &b.left)?;
                func.emit(&format!("local.tee {from}"));
                self.operand32(func, &b.right)?;
                func.emit(&format!("i32.{op}\nlocal.set {i}"));
                let ast::Expr::Lit(ast::Lit::Num(n)) = super::strip(&b.right) else { unreachable!("as `small` says") };
                return Ok(Some((i, format!("local.get {from}\nf64.convert_i32_s\nf64.const {}\nf64.{op}\n", n.value))));
            }
        }
        // `y * w + x`, as in `int_index`.
        if func.kind != super::Kind::Int && matches!(super::strip(e), ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub | ast::BinaryOp::Mul)) {
            if let Some((code, _)) = self.int64(func, e, true)? {
                let wide = format!("$iw{}", func.raw_locals.len());
                func.raw_locals.push((wide.clone(), "i64".into()));
                func.emit(&format!("{code}local.tee {wide}\ni32.wrap_i64\ni32.const -1\nlocal.get {wide}\ni64.const 0xFFFFFFFF\ni64.le_u\nselect\nlocal.set {i}"));
                return Ok(Some((i, format!("local.get {wide}\nf64.convert_i64_s\n"))));
            }
        }
        let before = std::mem::take(&mut func.code);
        let ty = self.expr_opt(func, e);
        let code = std::mem::replace(&mut func.code, before);
        match ty? {
            Ty::Int => {
                func.code.push_str(&code);
                func.emit(&format!("local.set {i}"));
                Ok(Some((i.clone(), format!("local.get {i}\nf64.convert_i32_s\n"))))
            }
            Ty::Num | Ty::Opt => {
                func.code.push_str(&code);
                let x = func.temp(Ty::Num);
                func.emit(&format!(
                    "local.tee {x}\ni32.trunc_sat_f64_u\nlocal.tee {i}\nf64.convert_i32_u\nlocal.get {x}\nf64.ne\nif\ni32.const -1\nlocal.set {i}\nend"
                ));
                Ok(Some((i, format!("local.get {x}\n"))))
            }
            _ => Ok(None),
        }
    }

    /// `s[e]` with a string on the stack, in JavaScript: a string, or
    /// undefined; `None` if `e` is not a number, with the string still there.
    pub(super) fn char_read(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<Ty>> {
        let s = func.temp(Ty::Str);
        func.emit(&format!("local.set {s}"));
        let Some((i, _)) = self.element_index(func, e)? else {
            func.emit(&format!("local.get {s}"));
            return Ok(None);
        };
        let ty = self.optional(Ty::Str);
        self.use_str_fn("$str_sub");
        func.emit(&format!(
            "local.get {i}\nlocal.get {s}\nstruct.get $S 0\ni32.lt_u\nif (result {})\nlocal.get {s}\nlocal.get {i}\nlocal.get {i}\ni32.const 1\ni32.add\ncall $str_sub",
            self.wt(ty)
        ));
        func.code.push_str(super::unions::to_union_code(Ty::Str));
        func.emit(&format!("else\n{}\nend", self.undefined_of(ty)));
        Ok(Some(ty))
    }

    /// `a[e]` with an array of type `Ty::Arr(k)` on the stack; `None` if `e`
    /// is not a number, with the array still there.
    pub(super) fn element_read(&mut self, func: &mut Func, k: usize, e: &ast::Expr, missing: super::records::Missing) -> R<Option<Ty>> {
        use super::records::Missing;
        let v = func.temp(Ty::Arr(k));
        func.emit(&format!("local.set {v}"));
        let Some((i, key)) = self.element_index(func, e)? else {
            func.emit(&format!("local.get {v}"));
            return Ok(None);
        };
        let below = self.decls.contains_key("__belowList");
        let missing = if below { Missing::Undefined } else { missing };
        let missing = if missing == Missing::False && matches!(self.elem(k), Ty::Bool | Ty::Str) { missing } else { Missing::Undefined };
        let ty = self.element_or(func, k, &v, &i, missing);
        if below {
            let r = func.temp(ty);
            func.emit(&format!("local.set {r}"));
            func.code.push_str(&key);
            func.emit("f64.const 0\nf64.ge");
            func.code.push_str(&key);
            func.emit("f64.trunc");
            func.code.push_str(&key);
            func.emit(&format!("f64.eq\ni32.and\ni32.eqz\nif (result {})", self.wt(ty)));
            func.scopes.push(Default::default());
            func.code.push_str(&key);
            let at = format!("%below{}", func.label_ids);
            func.label_ids += 1;
            self.bind_local(func, &at, Ty::Num);
            func.emit(&format!("local.get {v}"));
            let got = self.library_call(func, e.span(), "__belowList", Ty::Arr(k), vec![super::records::arg(super::records::ident(&at, e.span()))], None)?;
            self.coerce(func, e.span(), ty, got)?;
            func.scopes.pop();
            func.emit(&format!("else\nlocal.get {r}\nend"));
        }
        // An object or array that may be missing keeps its type.
        if missing == Missing::False || ty == Ty::Opt || matches!(self.non_nullish(ty), Ty::Obj(_) | Ty::Arr(_)) {
            return Ok(Some(ty));
        }
        let unknown = self.unknown();
        self.coerce(func, e.span(), unknown, ty)?;
        Ok(Some(unknown))
    }

    /// `a[e] = right`, or `a[e] op= right`, for an array of type
    /// `Ty::Arr(k)`; `None` if `e` is not a number. Storing right after the
    /// end adds an element.
    pub(super) fn element_store(&mut self, func: &mut Func, k: usize, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Option<Ty>> {
        let ast::MemberProp::Computed(c) = &m.prop else { return Ok(None) };
        // `xs[v.id]` with an `any`: the number that it has to be.
        let any = !self.loose_arrays(func) && !self.is_int32(func, &c.expr) && {
            let t = self.type_aside(func, &c.expr)?;
            self.is_unknown(t)
        };
        if !any && !self.element_is_number(func, &c.expr)? {
            return Ok(None);
        }
        let (span, elem, array) = (m.span, self.elem(k), Ty::Arr(k));
        self.impure(func);
        if !self.grow(func, k) {
            return Ok(Some(if keep { self.unknown() } else { Ty::Void }));
        }
        func.scopes.push(Default::default());
        let n = func.label_ids;
        func.label_ids += 1;
        let (o, i, v) = (format!("%o{n}"), format!("%i{n}"), format!("%v{n}"));
        let name = |n: &str| super::records::ident(n, span);
        let got = self.expr(func, &m.obj)?;
        let got = self.holder(func, &m.obj, got, &m.prop, op.is_none())?;
        debug_assert!(got == array);
        let a = func.temp(array);
        func.emit(&format!("local.tee {a}"));
        self.bind_local(func, &o, array);
        // The compile before this one can have said that the key is a number.
        let index = if any { None } else { self.element_index(func, &c.expr)? };
        let (at, key) = if let Some(index) = index {
            index
        } else {
            let got = self.expr(func, &c.expr)?;
            self.to_number(func, c.expr.span(), got)?;
            let (x, i) = (func.temp(Ty::Num), func.temp(Ty::Int));
            func.emit(&format!("local.tee {x}\ni32.trunc_sat_f64_u\nlocal.tee {i}\nf64.convert_i32_u\nlocal.get {x}\nf64.ne\nif\nunreachable\nend"));
            (i, "f64.const 0\n".into())
        };
        let value = match op {
            None => right.clone(),
            Some(op) => {
                func.emit(&format!("local.get {at}"));
                self.bind_local(func, &i, Ty::Int);
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(name(&i)) });
                let left = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(name(&o)), prop }));
                ast::Expr::Bin(ast::BinExpr { span, op, left, right: Box::new(right.clone()) })
            }
        };
        let got = self.init(func, &value, Some(elem), super::records::Missing::Trap)?;
        self.coerce(func, right.span(), elem, got)?;
        if !func.name.starts_with("__") && !(self.at)(span).starts_with("library.ts:") {
            self.solid(func, elem);
        }
        let x = func.temp(elem);
        func.emit(&format!("local.tee {x}"));
        self.bind_local(func, &v, elem);
        func.emit(&format!(
            "local.get {at}\nlocal.get {a}\nstruct.get $V{k} 1\ni32.lt_u\nif\nlocal.get {a}\nstruct.get $V{k} 0\nlocal.get {at}\nlocal.get {x}\narray.set $A{k}\nelse\n\
             local.get {at}\nlocal.get {a}\nstruct.get $V{k} 1\ni32.eq\nif\nlocal.get {a}\nlocal.get {x}\ncall $push_A{k}\ndrop\nelse"
        ));
        if !self.loose_arrays(func) {
            if elem == Ty::Bool || (self.at)(span).starts_with("library.ts:") {
                // What is missing could not be told from `false`. The library
                // leaves nothing out.
                func.emit("unreachable\nend\nend");
                let gives = if keep { self.expr(func, &name(&v))? } else { Ty::Void };
                func.scopes.pop();
                return Ok(Some(gives));
            }
            // Further away: what is between is stored later, as a rule. Until
            // then a number is `undefined` and NaN, and others are null.
            let hole = if elem == Ty::Num { UNDEFINED } else { self.zero(elem) };
            self.spec.holes = true;
            func.emit(&format!(
                "local.get {at}\ni32.const 0\ni32.lt_s\nif\nunreachable\nend\nloop\nlocal.get {a}\n{hole}\ncall $push_A{k}\nlocal.get {at}\ni32.lt_u\nbr_if 0\nend\n\
                 local.get {a}\nlocal.get {x}\ncall $push_A{k}\ndrop\nend\nend"
            ));
            let gives = if keep { self.expr(func, &name(&v))? } else { Ty::Void };
            func.scopes.pop();
            return Ok(Some(gives));
        }
        // Further away, or no index at all.
        func.code.push_str(&key);
        let far = format!("%k{n}");
        self.bind_local(func, &far, Ty::Num);
        func.emit(&format!("local.get {a}"));
        self.any_method(func, span, "__put", &[super::records::arg(name(&far)), super::records::arg(name(&v))])?;
        func.emit("drop\nend\nend");
        let gives = if keep { self.expr_opt(func, &name(&v))? } else { Ty::Void };
        func.scopes.pop();
        Ok(Some(gives))
    }

    pub(super) fn element_is_number(&mut self, func: &mut Func, e: &ast::Expr) -> R<bool> {
        Ok(self.is_int32(func, e) || matches!(self.aside_opt(func, e)?.0, Ty::Num | Ty::Int | Ty::Opt))
    }
}

/// `xs[i]` for `xs[i]!`, which says nothing about a value that is not there.
pub(super) fn sure(e: &ast::Expr) -> &ast::Expr {
    match super::strip(e) {
        ast::Expr::TsNonNull(n) => sure(&n.expr),
        e => e,
    }
}
