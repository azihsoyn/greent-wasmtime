//! Overloads: signatures without a body before a function or method. A call
//! has the result type of the first one that takes its arguments; the
//! function itself, whose result is often a union, is compiled once.

use std::collections::HashSet;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{strip, Compiler, Func, Ty, R};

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
        if let Some(a) = args.iter().find(|a| a.spread.is_some()) {
            return self.err(a.spread.unwrap_or(span), "an overloaded function does not take a spread yet");
        }
        let generic = all.iter().any(|f| f.type_params.is_some());
        let mut given = Vec::new();
        for a in args {
            // The type of a function or literal may come from the parameter it
            // is for.
            let open = matches!(strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_));
            given.push(if open {
                None
            } else {
                match self.aside(func, &a.expr) {
                    // `map((x) => x + 1)` in `pipe(map(...))`.
                    Err(_) if generic && matches!(strip(&a.expr), ast::Expr::Call(_)) => None,
                    got => Some(got?.0),
                }
            });
        }
        let mut first = None;
        for f in all {
            let mut env = this.map_or_else(Default::default, |c| {
                let mut env = self.classes[c].env.clone();
                env.insert("this".into(), Ty::Obj(c));
                env
            });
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
            let sig = sig?;
            let least = f.params.iter().zip(&sig.params).rposition(|(p, t)| !matches!(p.pat, ast::Pat::Rest(_)) && !self.takes_undefined(*t)).map_or(0, |i| i + 1);
            if args.len() < least || (args.len() > sig.params.len() && !sig.rest) {
                continue;
            }
            let mut fits = true;
            let mut wants = Vec::new();
            for (i, got) in given.iter().enumerate() {
                let last = sig.params.len() - 1;
                let want = match sig.params[i.min(last)] {
                    Ty::Arr(k) if sig.rest && i >= last => self.elem(k),
                    t => t,
                };
                wants.push(want);
                fits = fits
                    && match got {
                        Some(got) => (self.assignable(want, *got) || self.made_as(func, &args[i].expr, want)) && literal_fits(&f.params[i.min(last)].pat, &args[i].expr),
                        None => self.literal_is(func, &args[i].expr, want),
                    };
            }
            if fits {
                return Ok((sig.ret, if f.type_params.is_some() { wants } else { Vec::new() }));
            }
        }
        if let Some(e) = first {
            return Err(e);
        }
        self.err(span, format!("no overload of `{name}` takes these arguments"))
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
        if matches!(strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Call(_)) {
            return matches!(want, Ty::Fn(_) | Ty::Union(_) | Ty::Any);
        }
        // Compiling it for another type would make a type for it.
        let members = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
        if !members.iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_) | Ty::Any)) {
            return false;
        }
        let before = std::mem::take(&mut func.code);
        let got = self.expr_hint(func, e, Some(want));
        func.code = before;
        got.is_ok_and(|got| self.assignable(want, got))
    }

    /// The arguments of `c` as what an overload with type parameters takes,
    /// so that `call` compiles them for that and not for the function's own
    /// parameters, which are often `any`.
    pub(super) fn with_overload<T>(&mut self, c: &ast::CallExpr, wants: Vec<Ty>, call: impl FnOnce(&mut Self, &ast::CallExpr) -> R<T>) -> R<T> {
        if wants.is_empty() {
            return call(self, c);
        }
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let mut c = c.clone();
        c.type_args = None;
        for (i, (a, want)) in c.args.iter_mut().zip(wants).enumerate() {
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
            (Ty::Arr(w), Ty::Arr(g)) if !self.in_javascript && matches!(self.elem(g), Ty::Union(_)) && !of.is_empty() && self.assignable(self.elem(g), self.elem(w)) && of.iter().all(|f| gives_new(f)) => {
                self.library_call_as(func, span, "__array_filterAs", got, Vec::new(), self.elem(w))?;
            }
            (Ty::Void, _) => func.emit("drop"),
            (_, Ty::Union(_) | Ty::Any) => self.take(func, want),
            // `this`, from a method of a base class.
            (Ty::Obj(w), Ty::Obj(g)) if self.subclass(w, g) => func.emit(&format!("ref.cast (ref null ${})", self.cname(w))),
            _ => self.coerce(func, span, want, got)?,
        }
        Ok(want)
    }
}

/// Whether all that `f` returns is an array that it began empty and has given
/// to nothing else.
fn gives_new(f: &ast::Function) -> bool {
    /// The variables that begin as `[]`, those that are returned, and those
    /// that are used for more than their members.
    #[derive(Default)]
    struct Names {
        made: HashSet<String>,
        returned: HashSet<String>,
        others: HashSet<String>,
    }
    impl Visit for Names {
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(i), Some(ast::Expr::Array(a))) = (&d.name, d.init.as_deref().map(strip)) {
                if a.elems.is_empty() && self.made.insert(i.id.sym.to_string()) {
                    return;
                }
            }
            d.visit_children_with(self);
        }
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            match r.arg.as_deref().map(strip) {
                Some(ast::Expr::Ident(i)) => drop(self.returned.insert(i.sym.to_string())),
                _ => drop(self.returned.insert(String::new())),
            }
            if let Some(e) = r.arg.as_deref().map(strip).filter(|e| !e.is_ident()) {
                e.visit_with(self);
            }
        }
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            // `xs.sort()` gives the array itself.
            let plain = match &m.prop {
                ast::MemberProp::Ident(p) => matches!(&*p.sym, "push" | "unshift" | "pop" | "shift" | "length"),
                _ => true,
            };
            if !(plain && m.obj.is_ident()) {
                m.obj.visit_with(self);
            }
            m.prop.visit_with(self);
        }
        // What functions inside return is something else.
        fn visit_function(&mut self, f: &ast::Function) {
            let mut own = Names::default();
            f.visit_children_with(&mut own);
            self.others.extend(own.others.into_iter().chain(own.returned));
        }
        fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
            let mut own = Names::default();
            f.visit_children_with(&mut own);
            self.others.extend(own.others.into_iter().chain(own.returned));
        }
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.others.insert(i.sym.to_string());
        }
    }
    let mut names = Names::default();
    f.body.visit_with(&mut names);
    !f.is_async && !f.is_generator && !names.returned.is_empty() && names.returned.iter().all(|n| names.made.contains(n) && !names.others.contains(n))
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
