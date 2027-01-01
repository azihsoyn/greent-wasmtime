//! BigInt. A value is a `__BigInt`, a class of `bigint.ts`, which is joined to
//! the library of a program that uses one. A literal is a constant of the
//! library, made once. Operators call a function of the library if the type
//! of a side is, or can be, a BigInt.

use std::collections::BTreeSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::{Compiler, Func, R, Ty, strip};

const CLASS: &str = "__BigInt";
/// Starts the names of the constants.
pub(super) const LITERAL: &str = "__big_";

/// The operators, with the functions for two BigInts. The numbers are those
/// that `__bigBinary` takes.
const OPERATORS: [(ast::BinaryOp, &str); 12] = {
    use ast::BinaryOp as B;
    [
        (B::Add, "__bigAdd"),
        (B::Sub, "__bigSub"),
        (B::Mul, "__bigMul"),
        (B::Div, "__bigDiv"),
        (B::Mod, "__bigMod"),
        (B::Exp, "__bigPow"),
        (B::BitAnd, "__bigAnd"),
        (B::BitOr, "__bigOr"),
        (B::BitXor, "__bigXor"),
        (B::LShift, "__bigShl"),
        (B::RShift, "__bigShr"),
        (B::ZeroFillRShift, "__bigUShr"),
    ]
};

/// What a program has of BigInts.
#[derive(Default)]
pub(super) struct Used {
    pub(super) any: bool,
    /// The digits of its literals.
    literals: BTreeSet<String>,
}

impl VisitMut for Used {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        self.any |= super::big_typed::NAMES.contains(&&*i.sym);
    }
    fn visit_mut_ident_name(&mut self, i: &mut ast::IdentName) {
        self.any |= matches!(&*i.sym, "getBigInt64" | "getBigUint64" | "setBigInt64" | "setBigUint64");
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Lit(ast::Lit::BigInt(b)) = e {
            self.any = true;
            let digits = b.value.to_string();
            *e = ident(&format!("{LITERAL}{digits}"), b.span);
            self.literals.insert(digits);
            return;
        }
        e.visit_mut_children_with(self);
        if let ast::Expr::Member(m) = e {
            self.any |= matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "BigInt");
        }
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if let ast::Callee::Expr(f) = &mut c.callee {
            if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "BigInt") {
                self.any = true;
                *f = Box::new(ident("__bigFrom", f.span()));
            }
        }
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let own = match t {
            ast::TsType::TsKeywordType(k) => k.kind == ast::TsKeywordTypeKind::TsBigIntKeyword,
            ast::TsType::TsLitType(l) => matches!(l.lit, ast::TsLit::BigInt(_)),
            _ => false,
        };
        if own {
            self.any = true;
            let name = ast::Ident::new_no_ctxt(CLASS.into(), t.span());
            *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span: t.span(), type_name: ast::TsEntityName::Ident(name), type_params: None });
        }
    }
}

/// The library with BigInts, for a program that has any.
pub(super) fn library(text: &str, used: &Used) -> String {
    let mut out = String::with_capacity(text.len() + 16384);
    for line in text.lines() {
        out.push_str(line.trim_start().strip_prefix("//%n ").unwrap_or(line));
        out.push('\n');
    }
    // `primitives.rs` has been through the rest.
    let own = include_str!("bigint.ts");
    out.push_str(&if text.contains("function __primitive(") { own.replace("//% ", "") } else { own.to_string() });
    for d in &used.literals {
        out.push_str(&format!("const {LITERAL}{d}: {CLASS} = __bigLiteral(\"{d}\");\n"));
    }
    out
}

/// Whether files of JavaScript name BigInts, after `Used`.
pub(super) fn named(files: &[Vec<ast::Stmt>]) -> bool {
    struct Named(bool);
    impl Visit for Named {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 |= i.sym.starts_with(LITERAL) || matches!(&*i.sym, "__bigFrom" | "BigInt");
        }
    }
    let mut found = Named(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

fn call(f: &str, args: Vec<ast::Expr>, span: Span) -> ast::CallExpr {
    ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(f, span))), args: args.into_iter().map(arg).collect(), ..Default::default() }
}

