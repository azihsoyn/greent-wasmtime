//! Unions such as `number | string`: an `anyref`. A number is boxed in a
//! `$Num` struct, a boolean is an `i31ref`, and the rest are their own
//! references. `typeof`, `instanceof` and comparing with `null` narrow a
//! variable in the branches they guard (and after an `if` that leaves).

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{Compiler, Func, R, Ty, Var};

/// What `typeof` says of a value of this (non-union) type.
fn type_of(t: Ty) -> &'static str {
    match t {
        Ty::Int | Ty::Num => "number",
        Ty::Str => "string",
        Ty::Bool => "boolean",
        Ty::Fn(_) => "function",
        Ty::Obj(_) | Ty::Arr(_) | Ty::Null => "object",
        Ty::Void => "undefined",
        Ty::Union(_) => unreachable!(),
    }
}

fn order(t: &Ty) -> (u8, usize) {
    match *t {
        Ty::Null => (0, 0),
        Ty::Bool => (1, 0),
        Ty::Int | Ty::Num => (2, 0),
        Ty::Str => (3, 0),
        Ty::Obj(c) => (4, c),
        Ty::Arr(a) => (5, a),
        Ty::Fn(f) => (6, f),
        Ty::Void | Ty::Union(_) => (7, 0),
    }
}

