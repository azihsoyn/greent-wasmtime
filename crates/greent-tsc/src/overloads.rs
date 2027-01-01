//! Overloads: signatures without a body before a function or method. A call
//! has the result type of the first one that takes its arguments; the
//! function itself, whose result is often a union, is compiled once.

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::fresh_lists::gives_new;
use super::{strip, Compiler, Func, Ty, R};

/// Whether `e` is a function written out, or
/// `c ? (x, y) => ... : (x, y) => ...`.
pub(super) fn written(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
        ast::Expr::Cond(c) => written(&c.cons) && written(&c.alt),
        _ => false,
    }
}

/// Whether parameter `p` is a `(x: T) => x is S`.
fn says_what(p: &ast::Pat) -> bool {
    let ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }) = p else { return false };
    let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) = super::strip_ts(&t.type_ann) else { return false };
    matches!(super::strip_ts(&f.type_ann.type_ann), ast::TsType::TsTypePredicate(p) if !p.asserts)
}

impl<'a> Compiler<'a> {
    /// The signatures of the method `name` that class `c` declares.
    pub(super) fn method_overloads(&self, c: usize, name: &str) -> Vec<&'a ast::Function> {
        let of = |m: &'a ast::ClassMember| match m {
            ast::ClassMember::Method(m) if m.function.body.is_none() && !m.is_abstract && matches!(&m.key, ast::PropName::Ident(k) if *k.sym == *name) => {
                Some(&*m.function)
            }
            _ => None,
        };
        self.classes[c].decl.body.iter().filter_map(of).collect()
    }

    /// The result type of the first of `all` that takes the arguments of `c`;
    /// for methods, of the class of `this`. For one with type parameters, also
    /// what each argument is to be.
    pub(super) fn overload(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str, all: &[&'a ast::Function], this: Option<usize>) -> R<(Ty, Vec<Ty>)> {
        let (span, args) = (c.span, &c.args[..]);
        let spread = args.iter().position(|a| a.spread.is_some());
        let generic = all.iter().any(|f| f.type_params.is_some());
        let mut given = Vec::new();
        for a in args {
            if let Some(at) = a.spread {
                // Its elements are for a rest parameter.
                let one = match self.aside(func, &a.expr)?.0 {
                    Ty::Arr(k) if !self.in_javascript => self.elem(k),
                    _ => return self.err(at, "an overloaded function does not take a spread yet"),
                };
                given.push(Some(one));
                continue;
            }
            // The type of a function or literal may come from the parameter it
            // is for.
            let open = matches!(strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_));
            let open = open || !self.in_javascript && written(&a.expr);
            // `mergeMap(identity)` of a generic function
            let open = open || !self.in_javascript && matches!(strip(&a.expr), ast::Expr::Ident(i) if self.is_generic(func, &i.sym));
            // `take(2)`, which only what is expected tells of what.
            let open = open || generic && (self.told_by_hint(func, &a.expr) || !self.in_javascript && self.hinted_arm(func, &a.expr).is_some());
            given.push(if open {
                None
            } else {
                match self.aside(func, &a.expr) {
                    // `map((x) => x + 1)` in `pipe(map(...))`.
                    Err(_) if generic && matches!(strip(&a.expr), ast::Expr::Call(_)) => None,
                    // `ok(f())` with an `f` that gives nothing passes `undefined`.
                    Ok((Ty::Void, _)) if !self.in_javascript => Some(Ty::Undef),
                    got => Some(got?.0),
                }
            });
        }
        let mut first = None;
        // An `any` is taken by each of them, if none is for `any`s.
        // In JavaScript, what can be `undefined` is taken as if it is not.
        let any = self.in_javascript || given.iter().any(|t| t.is_some_and(|t| self.is_unknown(t)));
        let rounds = all.iter().map(|f| (f, false)).chain(all.iter().map(|f| (f, true)).filter(|_| any));
        for (f, any) in rounds {
            // `...a: [...A, Last]` does not say which one gets the last.
            let open = |p: &ast::Param| matches!(&p.pat, ast::Pat::Rest(r) if !matches!(r.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)), Some(ast::TsType::TsTupleType(t)) if t.elem_types.len() > 1));
            if spread.is_some_and(|at| at + 1 < f.params.len() || !f.params.last().is_some_and(open)) {
                continue;
            }
            let mut env = this.map_or_else(Default::default, |c| {
                let mut env = self.classes[c].env.clone();
                env.insert("this".into(), Ty::Obj(c));
                env
            });
            // `f(p: (x: T) => x is S)` is not for a function that tells nothing.
            if !self.in_javascript && f.params.iter().zip(args).any(|(p, a)| says_what(&p.pat) && written(&a.expr) && self.tells(func, &a.expr).is_none()) {
                continue;
            }
            let tps = Self::type_params(f);
            if !tps.is_empty() {
                let rest = f.params.last().is_some_and(|p| matches!(p.pat, ast::Pat::Rest(_)));
                if args.len() > f.params.len() && !rest {
                    continue;
                }
                match self.type_args(func, c, f, name, span, env.clone()) {
                    Ok(got) => env.extend(tps.into_iter().zip(got)),
                    Err(e) => {
                        first.get_or_insert(e);
                        continue;
                    }
                }
            }
            self.type_env.borrow_mut().push(env);
            let sig = self.signature(f);
            self.type_env.borrow_mut().pop();
            let sig = match sig {
                // `...a: [...Inputs<A>]` without what `A` is
                Err(e) if self.erases() && e.contains("a rest parameter must be an array") => {
                    first.get_or_insert(e);
                    continue;
                }
                sig => sig?,
            };
            // `...values: A` with a tuple for `A`
            let tuple = match sig.params.last() {
                Some(Ty::Obj(c)) if sig.rest && self.is_tuple(*c) => Some(self.classes[*c].fields.iter().map(|f| if f.1 == Ty::Int { Ty::Num } else { f.1 }).collect::<Vec<_>>()),
                _ => None,
            };
            if spread.is_some() && !sig.rest {
                continue;
            }
            if tuple.as_ref().is_some_and(|t| spread.is_some() || args.len() + 1 != sig.params.len() + t.len()) {
                continue;
            }
            // A `thisArg: A` has to be given, also one of any type.
            let asked = |p: &ast::Pat, t: Ty| !self.in_javascript && self.is_unknown(t) && matches!(p, ast::Pat::Ident(b) if !b.id.optional);
            let least = f.params.iter().zip(&sig.params).rposition(|(p, t)| !matches!(p.pat, ast::Pat::Rest(_)) && (!self.takes_undefined(*t) || asked(&p.pat, *t))).map_or(0, |i| i + 1);
            if args.len() < least || (args.len() > sig.params.len() && !sig.rest) {
                continue;
            }
            let mut fits = true;
            let mut wants = Vec::new();
            for (i, got) in given.iter().enumerate() {
                let last = sig.params.len() - 1;
                let want = match sig.params[i.min(last)] {
                    _ if tuple.is_some() && i >= last => tuple.as_ref().expect("just seen")[i - last],
                    Ty::Arr(k) if sig.rest && i >= last => self.elem(k),
                    t => t,
                };
                wants.push(want);
                fits = fits
                    && match got {
                        Some(got) if any && (self.is_unknown(*got) || self.in_javascript && (self.assignable(*got, want) || self.could_be(*got, want))) => true,
                        Some(got) => (self.assignable(want, *got) || self.made_as(func, &args[i].expr, want)) && literal_fits(&f.params[i.min(last)].pat, &args[i].expr),
                        None => self.literal_is(func, &args[i].expr, want),
                    };
            }
            if fits && f.type_params.is_none() && self.untold(func, args, &given, &wants) {
                // `readFile(path, { encoding: e })` can give a string or a
                // buffer: only the running program tells which.
                let others: Vec<&'a ast::Function> = all.iter().filter(|o| !std::ptr::eq(**o, *f)).copied().collect();
                if !others.is_empty() && self.overload(func, c, name, &others, this).is_ok_and(|(ret, _)| ret != sig.ret) {
                    return Ok((self.unknown(), Vec::new()));
                }
            }
            if fits {
                return Ok((sig.ret, if f.type_params.is_some() { wants } else { Vec::new() }));
            }
        }
        // `(a, b) => x.m(a, b)`, which the compiler makes for `x.m` as a value,
        // passes what the method itself takes; so does a call through an `any`.
        if let (Some((own, _)), false) = (this.and_then(|c| self.classes[c].methods.get(name)), self.in_javascript) {
            if !own.rest && own.params.len() >= given.len() && own.params[given.len()..].iter().all(|p| self.takes_undefined(*p)) && own.params.iter().zip(&given).all(|(p, g)| g.is_some_and(|g| self.assignable(*p, g))) {
                return Ok((own.ret, Vec::new()));
            }
        }
        if let Some(at) = args.iter().find_map(|a| a.spread).filter(|_| first.is_none()) {
            return self.err(at, "an overloaded function does not take a spread yet");
        }
        if let Some(e) = first {
            return Err(e);
        }
        self.err(span, format!("no overload of `{name}` takes these arguments"))
    }

    /// Whether an object, made in JavaScript, can be a `want` as the program
    /// runs, though its type says less.
    fn could_be(&self, got: Ty, want: Ty) -> bool {
        let members = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
        let Ty::Obj(g) = got else { return false };
        self.classes[g].object.is_some()
            && members.iter().any(|w| {
                let Ty::Obj(w) = w else { return false };
                self.classes[*w].object.is_some()
                    && self.classes[*w].fields.iter().all(|f| match self.classes[g].fields.iter().find(|x| x.0 == f.0) {
                        Some(x) => self.is_unknown(x.1) || self.assignable(x.1, f.1) || matches!(f.1, Ty::Union(u) if self.members(u).iter().any(|m| self.assignable(x.1, *m))) || self.takes_undefined(f.1) && self.takes_undefined(x.1),
                        None => self.takes_undefined(f.1),
                    })
            })
    }

    /// Whether JavaScript does not say what some argument is, or a property of
    /// one that is written out. `given` has the types of the others, and
    /// `wants` those that they are taken as.
    fn untold(&mut self, func: &mut Func, args: &[ast::ExprOrSpread], given: &[Option<Ty>], wants: &[Ty]) -> bool {
        self.in_javascript
            && args.iter().zip(given).zip(wants).any(|((a, t), want)| match (t, strip(&a.expr)) {
                // An object made by `(e) => ({ encoding: e })`
                (Some(Ty::Obj(c)), _) if self.classes[*c].object.is_some() && self.classes[*c].fields.iter().any(|f| self.is_unknown(f.1) || matches!(f.1, Ty::Union(_))) => true,
                (Some(t), _) => self.is_unknown(*t) || !self.assignable(*want, *t),
                (None, ast::Expr::Object(o)) => o.props.iter().any(|p| {
                    let value = match p {
                        ast::PropOrSpread::Prop(p) => match &**p {
                            ast::Prop::KeyValue(kv) => (*kv.value).clone(),
                            ast::Prop::Shorthand(i) => ast::Expr::Ident(i.clone()),
                            _ => return false,
                        },
                        ast::PropOrSpread::Spread(_) => return true,
                    };
                    !matches!(strip(&value), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_)) && self.aside(func, &value).is_ok_and(|(t, _)| self.is_unknown(t))
                }),
                _ => false,
            })
    }

    /// Whether `e`, such as `xs.map(f)`, makes an array that can be a `want`
    /// where that is asked for (`fresh_as`).
    fn made_as(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> bool {
        let made = matches!(strip(e), ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(strip(f), ast::Expr::Member(_))));
        !self.in_javascript && made && matches!(want, Ty::Arr(_) | Ty::Union(_)) && matches!(self.aside_hint(func, e, Some(want)), Ok((got, _)) if self.assignable(want, got))
    }

    /// Whether `e`, a function, an object or an array written out, can be a
    /// `want`.
    fn literal_is(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> bool {
        if matches!(strip(e), ast::Expr::Call(_)) || written(e) || self.hinted_arm(func, e).is_some() {
            return matches!(want, Ty::Fn(_) | Ty::Union(_) | Ty::Any);
        }
        if matches!(strip(e), ast::Expr::Ident(i) if self.is_generic(func, &i.sym)) {
            return match want {
                Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Fn(_) | Ty::Any)),
                t => matches!(t, Ty::Fn(_) | Ty::Any) || self.is_generic_fn(t),
            };
        }
        // Compiling it for another type would make a type for it.
        let members = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
        if !members.iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_) | Ty::Any)) {
            return false;
        }
        let before = std::mem::take(&mut func.code);
        let got = self.expr_hint(func, e, Some(want));
        func.code = before;
        got.is_ok_and(|got| self.assignable(want, got)) && self.props_fit(func, e, &members)
    }

    /// Whether what the properties of the object literal `e` are given can be
    /// in one of `wants`: JavaScript converts them without asking. In
    /// TypeScript only `{ encoding?: null }` is asked, as `null` tells overloads
    /// apart.
    fn props_fit(&mut self, func: &mut Func, e: &ast::Expr, wants: &[Ty]) -> bool {
        let ast::Expr::Object(o) = strip(e) else { return true };
        let mut given = Vec::new();
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return true };
            let ast::Prop::KeyValue(kv) = &**p else { continue };
            let Some(name) = super::objects::prop_name(&kv.key) else { continue };
            if matches!(strip(&kv.value), ast::Expr::Lit(_) | ast::Expr::Tpl(_)) {
                if let Ok((t, _)) = self.aside(func, &kv.value) {
                    given.push((name, t));
                }
            }
        }
        let nothing = |t: Ty| match t {
            Ty::Union(u) => self.members(u).iter().all(|m| matches!(m, Ty::Null | Ty::Undef)),
            t => matches!(t, Ty::Null | Ty::Undef),
        };
        wants.iter().any(|w| match w {
            Ty::Obj(c) => given.iter().all(|(n, t)| self.classes[*c].fields.iter().find(|f| f.0 == *n).is_none_or(|f| !self.in_javascript && !nothing(f.1) || self.assignable(f.1, *t))),
            _ => true,
        })
    }

    /// The arguments of `c` as what an overload with type parameters takes,
    /// so that `call` compiles them for that and not for the function's own
    /// parameters, which are often `any`. An object literal for one of these
    /// (`own`) that is a record becomes that record.
    pub(super) fn with_overload<T>(&mut self, c: &ast::CallExpr, wants: Vec<Ty>, own: &[Ty], call: impl FnOnce(&mut Self, &ast::CallExpr) -> R<T>) -> R<T> {
        if wants.is_empty() {
            return call(self, c);
        }
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let mut c = c.clone();
        c.type_args = None;
        for (i, (a, want)) in c.args.iter_mut().zip(wants).enumerate().filter(|(_, (a, _))| a.spread.is_none()) {
            let record = own.get(i).is_some_and(|t| match t {
                Ty::Union(u) if !self.is_unknown(*t) => {
                    let all = self.members(*u);
                    all.iter().any(|m| self.record_value(*m).is_some()) && !all.iter().any(|m| matches!(m, Ty::Obj(_)) && self.record_value(*m).is_none())
                }
                t => self.record_value(*t).is_some(),
            });
            if record && !self.in_javascript && matches!(want, Ty::Obj(c) if self.classes[c].object.is_some()) && self.record_value(want).is_none() && strip(&a.expr).is_object() {
                continue;
            }
            let name = format!("%want{i}");
            let span = a.expr.span();
            env.insert(name.clone(), want);
            let type_ann = Box::new(super::library::type_named(&name, span));
            a.expr = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: a.expr.clone(), type_ann }));
        }
        self.type_env.borrow_mut().push(env);
        let r = call(self, &c);
        self.type_env.borrow_mut().pop();
        r
    }

    /// Makes the result `got` on the stack that of the overload, `want`.
    pub(super) fn overload_result(&mut self, func: &mut Func, span: Span, of: &[&ast::Function], (want, got): (Ty, Ty)) -> R<Ty> {
        match (want, got) {
            _ if want == got => {}
            // `history(): string[]` and `history(o: Verbose): Move[]` of one
            // that makes a `(string | Move)[]`.
            (Ty::Arr(w), Ty::Arr(g)) if !self.in_javascript && (matches!(self.elem(g), Ty::Union(_)) || self.is_unknown(self.elem(g))) && !of.is_empty() && self.assignable(self.elem(g), self.elem(w)) && of.iter().all(|f| gives_new([&self.generics, &self.decls], f)) => {
                self.library_call_as(func, span, "__array_filterAs", got, Vec::new(), self.elem(w))?;
            }
            (Ty::Void, _) => func.emit("drop"),
            (_, Ty::Union(_) | Ty::Any) => self.take(func, want),
            // `this`, from a method of a base class.
            (Ty::Obj(w), Ty::Obj(g)) if self.subclass(w, g) => func.emit(&format!("ref.cast (ref null ${})", self.cname(w))),
            // `(x: T[]) => R` of one that gives an `(x: T[]) => R | T[]`: what
            // that gives traps if it is no `R`.
            (Ty::Fn(w), Ty::Fn(g)) if !self.in_javascript && !self.fn_fits(w, g) && matches!((self.sig_of(w).ret, self.sig_of(g).ret), (w, Ty::Union(u)) if self.members(u).iter().any(|m| self.assignable(w, *m))) => {
                let any = self.fn_type(super::Sig { ret: self.unknown(), ..self.sig_of(g) });
                self.coerce(func, span, any, got)?;
                self.coerce(func, span, want, any)?;
            }
            // `(s: { n: number }) => { n: number }` of one that takes and gives
            // a `{ [k: string]: any }`.
            (Ty::Fn(_), Ty::Fn(_)) if !self.in_javascript && !self.assignable(want, got) => {
                let any = self.unknown();
                self.coerce(func, span, any, got)?;
                self.take(func, want);
            }
            _ => self.coerce(func, span, want, got)?,
        }
        Ok(want)
    }
}

/// Whether `arg` can be for the parameter `p` as far as `p`'s type is made of
/// literals: `"a"` is not for `x: "b"`.
fn literal_fits(p: &ast::Pat, arg: &ast::Expr) -> bool {
    let ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }) = p else { return true };
    let (ast::TsType::TsLitType(t), ast::Expr::Lit(arg)) = (&*t.type_ann, strip(arg)) else { return true };
    match (&t.lit, arg) {
        (ast::TsLit::Str(a), ast::Lit::Str(b)) => a.value == b.value,
        (ast::TsLit::Number(a), ast::Lit::Num(b)) => a.value == b.value,
        (ast::TsLit::Bool(a), ast::Lit::Bool(b)) => a.value == b.value,
        _ => true,
    }
}
