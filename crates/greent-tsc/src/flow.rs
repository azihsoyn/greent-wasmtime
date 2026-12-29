//! `switch`, `for...of` and labels.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::records::Missing;
use super::{strings::LoopReads, strip, Compiler, Func, Label, Slot, R, Ty};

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
        // Outside of all blocks, a declaration runs once.
        let once = var_scope(func) + 1 == func.scopes.len();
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
        } else if set || once {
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
            ast::Expr::Ident(_) | ast::Expr::Member(_) | ast::Expr::OptChain(_) => true,
            _ => false,
        };
        let subject = (*s.discriminant).clone();
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(SWITCH.into(), s.span).into());
        let var = ast::VarDeclarator { span: s.span, name, init: Some(s.discriminant.clone()), definite: false };
        let decl = ast::VarDecl { span: s.span, kind: ast::VarDeclKind::Const, decls: vec![var], ..Default::default() };
        let guarded = Self::suspending(func, s);
        if guarded {
            Self::guard(func);
        }
        // `switch (s[i])` with a character in each case.
        let of_unit = self.unit_var(func, &s.discriminant).is_some();
        if guarded || !super::units::all_units(s) || !self.bind_unit(func, SWITCH, &s.discriminant)? {
            self.stmt(func, &ast::Stmt::Decl(ast::Decl::Var(Box::new(decl))))?;
        }
        if guarded {
            Self::unguard(func);
        }

        let n = s.cases.len();
        let default = s.cases.iter().position(|c| c.test.is_none());
        func.emit("block");
        func.labels.push(Label::Break);
        for _ in &s.cases {
            func.emit("block");
            func.labels.push(Label::Other);
        }
        if guarded {
            let mut skip = 0;
            for (i, c) in s.cases.iter().enumerate() {
                let n = super::resume::suspends(&c.cons);
                Self::resume_at(func, skip, n, &i.to_string());
                skip += n;
            }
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
            if narrows && !of_unit && !falls {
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
            self.stmts(func, &c.cons)?;
            func.bounds.truncate(bounds);
            func.narrow = before.clone();
            falls = !c.cons.last().is_some_and(|s| func.leaves(s));
            tests.clear();
        }
        // With a case for every value, it ends where the last case does.
        let ends = !falls && s.cases.last().is_some_and(|c| !c.cons.is_empty()) && !s.cases.iter().flat_map(|c| &c.cons).any(super::returns::breaks);
        if ends && (default.is_some() || self.all_cases(func, s)) {
            func.ended.insert(s.span.lo);
        }
        func.scopes.pop();
        func.labels.pop();
        func.emit("end");
        Ok(())
    }

    /// Whether `switch (x.f)` has a case for each literal that `f` can be.
    fn all_cases(&self, func: &Func, s: &ast::SwitchStmt) -> bool {
        let ast::Expr::Member(m) = strip(&s.discriminant) else { return false };
        let (Some(name), Some((key, declared))) = (super::objects::field_name(&m.prop), self.path_after(func, &[], &m.obj)) else { return false };
        let of = match super::narrow::known(func, &[], &key).unwrap_or(declared) {
            Ty::Union(u) => self.members(u),
            t => vec![t],
        };
        let cases: Vec<String> = s.cases.iter().filter_map(|c| super::objects::literal_text(c.test.as_deref()?)).collect();
        of.iter().all(|t| matches!(t, Ty::Obj(c) if self.classes[*c].literals.get(&name).is_some_and(|l| !l.is_empty() && l.iter().all(|l| cases.contains(l)))))
    }

    /// Picks the case with one jump when every case is an integer and they
    /// are close together.
    fn switch_table(&mut self, func: &mut Func, s: &ast::SwitchStmt, default: Option<usize>) -> bool {
        let Some((x, ty @ (Ty::Num | Ty::Int), _)) = func.local(SWITCH) else { return false };
        let mut cases = Vec::new();
        for (i, c) in s.cases.iter().enumerate() {
            let Some(test) = &c.test else { continue };
            let value = if func.units.contains(&x) { super::units::unit(test).map(|u| u as f64) } else { self.const_value(func, test) };
            match value {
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

    /// What iterating a value of type `ty` gives, for one with
    /// `[Symbol.iterator]()`.
    pub(super) fn iterated(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        let make = match (self.classes[c].methods.get("@iterator"), self.field(c, "@iterator")) {
            (Some((sig, _)), _) => sig.ret,
            // That of an object literal.
            (_, Some((_, Ty::Fn(f)))) => self.sig_of(f).ret,
            // The literal's that gives itself was left out (`own_iterator`).
            _ if self.classes[c].object.is_some() => ty,
            _ => return None,
        };
        self.next_value(make)
    }

    /// Whether it has a `[Symbol.iterator]`, in JavaScript, but what that gives
    /// is only known when it runs.
    pub(super) fn found_later(&self, func: &Func, ty: Ty) -> bool {
        let Ty::Obj(c) = ty else { return false };
        let has = self.classes[c].methods.contains_key("@iterator") || self.field(c, "@iterator").is_some();
        has && self.loose_arrays(func) && self.iterated(ty).is_none()
    }

    /// What `next()` of an iterator of type `it` gives as `value`.
    pub(super) fn next_value(&self, it: Ty) -> Option<Ty> {
        let Ty::Obj(it) = it else { return None };
        if let Some((value, _)) = self.classes[it].methods.get("__value") {
            return Some(value.ret);
        }
        let result = match (self.classes[it].methods.get("next"), self.field(it, "next")) {
            (Some((sig, _)), _) => sig.ret,
            // `{ iterator, next: iterator.next }` is no iterator: its `next` is
            // of another object.
            (_, Some((_, Ty::Fn(f)))) if self.sig_of(f).this && !self.assignable(self.sig_of(f).params[0], Ty::Obj(it)) => return None,
            (_, Some((_, Ty::Fn(f)))) => self.sig_of(f).ret,
            _ => return None,
        };
        let results = match result {
            Ty::Union(u) => self.members(u),
            t => vec![t],
        };
        let mut all: Option<Ty> = None;
        for r in results {
            let Ty::Obj(r) = r else { return None };
            if self.classes[r].literals.get("done").is_some_and(|l| l.len() == 1 && l[0] == "btrue") {
                continue;
            }
            let (_, value) = self.field(r, "value")?;
            all = Some(all.map_or(value, |t| self.joined(t, value)));
        }
        all
    }

    /// For the library's `__Iterable<T>` and `__Iterator<T>`: whether it is
    /// the second, and `T`.
    pub(super) fn iteration(&self, ty: Ty) -> Option<(bool, Ty)> {
        let Ty::Obj(c) = ty else { return None };
        match &self.classes[c].generic {
            Some((g, args)) if g == "__Iterable" || g == "__Iterator" => Some((g == "__Iterator", args[0])),
            _ => None,
        }
    }

    /// Makes an `Iterable` or `Iterator`, whichever `want` is, of the value
    /// on the stack if it is something else that can be iterated.
    pub(super) fn to_iteration(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<Option<Ty>> {
        // What is `null` stays that.
        let null = !self.in_javascript && !func.name.starts_with("__") && matches!((want, got), (Ty::Obj(_), Ty::Obj(_) | Ty::Arr(_))) && self.iteration(want).is_some() && !self.assignable(want, got);
        if !null {
            return self.to_iteration_of(func, span, want, got);
        }
        let x = func.temp(got);
        let before = std::mem::take(&mut func.code);
        func.emit(&format!("local.get {x}"));
        let made = self.to_iteration_of(func, span, want, got);
        let code = std::mem::replace(&mut func.code, before);
        let made = made?;
        if let Some(t) = made {
            func.emit(&format!("local.tee {x}\nref.is_null\nif (result {})\nref.null none\nelse", self.wt(t)));
            func.code.push_str(&code);
            func.emit("end");
        }
        Ok(made)
    }

    fn to_iteration_of(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<Option<Ty>> {
        // An `Iterable<T> | T[]` of an `Iterable<T>` (`asked.rs`).
        if let (Ty::Union(u), Some((false, item)), true) = (want, self.iteration(got), self.generics.contains_key("__original")) {
            let all = self.members(u);
            if !self.in_javascript && !func.name.starts_with("__") && all.contains(&got) && all.iter().any(|m| matches!(m, Ty::Arr(_)) || self.is_typed(*m)) {
                let (x, given) = (func.temp(got), func.temp(self.unknown()));
                func.emit(&format!("local.tee {x}"));
                self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__original", vec![x], &[item]))?;
                let others: Vec<Ty> = all.into_iter().filter(|m| *m != got).collect();
                func.emit(&format!("local.tee {given}"));
                self.test_any(func, &others);
                func.emit(&format!("if (result {})\nlocal.get {given}", self.wt(want)));
                self.take(func, want);
                func.emit(&format!("else\nlocal.get {x}"));
                self.coerce(func, span, want, got)?;
                func.emit("end");
                return Ok(Some(want));
            }
        }
        // `number[] | Set<number> | null` as an `Iterable<any> | null`: only those
        // that can be iterated become something else.
        if let (Ty::Union(w), Ty::Union(g), false) = (want, got, self.in_javascript || want == got || self.is_unknown(want) || self.is_unknown(got)) {
            let wants = self.members(w);
            let to = wants.iter().find_map(|m| self.iteration(*m).filter(|i| !i.0).map(|i| (*m, i.1)));
            if let Some((to, item)) = to {
                let given = |m: Ty| match m {
                    Ty::Arr(k) => Some(self.elem(k)),
                    Ty::Str => Some(Ty::Str),
                    m => self.iterated(m),
                };
                let all = self.members(g);
                let as_is = |m: Ty| wants.contains(&m) || self.in_union(w, m) && !matches!(m, Ty::Obj(c) if self.iteration(m).is_some() || self.classes[c].object.is_none() && self.iterated(m).is_some());
                let from: Vec<Ty> = all.iter().copied().filter(|m| !as_is(*m) && given(*m).is_some_and(|own| self.assignable(item, own))).collect();
                let others: Vec<Ty> = all.iter().copied().filter(|m| !from.contains(m)).collect();
                let rest = if others.is_empty() { Ty::Null } else { self.union_of(others) };
                if !from.is_empty() && !all.contains(&to) && self.assignable(want, rest) {
                    let x = func.temp(got);
                    func.emit(&format!("local.set {x}"));
                    for m in &from {
                        func.emit(&format!("local.get {x}"));
                        self.test_any(func, &[*m]);
                        func.emit(&format!("if (result {})\nlocal.get {x}", self.wt(want)));
                        self.from_union(func, *m);
                        let made = self.to_iteration(func, span, to, *m)?.unwrap_or(*m);
                        self.coerce(func, span, want, made)?;
                        func.emit("else");
                    }
                    func.emit(&format!("local.get {x}"));
                    if !matches!(rest, Ty::Union(_)) {
                        self.from_union(func, rest);
                    }
                    self.coerce(func, span, want, rest)?;
                    from.iter().for_each(|_| func.emit("end"));
                    return Ok(Some(want));
                }
            }
        }
        // The other way: whichever of them it is.
        if let (Ty::Union(u), Some((false, item))) = (got, self.iteration(want)) {
            let all = self.members(u);
            if !self.in_javascript && !func.name.starts_with("__") && all.iter().all(|m| *m == want || matches!(m, Ty::Arr(_)) || self.is_typed(*m) || self.iteration(*m).is_some_and(|i| !i.0 && self.assignable(item, i.1))) {
                let x = func.temp(got);
                func.emit(&format!("local.set {x}"));
                // An `Iterable<number> | number[]` as an `Iterable<unknown>`.
                let last = if all.contains(&want) { want } else { all.iter().copied().find(|m| self.iteration(*m).is_some()).unwrap_or(all[0]) };
                let others: Vec<Ty> = all.into_iter().filter(|m| *m != last).collect();
                for m in &others {
                    func.emit(&format!("local.get {x}"));
                    self.test_any(func, &[*m]);
                    func.emit(&format!("if (result {})\nlocal.get {x}", self.wt(want)));
                    self.from_union(func, *m);
                    let made = self.to_iteration(func, span, want, *m)?.unwrap_or(*m);
                    self.coerce(func, span, want, made)?;
                    func.emit("else");
                }
                func.emit(&format!("local.get {x}"));
                self.from_union(func, last);
                if last != want {
                    let made = self.to_iteration(func, span, want, last)?.unwrap_or(last);
                    self.coerce(func, span, want, made)?;
                }
                others.iter().for_each(|_| func.emit("end"));
                return Ok(Some(want));
            }
        }
        // `AsyncIterable<T> | Iterable<T>`, for what is only the second.
        let want = match want {
            // An array for an `ArrayLike<any> | Iterable<any>` stays one.
            Ty::Union(u) if !self.in_javascript && matches!(got, Ty::Arr(_)) && self.members(u).iter().any(|m| matches!(m, Ty::Arr(k) if self.is_unknown(self.elem(*k)))) => return Ok(None),
            Ty::Union(u) if !self.in_javascript && !matches!(got, Ty::Union(_)) && !self.takes_iterable(u, got) => {
                match self.members(u).into_iter().find(|m| self.iteration(*m).is_some()) {
                    Some(m) => m,
                    None => return Ok(None),
                }
            }
            t => t,
        };
        if let Some(types) = self.last_unknown(want, got) {
            return self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__async_any", vec![x], &types)).map(Some);
        }
        // `Readable.from(xs)`, which gives `any`s, as an `AsyncIterable<string>`.
        if let (Some(item), Ty::Obj(c), false) = (self.async_item(want), got, self.assignable(want, got)) {
            if self.classes[c].methods.contains_key("@asyncIterator") {
                return self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__takeAsync", vec![x], &[item])).map(Some);
            }
        }
        let Some((iterator, item)) = self.iteration(want) else { return Ok(None) };
        if self.assignable(want, got) {
            return Ok(None);
        }
        // `number[]` as an `Iterable<unknown>`: first one of numbers.
        if let (Ty::Arr(k), false, true) = (got, iterator || self.in_javascript, self.is_unknown(item)) {
            let own = match self.elem(k) {
                Ty::Int => Ty::Num,
                t => t,
            };
            // `[e]` in `catch (e)`: the type of `e` has every class, also the
            // one that this would make, so it would make another each time.
            if matches!(own, Ty::Union(u) if self.members(u).len() > 8) && own != item {
                let made = self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__array_unknowns", vec![x], &[own]))?;
                return self.to_iteration(func, span, want, made).map(|t| t.or(Some(made)));
            }
            if own != item {
                let made = self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__array_iterable", vec![x], &[own]))?;
                return self.to_iteration(func, span, want, made).map(|t| t.or(Some(made)));
            }
        }
        if got == Ty::Str && !iterator && !self.in_javascript && self.is_unknown(item) {
            let made = self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__str_iterable", vec![x], &[Ty::Str]))?;
            return self.to_iteration(func, span, want, made).map(|t| t.or(Some(made)));
        }
        let name = match got {
            Ty::Arr(_) if !iterator => "__array_iterable",
            Ty::Str if !iterator => "__str_iterable",
            Ty::Obj(_) if !iterator && self.iterated(got).is_some() => {
                let name = if self.generics.contains_key("__original") { "__iterable_of" } else { "__iterable" };
                return self.library_with(func, span, name, got, "@iterator", &[item]).map(Some);
            }
            Ty::Obj(_) if self.next_value(got).is_some() => return self.protocol(func, span, got, item).map(Some),
            _ => return Ok(None),
        };
        func.scopes.push(HashMap::new());
        let it = format!("%it{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &it, got);
        let r = self.library_of(func, span, name, vec![ident(&it, span)], &[item]);
        func.scopes.pop();
        r.map(Some)
    }

    /// Whether a member of the union `u` is what `got` is. An object type
    /// without fields, as an interface that only has a `[Symbol.observable]`,
    /// would take anything.
    fn takes_iterable(&self, u: usize, got: Ty) -> bool {
        let empty = |m: &Ty| matches!(m, Ty::Obj(c) if self.classes[*c].object.is_some() && self.classes[*c].fields.is_empty() && self.record_value(*m).is_none());
        let given = matches!(got, Ty::Obj(c) if self.classes[c].object.is_none()) && self.iterated(got).is_some();
        self.in_union(u, got) && !(given && self.members(u).iter().all(|m| *m == Ty::Null || empty(m) || !self.assignable(*m, got)))
    }

    /// `T` of an `AsyncIterable<T>`.
    pub(super) fn async_item(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        self.classes[c].generic.as_ref().filter(|g| g.0 == "AsyncIterable" && !self.in_javascript).map(|g| g.1[0])
    }

    /// The types `T`, `R` and `N` of an `AsyncGenerator<T, R, N>` that is
    /// given where an `AsyncIterable<T>` or the like is wanted.
    fn last_unknown(&self, want: Ty, got: Ty) -> Option<Vec<Ty>> {
        let (Ty::Obj(w), Ty::Obj(g)) = (want, got) else { return None };
        let (Some((name, wants)), Some((given, types))) = (&self.classes[w].generic, &self.classes[g].generic) else { return None };
        let ours = matches!(&**name, "AsyncGenerator" | "AsyncIterable" | "AsyncIterator") && given == "AsyncGenerator" && !self.in_javascript;
        let last = ours && wants.len() == 3 && types.len() == 3 && wants[0] == types[0] && wants[1..] != types[1..] && wants[1..].iter().all(|t| self.is_unknown(*t));
        last.then(|| types.clone())
    }

    /// `__firsts(x, n)`: `x` itself, or an array of the first `n` of what it
    /// gives if it is not one with elements.
    pub(super) fn firsts(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ty = self.expr(func, &c.args[0].expr)?;
        if self.loose_arrays(func) && (self.is_unknown(ty) || self.record_value(ty).is_some() || matches!(ty, Ty::Union(_)) || self.found_later(func, ty)) {
            let unknown = self.unknown();
            self.coerce(func, c.span, unknown, ty)?;
            return self.library_call(func, c.span, "__loose_firsts", unknown, vec![c.args[1].clone()], None);
        }
        if self.iterated(ty).is_none() || self.is_match(ty) {
            return Ok(ty);
        }
        self.library_call(func, c.span, "__iter_firsts", ty, vec![c.args[1].clone()], None)
    }

    /// `{ next() { ... } }` where an `Iterator<item>` is wanted.
    pub(super) fn iterator_lit(&mut self, func: &mut Func, o: &ast::ObjectLit, item: Ty) -> R<Ty> {
        let named = |p: &ast::PropOrSpread, name: &str| {
            let ast::PropOrSpread::Prop(p) = p else { return false };
            let key = match &**p {
                ast::Prop::KeyValue(kv) => &kv.key,
                ast::Prop::Method(m) => &m.key,
                _ => return false,
            };
            matches!(key, ast::PropName::Ident(i) if *i.sym == *name)
        };
        if !o.props.iter().any(|p| named(p, "next")) {
            // `{ [Symbol.iterator]() { ... } }`
            let ty = self.object_lit(func, o, None)?;
            let Some(to) = self.iterable_of(item) else { return self.err(o.span, "a new instance of `Iterable`") };
            return match self.to_iteration(func, o.span, to, ty)? {
                Some(t) => Ok(t),
                None => self.err(o.span, "this object cannot be iterated"),
            };
        }
        let span = o.span;
        self.library_of(func, span, "__protocol_like", vec![ast::Expr::Object(o.clone())], &[item])
    }

    fn iterable_of(&self, item: Ty) -> Option<Ty> {
        self.classes.iter().position(|c| matches!(&c.generic, Some((g, a)) if g == "__Iterable" && a[0] == item)).map(Ty::Obj)
    }

    /// An iterator of the library that goes through `next()` of the value of
    /// type `ty` on the stack, whose values are `item`s.
    fn protocol(&mut self, func: &mut Func, span: Span, ty: Ty, item: Ty) -> R<Ty> {
        let Ty::Obj(c) = ty else { unreachable!("it has `next`") };
        let result = match (self.classes[c].methods.get("next"), self.field(c, "next")) {
            (Some((sig, _)), _) => sig.ret,
            (_, Some((_, Ty::Fn(f)))) => self.sig_of(f).ret,
            _ => unreachable!("it has `next`"),
        };
        self.library_with(func, span, "__protocol", ty, "next", &[item, result])
    }

    /// `name<types>(() => x.method())` for the value `x` on the stack.
    fn library_with(&mut self, func: &mut Func, span: Span, name: &str, ty: Ty, method: &str, types: &[Ty]) -> R<Ty> {
        func.scopes.push(HashMap::new());
        let it = format!("%it{}", func.label_ids);
        func.label_ids += 1;
        func.captured.insert(it.clone());
        self.bind_local(func, &it, ty);
        let body = Box::new(ast::ArrowFunctionBody::Expr(method_of(&it, method, span)));
        let f = ast::Expr::Arrow(ast::ArrowExpr { span, body, ..Default::default() });
        let mut args = vec![f];
        args.extend((name == "__iterable_of").then(|| ident(&it, span)));
        if name == "__protocol" {
            args.push(self.closer(ty, &it, span));
        }
        let r = self.library_of(func, span, name, args, types);
        func.scopes.pop();
        r
    }

    /// `() => it.return()` for an iterator of type `ty` that has a `return`,
    /// or `null`.
    fn closer(&self, ty: Ty, it: &str, span: Span) -> ast::Expr {
        let null = ast::Expr::Lit(ast::Lit::Null(ast::Null { span }));
        let Ty::Obj(c) = ty else { return null };
        let arrow = |body: ast::Expr| ast::Expr::Arrow(ast::ArrowExpr { span, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() });
        if self.classes[c].methods.contains_key("return") || matches!(self.field(c, "return"), Some((_, Ty::Fn(_)))) {
            return arrow(*method_of(it, "return", span));
        }
        if self.field(c, "return").is_none() {
            return null;
        }
        // `return?(): R`
        let ast::Expr::Call(call) = *method_of(it, "return", span) else { unreachable!("a call") };
        let ast::Callee::Expr(read) = call.callee.clone() else { unreachable!("of a method") };
        let there = ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: read.clone() }))), ..call };
        ast::Expr::Cond(ast::CondExpr { span, test: read, cons: Box::new(arrow(ast::Expr::Call(there))), alt: Box::new(null) })
    }

    /// `it.%ends()` for `it.return` of an iterator that may have none.
    pub(super) fn iterator_end(&self, c: usize, m: &ast::MemberExpr) -> Option<ast::Expr> {
        let methods = &self.classes[c].methods;
        let ends = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "return") && methods.contains_key("__ends") && !methods.contains_key("return") && !self.in_javascript;
        ends.then(|| {
            let prop = ast::MemberProp::Ident(ast::IdentName::new("__ends".into(), m.span));
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: m.obj.clone(), prop })));
            ast::Expr::Call(ast::CallExpr { span: m.span, callee, ..Default::default() })
        })
    }

    /// Calls library function `name<types>(e)`.
    pub(super) fn library_of(&mut self, func: &mut Func, span: Span, name: &str, args: Vec<ast::Expr>, types: &[Ty]) -> R<Ty> {
        self.library_first(func, span, name, args, types, types.len())
    }

    /// The same with only the first `n` types as its type arguments. All are
    /// `%item0`, `%item1` and so on in `args`.
    pub(super) fn library_first(&mut self, func: &mut Func, span: Span, name: &str, args: Vec<ast::Expr>, types: &[Ty], n: usize) -> R<Ty> {
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let mut params = Vec::new();
        for (i, ty) in types.iter().enumerate() {
            let t = format!("%item{i}");
            env.insert(t.clone(), *ty);
            let t = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(t.into(), span));
            params.push(Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: t, type_params: None })));
        }
        params.truncate(n);
        let call = ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(ident(name, span))),
            args: args.into_iter().map(super::records::arg).collect(),
            type_args: Some(Box::new(ast::TsTypeParamInstantiation { span, params })),
            ..Default::default()
        };
        self.type_env.borrow_mut().push(env);
        let r = self.call(func, &call);
        self.type_env.borrow_mut().pop();
        r
    }

    /// `for...of` over the value on the stack, of type `ty`:
    /// `while (it.__more()) { const x = it.__value(); ... }`.
    fn for_of_iterator(&mut self, func: &mut Func, f: &ast::ForOfStmt, ty: Ty) -> R<()> {
        let span = f.span;
        func.scopes.push(HashMap::new());
        let it = format!("%it{}", func.label_ids);
        func.label_ids += 1;
        let mut got = self.accessor(func, span, ty, "@iterator", Vec::new())?;
        if !matches!(got, Ty::Obj(c) if self.classes[c].methods.contains_key("__more")) {
            let item = self.iterated(ty).expect("checked by `for_of`");
            got = self.protocol(func, span, got, item)?;
        }
        self.bind_local(func, &it, got);
        if Self::suspending(func, &*f.body) {
            // Opened by `for_of`.
            Self::unguard(func);
        }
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
        let mut s = ast::Stmt::While(ast::WhileStmt { span, test: method("__more"), body });
        if matches!(got, Ty::Obj(c) if self.classes[c].name == "__Each" || matches!(&self.classes[c].generic, Some((g, _)) if matches!(g.as_str(), "Generator" | "__Iterator" | "__Protocol"))) {
            // A generator that is left early runs its `finally`s.
            let close = ast::Stmt::Expr(ast::ExprStmt { span, expr: method("__close") });
            let of = |s| ast::BlockStmt { span, stmts: vec![s], ..Default::default() };
            s = ast::Stmt::Try(Box::new(ast::TryStmt { span, block: of(s), handler: None, finalizer: Some(of(close)) }));
        }
        let r = self.stmt(func, &s);
        func.scopes.pop();
        r
    }

    /// What a `string[] | Set<string>` gives, if all that it can be are
    /// iterated.
    pub(super) fn any_item(&self, ty: Ty) -> Option<Ty> {
        let Ty::Union(u) = ty else { return None };
        if self.in_javascript || self.is_unknown(ty) {
            return None;
        }
        let item = |t: Ty| match t {
            Ty::Arr(k) => Some(self.elem(k)),
            Ty::Str => Some(Ty::Str),
            Ty::Obj(c) if self.is_tuple(c) => self.tuple_elem(c),
            t => self.iterated(t),
        };
        let items: Vec<Ty> = self.members(u).into_iter().map(item).collect::<Option<_>>()?;
        if items.iter().any(|t| self.is_unknown(*t)) {
            return Some(self.unknown());
        }
        // `x instanceof Map` of an `unknown`: the entries of one of several
        // types of maps, as `[K, V]` with what all of them have.
        if self.members(u).iter().all(|t| matches!(t, Ty::Obj(c) if self.classes[*c].generic.as_ref().is_some_and(|g| g.0 == "Map"))) {
            let part = |i: usize| self.union_of(items.iter().filter_map(|t| if let Ty::Obj(c) = t { self.classes[*c].fields.get(i).map(|f| if f.1 == Ty::Int { Ty::Num } else { f.1 }) } else { None }).collect());
            return self.tuple_of(swc_common::DUMMY_SP, &[part(0), part(1)]).ok();
        }
        Some(self.union_of(items.into_iter().map(|t| if t == Ty::Int { Ty::Num } else { t }).collect()))
    }

    /// `for (const x of xs)` with `xs`, one of several that are iterated, on
    /// the stack: each value is taken as what they all give together.
    fn for_of_any(&mut self, func: &mut Func, f: &ast::ForOfStmt, ty: Ty, item: Ty) -> R<()> {
        let span = f.right.span();
        let unknown = self.unknown();
        self.coerce(func, span, unknown, ty)?;
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        env.insert("%item".into(), item);
        self.type_env.borrow_mut().push(env);
        let r = self.with_value(func, span, unknown, |this, func, x| {
            let ast::ForHead::VarDecl(v) = &f.left else { unreachable!("checked by for_of") };
            let raw = ast::Ident::new_no_ctxt("%raw".into(), span);
            let (mut each, mut own) = (v.clone(), v.clone());
            each.decls[0].name = ast::Pat::Ident(raw.clone().into());
            let taken = ast::TsAsExpr { span, expr: Box::new(ast::Expr::Ident(raw)), type_ann: Box::new(super::library::type_named("%item", span)) };
            own.decls[0].init = Some(Box::new(ast::Expr::TsAs(taken)));
            let stmts = vec![ast::Stmt::Decl(ast::Decl::Var(own)), (*f.body).clone()];
            let body = Box::new(ast::Stmt::Block(ast::BlockStmt { span: f.body.span(), stmts, ..Default::default() }));
            this.for_of(func, &ast::ForOfStmt { left: ast::ForHead::VarDecl(each), right: Box::new(x), body, ..f.clone() })?;
            Ok(Ty::Void)
        });
        self.type_env.borrow_mut().pop();
        r.map(|_| ())
    }

    /// `for (const x of xs)`.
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
        let suspending = Self::suspending(func, &*f.body);
        if suspending {
            Self::guard(func);
        }
        let mut ty = self.expr(func, &f.right)?;
        if let (Some(item), false) = (self.any_item(ty), suspending) {
            return self.for_of_any(func, f, ty, item);
        }
        ty = self.iterable(func, &f.right, ty)?;
        if let Ty::Obj(c) = ty {
            if self.is_tuple(c) && !self.classes[c].fields.is_empty() {
                func.scopes.push(Default::default());
                self.bind_local(func, "%tuple", ty);
                let items = self.tuple_items("%tuple", c, f.right.span());
                ty = self.expr(func, &items)?;
                func.scopes.pop();
            }
        }
        if self.loose_arrays(func) && self.record_value(ty).is_some() {
            // It can have a `[Symbol.iterator]`.
            let unknown = self.unknown();
            self.coerce(func, f.right.span(), unknown, ty)?;
            ty = unknown;
        }
        if self.is_unknown(ty) {
            ty = self.library_call(func, f.right.span(), "__each", ty, Vec::new(), None)?;
        }
        if suspending {
            // An iterator keeps the place by itself.
            match ty {
                Ty::Arr(_) => ty = self.library_call(func, f.span, "__array_values", ty, Vec::new(), None)?,
                Ty::Str => ty = self.library_call(func, f.span, "__str_values", ty, Vec::new(), None)?,
                _ => {}
            }
            if self.iterated(ty).is_none() {
                return self.err(f.right.span(), format!("{} cannot be iterated yet", self.tn(ty)));
            }
        }
        let elem = match ty {
            Ty::Arr(k) => self.elem(k),
            Ty::Str => Ty::Str,
            t if !suspending && self.typed_item(t).is_some() => self.typed_item(t).expect("just checked"),
            t if self.iterated(t).is_some() => return self.for_of_iterator(func, f, t),
            t => return self.err(f.right.span(), format!("{} cannot be iterated yet", self.tn(t))),
        };
        let (xs, i) = (func.temp(ty), func.temp(Ty::Int));
        let next = (ty == Ty::Str).then(|| func.temp(Ty::Int));
        func.emit(&format!("local.set {xs}\ni32.const 0\nlocal.set {i}"));
        let (entry, place) = (func.narrow.clone(), f.body.span().lo.0);
        self.forget_assigned(func, &f.body);
        let kept = self.keep_narrow(func, place, entry);
        let mut before = func.narrow.clone();
        let at = func.code.len();
        func.loops.push(LoopReads::new(at, func.raw_locals.len()));
        let named = func.loop_label.take();
        func.emit("block");
        func.labels.push(Label::Break);
        func.emit("loop");
        func.labels.push(Label::Other);
        // The length is read in each pass: the body may change it.
        let typed = matches!(ty, Ty::Obj(_));
        if !typed {
            func.emit(&format!("local.get {i}\nlocal.get {xs}"));
        }
        match ty {
            Ty::Str => func.emit("struct.get $S 0"),
            Ty::Arr(k) if self.grows(k) => func.emit(&format!("struct.get $V{k} 1")),
            Ty::Obj(_) => {
                let inside = self.typed_inside(&self.typed_at(ty, &xs, &i));
                func.emit(&format!("{inside}i32.eqz\nbr_if 1"));
            }
            _ => func.emit("array.len"),
        }
        if !typed {
            func.emit("i32.ge_u\nbr_if 1");
        }
        self.begin_continue(func, named);
        func.scopes.push(HashMap::new());
        if !typed {
            func.emit(&format!("local.get {xs}"));
        }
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
            (Ty::Obj(_), _) => {
                let e = self.typed_at(ty, &xs, &i);
                self.typed_get(func, f.span, &e, Missing::Trap)?;
            }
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
        self.kept_body(func, place, &kept, &f.body)?;
        self.check_kept(func, place, &kept);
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
        self.spec.assigned_later.extend(reads.assigned_later().map(|n| (func.name.clone(), n.clone())));
        self.hoist_string_reads(func, reads);
        self.after_breaks(func, place, &mut before);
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
        self.check_jump(func, &to);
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

fn method_of(obj: &str, name: &str, span: Span) -> Box<ast::Expr> {
    let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
    let callee = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(obj, span)), prop });
    Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), ..Default::default() }))
}
