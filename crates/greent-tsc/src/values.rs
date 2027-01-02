//! `undefined`, comparing with it and `null`, `a || b`, `a && b` and
//! `a ?? b` as values, and optional chaining (`a?.b`). `undefined` is an
//! object of its own (`$undef`), so a union can tell it from `null`.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{strip, unions, Compiler, Func, Label, R, Ty};

/// In an optional chain's code: what a chain cut short leaves on the stack.
const CUT: &str = "%undefined%\n";

impl Ty {
    pub(super) fn nullish(self) -> bool {
        matches!(self, Ty::Null | Ty::Undef)
    }
}

/// `x === null`, `x != undefined` and the like: `x`, whether it is `!==` or
/// `!=`, and whether `null` and `undefined` are equal to the other side.
pub(super) fn nullish_test(b: &ast::BinExpr) -> Option<(&ast::Expr, bool, bool, bool)> {
    use ast::BinaryOp as B;
    let (negate, loose) = match b.op {
        B::EqEqEq => (false, false),
        B::EqEq => (false, true),
        B::NotEqEq => (true, false),
        B::NotEq => (true, true),
        _ => return None,
    };
    let null = |e: &ast::Expr| matches!(strip(e), ast::Expr::Lit(ast::Lit::Null(_)));
    let undef = |e: &ast::Expr| matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined");
    for (x, c) in [(&b.left, &b.right), (&b.right, &b.left)] {
        if null(c) || undef(c) {
            return Some((x, negate, null(c) || loose, undef(c) || loose));
        }
    }
    None
}

pub(super) fn is_logical(op: ast::BinaryOp) -> bool {
    matches!(op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing)
}

impl<'a> Compiler<'a> {
    /// Whether leaving out a value of type `ty` makes it `undefined`.
    pub(super) fn takes_undefined(&self, ty: Ty) -> bool {
        match ty {
            Ty::Undef | Ty::Opt => true,
            Ty::Union(u) => self.members(u).contains(&Ty::Undef),
            _ => false,
        }
    }

    /// `T | undefined` for something optional of type `T`.
    pub(super) fn optional(&self, ty: Ty) -> Ty {
        self.union_of(vec![ty, Ty::Undef])
    }

    /// The end of a function's body: it returns `undefined` if its type says
    /// it may, and else has returned before.
    pub(super) fn fall_off(&self, func: &mut Func) {
        if self.takes_undefined(func.ret) {
            func.emit(self.undefined_of(func.ret));
        } else if func.ret != Ty::Void {
            func.emit("unreachable");
        }
    }

    /// The type of `c ? a : b` for `a` and `b` of these types.
    pub(super) fn joined(&self, a: Ty, b: Ty) -> Ty {
        let ty = self.joined_of(a, b);
        if matches!(ty, Ty::Union(_)) && (a == Ty::Bool || b == Ty::Bool) && !self.in_javascript {
            self.note_booleans(ty, true);
        }
        ty
    }

    /// `joined`, where the caller knows whether a boolean is only `false`
    /// (`note_boolean`).
    pub(super) fn joined_of(&self, a: Ty, b: Ty) -> Ty {
        let ty = if a.numeric() && b.numeric() {
            if a == b { a } else { Ty::Num }
        } else if self.same_code(a, b) && self.assignable(a, b) {
            a
        } else if self.same_code(b, a) && self.assignable(b, a) {
            b
        } else {
            self.union_of(vec![a, b])
        };
        // `{ .. } | number` takes a `null` as an object, but a `typeof` test
        // of the value has to know of it.
        let null = |t: Ty| t == Ty::Null || matches!(t, Ty::Union(u) if self.members(u).contains(&Ty::Null));
        let ty = if matches!(ty, Ty::Union(_)) && !self.is_unknown(ty) && !null(ty) && (null(a) || null(b)) { self.union_of(vec![ty, Ty::Null]) } else { ty };
        if a == Ty::Null || b == Ty::Null {
            self.with_null_too(ty);
        }
        self.flow(ty, a);
        self.flow(ty, b);
        ty
    }

    /// Notes that the program has values that are a `ty` or `null`.
    pub(super) fn with_null_too(&self, ty: Ty) {
        if matches!(ty, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) {
            self.nullable.borrow_mut().insert(self.tn(ty));
        }
    }

