//! Overloads: signatures without a body before a function or method. A call
//! has the result type of the first one that takes its arguments; the
//! function itself, whose result is often a union, is compiled once.

use swc_common::Span;
use swc_ecma_ast as ast;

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

    /// The result type of the first of `all` that takes `args`; for methods,
    /// of the class of `this`.
    pub(super) fn overload(&mut self, func: &mut Func, span: Span, name: &str, all: &[&'a ast::Function], this: Option<usize>, args: &[ast::ExprOrSpread]) -> R<Ty> {
        if let Some(a) = args.iter().find(|a| a.spread.is_some()) {
            return self.err(a.spread.unwrap_or(span), "an overloaded function does not take a spread yet");
        }
        let mut given = Vec::new();
        for a in args {
            // The type of a function or literal may come from the parameter it
            // is for.
            let open = matches!(strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_));
            given.push(if open { None } else { Some(self.aside(func, &a.expr)?.0) });
        }
        for f in all {
            if f.type_params.is_some() {
                return self.err(f.span, "an overload with type parameters is not supported yet");
            }
            let env = this.map(|c| {
                let mut env = self.classes[c].env.clone();
                env.insert("this".into(), Ty::Obj(c));
                env
            });
            self.type_env.borrow_mut().push(env.unwrap_or_default());
            let sig = self.signature(f);
            self.type_env.borrow_mut().pop();
            let sig = sig?;
            let least = f.params.iter().zip(&sig.params).rposition(|(p, t)| !matches!(p.pat, ast::Pat::Rest(_)) && !self.takes_undefined(*t)).map_or(0, |i| i + 1);
            if args.len() < least || (args.len() > sig.params.len() && !sig.rest) {
                continue;
            }
            let mut fits = true;
            for (i, got) in given.iter().enumerate() {
                let last = sig.params.len() - 1;
                let want = match sig.params[i.min(last)] {
                    Ty::Arr(k) if sig.rest && i >= last => self.elem(k),
                    t => t,
                };
                fits = fits
                    && match got {
                        Some(got) => self.assignable(want, *got) && literal_fits(&f.params[i.min(last)].pat, &args[i].expr),
                        None => self.literal_is(func, &args[i].expr, want),
                    };
            }
            if fits {
                return Ok(sig.ret);
            }
        }
        self.err(span, format!("no overload of `{name}` takes these arguments"))
    }

    /// Whether `e`, a function, an object or an array written out, can be a
    /// `want`.
    fn literal_is(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> bool {
        if matches!(strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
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

    /// Makes the result `got` on the stack that of the overload, `want`.
    pub(super) fn overload_result(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<Ty> {
        match (want, got) {
            _ if want == got => {}
            (Ty::Void, _) => func.emit("drop"),
            (_, Ty::Union(_) | Ty::Any) => self.take(func, want),
            // `this`, from a method of a base class.
            (Ty::Obj(w), Ty::Obj(g)) if self.subclass(w, g) => func.emit(&format!("ref.cast (ref null ${})", self.cname(w))),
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
