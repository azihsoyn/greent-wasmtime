//! `create({ add: (s, n) => s + n })` for a `T extends Record<string, (s: S, n:
//! number) => S>`: the functions of the literal take the types of their
//! parameters from what `T` extends, and `T` is the type that the literal has
//! then.
use std::collections::HashMap;

use swc_ecma_ast as ast;

use super::{strip, strip_ts, Compiler, Func, Ty};

/// `params` with the types that `of` gives to those without one; false if some
/// parameter has none still.
fn typed<'p>(params: impl Iterator<Item = &'p mut ast::Pat>, of: &ast::TsFnType) -> bool {
    params.enumerate().all(|(i, p)| match p {
        ast::Pat::Ident(b) if b.type_ann.is_none() => {
            let Some(ast::TsFnParam::Ident(from)) = of.params.get(i) else { return false };
            b.type_ann.clone_from(&from.type_ann);
            b.type_ann.is_some()
        }
        ast::Pat::Ident(_) => true,
        _ => false,
    })
}

/// Types the functions of the literal, if one of them needs it.
fn typed_literal(o: &ast::ObjectLit, of: &ast::TsFnType) -> Option<ast::ObjectLit> {
    let mut o = o.clone();
    let mut any = false;
    for p in &mut o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let bare = |p: &ast::Pat| matches!(p, ast::Pat::Ident(b) if b.type_ann.is_none());
        let ok = match &mut **p {
            ast::Prop::KeyValue(kv) => match &mut *kv.value {
                ast::Expr::Arrow(a) => {
                    any |= a.params.iter().any(bare);
                    typed(a.params.iter_mut(), of)
                }
                ast::Expr::Fn(f) => {
                    any |= f.function.params.iter().any(|p| bare(&p.pat));
                    typed(f.function.params.iter_mut().map(|p| &mut p.pat), of)
                }
                _ => true,
            },
            ast::Prop::Method(m) => {
                any |= m.function.params.iter().any(|p| bare(&p.pat));
                typed(m.function.params.iter_mut().map(|p| &mut p.pat), of)
            }
            _ => true,
        };
        if !ok {
            return None;
        }
    }
    any.then_some(o)
}

impl<'a> Compiler<'a> {
    /// The type of the values, if `t` is a record of functions.
    fn table_of_functions(&self, t: &'a ast::TsType, depth: u32) -> Option<&'a ast::TsFnType> {
        if depth > 8 {
            return None;
        }
        let function = |t: &'a ast::TsType| self.function_type(t, depth);
        match strip_ts(t) {
            ast::TsType::TsTypeRef(r) => {
                let ast::TsEntityName::Ident(name) = &r.type_name else { return None };
                match (&*name.sym, r.type_params.as_ref().map(|p| &p.params[..])) {
                    ("Record", Some([_, v])) => function(v),
                    (name, None) => self.table_of_functions(&self.aliases.get(name)?.type_ann, depth + 1),
                    _ => None,
                }
            }
            ast::TsType::TsTypeLit(l) => super::records::index_signature(&l.members).and_then(function),
            _ => None,
        }
    }

    fn function_type(&self, t: &'a ast::TsType, depth: u32) -> Option<&'a ast::TsFnType> {
        match strip_ts(t) {
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) if f.type_params.is_none() => Some(f),
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(name), type_params: None, .. }) if depth <= 8 => self.function_type(&self.aliases.get(&*name.sym)?.type_ann, depth + 1),
            _ => None,
        }
    }

    /// Binds the type parameters that only such literals say.
    pub(super) fn bind_arms(&mut self, func: &mut Func, types: &'a Option<Box<ast::TsTypeParamDecl>>, params: &[&ast::Pat], args: &[ast::ExprOrSpread], env: &mut HashMap<String, Ty>) {
        if self.in_javascript {
            return;
        }
        for p in types.iter().flat_map(|t| &t.params) {
            let name = p.name.sym.to_string();
            let Some(of) = p.constraint.as_deref().filter(|_| !env.contains_key(&name)).and_then(|c| self.table_of_functions(c, 0)) else { continue };
            let is = |q: &&ast::Pat| matches!(q, ast::Pat::Ident(b) if b.type_ann.as_ref().is_some_and(|t| super::type_maps::is_name(&t.type_ann, &name)));
            let Some(ast::ExprOrSpread { spread: None, expr }) = params.iter().position(|q| is(&q)).and_then(|i| args.get(i)) else { continue };
            let ast::Expr::Object(o) = strip(expr) else { continue };
            let Some(o) = typed_literal(o, of) else { continue };
            let mut all = self.env();
            all.extend(env.iter().map(|(n, t)| (n.clone(), *t)));
            self.type_env.borrow_mut().push(all);
            let got = self.type_aside(func, &ast::Expr::Object(o));
            self.type_env.borrow_mut().pop();
            if let Ok(t) = got {
                env.insert(name, t);
            }
        }
    }
}
