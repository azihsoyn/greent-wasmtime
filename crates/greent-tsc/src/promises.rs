//! Promises, `await` and timers, as far as the compiler knows of them. The
//! classes and the loop that runs jobs are in `library.ts`; `resume.rs` turns
//! async functions into closures.

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::objects::Member;
use super::records::{arg, ident};
use super::{strip, Compiler, Func, R, Ty};

/// The library's variable with the jobs and timers. It is there if the
/// program uses them.
pub(super) const LOOP: &str = "__loop";

pub(super) const SLEEP_IMPORT: &str =
    "  (import \"wasi_snapshot_preview1\" \"poll_oneoff\" (func $rt_poll (param i32 i32 i32 i32) (result i32)))\n";

/// Waits for `$ms` milliseconds of the monotonic clock.
pub(super) const SLEEP: &str = "
(func $rt_sleep (param $ms f64)
  (call $rt_flush)
  (i64.store (i32.const (;@;) 32) (i64.const 0))
  (i64.store (i32.const (;@;) 40) (i64.const 0))
  (i64.store (i32.const (;@;) 48) (i64.const 1))
  (i64.store (i32.const (;@;) 56) (i64.trunc_sat_f64_u (f64.ceil (f64.mul (local.get $ms) (f64.const 1000000)))))
  (i64.store (i32.const (;@;) 64) (i64.const 0))
  (i64.store (i32.const (;@;) 72) (i64.const 0))
  (drop (call $rt_poll (i32.const (;@;) 32) (i32.const (;@;) 96) (i32.const 1) (i32.const (;@;) 128))))
";

/// `__loop.run()`, which ends a program.
pub(super) fn run(span: Span) -> ast::Expr {
    method(ident(LOOP, span), "run", Vec::new(), span)
}

fn method(obj: ast::Expr, name: &str, args: Vec<ast::ExprOrSpread>, span: Span) -> ast::Expr {
    let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
    let callee = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop });
    call(callee, args, span)
}

fn call(callee: ast::Expr, args: Vec<ast::ExprOrSpread>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() })
}

/// The type that `Compiler::library_of` calls `%item<i>`.
fn item_type(i: usize, span: Span) -> Box<ast::TsType> {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(format!("%item{i}").into(), span));
    Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: None }))
}

fn arrow(param: &str, body: ast::Expr, span: Span) -> ast::Expr {
    let p = ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(param.into(), span), type_ann: None });
    ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![p], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() })
}

impl<'a> Compiler<'a> {
    /// `T` of a `Promise<T>`.
    pub(super) fn promise_item(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        let mut c = Some(c);
        while let Some(k) = c {
            match &self.classes[k].generic {
                Some((g, args)) if g == "Promise" => return Some(args[0]),
                _ => c = self.classes[k].parent,
            }
        }
        None
    }

    /// The same, also for a union with one, such as `T | Promise<T>`.
    pub(super) fn promised(&self, ty: Ty) -> Option<Ty> {
        match ty {
            Ty::Union(u) => self.members(u).into_iter().find_map(|m| self.promise_item(m)),
            t => self.promise_item(t),
        }
    }

