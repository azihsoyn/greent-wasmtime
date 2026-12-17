//! Generic functions, made once per list of type arguments: `id<number>`
//! and `id<string>` are two functions. The type arguments are given, or
//! inferred from the arguments' types, closures last.

use std::collections::{BTreeSet, HashMap};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{Compiler, Func, R, Sig, Ty};

/// What compiling an argument only to learn its type leaves behind, to be
/// put back afterwards.
struct Snapshot {
    lifted: usize,
    closure_types: usize,
    fn_values: BTreeSet<String>,
}

impl<'a> Compiler<'a> {
    /// Whether `name` here calls a generic function.
    pub(super) fn is_generic(&self, func: &Func, name: &str) -> bool {
        func.binding(name).is_none() && !self.globals.contains_key(name) && self.generics.contains_key(name)
    }

    fn type_params(f: &ast::Function) -> Vec<String> {
        f.type_params.as_ref().map_or(Vec::new(), |t| t.params.iter().map(|p| p.name.sym.to_string()).collect())
    }

    /// The name of the instance of generic `name` that call `c` calls,
    /// declaring it if it is new.
    pub(super) fn instance(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str, span: Span) -> R<String> {
        let f: &'a ast::Function = self.generics[name];
        let tps = Self::type_params(f);
        let mut env: HashMap<String, Ty> = HashMap::new();
        if let Some(ta) = &c.type_args {
            if ta.params.len() != tps.len() {
                return self.err(span, format!("`{name}` takes {} type argument{}", tps.len(), if tps.len() == 1 { "" } else { "s" }));
            }
            for (p, t) in tps.iter().zip(&ta.params) {
                let ty = self.ty(t)?;
                env.insert(p.clone(), if ty == Ty::Int { Ty::Num } else { ty });
            }
        } else {
            self.infer(func, f, c, &tps, &mut env)?;
        }
        let mut args = Vec::new();
        for p in &tps {
            match env.get(p) {
                Some(Ty::Null) | None => {
                    return self.err(span, format!("cannot infer `{p}` of `{name}`; give it as `{name}<...>(...)`"));
                }
                Some(t) => args.push(*t),
            }
        }
        let key = (name.to_string(), args);
        let idx = match self.instances.iter().position(|i| *i == key) {
            Some(i) => i,
            None => {
                self.instances.push(key);
                self.instances.len() - 1
            }
        };
        let inst = format!("{name}__g{idx}");
        if !self.fns.contains_key(&inst) {
            self.type_env.borrow_mut().push(env);
            let sig = self.signature(f);
            self.type_env.borrow_mut().pop();
            self.fns.insert(inst.clone(), sig?);
        }
        Ok(inst)
    }

    /// Binds the type parameters from the arguments' types: first those that
    /// are not closures, then closures typed by what is known so far.
    fn infer(&mut self, func: &mut Func, f: &ast::Function, c: &ast::CallExpr, tps: &[String], env: &mut HashMap<String, Ty>) -> R<()> {
        let snap = Snapshot {
            lifted: self.lifted.len(),
            closure_types: self.closure_types.len(),
            fn_values: self.fn_values.clone(),
        };
        let pairs: Vec<(&ast::Param, &ast::ExprOrSpread)> = f.params.iter().zip(&c.args).collect();
        let is_closure = |a: &ast::ExprOrSpread| matches!(super::strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_));
        fn ann(p: &ast::Param) -> Option<&ast::TsType> {
            match &p.pat {
                ast::Pat::Ident(b) => b.type_ann.as_ref().map(|t| &*t.type_ann),
                _ => None,
            }
        }
        let mut result = Ok(());
        for (p, a) in pairs.iter().filter(|(_, a)| !is_closure(a)) {
            let Some(t) = ann(p) else { continue };
            match self.aside(func, &a.expr) {
                Ok((got, _)) => self.unify(t, got, tps, env),
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        if result.is_ok() {
            for (p, a) in pairs.iter().filter(|(_, a)| is_closure(a)) {
                let Some(t) = ann(p) else { continue };
                // The closure's parameters as far as they are known.
                self.type_env.borrow_mut().push(env.clone());
                let hint = match super::strip_ts(t) {
                    ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)) => {
                        let params: R<Vec<Ty>> = ft
                            .params
                            .iter()
                            .map(|q| match q {
                                ast::TsFnParam::Ident(b) => match &b.type_ann {
                                    Some(ta) => self.ty(&ta.type_ann),
                                    None => self.err(b.span(), "a parameter needs a type"),
                                },
                                q => self.err(q.span(), "only plain parameters are supported yet"),
                            })
                            .collect();
                        params.ok().map(|params| self.fn_type(Sig { params, ret: Ty::Void }))
                    }
                    _ => None,
                };
                self.type_env.borrow_mut().pop();
                self.hint_params_only = true;
                let got = self.aside_hint(func, &a.expr, hint);
                self.hint_params_only = false;
                match got {
                    Ok(got) => self.unify(t, got, tps, env),
                    Err(e) => {
                        result = Err(e);
                        break;
                    }
                }
            }
        }
        self.lifted.truncate(snap.lifted);
        self.closure_types.truncate(snap.closure_types);
        self.fn_values = snap.fn_values;
        result
    }

    fn aside_hint(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Ty> {
        let before = std::mem::take(&mut func.code);
        let ty = self.expr_hint(func, e, hint);
        func.code = before;
        ty
    }

    /// Binds what `ts` (a parameter's declared type) says of the type
    /// parameters, given the argument's type `got`.
    fn unify(&self, ts: &ast::TsType, got: Ty, tps: &[String], env: &mut HashMap<String, Ty>) {
        match (super::strip_ts(ts), got) {
            (ast::TsType::TsTypeRef(r), got) => {
                if let ast::TsEntityName::Ident(i) = &r.type_name {
                    if r.type_params.is_none() && tps.iter().any(|p| *p == *i.sym) {
                        let got = if got == Ty::Int { Ty::Num } else { got };
                        match env.get(&*i.sym) {
                            None | Some(Ty::Null) => {
                                env.insert(i.sym.to_string(), got);
                            }
                            _ => {}
                        }
                    }
                }
            }
            (ast::TsType::TsArrayType(a), Ty::Arr(k)) => self.unify(&a.elem_type, self.elem(k), tps, env),
            (ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)), Ty::Fn(g)) => {
                let sig = self.sig_of(g);
                for (q, t) in ft.params.iter().zip(&sig.params) {
                    if let ast::TsFnParam::Ident(b) = q {
                        if let Some(ta) = &b.type_ann {
                            self.unify(&ta.type_ann, *t, tps, env);
                        }
                    }
                }
                self.unify(&ft.type_ann.type_ann, sig.ret, tps, env);
            }
            _ => {}
        }
    }

    /// Every instance asked for so far, and those they ask for.
    pub(super) fn compile_instances(&mut self, out: &mut String) -> R<()> {
        let mut i = 0;
        while i < self.instances.len() {
            let (name, args) = self.instances[i].clone();
            let f: &'a ast::Function = self.generics[&*name];
            let env: HashMap<String, Ty> = Self::type_params(f).into_iter().zip(args).collect();
            self.type_env.borrow_mut().push(env);
            let code = self.compile_fn(&format!("{name}__g{i}"), f);
            self.type_env.borrow_mut().pop();
            out.push_str(&code?);
            i += 1;
        }
        Ok(())
    }
}