impl<'a> Compiler<'a> {
    /// The type of a value of any of `members`: one of them, a nullable
    /// reference (`C | null`), or a union.
    pub(super) fn union_of(&self, members: Vec<Ty>) -> Ty {
        let mut flat = Vec::new();
        for m in members {
            match m {
                Ty::Union(u) => flat.extend(self.unions.borrow()[u].iter().copied()),
                Ty::Int => flat.push(Ty::Num),
                m => flat.push(m),
            }
        }
        flat.sort_by_key(order);
        flat.dedup();
        match flat.as_slice() {
            [t] => return *t,
            [Ty::Null, t @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))] => return *t,
            _ => {}
        }
        let mut unions = self.unions.borrow_mut();
        let i = match unions.iter().position(|u| *u == flat) {
            Some(i) => i,
            None => {
                unions.push(flat);
                unions.len() - 1
            }
        };
        Ty::Union(i)
    }

    pub(super) fn members(&self, u: usize) -> Vec<Ty> {
        self.unions.borrow()[u].clone()
    }

    /// Whether a value of type `got` is a value of union `u`.
    pub(super) fn in_union(&self, u: usize, got: Ty) -> bool {
        let members = self.members(u);
        match got {
            Ty::Union(v) => self.members(v).iter().all(|g| self.in_union(u, *g)),
            Ty::Null => members.iter().any(|m| matches!(m, Ty::Null | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))),
            g => members.iter().any(|m| *m != Ty::Null && self.assignable(*m, g)),
        }
    }

    /// Turns the value of type `got` on the stack into a union's `anyref`.
    pub(super) fn to_union(&self, func: &mut Func, got: Ty) {
        func.code.push_str(to_union_code(got));
    }

    /// Turns a union's `anyref` on the stack into a value of member (or
    /// narrower union) `t`; traps if it is not one.
    pub(super) fn from_union(&self, func: &mut Func, t: Ty) {
        match t {
            Ty::Num => func.emit("ref.cast (ref $Num)\nstruct.get $Num 0"),
            Ty::Bool => func.emit("ref.cast (ref i31)\ni31.get_s"),
            Ty::Str => func.emit("ref.cast (ref $S)"),
            Ty::Union(_) | Ty::Null => {}
            t => func.emit(&format!("ref.cast {}", self.wt(t))),
        }
    }

    /// Whether the `anyref` on the stack holds a value of member `t`.
    fn test(&self, func: &mut Func, t: Ty) {
        match t {
            Ty::Num | Ty::Int => func.emit("ref.test (ref $Num)"),
            Ty::Bool => func.emit("ref.test (ref i31)"),
            Ty::Str => func.emit("ref.test (ref $S)"),
            Ty::Null => func.emit("ref.is_null"),
            Ty::Obj(c) => func.emit(&format!("ref.test (ref ${})", self.cname(c))),
            Ty::Arr(a) if self.grows(a) => func.emit(&format!("ref.test (ref $V{a})")),
            Ty::Arr(a) => func.emit(&format!("ref.test (ref $A{a})")),
            Ty::Fn(f) => func.emit(&format!("ref.test (ref $FN{f})")),
            Ty::Void | Ty::Union(_) => func.emit("drop\ni32.const 0"),
        }
    }

    /// `typeof x === "name"` on a union `anyref` on the stack, as an i32.
    fn test_typeof(&self, func: &mut Func, u: usize, name: &str) {
        let hits: Vec<Ty> = self.members(u).into_iter().filter(|m| type_of(*m) == name).collect();
        self.test_any(func, &hits);
    }

    /// Whether the `anyref` on the stack holds a value of any of `hits`.
    fn test_any(&self, func: &mut Func, hits: &[Ty]) {
        if let [t] = hits {
            return self.test(func, *t);
        }
        let t = format!("$ut{}", func.raw_locals.len());
        func.raw_locals.push((t.clone(), "anyref".into()));
        func.emit(&format!("local.set {t}\ni32.const 0"));
        for h in hits {
            func.emit(&format!("local.get {t}"));
            self.test(func, *h);
            func.emit("i32.or");
        }
    }

    /// `typeof e`, as a string.
    pub(super) fn type_of_expr(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        let ty = self.expr(func, e)?;
        let Ty::Union(u) = ty else {
            if ty != Ty::Void {
                func.emit("drop");
            }
            return Ok(self.string_units(func, type_of(ty).encode_utf16().collect()));
        };
        let t = format!("$ut{}", func.raw_locals.len());
        func.raw_locals.push((t.clone(), "anyref".into()));
        func.emit(&format!("local.set {t}"));
        let mut names: Vec<&str> = self.members(u).iter().map(|m| type_of(*m)).collect();
        names.dedup();
        // Test each name but the last; the last is what is left.
        let last = names.pop().unwrap();
        for name in &names {
            func.emit(&format!("local.get {t}"));
            self.test_typeof(func, u, name);
            func.emit("if (result (ref null $S))");
            self.string_units(func, name.encode_utf16().collect());
            func.emit("else");
        }
        self.string_units(func, last.encode_utf16().collect());
        for _ in &names {
            func.emit("end");
        }
        Ok(Ty::Str)
    }

    /// `typeof x === "name"` (or `!==`) with `x` a union: a test, not a
    /// string comparison. `None` if `b` is not that.
    pub(super) fn typeof_compare(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Option<Ty>> {
        let Some((arg, name, negate)) = typeof_test(b) else { return Ok(None) };
        let (ty, code) = self.aside(func, arg)?;
        let Ty::Union(u) = ty else { return Ok(None) };
        func.code.push_str(&code);
        self.test_typeof(func, u, &name);
        if negate {
            func.emit("i32.eqz");
        }
        Ok(Some(Ty::Bool))
    }

    /// The class called `name`, or every instance of it if it is generic.
    fn classes_named(&self, name: &str) -> Option<Vec<Ty>> {
        if self.generic_classes.contains_key(name) {
            let of = |c: &super::Class| matches!(&c.generic, Some((g, _)) if g == name);
            return Some((0..self.classes.len()).filter(|&c| of(&self.classes[c])).map(Ty::Obj).collect());
        }
        self.class_ids.get(name).map(|&c| vec![Ty::Obj(c)])
    }

    /// `x instanceof C`, for an object or a union `x`.
    pub(super) fn instance_of(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        let ast::Expr::Ident(c) = &*b.right else {
            return self.err(b.right.span(), "`instanceof` needs a class name");
        };
        let Some(classes) = self.classes_named(&c.sym) else {
            return self.err(c.span, format!("`{}` is not a class", c.sym));
        };
        match self.expr(func, &b.left)? {
            Ty::Obj(_) | Ty::Union(_) | Ty::Null => self.test_any(func, &classes),
            t => return self.err(b.left.span(), format!("{} is never an instance of a class", self.tn(t))),
        }
        Ok(Ty::Bool)
    }

    /// The narrowings `test` proves of union variables when it is true (or,
    /// with `negate`, false): each variable's key and narrower type.
    pub(super) fn narrowings(&self, func: &Func, test: &ast::Expr, negate: bool) -> Vec<(String, Ty)> {
        self.narrow_more(func, test, negate, &[])
    }

    /// `narrowings` where `so_far` holds on top of what `func` knows.
    fn narrow_more(&self, func: &Func, test: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> Vec<(String, Ty)> {
        use ast::BinaryOp as B;
        let both = |l: &ast::Expr, r: &ast::Expr| {
            let mut all = so_far.to_vec();
            all.extend(self.narrow_more(func, l, negate, &all));
            all.extend(self.narrow_more(func, r, negate, &all));
            all.split_off(so_far.len())
        };
        match super::strip(test) {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.narrow_more(func, &u.arg, !negate, so_far),
            ast::Expr::Bin(b) if b.op == B::LogicalAnd && !negate => both(&b.left, &b.right),
            ast::Expr::Bin(b) if b.op == B::LogicalOr && negate => both(&b.left, &b.right),
            // The left side decided, or the right one after it: what both say.
            ast::Expr::Bin(b) if matches!(b.op, B::LogicalAnd | B::LogicalOr) => {
                let left = self.narrow_more(func, &b.left, negate, so_far);
                let mut right = so_far.to_vec();
                right.extend(self.narrow_more(func, &b.left, !negate, so_far));
                right.extend(self.narrow_more(func, &b.right, negate, &right));
                let right = right.split_off(so_far.len());
                let last = |all: &[(String, Ty)], key: &str| all.iter().rev().find(|(k, _)| k == key).map(|(_, t)| *t);
                let mut out: Vec<(String, Ty)> = Vec::new();
                for (key, _) in &left {
                    if let (Some(l), Some(r), None) = (last(&left, key), last(&right, key), last(&out, key)) {
                        out.push((key.clone(), self.union_of(vec![l, r])));
                    }
                }
                out
            }
            ast::Expr::Bin(b) => {
                // `typeof x === "name"`, `x === null` and `x instanceof C`.
                let (x, keep): (&ast::Expr, Box<dyn Fn(Ty) -> bool>) = if let Some((arg, name, neg)) = typeof_test(b) {
                    let want = neg == negate;
                    (arg, Box::new(move |m: Ty| (type_of(m) == name) == want))
                } else if let Some((arg, neg)) = null_test(b) {
                    let want = neg == negate;
                    (arg, Box::new(move |m: Ty| (m == Ty::Null) == want))
                } else if b.op == B::InstanceOf {
                    let ast::Expr::Ident(c) = &*b.right else { return Vec::new() };
                    let Some(classes) = self.classes_named(&c.sym) else { return Vec::new() };
                    let me = self;
                    let sub = move |m: Ty| {
                        matches!(m, Ty::Obj(k) if classes.iter().any(|c| matches!(c, Ty::Obj(c) if me.subclass(k, *c))))
                    };
                    if negate {
                        (&*b.left, Box::new(move |m: Ty| !sub(m)))
                    } else {
                        (&*b.left, Box::new(sub))
                    }
                } else {
                    return Vec::new();
                };
                let ast::Expr::Ident(i) = super::strip(x) else { return Vec::new() };
                let Some((key, declared @ Ty::Union(_))) = self.var_key(func, &i.sym) else { return Vec::new() };
                let now = so_far.iter().rev().chain(func.narrow.iter().rev()).find(|(k, _)| *k == key);
                let Ty::Union(u) = now.map_or(declared, |(_, t)| *t) else { return Vec::new() };
                let kept: Vec<Ty> = self.members(u).into_iter().filter(|m| keep(*m)).collect();
                if kept.is_empty() {
                    return Vec::new();
                }
                // `x instanceof C` makes `x` a `C`, whichever subclass it is.
                if let (B::InstanceOf, false, ast::Expr::Ident(c)) = (b.op, negate, &*b.right) {
                    let mut classes = self.classes_named(&c.sym).unwrap_or_default();
                    classes.retain(|c| kept.iter().any(|m| matches!((m, c), (Ty::Obj(k), Ty::Obj(c)) if self.subclass(*k, *c))));
                    return vec![(key, self.union_of(classes))];
                }
                vec![(key, self.union_of(kept))]
            }
            _ => Vec::new(),
        }
    }

    /// The key a variable's narrowing is kept under, and its declared type.
    fn var_key(&self, func: &Func, name: &str) -> Option<(String, Ty)> {
        match self.var(func, Span::default(), name).ok()? {
            (Var::Local(w, _), t) | (Var::Global(w), t) => Some((w, t)),
        }
    }

    /// The type a read of `var` (declared `ty`) gives here, converting the
    /// value on the stack if a test narrowed it.
    pub(super) fn narrowed_read(&self, func: &mut Func, var: &Var, ty: Ty) -> Ty {
        let Ty::Union(_) = ty else { return ty };
        let key = match var {
            Var::Local(w, _) | Var::Global(w) => w,
        };
        match func.narrow.iter().rev().find(|(k, _)| k == key) {
            Some((_, t)) => {
                let t = *t;
                self.from_union(func, t);
                t
            }
            None => ty,
        }
    }

    /// An assignment to a narrowed variable must keep it what it was
    /// narrowed to.
    pub(super) fn check_narrowed_store(&self, func: &Func, span: Span, var: &Var, got: Ty) -> R<()> {
        let key = match var {
            Var::Local(w, _) | Var::Global(w) => w,
        };
        if let Some((_, t)) = func.narrow.iter().rev().find(|(k, _)| k == key) {
            if !self.assignable(*t, got) {
                return self.err(
                    span,
                    format!("assigning {} to a variable narrowed to {} is not supported yet", self.tn(got), self.tn(*t)),
                );
            }
        }
        Ok(())
    }

    /// The `$Num` type, if a union is used.
    pub(super) fn union_type_defs(&self) -> &'static str {
        if self.unions.borrow().is_empty() { "" } else { "(type $Num (struct (field f64)))\n" }
    }

    /// `console.log` of a union of numbers, strings, booleans and null.
    pub(super) fn print_union(&mut self, func: &mut Func, span: Span, u: usize) -> R<()> {
        let members = self.members(u);
        if let Some(m) = members.iter().find(|m| !matches!(m, Ty::Num | Ty::Str | Ty::Bool | Ty::Null)) {
            return self.err(span, format!("printing {} is not supported yet", self.tn(*m)));
        }
        self.use_str_fn("$u_print");
        func.emit("call $u_print");
        Ok(())
    }

    /// A union as a condition: JavaScript's truthiness of what it holds.
    pub(super) fn union_cond(&mut self, func: &mut Func) {
        self.use_str_fn("$u_truthy");
        func.emit("call $u_truthy");
    }
}