    /// The code that turns a `from` into the `to` it was joined into.
    pub(super) fn join_code(from: Ty, to: Ty) -> &'static str {
        match to {
            Ty::Union(_) => unions::to_union_code(from),
            Ty::Opt if from == Ty::Undef => "drop\nf64.const nan:0x8000000000001\n",
            Ty::Opt if from == Ty::Num => "call $opt_of\n",
            _ if from != to && from.numeric() => "f64.convert_i32_s\n",
            _ => "",
        }
    }

    /// Whether the value of type `ty` on the stack is `null` or `undefined`,
    /// as asked.
    pub(super) fn test_nullish(&self, func: &mut Func, ty: Ty, null: bool, undef: bool) {
        match ty {
            Ty::Union(_) => {
                let hits: Vec<Ty> = [(null, Ty::Null), (undef, Ty::Undef)].into_iter().filter(|h| h.0).map(|h| h.1).collect();
                self.test_any(func, &hits);
            }
            Ty::Null | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) if null => func.emit("ref.is_null"),
            Ty::Undef if undef => func.emit("drop\ni32.const 1"),
            Ty::Str if (if self.lost_strings() { undef } else { null }) && self.spec.null_strings && !func.name.starts_with("__") => {
                if undef && self.spec.no_char {
                    let t = func.temp(Ty::Str);
                    func.emit(&format!("local.tee {t}\nref.is_null\nlocal.get {t}\nglobal.get $no_char\nref.eq\ni32.or"));
                } else {
                    func.emit("ref.is_null");
                }
            }
            Ty::Str if undef && !self.in_javascript => {
                self.char_reads.set((self.char_reads.get().0, true));
                func.emit(if self.spec.no_char { "global.get $no_char\nref.eq" } else { "drop\ni32.const 0" });
            }
            Ty::Opt if undef => func.emit("i64.reinterpret_f64\ni64.const 0x7ff8000000000001\ni64.sub\ni64.const 2\ni64.lt_u"),
            _ => func.emit("drop\ni32.const 0"),
        }
    }

    /// Comparing with `null` or `undefined`; `None` if `b` does not.
    pub(super) fn nullish_compare(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Option<Ty>> {
        let Some((x, negate, null, undef)) = nullish_test(b) else { return Ok(None) };
        if matches!(super::opt::sure(x), ast::Expr::Member(_)) {
            func.missing = if undef { super::records::Missing::Flag } else { super::records::Missing::Undefined };
        }
        func.opt = super::opt::id(x);
        let ty = self.expr_raw(func, x)?.0;
        if let Some(present) = func.present.take() {
            func.emit("drop");
            func.code.push_str(&present);
            if !negate {
                func.emit("i32.eqz");
            }
            return Ok(Some(Ty::Bool));
        }
        if ty == Ty::Void {
            return self.err(x.span(), "a void value cannot be compared");
        }
        self.test_nullish(func, ty, null, undef);
        if negate {
            func.emit("i32.eqz");
        }
        Ok(Some(Ty::Bool))
    }

    /// `===` or `!==` with a union on either side, which any value equals if
    /// its type and value are the same.
    pub(super) fn union_equal(&mut self, func: &mut Func, l: Ty, r: Ty, right: &str, negate: bool) -> Ty {
        self.to_union(func, l);
        func.code.push_str(right);
        self.to_union(func, r);
        self.use_str_fn("$u_eq");
        if self.bigint_class().is_some() {
            self.library.insert("__bigSame".into());
        }
        func.emit("call $u_eq");
        if negate {
            func.emit("i32.eqz");
        }
        Ty::Bool
    }

    /// `ty` without `null` and `undefined`.
    pub(super) fn non_nullish(&self, ty: Ty) -> Ty {
        match ty {
            Ty::Union(u) => {
                let rest: Vec<Ty> = self.members(u).into_iter().filter(|m| !m.nullish()).collect();
                if rest.is_empty() { ty } else { self.union_of(rest) }
            }
            _ => ty,
        }
    }

    /// `left || right`, `left && right` or `left ?? right`, with `left` (of
    /// type `l`, narrowed to `now`) on the stack, as the value of one of them.
    pub(super) fn logical_value(&mut self, func: &mut Func, b: &ast::BinExpr, (l, now): (Ty, Ty), hint: Option<Ty>, missing: super::records::Missing) -> R<Ty> {
        use ast::BinaryOp as B;
        if l == Ty::Void {
            return self.err(b.left.span(), "a void value has no result");
        }
        // What the left side is when it is the result.
        let left = match b.op {
            B::LogicalAnd => match l {
                Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) => Ty::Null,
                // Of an `{ v: T } | undefined` only the `undefined`.
                Ty::Union(u) if !self.is_unknown(l) && !self.in_javascript => {
                    let all = self.members(u);
                    let falsy: Vec<Ty> = all.iter().copied().filter(|t| !matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))).collect();
                    if falsy.is_empty() || falsy.len() == all.len() { l } else { self.union_of(falsy) }
                }
                _ => l,
            },
            B::LogicalOr => self.non_nullish(self.without_false(now)),
            _ => self.non_nullish(now),
        };
        let x = func.temp(l);
        let present = func.present.take();
        func.emit(&format!("local.{} {x}", if present.is_some() { "set" } else { "tee" }));
        // 1 when the left side is the result.
        match b.op {
            B::NullishCoalescing if present.is_some() => func.code.push_str(&present.unwrap()),
            B::NullishCoalescing => {
                self.test_nullish(func, l, true, true);
                func.emit("i32.eqz");
            }
            op => {
                self.truthy(func, b.left.span(), l)?;
                if op == B::LogicalAnd {
                    func.emit("i32.eqz");
                }
            }
        }
        let state = func.narrow.clone();
        if b.op != B::NullishCoalescing {
            func.narrow_to(self.narrowings(func, &b.left, b.op == B::LogicalOr));
        }
        // `total(rows ?? [])`: `[]` is a list like `rows`, which can become
        // another one as a whole (`read_only.rs`).
        let empty = matches!(strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty()) && !self.in_javascript;
        let hint = hint.filter(|h| {
            let object = |t: Ty| matches!(t, Ty::Arr(k) if matches!(self.elem(k), Ty::Obj(_)));
            !empty || *h == left || !object(*h) || !object(left)
        });
        let beside = if hint.is_none() { self.empty_beside(&b.right, left) } else { None };
        // `p ?? {}`, where a `p` has properties that `{}` has not.
        let beside = match (beside, left, strip(&b.right)) {
            (None, Ty::Obj(c), ast::Expr::Object(o)) if o.props.is_empty() && !self.in_javascript && hint.is_none_or(|h| h == left) => {
                let needs = self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(left).is_none() && self.classes[c].fields.iter().any(|f| !self.takes_undefined(f.1));
                if needs { Some(self.shape(o.span, Vec::new())?) } else { None }
            }
            (beside, ..) => beside,
        };
        let hint = hint.filter(|h| beside.is_none() || *h != left);
        // `r.exec(s) ?? []`: a match without groups.
        let none = matches!(strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty()) && !self.in_javascript && self.library_class(left, "RegExpMatchArray").is_some();
        let none = none.then(|| super::this::call("__noMatch", Vec::new(), b.right.span()));
        let other = none.as_ref().unwrap_or(&b.right);
        self.missing_in(func, other, missing);
        // `x && { ...x, n: 1 }` is taken as another of what `x` is.
        let like = matches!(strip(other), ast::Expr::Object(o) if o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Spread(_))));
        let r = self.arm(func, other, hint.or(beside).or(Some(if like && left != Ty::Null { l } else { left })));
        self.note_right(func, &b.right);
        func.narrow = state;
        self.forget_assigned(func, other);
        let (mut r, mut right) = r?;
        if super::desugar::never(&b.right).is_some() {
            r = left;
        }
        if r == Ty::Void {
            // `x && f(x)`, where `f` returns nothing.
            right.push_str("global.get $undef\n");
            r = Ty::Undef;
        }
        // `keep ?? (() => true)`: two functions, of which one can stand for
        // the other.
        let one = match (left, r) {
            (Ty::Fn(_), Ty::Fn(_)) if left != r && !self.loose_arrays(func) => {
                let fits = |want: &Ty| self.assignable(*want, left) && self.assignable(*want, r);
                hint.filter(|h| matches!(h, Ty::Fn(_))).into_iter().chain([left, r]).find(fits)
            }
            _ => None,
        };
        // `{}` is not taken as what `p` is too: its properties are read later.
        let bare = beside.is_some_and(|b| b == r && b != left && matches!(b, Ty::Obj(c) if self.named(c).next().is_none()));
        let ty = one.unwrap_or_else(|| if bare { self.union_of(vec![left, r]) } else { self.joined_of(left, r) });
        // The left side of `a && b` is only a result if it is `false`.
        let parts = [(left, &*b.left), (r, &*b.right)];
        self.note_boolean(ty, &parts[usize::from(b.op == B::LogicalAnd)..]);
        func.emit(&format!("if (result {})", self.wt(ty)));
        if left == Ty::Null {
            func.emit("ref.null none");
        } else if left == Ty::Undef && l != left {
            func.emit("global.get $undef");
            func.code.push_str(&one.map_or_else(|| Self::join_code(left, ty).to_string(), |to| self.convert(left, to)));
        } else {
            func.emit(&format!("local.get {x}"));
            if l != left && l != Ty::Opt {
                self.from_union(func, left);
            }
            func.code.push_str(&one.map_or_else(|| Self::join_code(left, ty).to_string(), |to| self.convert(left, to)));
        }
        func.emit("else");
        func.code.push_str(&right);
        func.code.push_str(&one.map_or_else(|| Self::join_code(r, ty).to_string(), |to| self.convert(r, to)));
        func.emit("end");
        Ok(ty)
    }

    /// The type of `[]` in `x ?? []`, where `x` is a `beside` that is no
    /// array: `xs.flatMap((x) => x.name ?? [])`.
    pub(super) fn empty_beside(&self, e: &ast::Expr, beside: Ty) -> Option<Ty> {
        let empty = matches!(strip(e), ast::Expr::Array(a) if a.elems.is_empty());
        let plain = |t: &Ty| matches!(t, Ty::Num | Ty::Int | Ty::Str | Ty::Bool) || matches!(t, Ty::Obj(c) if self.classes[*c].object.is_some());
        let all = if let Ty::Union(u) = beside { self.members(u) } else { vec![beside] };
        // Next to a tuple it is a list of nothing, not one of tuples.
        if empty && !self.in_javascript && all.iter().any(|t| matches!(t, Ty::Obj(c) if self.is_tuple(*c))) && all.iter().all(|t| t.nullish() || matches!(t, Ty::Obj(c) if self.is_tuple(*c))) {
            return Some(self.array(self.unknown()));
        }
        (empty && !self.in_javascript && all.iter().all(plain)).then(|| self.array(if beside == Ty::Int { Ty::Num } else { beside }))
    }

    /// `left && right;` and the like, for the right side's effect.
    pub(super) fn logical_effect(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<()> {
        use ast::BinaryOp as B;
        let mut state = func.narrow.clone();
        if b.op == B::NullishCoalescing {
            if matches!(super::opt::sure(&b.left), ast::Expr::Member(_)) {
                func.missing = super::records::Missing::Undefined;
            }
            let l = self.expr_raw(func, &b.left)?.0;
            func.missing = super::records::Missing::Trap;
            self.test_nullish(func, l, true, true);
        } else {
            self.cond(func, &b.left)?;
            if b.op == B::LogicalOr {
                func.emit("i32.eqz");
            }
            state = func.narrow.clone();
            func.narrow_to(self.narrowings(func, &b.left, b.op == B::LogicalOr));
        }
        func.emit("if");
        self.effect(func, &b.right)?;
        func.emit("end");
        func.narrow = state;
        self.forget_assigned(func, &b.right);
        Ok(())
    }

    /// `a &&= b` and the like, as `a = a && b`: a store of the value that is
    /// there changes nothing.
    pub(super) fn logical_assign(&mut self, func: &mut Func, a: &ast::AssignExpr, op: ast::BinaryOp, keep: bool) -> R<Ty> {
        // `(buckets[i] ??= []).push(x)`: `i` can be past the end.
        if let (ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }), true, false) = (super::assign_target(a), op != ast::BinaryOp::LogicalAnd, self.in_javascript || func.name.starts_with("__")) {
            if let Ok(Ty::Arr(k)) = self.type_aside(func, &obj) {
                if k >= super::typed::STORES.len() && !self.grows(k) {
                    self.spec.grow.insert(self.tn(Ty::Arr(k)));
                }
            }
        }
        if let ast::Expr::Member(m) = super::assign_target(a) {
            // What a getter gives is not stored again.
            let same_key = match &m.prop { ast::MemberProp::Computed(c) => super::untyped::plain(&c.expr), _ => true };
            if self.in_javascript && super::base::on() && super::untyped::plain(&m.obj) && same_key {
                let ty = self.type_aside(func, &m.obj)?;
                if self.record_value(ty).is_some() {
                    return self.logical_store(func, a.span, &m, op, &a.right, keep);
                }
            }
            if let Some(ty) = self.record_assign(func, &m, Some(op), &a.right, keep)? {
                self.stored_by_key(func, &m, Some(op), &a.right);
                return Ok(ty);
            }
            if let Some(ty) = self.any_assign(func, a.span, &m, Some(op), &a.right, keep)? {
                return Ok(ty);
            }
            if let Some(ty) = self.set_accessor(func, a.span, &m, Some(op), &a.right, keep)? {
                return Ok(ty);
            }
        }
        // `x ??= [] as any`: the type of `x` says what the array is.
        let right = match strip(&a.right) {
            ast::Expr::TsAs(e) if !self.in_javascript && matches!(&*e.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword) => match strip(&e.expr) {
                ast::Expr::Array(l) if l.elems.is_empty() => &e.expr,
                _ => &a.right,
            },
            _ => &a.right,
        };
        self.assign_op(func, a.span, &super::assign_target(a), op, right, keep)
    }

    /// `target ||= right` and the others, as `target || (target = right)`:
    /// a setter is not called if there is nothing to store.
    pub(super) fn logical_store(&mut self, func: &mut Func, span: Span, target: &ast::MemberExpr, op: ast::BinaryOp, right: &ast::Expr, keep: bool) -> R<Ty> {
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(target.clone()));
        let store = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(right.clone()) });
        let all = ast::BinExpr { span, op, left: Box::new(ast::Expr::Member(target.clone())), right: Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(store) })) };
        let ty = self.expr(func, &ast::Expr::Bin(all))?;
        if keep || ty == Ty::Void {
            return Ok(ty);
        }
        func.emit("drop");
        Ok(Ty::Void)
    }

    /// `target op= right`, as `target = target op right`.
    pub(super) fn assign_op(&mut self, func: &mut Func, span: Span, target: &ast::Expr, op: ast::BinaryOp, right: &ast::Expr, keep: bool) -> R<Ty> {
        fn plain(e: &ast::Expr) -> bool {
            match strip(e) {
                ast::Expr::Ident(_) | ast::Expr::This(_) | ast::Expr::Lit(_) => true,
                ast::Expr::TsAs(a) => plain(&a.expr),
                ast::Expr::Member(m) => plain(&m.obj) && !matches!(&m.prop, ast::MemberProp::Computed(c) if !plain(&c.expr)),
                _ => false,
            }
        }
        let left = match target {
            ast::Expr::Ident(i) => ast::SimpleAssignTarget::Ident(i.clone().into()),
            ast::Expr::Member(m) if plain(target) => ast::SimpleAssignTarget::Member(m.clone()),
            ast::Expr::Member(m) if !matches!(m.prop, ast::MemberProp::PrivateName(_)) => {
                // The object and the key are computed once.
                let name = |n: String| ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span));
                let n = func.label_ids;
                func.label_ids += 1;
                func.scopes.push(Default::default());
                let of = self.expr(func, &m.obj)?;
                self.bind_local(func, &format!("%to{n}"), of);
                let prop = match &m.prop {
                    ast::MemberProp::Computed(c) if !plain(&c.expr) => {
                        let ty = self.expr(func, &c.expr)?;
                        self.bind_local(func, &format!("%at{n}"), ty);
                        ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(name(format!("%at{n}"))) })
                    }
                    p => p.clone(),
                };
                let target = ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(name(format!("%to{n}"))), prop });
                let ty = self.assign_op(func, span, &target, op, right, keep);
                func.scopes.pop();
                return ty;
            }
            t => return self.err(t.span(), "this target of an assignment operator is not supported yet"),
        };
        let value = ast::BinExpr { span, op, left: Box::new(target.clone()), right: Box::new(right.clone()) };
        let assign = ast::AssignExpr {
            span,
            op: ast::AssignOp::Assign,
            left: ast::AssignTarget::Simple(left),
            right: Box::new(ast::Expr::Bin(value)),
        };
        self.assign(func, &assign, keep)
    }

    /// `a?.b.c`, `a?.[i]`, `a?.m(x)` and `f?.(x)`: `undefined` once what is
    /// before a `?.` is `null` or `undefined`.
    pub(super) fn opt_chain(&mut self, func: &mut Func, o: &ast::OptChainExpr) -> R<Ty> {
        let block = format!("$chain{}", func.label_ids);
        func.label_ids += 1;
        func.labels.push(Label::Other);
        let before = std::mem::take(&mut func.code);
        let narrow = func.narrow.clone();
        let ty = self.chain_link(func, o, &block, true);
        let code = std::mem::replace(&mut func.code, before);
        // After it, `a` in `a?.f(a.b)` can be `undefined` again.
        func.narrow = narrow;
        self.forget_assigned(func, o);
        func.labels.pop();
        let ty = ty?;
        if !code.contains(CUT) {
            func.code.push_str(&code);
            return Ok(ty);
        }
        if ty == Ty::Void {
            func.emit(&format!("block {block}"));
            func.code.push_str(&code.replace(CUT, ""));
            func.emit("end");
            return Ok(ty);
        }
        func.emit(&format!("block {block} (result eqref)"));
        func.code.push_str(&code.replace(CUT, "global.get $undef\n"));
        self.to_union(func, ty);
        func.emit("end");
        Ok(self.optional(ty))
    }

    fn chain_link(&mut self, func: &mut Func, o: &ast::OptChainExpr, block: &str, open: bool) -> R<Ty> {
        match &*o.base {
            ast::OptChainBase::Member(m) => {
                let obj = self.chain_object(func, &m.obj, o.optional, block)?;
                // `a?.[i]`, and not `a?.[i].x`: what reads it can take `undefined`.
                let missing = if open && !self.in_javascript { super::records::Missing::Undefined } else { super::records::Missing::Trap };
                let m = ast::MemberExpr { span: m.span, obj, prop: m.prop.clone() };
                let ty = self.expr_missing(func, &ast::Expr::Member(m), missing);
                func.scopes.pop();
                ty
            }
            ast::OptChainBase::Call(c) => {
                // A method call keeps its object.
                let (m, optional) = match strip(&c.callee) {
                    ast::Expr::Member(m) => (Some(m), false),
                    ast::Expr::OptChain(i) => match &*i.base {
                        ast::OptChainBase::Member(m) => (Some(m), i.optional),
                        _ => (None, false),
                    },
                    _ => (None, false),
                };
                let scopes = func.scopes.len();
                let mut args = c.args.clone();
                let callee = match m {
                    // `a.m?.(x)`
                    Some(m) if o.optional => {
                        let obj = self.chain_object(func, &m.obj, optional, block)?;
                        let ty = obj.as_ident().and_then(|i| func.binding(&i.sym)).map(|b| b.1);
                        let mut m = m.clone();
                        // `it.return?.()` of any iterator: a generator ends.
                        if let (Some(Ty::Obj(i)), ast::MemberProp::Ident(p), true) = (ty, &mut m.prop, c.args.is_empty()) {
                            let has = |n: &str| self.classes[i].methods.contains_key(n);
                            if &*p.sym == "return" && !has("return") && has("__close") && self.in_javascript {
                                p.sym = "__close".into();
                            }
                        }
                        let member = Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: obj.clone(), prop: m.prop.clone() }));
                        let there = match (ty, &m.prop) {
                            (Some(Ty::Obj(c)), ast::MemberProp::Ident(p)) => self.classes[c].methods.contains_key(&*p.sym) || self.classes[c].generic_methods.contains_key(&*p.sym),
                            (Some(Ty::Str | Ty::Arr(_)), ast::MemberProp::Ident(_)) => true,
                            _ => false,
                        };
                        if there {
                            member
                        } else {
                            let value = self.chain_object(func, &member, true, block)?;
                            let ty = value.as_ident().and_then(|i| func.binding(&i.sym)).map(|b| b.1);
                            if self.loose_arrays(func) {
                                member
                            } else if matches!(ty, Some(Ty::Fn(f)) if self.sig_of(f).this) {
                                // `a.f?.(x)` as `a.f?.call(a, x)`
                                args.insert(0, super::records::arg(*obj));
                                let prop = ast::MemberProp::Ident(ast::IdentName::new("call".into(), m.span));
                                Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: value, prop }))
                            } else {
                                // Other functions of TypeScript do not take
                                // their object.
                                value
                            }
                        }
                    }
                    Some(m) => {
                        let obj = self.chain_object(func, &m.obj, optional, block)?;
                        Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj, prop: m.prop.clone() }))
                    }
                    None => self.chain_object(func, &c.callee, o.optional, block)?,
                };
                let call = ast::CallExpr {
                    span: c.span,
                    callee: ast::Callee::Expr(callee),
                    args,
                    type_args: c.type_args.clone(),
                    ..Default::default()
                };
                let ty = self.call(func, &call);
                func.scopes.truncate(scopes);
                ty
            }
        }
    }

    /// Keeps the value of `e` in a variable, in a new scope that the caller
    /// ends, and gives its name. With `optional`, leaves the chain if the
    /// value is `null` or `undefined`.
    fn chain_object(&mut self, func: &mut Func, e: &ast::Expr, optional: bool, block: &str) -> R<Box<ast::Expr>> {
        let mut now = None;
        let mut ty = match strip(e) {
            ast::Expr::OptChain(o) => self.chain_link(func, o, block, optional)?,
            e if optional => {
                if matches!(e, ast::Expr::Member(_)) {
                    func.missing = super::records::Missing::Undefined;
                }
                let (raw, narrowed) = self.expr_raw(func, e)?;
                now = Some(narrowed);
                raw
            }
            e => self.expr(func, e)?,
        };
        if optional && ty.nullish() {
            // The rest of the chain never runs.
            func.emit("drop");
            func.code.push_str(CUT);
            func.emit(&format!("br {block}"));
            ty = self.unknown();
        } else if ty == Ty::Void || ty.nullish() {
            return self.err(e.span(), format!("{} has no properties", self.tn(ty)));
        }
        let rest = if now.is_some_and(|t| t.nullish()) { ty } else { self.non_nullish(now.unwrap_or(ty)) };
        // `null as unknown as string` is one of its own.
        let null_string = ty == Ty::Str && self.spec.null_strings && !func.name.starts_with("__");
        if optional && (rest != ty || null_string || matches!(ty, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))) {
            let x = func.temp(ty);
            func.emit(&format!("local.tee {x}"));
            self.test_nullish(func, ty, true, true);
            func.emit("if");
            func.code.push_str(CUT);
            func.emit(&format!("br {block}\nend\nlocal.get {x}"));
            if rest != ty {
                self.from_union(func, rest);
                if let Some((key, _)) = self.path(func, e).filter(|_| !self.in_javascript) {
                    func.narrow_to(vec![(key, rest)]);
                }
            }
            ty = rest;
        }
        let name = format!("%chain{}", func.label_ids);
        func.label_ids += 1;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &name, ty);
        Ok(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), e.span()))))
    }

    /// Turns the union on the stack into a string, as `String(v)`.
    pub(super) fn union_to_string(&mut self, func: &mut Func, span: Span, u: usize) -> R<()> {
        let x = func.temp(Ty::Union(u));
        func.emit(&format!("local.set {x}"));
        let members = self.members(u);
        for (i, m) in members.iter().enumerate() {
            if i + 1 < members.len() {
                func.emit(&format!("local.get {x}"));
                self.test_any(func, &[*m]);
                func.emit("if (result (ref null $S))");
            }
            func.emit(&format!("local.get {x}"));
            self.from_union(func, *m);
            self.to_string(func, span, *m)?;
            if i + 1 < members.len() {
                func.emit("else");
            }
        }
        for _ in 1..members.len() {
            func.emit("end");
        }
        Ok(())
    }
}
