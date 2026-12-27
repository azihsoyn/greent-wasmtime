//! `type Token<T> = symbol & { [brand]: T }`: a value of `Token<number>` is a
//! symbol, and its type here says nothing of the `number`. The arguments of
//! such aliases are kept by the names of variables, so that `get<T>(t:
//! Token<T>): T` can be called with one.

use std::collections::HashMap;

use swc_ecma_ast as ast;

use super::{strip, strip_ts, Compiler, Func, Ty};

/// The name of the alias, and what its type parameters are.
pub(super) type Phantom = (String, Vec<Ty>);

impl Compiler<'_> {
    /// `Token` and `T` of `Token<T>`, if it is such an alias.
    fn phantom_ref<'t>(&self, t: &'t ast::TsType) -> Option<(&'t str, &'t [Box<ast::TsType>])> {
        let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(given), .. }) = strip_ts(t) else { return None };
        let alias = self.aliases.get(&*i.sym)?;
        let joined = matches!(strip_ts(&alias.type_ann), ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(_)));
        (joined && alias.type_params.is_some()).then_some((&*i.sym, &given.params[..]))
    }

    fn phantom_type(&self, t: &ast::TsType) -> Option<Phantom> {
        let (name, given) = self.phantom_ref(t)?;
        if !matches!(self.ty(t), Ok(ty) if matches!(ty, Ty::Str | Ty::Num | Ty::Bool) || self.is_symbol(ty) || self.is_bigint(ty)) {
            return None;
        }
        let types: Result<Vec<Ty>, _> = given.iter().map(|t| self.ty(t)).collect();
        Some((name.to_string(), types.ok()?))
    }

    fn phantom_of(&self, func: Option<&Func>, e: &ast::Expr, depth: usize) -> Option<Phantom> {
        if self.in_javascript || depth > 4 {
            return None;
        }
        match strip(e) {
            ast::Expr::Ident(i) => {
                if let Some(func) = func {
                    if func.binding(&i.sym).is_some() {
                        return func.phantoms.get(&*i.sym).cloned();
                    }
                }
                let d = self.top_vars.get(&*i.sym)?;
                match &d.name {
                    ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }) => self.phantom_type(&t.type_ann),
                    _ => self.phantom_of(None, d.init.as_deref()?, depth + 1),
                }
            }
            ast::Expr::TsAs(a) => self.phantom_type(&a.type_ann),
            // `Tokens.log` of `const Tokens = { log: token<Log>("log") }`.
            ast::Expr::Member(m) => {
                let (ast::Expr::Ident(of), ast::MemberProp::Ident(key)) = (strip(&m.obj), &m.prop) else { return None };
                if func.is_some_and(|f| f.binding(&of.sym).is_some()) {
                    return None;
                }
                let init = self.top_vars.get(&*of.sym)?.init.as_deref()?;
                let init = if let ast::Expr::TsConstAssertion(a) = strip(init) { strip(&a.expr) } else { strip(init) };
                let value = init.as_object()?.props.iter().find_map(|p| match p {
                    ast::PropOrSpread::Prop(p) => match &**p {
                        ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some(&*key.sym) => Some(&*kv.value),
                        _ => None,
                    },
                    _ => None,
                })?;
                self.phantom_of(None, value, depth + 1)
            }
            // `token<Log>("log")`, where `token` gives a `Token<T>`.
            ast::Expr::Call(c) => {
                let ast::Callee::Expr(f) = &c.callee else { return None };
                let ast::Expr::Ident(name) = strip(f) else { return None };
                let (f, given) = (self.generics.get(&*name.sym)?, c.type_args.as_ref()?);
                let ret = match &f.return_type {
                    Some(t) => &*t.type_ann,
                    None => match &f.body.as_ref()?.stmts[..] {
                        [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] => match strip(e) {
                            ast::Expr::TsAs(a) => &*a.type_ann,
                            _ => return None,
                        },
                        _ => return None,
                    },
                };
                self.phantom_ref(ret)?;
                let names = Self::type_param_names(&f.type_params);
                let types: Result<Vec<Ty>, _> = given.params.iter().map(|t| self.ty(t)).collect();
                self.type_env.borrow_mut().push(names.into_iter().zip(types.ok()?).collect());
                let made = self.phantom_type(ret);
                self.type_env.borrow_mut().pop();
                made
            }
            _ => None,
        }
    }

    /// Notes a parameter or variable of such a type.
    pub(super) fn note_phantom(&self, func: &mut Func, name: &str, ann: Option<&ast::TsType>, init: Option<&ast::Expr>) {
        let made = match ann {
            Some(t) => self.phantom_type(t),
            None => init.and_then(|e| self.phantom_of(Some(func), e, 0)),
        };
        match made {
            Some(p) => drop(func.phantoms.insert(name.to_string(), p)),
            None => drop(func.phantoms.remove(name)),
        }
    }

    /// What argument `e` says of the type parameters in `Token<T>`.
    pub(super) fn infer_phantom(&self, func: &Func, ts: &ast::TsType, e: &ast::Expr, tps: &[String], env: &mut HashMap<String, Ty>) {
        let Some((name, given)) = self.phantom_ref(ts) else { return };
        let Some((of, types)) = self.phantom_of(Some(func), e, 0) else { return };
        if of == name {
            for (t, ty) in given.iter().zip(types) {
                self.unify(t, ty, tps, env);
            }
        }
    }
}