impl Compiler<'_> {
    /// Whether operators in this function can meet a BigInt.
    pub(super) fn has_bigints(&self, func: &Func) -> bool {
        self.decls.contains_key("__bigBinary") && !func.name.starts_with("__")
    }

    pub(super) fn is_bigint(&self, ty: Ty) -> bool {
        matches!(ty, Ty::Obj(c) if self.classes[c].name == CLASS)
    }

    /// Whether a value of type `ty` can be a BigInt.
    pub(super) fn may_be_bigint(&self, ty: Ty) -> bool {
        match ty {
            Ty::Union(u) => self.is_unknown(ty) || self.members(u).iter().any(|m| self.is_bigint(*m)),
            ty => self.is_bigint(ty),
        }
    }

    /// The same for what it is as a primitive value, which an object's
    /// `valueOf()` says.
    fn gives_bigint(&self, func: &Func, ty: Ty) -> bool {
        self.may_be_bigint(ty) || matches!(ty, Ty::Obj(_)) && self.has_primitives(func)
    }

    /// The class of BigInts, if the program has it.
    pub(super) fn bigint_class(&self) -> Option<usize> {
        self.class_ids.get(CLASS).copied().filter(|_| self.decls.contains_key("__bigBinary"))
    }

    /// `left op right`, with the left side, an `l`, on the stack, and the code
    /// of the right side, an `r`. `None`, with nothing done, if neither side
    /// can be a BigInt.
    pub(super) fn big_binary(&mut self, func: &mut Func, span: Span, op: ast::BinaryOp, l: Ty, (r, code): (Ty, &str)) -> R<Option<Ty>> {
        if !self.has_bigints(func) || !(self.gives_bigint(func, l) || self.gives_bigint(func, r)) {
            return Ok(None);
        }
        // These join strings, too.
        let joins = |t: Ty| t == Ty::Str || self.gives_bigint(func, t) && !self.is_bigint(t);
        if op == ast::BinaryOp::Add && (joins(l) || joins(r)) {
            return Ok(None);
        }
        let Some(n) = OPERATORS.iter().position(|o| o.0 == op) else { return Ok(None) };
        let both = self.is_bigint(l) && self.is_bigint(r);
        let unknown = self.unknown();
        let (a, b) = (format!("%bl{}", func.label_ids), format!("%br{}", func.label_ids));
        func.label_ids += 1;
        func.scopes.push(Default::default());
        if !both {
            self.coerce(func, span, unknown, l)?;
        }
        self.bind_local(func, &a, if both { l } else { unknown });
        func.code.push_str(code);
        if !both {
            self.coerce(func, span, unknown, r)?;
        }
        self.bind_local(func, &b, if both { r } else { unknown });
        let mut args = vec![ident(&a, span), ident(&b, span)];
        if !both {
            args.push(super::library::number(n as f64, span));
        }
        let got = self.call(func, &call(if both { OPERATORS[n].1 } else { "__bigBinary" }, args, span));
        func.scopes.pop();
        got.map(Some)
    }

    /// `-x`, or `~x` if `not`, with `x`, a `ty`, on the stack. As above.
    pub(super) fn big_unary(&mut self, func: &mut Func, span: Span, ty: Ty, not: bool) -> R<Option<Ty>> {
        if !self.has_bigints(func) || !self.gives_bigint(func, ty) {
            return Ok(None);
        }
        if self.is_bigint(ty) {
            return self.library_call(func, span, if not { "__bigNot" } else { "__bigNeg" }, ty, Vec::new(), None).map(Some);
        }
        let unknown = self.unknown();
        self.coerce(func, span, unknown, ty)?;
        let not = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: not }));
        self.library_call(func, span, "__bigUnary", unknown, vec![arg(not)], None).map(Some)
    }

    /// `x++` and the like, if the type of `x` can be that of a BigInt.
    pub(super) fn big_update(&mut self, func: &mut Func, u: &ast::UpdateExpr, ty: Ty, keep: bool) -> R<Option<Ty>> {
        if !self.has_bigints(func) || !self.may_be_bigint(ty) {
            return Ok(None);
        }
        let (span, x) = (u.span, strip(&u.arg));
        // Of its type, so that a variable of that type can take the result.
        let one = if self.is_bigint(ty) { call("__bigSmall", vec![super::library::number(1.0, span)], span) } else { call("__bigUnit", vec![x.clone()], span) };
        let old = (keep && !u.prefix).then(|| format!("%old{}", func.label_ids));
        if let Some(old) = &old {
            func.label_ids += 1;
            let ty = if self.is_bigint(ty) { self.expr(func, x)? } else { self.call(func, &call("__bigNumeric", vec![x.clone()], span))? };
            self.bind_local(func, old, ty);
        }
        // `-` for `x--`, and `x - -1` for `x++`: `+` could join strings.
        let one = ast::Expr::Call(one);
        let one = if u.op == ast::UpdateOp::PlusPlus { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Minus, arg: Box::new(one) }) } else { one };
        let got = self.assign_op(func, span, x, ast::BinaryOp::Sub, &one, keep && u.prefix)?;
        match old {
            Some(old) => self.expr(func, &ident(&old, span)).map(Some),
            None => Ok(Some(got)),
        }
    }

    /// `$u_eq` or `$u_truthy` for BigInts, which are of class `c`.
    pub(super) fn with_bigints(&self, name: &str, code: &str, c: usize) -> String {
        let (class, (at, ty)) = (self.cname(c), self.field(c, "__n").expect("it has one"));
        let is = |v: &str| format!("(ref.test (ref ${class}) (local.get {v}))");
        let of = |v: &str| format!("(ref.cast (ref ${class}) (local.get {v}))");
        let (last, more) = if name == "$u_eq" {
            ("  (i32.const 0))", format!("  (if (i32.and {} {}) (then (return (call $f___bigSame {} {}))))\n", is("$a"), is("$b"), of("$a"), of("$b")))
        } else {
            // The field is an i32 where the program makes no BigInts itself.
            let num = if ty == Ty::Int { "i32" } else { "f64" };
            ("  (i32.const 1))", format!("  (if {} (then (return ({num}.ne (struct.get ${class} {at} {}) ({num}.const 0)))))\n", is("$v"), of("$v")))
        };
        let at = code.rfind(last).expect("it ends with that");
        format!("{}{more}{}", &code[..at], &code[at..])
    }

    /// The part of `$hash_any` for BigInts.
    pub(super) fn hash_bigint(&self) -> String {
        let Some(c) = self.bigint_class() else { return String::new() };
        let class = self.cname(c);
        format!("(if (ref.test (ref ${class}) (local.get $v)) (then (return (i32.trunc_sat_f64_s (call $f___bigHash (ref.cast (ref ${class}) (local.get $v)))))))\n")
    }

    /// Whether `e` has only numbers in it, as far as its form and the types of
    /// variables say.
    pub(super) fn only_numbers(&self, func: &Func, e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Lit(ast::Lit::Num(_)) => true,
            ast::Expr::Bin(b) if OPERATORS.iter().any(|o| o.0 == b.op) => self.only_numbers(func, &b.left) && self.only_numbers(func, &b.right),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde => self.only_numbers(func, &u.arg),
            ast::Expr::Ident(i) => func.binding(&i.sym).map(|b| b.1).or(self.globals.get(&*i.sym).copied()).is_some_and(|t| t.numeric()),
            _ => false,
        }
    }
}