/// The code that turns a value of type `t` into a union's `anyref`.
pub(super) fn to_union_code(t: Ty) -> &'static str {
    match t {
        Ty::Int => "f64.convert_i32_s\nstruct.new $Num\n",
        Ty::Num => "struct.new $Num\n",
        Ty::Bool => "ref.i31\n",
        _ => "",
    }
}

/// `typeof x === "name"` and the like: `x`, the name, and whether it is
/// `!==` or `!=`.
fn typeof_test(b: &ast::BinExpr) -> Option<(&ast::Expr, String, bool)> {
    use ast::BinaryOp as B;
    let negate = match b.op {
        B::EqEqEq | B::EqEq => false,
        B::NotEqEq | B::NotEq => true,
        _ => return None,
    };
    let pick = |a: &'_ ast::Expr, s: &'_ ast::Expr| -> Option<(String, String)> {
        let ast::Expr::Unary(u) = super::strip(a) else { return None };
        if u.op != ast::UnaryOp::TypeOf {
            return None;
        }
        let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(s) else { return None };
        Some((String::new(), s.value.to_string_lossy().into_owned()))
    };
    let (arg, name) = if let Some((_, n)) = pick(&b.left, &b.right) {
        let ast::Expr::Unary(u) = super::strip(&b.left) else { unreachable!() };
        (&*u.arg, n)
    } else if let Some((_, n)) = pick(&b.right, &b.left) {
        let ast::Expr::Unary(u) = super::strip(&b.right) else { unreachable!() };
        (&*u.arg, n)
    } else {
        return None;
    };
    Some((arg, name, negate))
}

/// `x === null` and the like: `x`, and whether it is `!==` or `!=`.
fn null_test(b: &ast::BinExpr) -> Option<(&ast::Expr, bool)> {
    use ast::BinaryOp as B;
    let negate = match b.op {
        B::EqEqEq | B::EqEq => false,
        B::NotEqEq | B::NotEq => true,
        _ => return None,
    };
    let is_null = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Null(_)));
    if is_null(&b.right) {
        Some((&b.left, negate))
    } else if is_null(&b.left) {
        Some((&b.right, negate))
    } else {
        None
    }
}

