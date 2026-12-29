//! Types such as `number | "auto"`, whose only strings are literals: where
//! `x` is none of them, it is a number.

use std::collections::HashSet;

use swc_ecma_ast as ast;

use super::narrow::known;
use super::objects::{field_name, literal_text, Member};
use super::unions::literal_test;
use super::{strip, strip_ts, Compiler, Func, Ty};

/// After the key of a variable or field: a string that it is not.
const IS_NOT: &str = ".%not ";

impl Compiler<'_> {
    /// The strings that a value of type `t` can be, if they are known and it
    /// can also be something else.
    pub(super) fn only_strings(&self, t: &ast::TsType) -> Vec<String> {
        if self.in_javascript || !matches!(self.ty(t), Ok(Ty::Union(u)) if self.members(u).contains(&Ty::Str) && self.members(u).len() > 1) {
            return Vec::new();
        }
        self.strings_in(t, 0).unwrap_or_default()
    }

    /// The strings among the values of `t`; `None` if any string can be.
    fn strings_in(&self, t: &ast::TsType, depth: usize) -> Option<Vec<String>> {
        let all = self.literals(t, 0);
        if !all.is_empty() {
            return Some(all.into_iter().filter(|l| l.starts_with('s')).collect());
        }
        match strip_ts(t) {
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => {
                let all: Option<Vec<_>> = u.types.iter().map(|t| self.strings_in(t, depth)).collect();
                return Some(all?.concat());
            }
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if depth < 20 => {
                let own = self.type_env.borrow().last().is_some_and(|e| e.contains_key(&*i.sym));
                if let Some(a) = self.aliases.get(&*i.sym).filter(|a| !own && a.type_params.is_none()) {
                    return self.strings_in(&a.type_ann, depth + 1);
                }
            }
            _ => {}
        }
        let ty = self.ty(t).ok()?;
        let any = match ty {
            Ty::Union(u) => self.members(u).contains(&Ty::Str),
            t => t == Ty::Str,
        };
        (!any && !self.is_unknown(ty)).then(Vec::new)
    }

    /// Keeps the strings of the fields of object type `id`. The same type can
    /// have been written with others.
    pub(super) fn note_strings(&self, id: usize, members: &[Member]) {
        for m in members.iter().filter(|m| matches!(m.ty, Ty::Union(u) if self.members(u).contains(&Ty::Str))) {
            let mut all = self.shape_strings.borrow_mut();
            let had = all.entry((id, m.name.clone())).or_insert_with(|| m.strings.clone());
            if *had != m.strings {
                self.mixed_strings.borrow_mut().insert((self.classes[id].name.clone(), m.name.clone()));
            }
        }
    }

    pub(super) fn note_param(&self, func: &mut Func, p: &ast::Pat) {
        let p = if let ast::Pat::Assign(a) = p { &*a.left } else { p };
        let ast::Pat::Ident(b) = p else { return };
        self.note_phantom(func, &b.id.sym, b.type_ann.as_ref().map(|t| &*t.type_ann), None);
        self.note_never_null(func, &b.id.sym, b.type_ann.as_ref().map(|t| &*t.type_ann), None);
        let strings = b.type_ann.as_ref().map_or(Vec::new(), |t| self.only_strings(&t.type_ann));
        if !strings.is_empty() {
            func.param_strings.insert(b.id.sym.to_string(), strings);
        }
    }

    /// The same for `let x: number | "auto"` and `const x = s.width`.
    pub(super) fn note_variable(&self, func: &mut Func, name: &str, d: &ast::VarDeclarator) {
        let ast::Pat::Ident(b) = &d.name else { return };
        self.note_phantom(func, name, b.type_ann.as_ref().map(|t| &*t.type_ann), d.init.as_deref());
        self.note_never_null(func, name, b.type_ann.as_ref().map(|t| &*t.type_ann), d.init.as_deref());
        let strings = match (&b.type_ann, d.init.as_deref()) {
            (Some(t), _) => self.only_strings(&t.type_ann),
            (None, Some(init)) => self.strings_at(func, &[], init).unwrap_or_default(),
            _ => return,
        };
        if let (Some((key, _)), false) = (self.var_key(func, name), strings.is_empty()) {
            func.strings.insert(key, strings);
        }
    }

    /// The only strings that variable `name` can have.
    pub(super) fn strings_of<'f>(&self, func: &'f Func, name: &str) -> Option<&'f Vec<String>> {
        let (key, _, _) = func.binding(name)?;
        let param = func.scopes.iter().rposition(|s| s.contains_key(name)) == Some(0);
        func.strings.get(&key).or_else(|| func.param_strings.get(name).filter(|_| param))
    }

    fn strings_at(&self, func: &Func, so_far: &[(String, Ty)], x: &ast::Expr) -> Option<Vec<String>> {
        match strip(x) {
            ast::Expr::Ident(i) => self.strings_of(func, &i.sym).cloned(),
            // `x === undefined ? 0 : x`, for a parameter `x: number | "auto" = 0`
            ast::Expr::Cond(c) => {
                let of = |e: &ast::Expr| match strip(e) {
                    ast::Expr::Lit(ast::Lit::Str(_)) => literal_text(e).map(|l| vec![l]),
                    ast::Expr::Lit(ast::Lit::Num(_) | ast::Lit::Bool(_) | ast::Lit::Null(_)) => Some(Vec::new()),
                    e => self.strings_at(func, so_far, e),
                };
                Some([of(&c.cons)?, of(&c.alt)?].concat()).filter(|all| !all.is_empty())
            }
            ast::Expr::Member(m) => {
                let name = field_name(&m.prop)?;
                let (key, ty) = self.path_after(func, so_far, &m.obj)?;
                let Ty::Obj(c) = known(func, so_far, &key).unwrap_or(ty) else { return None };
                if let Some(s) = self.classes[c].strings.get(&name) {
                    return Some(s.clone());
                }
                let mixed = self.spec.mixed_strings.contains(&(self.classes[c].name.clone(), name.clone()));
                self.shape_strings.borrow().get(&(c, name)).filter(|s| !mixed && !s.is_empty()).cloned()
            }
            _ => None,
        }
    }

    /// `x !== "auto"`: `x` is no string, if that was the last one it could be.
    pub(super) fn one_string_less(&self, func: &Func, b: &ast::BinExpr, negate: bool, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        let (x, "string") = literal_test(b, !negate)? else { return None };
        let literal = literal_text(&b.right).or_else(|| literal_text(&b.left))?;
        let (key, declared) = self.path_after(func, so_far, x)?;
        let Ty::Union(u) = known(func, so_far, &key).unwrap_or(declared) else { return None };
        let strings: HashSet<String> = self.strings_at(func, so_far, x)?.into_iter().collect();
        let is_not = |l: &String| *l == literal || known(func, so_far, &format!("{key}{IS_NOT}{l}")).is_some();
        if !strings.iter().all(is_not) {
            return Some((format!("{key}{IS_NOT}{literal}"), Ty::Void));
        }
        let rest: Vec<Ty> = self.members(u).into_iter().filter(|m| *m != Ty::Str).collect();
        (!rest.is_empty()).then(|| (key, self.union_of(rest)))
    }
}