    /// Whether class `c` or one above it declares method `name`, also a
    /// generic one.
    fn method_of_class(&self, c: usize, name: &str) -> bool {
        let mut at = Some(c);
        while let Some(c) = at {
            if self.classes[c].decl.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && m.key.as_ident().is_some_and(|k| &*k.sym == name))) {
                return true;
            }
            at = self.classes[c].parent;
        }
        false
    }

    /// Whether a `ty` is an object with a `then` that is no promise.
    fn thenable(&self, ty: Ty) -> bool {
        match ty {
            // A dictionary may have one, in a program that has any.
            Ty::Obj(_) if self.record_value(ty).is_some() => self.fns.contains_key("__thenable"),
            Ty::Obj(k) => self.promise_item(ty).is_none() && (self.classes[k].methods.contains_key("then") || self.classes[k].object.is_none() && self.method_of_class(k, "then") || self.field(k, "then").is_some()),
            Ty::Union(u) => self.members(u).into_iter().any(|m| self.thenable(m)),
            _ => false,
        }
    }

    /// What `await` gives for a `ty`.
    pub(super) fn awaited(&self, ty: Ty) -> Ty {
        match ty {
            t if self.thenable(t) => self.unknown(),
            Ty::Union(u) if self.promised(ty).is_some() => {
                let members = self.members(u).into_iter().map(|m| self.promise_item(m).unwrap_or(m)).collect();
                self.union_of(members)
            }
            t => self.promise_item(t).unwrap_or(t),
        }
    }

    /// That type as a type argument.
    fn settled(&self, ty: Ty) -> Ty {
        match self.awaited(ty) {
            Ty::Void => Ty::Undef,
            Ty::Int => Ty::Num,
            Ty::Null => self.unknown(),
            t => t,
        }
    }

    /// Says that the type that `name` stands for holds a `ty`.
    pub(super) fn expect(&mut self, name: &str, ty: Ty) {
        // What `go(async () => ...)` gives is `undefined` until the function is
        // read, which may have been in this very compile, or while there are
        // errors.
        let known = self.guess(name);
        let early = known.is_none() || self.new_guesses.contains(&self.guess_key(name)) || self.postponed.is_some() || !self.unsure.is_empty();
        if matches!(ty, Ty::Undef | Ty::Void) && !self.in_javascript && early {
            return;
        }
        let all = known.map_or(ty, |k| self.joined(k, ty));
        if known != Some(all) {
            self.learned_type(name, all);
        }
    }

    /// `B`, if `got` is a `Promise<A>` that has to become a `Promise<B>` to
    /// be a `want`, as an `A` can be a `B`.
    pub(super) fn promise_goes(&self, want: Ty, got: Ty) -> Option<Ty> {
        let item = |t: Ty| match t {
            Ty::Obj(c) => self.classes[c].generic.as_ref().filter(|(g, _)| g == "Promise").map(|(_, args)| args[0]),
            _ => None,
        };
        let a = item(got)?;
        match want {
            Ty::Union(u) => {
                let all = self.members(u);
                if all.iter().any(|m| *m == got || *m == Ty::Any) {
                    return None;
                }
                all.into_iter().find_map(|m| self.promise_goes(m, got))
            }
            _ => item(want).filter(|b| *b != a && self.assignable(*b, a)),
        }
    }

    /// Turns a promise into a `Promise<to>`. The function that it calls is in
    /// the next compile, if this is the first time.
    pub(super) fn promise_as(&self, to: Ty) -> String {
        self.wanted.borrow_mut().insert("__promise_as".into());
        let mut all = self.promise_casts.borrow_mut();
        let i = all.iter().position(|t| *t == to).unwrap_or_else(|| {
            all.push(to);
            all.len() - 1
        });
        format!("call $promise_as_{i}\n")
    }

    /// Asks for what the functions of `promise_as` call.
    pub(super) fn promise_instances(&mut self) -> R<()> {
        if self.generics.contains_key("__promise_as") {
            let all: Vec<Ty> = self.spec.promise_casts.iter().map(|k| self.key_ty(k)).collect();
            for to in all {
                self.instance_for("__promise_as", vec![to])?;
            }
        }
        Ok(())
    }

    pub(super) fn promise_funcs(&mut self) -> R<String> {
        let mut out = String::new();
        let all = self.promise_casts.borrow().clone();
        for (i, to) in all.into_iter().enumerate() {
            if !self.spec.promise_casts.contains(&self.ty_key(to)) || !self.generics.contains_key("__promise_as") {
                continue;
            }
            let f = self.instance_for("__promise_as", vec![to])?;
            let sig = self.fns[&f].clone();
            out.push_str(&format!(
                "(func $promise_as_{i} (param $p {}) (result {})\nlocal.get $p\nref.is_null\nif\nref.null none\nreturn\nend\nlocal.get $p\ncall $f_{f})\n",
                self.wt(sig.params[0]),
                self.wt(sig.ret)
            ));
        }
        Ok(out)
    }

    /// Turns the `Promise<A>` on the stack into a `Promise<B>` if that is
    /// what `want` asks for and an `A` can be a `B`.
    pub(super) fn to_promise(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<Option<Ty>> {
        let (Some(a), Some(b)) = (self.promise_item(got), self.promised(want)) else { return Ok(None) };
        if a == b || !(self.assignable(b, a) || self.is_unknown(a)) {
            return Ok(None);
        }
        self.with_value(func, span, got, |this, func, x| this.library_of(func, span, "__promise_as", vec![x], &[b])).map(Some)
    }

    /// `f` with an expression for the value of type `ty` on the stack.
    pub(super) fn with_value(&mut self, func: &mut Func, span: Span, ty: Ty, f: impl FnOnce(&mut Self, &mut Func, ast::Expr) -> R<Ty>) -> R<Ty> {
        func.scopes.push(Default::default());
        let x = format!("%pv{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &x, ty);
        let r = f(self, func, ident(&x, span));
        func.scopes.pop();
        r
    }

    /// `e` as a promise: itself, or one that has it as its value.
    fn as_promise(&mut self, func: &mut Func, e: &ast::Expr, want: Option<Ty>) -> R<Ty> {
        let ty = match self.expr_hint(func, e, want)? {
            Ty::Int => {
                func.emit("f64.convert_i32_s");
                Ty::Num
            }
            Ty::Void => {
                func.emit("global.get $undef");
                Ty::Undef
            }
            t => t,
        };
        if self.promise_item(ty).is_some() {
            return Ok(ty);
        }
        let item = self.settled(ty);
        let item = want.filter(|w| self.assignable(*w, item)).unwrap_or(item);
        let name = if self.is_unknown(ty) || self.thenable(ty) || self.promised(ty).is_some() { "__promise_from" } else { "__promise_new" };
        self.with_value(func, e.span(), ty, |this, func, x| this.library_of(func, e.span(), name, vec![x], &[item]))
    }

    /// The iterator `got` on the stack as an `AsyncIterator` of its values,
    /// the same for each member of a union.
    fn as_async(&mut self, func: &mut Func, span: Span, got: Ty) -> R<Ty> {
        let of = |c: usize| match self.classes[c].methods.get("next") {
            Some((sig, _)) => Some(sig.ret),
            None => match self.field(c, "next") {
                Some((_, Ty::Fn(f))) => Some(self.sig_of(f).ret),
                _ => None,
            },
        };
        let result = if let Ty::Obj(c) = got { of(c).and_then(|p| self.promise_item(p)) } else { None };
        let all = match result {
            Some(Ty::Union(u)) => self.members(u),
            t => t.into_iter().collect(),
        };
        // That of `{ value: T; done: false }`.
        let goes_on = all.iter().find_map(|t| match t {
            Ty::Obj(c) if self.classes[*c].generic.as_ref().is_none_or(|g| g.0 != "__Done") => self.field(*c, "value").map(|f| f.1),
            _ => None,
        });
        let Some(item) = goes_on else { return self.err(span, format!("{} cannot be iterated yet", self.tn(got))) };
        let mut env = self.env();
        env.insert("%item".into(), item);
        let mut t = super::library::type_named("AsyncIterator", span);
        if let ast::TsType::TsTypeRef(r) = &mut t {
            r.type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![Box::new(super::library::type_named("%item", span))] }));
        }
        let want = self.with_types(env, Default::default(), || self.ty(&t))?;
        self.coerce(func, span, want, got)?;
        Ok(want)
    }

    /// The calls that `resume.rs` makes, the functions of `Promise`, and
    /// timers with arguments for their function. `hint` is the type that is
    /// expected of the call.
    pub(super) fn promise_call(&mut self, func: &mut Func, c: &ast::CallExpr, hint: Option<Ty>) -> R<Option<Ty>> {
        let ast::Callee::Expr(callee) = &c.callee else { return Ok(None) };
        let span = c.span;
        let name = match &**callee {
            ast::Expr::Ident(i) => &*i.sym,
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => {
                let ours = matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Promise") && func.binding("Promise").is_none();
                if !ours || self.class_ids.contains_key("Promise") {
                    return Ok(None);
                }
                return self.promise_static(func, c, &p.sym, hint.and_then(|h| self.promised(h)));
            }
            _ => return Ok(None),
        };
        match name {
            "__promise" => self.as_promise(func, &c.args[0].expr, None).map(Some),
            "__await" => {
                let ty = self.as_promise(func, &c.args[0].expr, None)?;
                self.library_call(func, span, "__await_now", ty, Vec::new(), None).map(Some)
            }
            "__sleep" => {
                let ty = self.expr(func, &c.args[0].expr)?;
                self.coerce(func, span, Ty::Num, ty)?;
                self.impure(func);
                func.emit(if self.threaded() { "call $rt_wait" } else { "call $rt_sleep" });
                Ok(Some(Ty::Void))
            }
            // How many threads can run at once.
            "__parallel" => {
                func.emit("call $greent_parallel\nf64.convert_i32_s");
                Ok(Some(Ty::Num))
            }
            "__async_iterator" => {
                let e = &c.args[0].expr;
                let ty = self.expr(func, e)?;
                // `AsyncIterable<T> | Iterable<T>`
                if let (Ty::Union(u), false, false) = (ty, self.is_unknown(ty), self.in_javascript) {
                    let all = self.members(u);
                    if !all.iter().any(|t| t.nullish()) {
                        return self.each_member(func, span, ty, all, |this, func, one, _| {
                            let got = this.expr(func, &call(ident("__async_iterator", span), vec![arg(one)], span))?;
                            this.as_async(func, span, got)
                        }).map(Some);
                    }
                }
                if matches!(ty, Ty::Obj(k) if self.classes[k].methods.contains_key("__each")) {
                    return self.accessor(func, span, ty, "__each", Vec::new()).map(Some);
                }
                let own = matches!(ty, Ty::Obj(k) if self.classes[k].methods.contains_key("@asyncIterator") || self.field(k, "@asyncIterator").is_some());
                if own {
                    return self.accessor(func, span, ty, "@asyncIterator", Vec::new()).map(Some);
                }
                // `{ next() { ... } }`, whose `[Symbol.asyncIterator]` gives itself.
                let next = match ty {
                    Ty::Obj(k) => match self.field(k, "next") {
                        Some((_, Ty::Fn(f))) => self.promise_item(self.sig_of(f).ret).is_some(),
                        _ => false,
                    },
                    _ => false,
                };
                if next {
                    return Ok(Some(ty));
                }
                let array = matches!(self.non_nullish(ty), Ty::Arr(_)) && !matches!(strip(e), ast::Expr::Array(_));
                // It can have a `[Symbol.iterator]`.
                let array = array || self.record_value(ty).is_some();
                let ty = if array && self.loose_arrays(func) {
                    // It can be null.
                    let unknown = self.unknown();
                    self.coerce(func, span, unknown, ty)?;
                    unknown
                } else {
                    self.iterable(func, e, ty)?
                };
                if self.is_unknown(ty) {
                    return self.library_call(func, span, "__async_each", ty, Vec::new(), None).map(Some);
                }
                let item = match ty {
                    Ty::Arr(k) => self.elem(k),
                    Ty::Str => Ty::Str,
                    t => match self.iterated(t) {
                        Some(item) => item,
                        None => return self.err(e.span(), format!("{} cannot be iterated yet", self.tn(t))),
                    },
                };
                let to = self.settled(item);
                let make = arrow("%x", call(ident("__promise", span), vec![arg(ident("%x", span))], span), span);
                self.with_value(func, span, ty, |this, func, x| this.library_of(func, span, "__async_from", vec![x, make], &[item, to])).map(Some)
            }
            "__async_close" => {
                let ty = self.expr(func, &c.args[0].expr)?;
                if matches!(ty, Ty::Obj(k) if self.classes[k].methods.contains_key("return") || matches!(self.field(k, "return"), Some((_, Ty::Fn(_))))) {
                    return self.accessor(func, span, ty, "return", Vec::new()).map(Some);
                }
                // `AsyncIterator<T>`, whose `return` can be missing.
                if matches!(ty, Ty::Obj(k) if matches!(self.field(k, "return"), Some((_, Ty::Union(_))))) && !self.in_javascript {
                    return self.with_value(func, span, ty, |this, func, x| {
                        let callee = ast::MemberExpr { span, obj: Box::new(x), prop: ast::MemberProp::Ident(ast::IdentName::new("return".into(), span)) };
                        let call = ast::OptCall { span, callee: Box::new(ast::Expr::Member(callee)), ..Default::default() };
                        this.expr(func, &ast::Expr::OptChain(ast::OptChainExpr { span, optional: true, base: Box::new(ast::OptChainBase::Call(call)) }))
                    }).map(Some);
                }
                if self.is_unknown(ty) && self.loose_arrays(func) {
                    return self.library_call(func, span, "__asyncReturn", ty, Vec::new(), None).map(Some);
                }
                func.emit("drop\nglobal.get $undef");
                Ok(Some(Ty::Undef))
            }
            "setTimeout" | "setInterval" | "setImmediate" | "queueMicrotask" => {
                if func.binding(name).is_some() || self.globals.contains_key(name) || self.fns.contains_key(name) || self.generics.contains_key(name) {
                    return Ok(None);
                }
                let plain = if name == "setTimeout" || name == "setInterval" { 2 } else { 1 };
                if c.args.len() <= plain {
                    return Ok(None);
                }
                let mut args = c.args.clone();
                // It is looked at now and not when its time comes.
                if self.loose_arrays(func) && args[0].spread.is_none() && !matches!(strip(&args[0].expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
                    let ty = self.type_aside(func, &args[0].expr)?;
                    if !matches!(ty, Ty::Fn(_)) {
                        *args[0].expr = call(ident("__asJob", span), vec![args[0].clone()], span);
                    }
                }
                let mut bound = vec![args[0].clone()];
                bound.extend(args.drain(plain..));
                if bound.len() > 4 || bound.iter().any(|a| a.spread.is_some()) {
                    let elems = bound.drain(1..).map(Some).collect();
                    bound.push(arg(ast::Expr::Array(ast::ArrayLit { span, elems })));
                    args[0] = arg(call(ident("__boundAll", span), bound, span));
                    return self.call(func, &ast::CallExpr { args, ..c.clone() }).map(Some);
                }
                args[0] = arg(call(ident(&format!("__bound{}", bound.len() - 1), span), bound, span));
                self.call(func, &ast::CallExpr { args, ..c.clone() }).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// `Promise.name(...)`; `hint` is what the promise is expected to hold.
    fn promise_static(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str, hint: Option<Ty>) -> R<Option<Ty>> {
        let span = c.span;
        let hint = match &c.type_args {
            Some(t) if t.params.len() == 1 => Some(self.settled(self.ty(&t.params[0])?)),
            _ => hint,
        };
        if let ("withResolvers", []) = (name, c.args.as_slice()) {
            let item = hint.unwrap_or_else(|| self.unknown());
            return self.library_of(func, span, "__promise_resolvers", Vec::new(), &[item]).map(Some);
        }
        let undefined = ident("undefined", span);
        let e = match c.args.as_slice() {
            [] => &undefined,
            [a] if a.spread.is_none() => &*a.expr,
            _ => return self.err(span, format!("`Promise.{name}` takes one argument")),
        };
        match name {
            "resolve" => return self.as_promise(func, e, hint).map(Some),
            "reject" => {
                let item = hint.unwrap_or_else(|| self.unknown());
                return self.library_of(func, span, "__promise_rejected", vec![e.clone()], &[item]).map(Some);
            }
            "all" | "allSettled" | "race" | "any" => {}
            _ => return Ok(None),
        }
        // `Promise.all(ps)` of a tuple: `Promise.all([ps[0], ps[1]])`.
        if !strip(e).is_array() && !self.in_javascript {
            let ty = self.type_aside(func, e)?;
            let many = if let Ty::Obj(k) = ty { self.classes[k].fields.len() } else { 0 };
            if many > 0 && matches!(ty, Ty::Obj(k) if self.is_tuple(k)) {
                let ty = self.expr(func, e)?;
                return self.with_value(func, span, ty, |this, func, x| {
                    let of = |i: usize| {
                        let expr = Box::new(ast::Expr::Lit(ast::Lit::Num((i as f64).into())));
                        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr });
                        Some(arg(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x.clone()), prop })))
                    };
                    let all = ast::Expr::Array(ast::ArrayLit { span, elems: (0..many).map(of).collect() });
                    let made = this.promise_static(func, &ast::CallExpr { args: vec![arg(all)], ..c.clone() }, name, hint)?;
                    Ok(made.expect("one of those above"))
                }).map(Some);
            }
        }
        let library = format!("__Promise_{name}");
        let promise = |e: &ast::Expr| call(ident("__promise", span), vec![arg(e.clone())], span);
        let (from, items) = match strip(e) {
            ast::Expr::Array(a) if a.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) => {
                let elems: Vec<&ast::Expr> = a.elems.iter().flatten().map(|e| &*e.expr).collect();
                let mut items = Vec::new();
                for e in &elems {
                    let ty = self.aside(func, &promise(e))?.0;
                    items.push(self.settled(ty));
                }
                let elems = elems.iter().map(|e| Some(arg(promise(e)))).collect();
                (ast::Expr::Array(ast::ArrayLit { span, elems }), items)
            }
            e => {
                let mut ty = self.aside(func, e)?.0;
                let mut e = e.clone();
                if self.is_unknown(ty) && self.loose_arrays(func) {
                    // Whatever it has, in an array.
                    e = ast::Expr::Array(ast::ArrayLit { span, elems: vec![Some(ast::ExprOrSpread { spread: Some(span), expr: Box::new(e) })] });
                    ty = self.array(self.unknown());
                }
                let item = match ty {
                    Ty::Arr(k) => self.elem(k),
                    t => match self.iterated(t) {
                        Some(item) => item,
                        None => return self.err(e.span(), format!("{} cannot be iterated yet", self.tn(t))),
                    },
                };
                (call(ident("__promises", span), vec![arg(e.clone())], span), vec![self.settled(item)])
            }
        };
        let tuple = hint.filter(|h| matches!(h, Ty::Obj(c) if self.is_tuple(*c)));
        let mixed = items.windows(2).any(|w| w[0] != w[1]);
        if name == "all" && (tuple.is_some() || (mixed && !matches!(hint, Some(Ty::Arr(_))))) {
            let to = match tuple {
                Some(t) => t,
                None => {
                    let members = items.iter().enumerate().map(|(i, t)| Member { name: i.to_string(), ty: *t, literals: Vec::new(), strings: Vec::new(), given: false });
                    self.tuple_shape(span, members.collect())?
                }
            };
            let value = |i: usize| {
                let n = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }));
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(n) });
                let v = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("%vs", span)), prop });
                Some(arg(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(v), type_ann: item_type(i + 1, span) })))
            };
            let all = ast::Expr::Array(ast::ArrayLit { span, elems: (0..items.len()).map(value).collect() });
            let mut types = vec![to];
            types.extend(items);
            return self.library_first(func, span, "__promise_tuple", vec![from, arrow("%vs", all, span)], &types, 1).map(Some);
        }
        if name == "allSettled" && mixed && !self.in_javascript && !matches!(hint, Some(Ty::Arr(_))) {
            let one = |p: ast::Expr, i: usize| {
                let type_args = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![item_type(i, span)] }));
                let callee = ast::Callee::Expr(Box::new(ident("__settled_one", span)));
                ast::Expr::Call(ast::CallExpr { span, callee, args: vec![arg(p)], type_args, ..Default::default() })
            };
            let ast::Expr::Array(promises) = &from else { unreachable!("only a literal has several types") };
            let mut members = Vec::new();
            for (i, (t, p)) in items.iter().zip(promises.elems.iter().flatten()).enumerate() {
                let mut env = self.env();
                env.insert("%item1".into(), *t);
                self.type_env.borrow_mut().push(env);
                let ty = self.aside(func, &one((*p.expr).clone(), 1));
                self.type_env.borrow_mut().pop();
                let ty = ty?.0;
                members.push(Member { name: i.to_string(), ty, literals: Vec::new(), strings: Vec::new(), given: false });
            }
            let mut types = vec![self.tuple_shape(span, members)?];
            let value = |i: usize| {
                let n = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }));
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(n) });
                let v = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("%ps", span)), prop });
                Some(arg(one(v, i + 1)))
            };
            let all = ast::Expr::Array(ast::ArrayLit { span, elems: (0..items.len()).map(value).collect() });
            types.extend(items);
            return self.library_first(func, span, "__settled_tuple", vec![from, arrow("%ps", all, span)], &types, 1).map(Some);
        }
        let joined = items.into_iter().reduce(|a, b| self.joined(a, b)).unwrap_or_else(|| self.unknown());
        let item = match (name, hint) {
            ("all", Some(Ty::Arr(k))) => self.elem(k),
            ("race" | "any", Some(h)) => h,
            _ => joined,
        };
        self.library_of(func, span, &library, vec![from], &[item]).map(Some)
    }
}
