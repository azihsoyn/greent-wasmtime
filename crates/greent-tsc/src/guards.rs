//! Functions that tell a type: `function isCat(a: Animal): a is Cat`,
//! `function assert(x: unknown): asserts x`, and `xs.filter((x) => x !== null)`.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, R, Ty};

impl<'a> Compiler<'a> {
    /// The argument that the call `c` tells about, what it says of it, and
    /// the function.
    fn told_by<'c>(&self, func: &Func, c: &'c ast::CallExpr) -> Option<(&'c ast::Expr, &'a ast::TsTypePredicate, &'a ast::Function)> {
        let ast::Callee::Expr(callee) = &c.callee else { return None };
        let f: &'a ast::Function = match strip(callee) {
            ast::Expr::Ident(i) if func.binding(&i.sym).is_none() => self.decls.get(&*i.sym).copied()?,
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&**obj, ast::Expr::This(_)) => {
                let mut class = func.this;
                loop {
                    let k = &self.classes[class?];
                    let own = k.decl.body.iter().find_map(|m| match m {
                        ast::ClassMember::Method(m) if matches!(&m.key, ast::PropName::Ident(i) if i.sym == p.sym) => Some(&*m.function),
                        _ => None,
                    });
                    match own {
                        Some(f) => break f,
                        None => class = k.parent,
                    }
                }
            }
            _ => return None,
        };
        let Some(ast::TsType::TsTypePredicate(says)) = f.return_type.as_deref().map(|t| &*t.type_ann) else { return None };
        let ast::TsThisTypeOrIdent::Ident(name) = &says.param_name else { return None };
        let at = f.params.iter().position(|p| matches!(&p.pat, ast::Pat::Ident(b) if b.id.sym == name.sym))?;
        let arg = c.args.get(at).filter(|_| c.args.iter().all(|a| a.spread.is_none()))?;
        Some((&arg.expr, says, f))
    }

    /// The type parameters of `f`, if the call `c` says all of them with
    /// parameters that are literals: `is(t, "word")`.
    fn by_literals(&self, f: &ast::Function, c: &ast::CallExpr) -> Option<(HashMap<String, Ty>, HashMap<String, Vec<String>>)> {
        let (mut env, mut literals) = (self.type_env.borrow().last().cloned().unwrap_or_default(), HashMap::new());
        for p in f.type_params.iter().flat_map(|t| &t.params) {
            let at = f.params.iter().position(|q| match super::ctors::annotation(&q.pat).map(super::strip_ts) {
                Some(ast::TsType::TsTypeRef(r)) => r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if i.sym == p.name.sym),
                _ => false,
            })?;
            let text = super::objects::literal_text(strip(&c.args.get(at)?.expr))?;
            env.insert(p.name.sym.to_string(), if text.starts_with('n') { Ty::Num } else if text.starts_with('b') { Ty::Bool } else { Ty::Str });
            literals.insert(p.name.sym.to_string(), vec![text]);
        }
        (!literals.is_empty() && !self.in_javascript).then_some((env, literals))
    }

    /// Of `now`, what is a `want`, or with `negate` what is not.
    fn told(&self, now: Ty, want: Ty, negate: bool) -> Option<Ty> {
        let members = |t: Ty| if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
        let (now, want) = (members(now), members(want));
        let is = |m: Ty| want.iter().any(|w| *w == m || (m != Ty::Null && self.assignable(*w, m)));
        let mut found: Vec<Ty> = now.iter().copied().filter(|m| is(*m) != negate).collect();
        if !negate {
            if now.contains(&Ty::Any) {
                found = want;
            } else if found.is_empty() {
                found = want.into_iter().filter(|w| now.iter().any(|m| self.assignable(*m, *w))).collect();
            }
        }
        (!found.is_empty()).then(|| self.union_of(found))
    }

    /// What the call `c` tells when it is true, or with `negate` when false.
    pub(super) fn guard_narrowing(&self, func: &Func, c: &ast::CallExpr, negate: bool, now: impl Fn(&ast::Expr) -> Option<(String, Ty)>) -> Option<(String, Ty)> {
        let (x, says, f) = self.told_by(func, c)?;
        let (key, ty) = now(x)?;
        let told = match &says.type_ann {
            // `t is Extract<Token, { kind: K }>` for a `kind: K` that is given
            // as a literal.
            Some(t) if self.by_literals(f, c).is_some() => {
                let (env, literals) = self.by_literals(f, c).expect("just seen");
                let want = self.with_types(env, literals, || self.ty(&t.type_ann)).ok()?;
                self.told(ty, want, negate)
            }
            // `x is T` for a `T | null`.
            _ if f.type_params.is_some() => {
                let Ty::Union(u) = ty else { return None };
                let left: Vec<Ty> = self.members(u).into_iter().filter(|m| m.nullish() == negate).collect();
                (!left.is_empty()).then(|| self.union_of(left))
            }
            Some(t) => {
                let want = self.ty(&t.type_ann).ok()?;
                // An object of any type passes the test for a record of
                // `unknown`s. It is used as what it is.
                if !negate && !self.in_javascript && self.is_unknown(ty) && self.record_value(want).is_some_and(|v| self.is_unknown(v)) {
                    return None;
                }
                self.told(ty, want, negate)
            }
            None => None,
        }?;
        (told != ty).then_some((key, told))
    }

    /// After the statement `c`, a call: what `asserts x` says.
    pub(super) fn asserted(&self, func: &mut Func, c: &ast::CallExpr) {
        let Some((x, says, _)) = self.told_by(func, c).filter(|g| g.1.asserts) else { return };
        let all = match says.type_ann {
            None => self.narrowings(func, x, false),
            Some(_) => self.guard_narrowing(func, c, false, |x| self.path(func, x).map(|(k, t)| (k.clone(), func.narrowed(&k).unwrap_or(t)))).into_iter().collect(),
        };
        func.narrow_to(all);
    }

    /// The type of the elements for which `f`, given to `filter`, is true, if
    /// it is not just `elem`.
    pub(super) fn filtered(&mut self, func: &mut Func, f: &ast::Expr, elem: Ty) -> R<Option<Ty>> {
        let union = matches!(elem, Ty::Union(_));
        let told = match strip(f) {
            ast::Expr::Arrow(a) => match (a.return_type.as_deref().map(|t| &*t.type_ann), &a.params[..], &*a.body) {
                (Some(ast::TsType::TsTypePredicate(p)), ..) => match &p.type_ann {
                    Some(t) => self.told(elem, self.ty(&t.type_ann)?, false),
                    None => None,
                },
                (None, [ast::Pat::Ident(p)], ast::ArrowFunctionBody::Expr(body)) if union => {
                    let before = (std::mem::take(&mut func.code), func.narrow.clone());
                    func.scopes.push(HashMap::new());
                    self.bind_local(func, &p.id.sym, elem);
                    let key = self.var_key(func, &p.id.sym).map(|(k, _)| k);
                    let of = |all: Vec<(String, Ty)>| all.into_iter().find(|(k, _)| Some(k) == key.as_ref()).map(|(_, t)| t);
                    let (yes, no) = (of(self.narrowings(func, body, false)), of(self.narrowings(func, body, true)));
                    func.scopes.pop();
                    (func.code, func.narrow) = before;
                    // As TypeScript does, only if what is left out is of
                    // other types: `(x) => x` also leaves out "".
                    let members = |t: Ty| if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
                    yes.zip(no).filter(|(y, n)| members(*y).iter().all(|m| !members(*n).contains(m))).map(|(y, _)| y)
                }
                _ => None,
            },
            ast::Expr::Ident(i) if func.binding(&i.sym).is_none() => {
                let arg = ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Ident(i.clone())) };
                let c = ast::CallExpr { span: i.span(), callee: ast::Callee::Expr(Box::new(f.clone())), args: vec![arg], ..Default::default() };
                self.guard_narrowing(func, &c, false, |_| Some((String::new(), elem))).map(|(_, t)| t)
            }
            _ => None,
        };
        Ok(told.filter(|t| *t != elem))
    }
}
