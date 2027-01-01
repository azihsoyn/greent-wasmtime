//! Types that are computed from types: `{ [K in keyof T]: ... }`,
//! `A extends B ? X : Y` with `infer`, and `Exclude`, `Extract`,
//! `Parameters`, `InstanceType` and the like.
//!
//! They are worked out for each instance, where the type parameters stand for
//! known types. A string type does not know its literals, so those of type
//! arguments are kept next to them (`literal_env`).

use std::borrow::Cow;
use std::collections::HashMap;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::Member;
use super::{strip_ts, Compiler, R, Ty};

/// What `infer` and type parameters stand for.
type Env = HashMap<String, Ty>;

/// What the `infer`s of a type stand for, and their literals.
#[derive(Clone, Default)]
struct Found {
    types: Env,
    literals: HashMap<String, Vec<String>>,
}

fn named(t: &ast::TsType) -> Option<(&str, &[Box<ast::TsType>])> {
    let ast::TsType::TsTypeRef(r) = strip_ts(t) else { return None };
    let ast::TsEntityName::Ident(i) = &r.type_name else { return None };
    Some((&i.sym, r.type_params.as_ref().map_or(&[][..], |p| &p.params[..])))
}

pub(super) fn is_never(t: &ast::TsType) -> bool {
    matches!(strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword)
}

/// `infer U`, or a type with one in it.
fn infers(t: &ast::TsType) -> bool {
    use swc_ecma_visit::{Visit, VisitWith};
    struct Infers(bool);
    impl Visit for Infers {
        fn visit_ts_infer_type(&mut self, _: &ast::TsInferType) {
            self.0 = true;
        }
    }
    let mut found = Infers(false);
    t.visit_with(&mut found);
    found.0
}

fn cased(name: &str, s: &str) -> Option<String> {
    let first = |f: fn(&str) -> String| {
        let n = s.chars().next().map_or(0, char::len_utf8);
        f(&s[..n]) + &s[n..]
    };
    Some(match name {
        "Uppercase" => s.to_uppercase(),
        "Lowercase" => s.to_lowercase(),
        "Capitalize" => first(str::to_uppercase),
        "Uncapitalize" => first(str::to_lowercase),
        _ => return None,
    })
}

pub(super) fn is_name(t: &ast::TsType, name: &str) -> bool {
    matches!(super::strip_ts(t), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if *i.sym == *name)
}

/// `NoInfer<T>` as `T`.
pub(super) struct NoInfer;

impl VisitMut for NoInfer {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(p), .. }) = t else { return };
        if let ("NoInfer", [_]) = (&*i.sym, &p.params[..]) {
            *t = *p.params.remove(0);
        }
    }
}

/// Writes types in the place of type parameters.
pub(super) struct Put<'t>(pub(super) HashMap<String, &'t ast::TsType>);

impl VisitMut for Put<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let Some((name, [])) = named(t) {
            if let Some(new) = self.0.get(name) {
                *t = (*new).clone();
                return;
            }
        }
        t.visit_mut_children_with(self);
    }
}

/// Looks for `E[name]`, and for `{ kind: name }` in what `Extract` takes.
struct Indexed<'n> {
    name: &'n str,
    found: bool,
    aliases: &'n HashMap<String, &'n ast::TsTypeAliasDecl>,
    depth: usize,
}

impl Visit for Indexed<'_> {
    fn visit_ts_indexed_access_type(&mut self, a: &ast::TsIndexedAccessType) {
        self.found |= is_name(&a.index_type, self.name);
        a.visit_children_with(self);
    }
    /// `EventOf<K>` of `type EventOf<P> = { [Q in P]: ... }[P]`
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        let alias = r.type_name.as_ident().and_then(|i| self.aliases.get(&*i.sym));
        // `Extract<Event, { type: K }>`
        if let (true, Some(given)) = (is_name_of(&r.type_name, "Extract") || is_name_of(&r.type_name, "Exclude"), &r.type_params) {
            if let Some(ast::TsType::TsTypeLit(l)) = given.params.get(1).map(|t| strip_ts(t)) {
                let by = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, self.name)));
                self.found |= l.members.iter().any(by);
            }
        }
        if let (Some(a), Some(given), true) = (alias, &r.type_params, self.depth < 5) {
            for (p, t) in a.type_params.iter().flat_map(|p| &p.params).zip(&given.params) {
                if is_name(t, self.name) {
                    let mut inside = Indexed { name: &p.name.sym, found: false, aliases: self.aliases, depth: self.depth + 1 };
                    a.type_ann.visit_with(&mut inside);
                    self.found |= inside.found;
                }
            }
        }
        r.visit_children_with(self);
    }
}

/// How often there is an `x[k]`.
/// Those in the arguments of a call are the third number: `get(o, k)`.
struct ReadsBy<'k>(&'k str, usize, usize);

impl Visit for ReadsBy<'_> {
    fn visit_member_prop(&mut self, p: &ast::MemberProp) {
        if matches!(p, ast::MemberProp::Computed(c) if matches!(super::strip(&c.expr), ast::Expr::Ident(i) if &*i.sym == self.0)) {
            self.1 += 1;
        }
        p.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) {
            self.2 += c.args.iter().filter(|a| a.spread.is_none() && matches!(super::strip(&a.expr), ast::Expr::Ident(i) if &*i.sym == self.0)).count();
        }
        c.visit_children_with(self);
    }
}

/// `...rest` in a pattern (`desugar.rs`).
fn is_rest(c: &ast::CallExpr) -> bool {
    matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__rest"))
}

/// Whether there is a `const { [k]: _, ...rest } = x`.
struct LeftOut<'k>(&'k str, bool);

impl Visit for LeftOut<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.1 |= is_rest(c) && c.args.iter().skip(1).any(|a| matches!(&*a.expr, ast::Expr::Ident(i) if &*i.sym == self.0));
        c.visit_children_with(self);
    }
}

/// `o[k]` as `o["login"]` for the variables and their texts, and their names
/// as they were.
struct Keyed<'k>(&'k [(String, String, String)]);

impl VisitMut for Keyed<'_> {
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        if let ast::MemberProp::Computed(c) = p {
            if let ast::Expr::Ident(i) = super::strip(&c.expr) {
                if let Some((_, _, text)) = self.0.iter().find(|k| *i.sym == *k.1) {
                    *c.expr = super::records::text(text, c.span);
                }
            }
        }
        p.visit_mut_children_with(self);
    }
    // `this.on(k, f)` and `get(o, k)`: what is called is for this key as well.
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(_)) || matches!(&**f, ast::Expr::Member(m) if m.obj.is_this())) {
            for a in c.args.iter_mut().filter(|a| a.spread.is_none()) {
                if let ast::Expr::Ident(i) = super::strip(&a.expr) {
                    if let Some((_, _, text)) = self.0.iter().find(|k| *i.sym == *k.1) {
                        *a.expr = super::records::text(text, i.span);
                    }
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    // `k === "a"`: only one of the arms is compiled (`decided.rs`).
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq) && matches!(&*b.right, ast::Expr::Lit(ast::Lit::Str(_))) {
            if let ast::Expr::Ident(i) = &*b.left {
                if let Some((_, _, text)) = self.0.iter().find(|k| *i.sym == *k.1) {
                    *b.left = super::records::text(text, i.span);
                }
            }
        }
        b.visit_mut_children_with(self);
    }
    // `{ ...o, [k]: v }`
    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        if let ast::PropName::Computed(c) = p {
            if let ast::Expr::Ident(i) = super::strip(&c.expr) {
                if let Some((_, _, text)) = self.0.iter().find(|k| *i.sym == *k.1) {
                    *p = ast::PropName::Str(ast::Str { span: c.span, value: text.as_str().into(), raw: None });
                    return;
                }
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some((name, ..)) = self.0.iter().find(|k| *i.sym == *k.1) {
            i.sym = name.as_str().into();
        }
    }
}

fn put_keys<N>(n: &mut N, keys: &[(String, String, String)])
where
    N: for<'n> VisitMutWith<super::nested::Global<'n>> + for<'n> VisitMutWith<Keyed<'n>>,
{
    for (name, own, _) in keys {
        n.visit_mut_with(&mut super::nested::Global::one(name, own));
    }
    n.visit_mut_with(&mut Keyed(keys));
}

fn is_name_of(e: &ast::TsEntityName, name: &str) -> bool {
    matches!(e, ast::TsEntityName::Ident(i) if &*i.sym == name)
}

impl<'a> Compiler<'a> {
    pub(super) fn env(&self) -> Env {
        self.type_env.borrow().last().cloned().unwrap_or_default()
    }

    /// The literals that type parameter `name` stands for here.
    pub(super) fn param_literals(&self, name: &str) -> Vec<String> {
        let depth = self.type_env.borrow().len();
        match self.literal_env.borrow().last() {
            Some((d, all)) if *d == depth && all.contains_key(name) => all[name].clone(),
            _ => match self.type_env.borrow().last().and_then(|e| e.get(name)) {
                Some(Ty::Lit(i)) => vec![format!("s{}", self.texts.borrow()[*i])],
                _ => Vec::new(),
            },
        }
    }

    /// The type of string `s` alone.
    pub(super) fn literal(&self, s: &str) -> Ty {
        let mut all = self.texts.borrow_mut();
        let known = all.iter().position(|t| t == s);
        Ty::Lit(known.unwrap_or_else(|| {
            all.push(s.into());
            all.len() - 1
        }))
    }

    /// In `f(k: K, x: E[K])`, and with `(...a: E[K]) => void` as a parameter,
    /// the string given as `k` says what is taken, and how many: `K` stands
    /// for that string.
    pub(super) fn bind_literals(&self, f: &ast::Function, args: &[ast::ExprOrSpread], env: &mut Env) {
        for p in f.type_params.iter().flat_map(|t| &t.params) {
            let Some(of) = &p.constraint else { continue };
            let mut uses = Indexed { name: &p.name.sym, found: false, aliases: &self.aliases, depth: 0 };
            f.params.visit_with(&mut uses);
            f.return_type.visit_with(&mut uses);
            let mut by_key = false;
            match f.return_type.as_ref().map(|t| &*t.type_ann) {
                // What it gives is found from the body.
                None if !self.in_javascript => {
                    f.body.visit_with(&mut uses);
                    by_key = true;
                }
                Some(ast::TsType::TsTypeRef(r)) => uses.found |= r.type_name.as_ident().is_some_and(|i| i.sym.starts_with(super::generic_members::BY_KEY)),
                _ => {}
            }
            let is_k = |q: &ast::Param| match &q.pat {
                ast::Pat::Ident(b) => b.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, &p.name.sym)),
                _ => false,
            };
            // `T extends Record<K, string>, K extends string`
            let is_text = matches!(super::strip_ts(of), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsStringKeyword);
            let keys = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeRef(r) if is_name_of(&r.type_name, "Record") && r.type_params.as_ref().is_some_and(|a| a.params.first().is_some_and(|k| is_name(k, &p.name.sym))));
            let of_record = is_text && f.type_params.iter().flat_map(|t| &t.params).any(|q| q.constraint.as_ref().is_some_and(|t| keys(super::strip_ts(t))));
            let Some(i) = f.params.iter().position(is_k) else { continue };
            // `rules[k].check(model[k])`: what one gives fits the other.
            let several = |k: &str| {
                let mut reads = ReadsBy(k, 0, 0);
                f.body.visit_with(&mut reads);
                reads.1 > usize::from(!by_key) || by_key && reads.2 > 0
            };
            let mut left = LeftOut("", false);
            if let ast::Pat::Ident(b) = &f.params[i].pat {
                left.0 = &b.id.sym;
                f.body.visit_with(&mut left);
            }
            if !uses.found && !of_record && !left.1 && (is_text || !matches!(&f.params[i].pat, ast::Pat::Ident(b) if several(&b.id.sym))) {
                continue;
            }
            let Some(ast::ExprOrSpread { spread: None, expr }) = args.get(i) else { continue };
            let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(expr) else { continue };
            let s = s.value.to_string_lossy();
            if of_record || self.with_types(env.clone(), HashMap::new(), || self.literals(of, 0)).contains(&format!("s{s}")) {
                env.insert(p.name.sym.to_string(), self.literal(&s));
            }
        }
    }

    /// `get(o, k)` with a `k: "a" | "b"`, where `o` has more names than these,
    /// as `k === "a" ? get(o, "a") : get(o, "b")`: what it gives depends on
    /// the name.
    pub(super) fn by_each_key(&mut self, func: &mut super::Func, c: &ast::CallExpr, f: &ast::Function, around: &Env) -> Option<ast::Expr> {
        if self.in_javascript || c.type_args.is_some() || func.name.starts_with("__") || !c.args.iter().all(|a| a.spread.is_none() && super::decided::quiet(&a.expr)) {
            return None;
        }
        let tps = f.type_params.as_ref()?;
        let (i, texts) = c.args.iter().enumerate().find_map(|(i, a)| {
            let known = if super::strip(&a.expr).is_ident() { self.key_texts(&a.expr) } else { Vec::new() };
            let texts: Option<Vec<String>> = known.iter().map(|t| t.strip_prefix('s').map(str::to_string)).collect();
            texts.filter(|t| (1..=8).contains(&t.len())).map(|t| (i, t))
        })?;
        let with = |text: &str| {
            let mut c = c.clone();
            c.args[i].expr = Box::new(super::records::text(text, c.span));
            c
        };
        let ast::Pat::Ident(b) = &f.params.get(i)?.pat else { return None };
        let p = tps.params.iter().find(|p| b.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, &p.name.sym)))?;
        let mut env = around.clone();
        // `o: T` says what the `T` of `keyof T` is.
        for (q, a) in f.params.iter().zip(&c.args) {
            let ast::Pat::Ident(b) = &q.pat else { continue };
            let Some(t) = tps.params.iter().find(|p| b.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, &p.name.sym))) else { continue };
            if t.name.sym != p.name.sym {
                env.insert(t.name.sym.to_string(), self.type_aside(func, &a.expr).ok()?);
            }
        }
        self.bind_literals(f, &with(&texts[0]).args, &mut env);
        if !matches!(env.get(&*p.name.sym), Some(Ty::Lit(_))) {
            return None;
        }
        env.remove(&*p.name.sym);
        let of = p.constraint.as_ref()?;
        let all = self.with_types(env, HashMap::new(), || self.literals(of, 0));
        if texts.len() > 1 && all.len() <= texts.len() {
            return None;
        }
        let (last, first) = texts.split_last()?;
        let of = |e: ast::CallExpr| Box::new(ast::Expr::Call(e));
        Some(*first.iter().rev().fold(of(with(last)), |alt, text| {
            let test = ast::BinExpr { span: c.span, op: ast::BinaryOp::EqEqEq, left: c.args[i].expr.clone(), right: Box::new(super::records::text(text, c.span)) };
            Box::new(ast::Expr::Cond(ast::CondExpr { span: c.span, test: Box::new(ast::Expr::Bin(test)), cons: of(with(text)), alt }))
        }))
    }

    /// `{ port: ... }` of `command({ name: "x", options: { port: ... } })` for
    /// a `c: Command<O>` with `options: O`.
    fn held_table<'e>(&self, param: &ast::Pat, arg: &'e ast::ExprOrSpread, of: &str) -> Option<&'e ast::Expr> {
        let (ast::Pat::Ident(b), None, ast::Expr::Object(o)) = (param, arg.spread, super::strip(&arg.expr)) else { return None };
        let (name, args) = named(&b.type_ann.as_ref()?.type_ann)?;
        let at = args.iter().position(|a| is_name(a, of))?;
        let (types, members) = match (self.generic_objects.get(name), self.aliases.get(name)) {
            (Some(g), _) => (g.type_params, g.members),
            (None, Some(a)) => match strip_ts(&a.type_ann) {
                ast::TsType::TsTypeLit(l) => (&a.type_params, &l.members[..]),
                _ => return None,
            },
            _ => return None,
        };
        let own = types.iter().flat_map(|t| &t.params).nth(at)?;
        let key = members.iter().find_map(|m| match m {
            ast::TsTypeElement::TsPropertySignature(p) if p.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, &own.name.sym)) => p.key.as_ident(),
            _ => None,
        })?;
        o.props.iter().find_map(|p| match p {
            ast::PropOrSpread::Prop(p) => match &**p {
                ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some(&*key.sym) => Some(&*kv.value),
                _ => None,
            },
            _ => None,
        })
    }

    /// Whether `t` has a `Record<S, V>` for a type parameter `name` that is `S`.
    fn has_keys(&self, t: &ast::TsType, name: &str, depth: usize) -> bool {
        let any = |members: &[ast::TsTypeElement], name: &str| {
            members.iter().any(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.type_ann.as_ref().is_some_and(|t| self.has_keys(&t.type_ann, name, depth + 1))))
        };
        match strip_ts(t) {
            _ if depth > 8 => false,
            ast::TsType::TsTypeLit(l) => any(&l.members, name),
            ast::TsType::TsMappedType(m) => m.type_param.constraint.as_ref().is_some_and(|c| is_name(c, name)),
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(p), .. }) => match (&*i.sym, &p.params[..]) {
                ("Record", [k, _]) => is_name(k, name),
                ("Readonly" | "Partial", [t]) => self.has_keys(t, name, depth + 1),
                (of, args) => args.iter().enumerate().filter(|a| is_name(a.1, name)).any(|(at, _)| {
                    let own = |types: &Option<Box<ast::TsTypeParamDecl>>| types.iter().flat_map(|t| &t.params).nth(at).map(|p| p.name.sym.to_string());
                    match (self.generic_objects.get(of), self.aliases.get(of)) {
                        (Some(g), _) => own(g.type_params).is_some_and(|n| any(g.members, &n)),
                        (None, Some(a)) => own(&a.type_params).is_some_and(|n| self.has_keys(&a.type_ann, &n, depth + 1)),
                        _ => false,
                    }
                }),
            },
            _ => false,
        }
    }

    /// The `S extends string` of `machine({ states: { idle: ..., busy: ... } })`
    /// for a `states: Record<S, State>`, whatever the values are: a string.
    pub(super) fn bind_keys(&self, (types, params): (&Option<Box<ast::TsTypeParamDecl>>, &[&ast::Pat]), args: &[ast::ExprOrSpread], env: &mut Env) {
        for p in types.iter().flat_map(|t| &t.params) {
            let text = p.constraint.as_ref().is_some_and(|c| matches!(strip_ts(c), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsStringKeyword));
            let told = |(q, a): (&&ast::Pat, &ast::ExprOrSpread)| {
                let ast::Pat::Ident(b) = q else { return false };
                a.spread.is_none() && super::strip(&a.expr).is_object() && b.type_ann.as_ref().is_some_and(|t| self.has_keys(&t.type_ann, &p.name.sym, 0))
            };
            if text && !env.contains_key(&*p.name.sym) && params.iter().zip(args).any(told) {
                env.insert(p.name.sym.to_string(), Ty::Str);
            }
        }
    }

    /// Whether `t` is a `Record<string, "int" | "text">`.
    fn holds_literals(&self, t: &ast::TsType, depth: usize) -> bool {
        let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params, .. }) = strip_ts(t) else { return false };
        match (&*i.sym, type_params) {
            ("Record", Some(p)) => matches!(&p.params[..], [_, v] if !self.literals(v, 0).is_empty()),
            (name, None) if depth < 8 => self.aliases.get(name).is_some_and(|a| a.type_params.is_none() && self.holds_literals(&a.type_ann, depth + 1)),
            _ => false,
        }
    }

    /// The type of `{ port: { type: "number" } }` for a `T extends
    /// Record<string, { type: "number" | "string" }>` or a `const T`: its
    /// literals keep their types.
    pub(super) fn bind_tables(&mut self, func: &mut super::Func, (types, params): (&Option<Box<ast::TsTypeParamDecl>>, &[&ast::Pat]), args: &[ast::ExprOrSpread], env: &mut Env) {
        for p in types.iter().flat_map(|t| &t.params) {
            let of = |q: &&ast::Pat| match q {
                ast::Pat::Ident(b) => b.type_ann.as_ref().is_some_and(|t| is_name(&t.type_ann, &p.name.sym)),
                _ => false,
            };
            let expr = match params.iter().position(of) {
                Some(i) => match args.get(i) {
                    Some(ast::ExprOrSpread { spread: None, expr }) => &**expr,
                    _ => continue,
                },
                None => match params.iter().zip(args).find_map(|(q, a)| self.held_table(q, a, &p.name.sym)) {
                    Some(expr) => expr,
                    None => continue,
                },
            };
            let ast::Expr::Object(o) = super::strip(expr) else { continue };
            // `emit({ op: "char", test: (c) => ... })` for an `O extends Op`:
            // the one of `Op` that it is, if that has all of the fields.
            if let (Some(of), false) = (&p.constraint, p.is_const) {
                let of = self.with_types(env.clone(), HashMap::new(), || self.ty(of).ok());
                let marked = |t: &Ty| matches!(t, Ty::Obj(c) if !self.classes[*c].literals.is_empty());
                let marked = match of {
                    Some(Ty::Union(u)) => self.members(u).iter().any(marked),
                    Some(t) => marked(&t),
                    None => false,
                };
                let names = o.props.iter().map(|p| match p {
                    ast::PropOrSpread::Prop(p) => match &**p {
                        ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                        ast::Prop::KeyValue(kv) => super::objects::prop_name(&kv.key),
                        ast::Prop::Method(m) => super::objects::prop_name(&m.key),
                        _ => None,
                    },
                    _ => None,
                });
                let names: Option<Vec<String>> = names.collect();
                if let (Some(of), Some(names)) = (of.filter(|_| marked || self.type_aside(func, expr).is_err()), names) {
                    let snap = self.snapshot();
                    let got = self.aside_hint(func, expr, Some(of));
                    self.restore(snap);
                    if let Ok((t @ Ty::Obj(c), _)) = got {
                        if names.iter().all(|n| self.field(c, n).is_some()) {
                            env.insert(p.name.sym.to_string(), t);
                            continue;
                        }
                    }
                }
            }
            let kinds = |me: &Self| {
                let of = me.with_types(env.clone(), HashMap::new(), || me.ty(p.constraint.as_ref()?).ok())?;
                let all = match me.record_value(of)? {
                    Ty::Union(u) => me.members(u),
                    t => vec![t],
                };
                Some(all.iter().any(|t| matches!(t, Ty::Obj(c) if !me.classes[*c].literals.is_empty())))
            };
            if !p.is_const && kinds(self) != Some(true) && !p.constraint.as_ref().is_some_and(|c| self.holds_literals(c, 0)) {
                continue;
            }
            if let Ok(t) = self.type_aside(func, &super::objects::const_values(o)) {
                env.insert(p.name.sym.to_string(), t);
            }
        }
    }

    /// What call `c` of a function that gives a `Pick<T, K>` or `Omit<T, K>`
    /// left on the stack, which is of type `got`, where none of the fields
    /// need be there. If the call names the keys, as in `pick(o, "a", "b")`,
    /// the fields that are left are known here, and so are their types.
    pub(super) fn picked(&mut self, func: &mut super::Func, c: &ast::CallExpr, got: Ty) -> R<Ty> {
        let (ast::Callee::Expr(callee), Ty::Obj(_), false) = (&c.callee, got, self.in_javascript) else { return Ok(got) };
        let (f, env): (&ast::Function, _) = match &**callee {
            ast::Expr::Ident(i) if self.is_generic(func, &i.sym) => (self.generics[&*i.sym], HashMap::new()),
            // `rows.pick("a", "b")`
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if !func.name.starts_with("__") && !super::strip(obj).is_super_prop() => {
                let name = p.sym.to_string();
                if !self.classes.iter().any(|c| c.generic_methods.contains_key(&name)) {
                    return Ok(got);
                }
                let Ok(Ty::Obj(id)) = self.type_aside(func, obj) else { return Ok(got) };
                let Some(&(_, def)) = self.classes[id].generic_methods.get(&name) else { return Ok(got) };
                let Some(f) = self.method_decl(def, &name) else { return Ok(got) };
                (f, self.classes[def].env.clone())
            }
            _ => return Ok(got),
        };
        let Some(ast::TsType::TsTypeRef(r)) = f.return_type.as_ref().map(|r| super::strip_ts(&r.type_ann)) else { return Ok(got) };
        let picks = is_name_of(&r.type_name, "Pick");
        let (true, Some([t, k])) = (picks || is_name_of(&r.type_name, "Omit"), r.type_params.as_ref().map(|p| &p.params[..])) else { return Ok(got) };
        let parameter = |t: &ast::TsType| f.type_params.iter().flat_map(|p| &p.params).find(|p| is_name(t, &p.name.sym)).map(|p| p.name.sym.clone());
        // `K[number]`, where `K` is a list of keys.
        let (k, list) = match super::strip_ts(k) {
            ast::TsType::TsIndexedAccessType(a) if matches!(super::strip_ts(&a.index_type), ast::TsType::TsKeywordType(n) if n.kind == ast::TsKeywordTypeKind::TsNumberKeyword) => (&*a.obj_type, true),
            k => (k, false),
        };
        let Some(k) = parameter(k) else { return Ok(got) };
        // A type that is not one of the function's own is one of the class's.
        let known = if parameter(t).is_none() { self.with_types(env, HashMap::new(), || self.ty(t).ok()) } else { None };
        let t = match (parameter(t), known) {
            (Some(t), _) => t,
            (None, Some(_)) => Default::default(),
            _ => return Ok(got),
        };
        let (mut of, mut keys) = (None, Vec::new());
        for (i, p) in f.params.iter().enumerate() {
            let (ann, rest) = match &p.pat {
                ast::Pat::Ident(b) => (&b.type_ann, false),
                ast::Pat::Rest(r) => (&r.type_ann, true),
                _ => return Ok(got),
            };
            let Some(ann) = ann.as_ref().map(|a| super::strip_ts(&a.type_ann)) else { continue };
            // `readonly K[]`
            let ann = match ann {
                ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => super::strip_ts(&o.type_ann),
                ann => ann,
            };
            let several = list || matches!(ann, ast::TsType::TsArrayType(a) if is_name(&a.elem_type, &k));
            let takes = if list { is_name(ann, &k) } else { several || is_name(ann, &k) };
            let given = c.args.get(i..if rest { c.args.len().max(i) } else { (i + 1).min(c.args.len().max(i)) }).unwrap_or(&[]);
            if given.iter().any(|a| a.spread.is_some()) {
                return Ok(got);
            }
            if is_name(ann, &t) {
                of = given.first().map(|a| &a.expr);
            } else if takes {
                for a in given {
                    // `["a", "b"] as const`, also as the value of a constant.
                    let as_const = |e: &'a ast::Expr| if let ast::Expr::TsConstAssertion(c) = super::strip(e) { Some(super::strip(&c.expr)) } else { None };
                    let e = match super::strip(&a.expr) {
                        ast::Expr::Ident(i) if several && !rest && func.binding(&i.sym).is_none() && self.constants.contains(&*i.sym) => {
                            self.top_vars.get(&*i.sym).and_then(|d| as_const(d.init.as_deref()?)).unwrap_or(super::strip(&a.expr))
                        }
                        ast::Expr::TsConstAssertion(c) => super::strip(&c.expr),
                        e => e,
                    };
                    let elems: Vec<&ast::Expr> = match e {
                        ast::Expr::Array(l) if several && !rest && l.elems.iter().flatten().all(|e| e.spread.is_none()) => l.elems.iter().flatten().map(|e| &*e.expr).collect(),
                        e if rest || !several => vec![e],
                        _ => return Ok(got),
                    };
                    for e in elems {
                        let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(e) else { return Ok(got) };
                        keys.push(s.value.to_string_lossy().into_owned());
                    }
                }
            }
        }
        let of = match (known, of) {
            _ if keys.is_empty() => return Ok(got),
            (Some(t), _) => t,
            (None, Some(of)) => self.type_aside(func, of)?,
            _ => return Ok(got),
        };
        let Ty::Obj(class) = of else { return Ok(got) };
        if self.record_value(of).is_some() {
            return Ok(got);
        }
        let mut all = self.members_of(class, c.span)?;
        all.retain(|m| keys.contains(&m.name) == picks);
        if picks {
            all.sort_by_key(|m| keys.iter().position(|k| *k == m.name));
        }
        let from = format!("%picked{}", func.label_ids);
        func.label_ids += 1;
        let read = |m: &super::objects::Member| {
            let prop = ast::MemberProp::Ident(ast::IdentName::new(m.name.as_str().into(), c.span));
            let e = Box::new(ast::Expr::Member(ast::MemberExpr { span: c.span, obj: Box::new(super::records::ident(&from, c.span)), prop }));
            let value = if self.takes_undefined(m.ty) { e } else { Box::new(ast::Expr::TsNonNull(ast::TsNonNullExpr { span: c.span, expr: e })) };
            let key = ast::PropName::Ident(ast::IdentName::new(m.name.as_str().into(), c.span));
            ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value })))
        };
        let lit = ast::Expr::Object(ast::ObjectLit { span: c.span, props: all.iter().map(read).collect() });
        let want = self.shape(c.span, all)?;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &from, got);
        let done = self.expr_hint(func, &lit, Some(want));
        func.scopes.pop();
        done
    }

    /// The body of `f` in the instance that is being compiled: where `k: K` and
    /// `K` stands for one string, `o[k]` reads the field with that name.
    pub(super) fn keyed_body<'b>(&self, f: &ast::Function, body: &'b ast::FunctionBody) -> Cow<'b, Vec<ast::Stmt>> {
        let keys = self.keys_of(f.params.iter().map(|p| &p.pat), |name| super::nested::changes(&body.stmts, name));
        if keys.is_empty() {
            return Cow::Borrowed(&body.stmts);
        }
        let mut stmts = body.stmts.clone();
        stmts.iter_mut().for_each(|s| put_keys(s, &keys));
        Cow::Owned(stmts)
    }

    /// The same for a function expression.
    pub(super) fn key_closure(&self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Arrow(a) => {
                let changes = |name: &str| match &*a.body {
                    ast::ArrowFunctionBody::FunctionBody(b) => super::nested::changes(&b.stmts, name),
                    ast::ArrowFunctionBody::Expr(e) => super::nested::changes(&vec![ast::Stmt::Expr(ast::ExprStmt { span: a.span, expr: e.clone() })], name),
                };
                let keys = self.keys_of(a.params.iter(), changes);
                if !keys.is_empty() {
                    put_keys(&mut *a.body, &keys);
                }
            }
            ast::Expr::Fn(f) => {
                let Some(body) = &mut f.function.body else { return };
                let keys = self.keys_of(f.function.params.iter().map(|p| &p.pat), |name| super::nested::changes(&body.stmts, name));
                if !keys.is_empty() {
                    body.stmts.iter_mut().for_each(|s| put_keys(s, &keys));
                }
            }
            _ => {}
        }
    }

    /// The parameters that stand for one string, their names in the body, and
    /// the strings.
    fn keys_of<'p>(&self, params: impl Iterator<Item = &'p ast::Pat>, changes: impl Fn(&str) -> bool) -> Vec<(String, String, String)> {
        let env = self.type_env.borrow();
        let mut keys = Vec::new();
        for p in params {
            let ast::Pat::Ident(b) = p else { continue };
            let Some(ann) = &b.type_ann else { continue };
            for (name, ty) in env.last().into_iter().flatten() {
                if let (Ty::Lit(i), true) = (ty, is_name(&ann.type_ann, name)) {
                    if !changes(&b.id.sym) {
                        keys.push((b.id.sym.to_string(), format!("{}%key", b.id.sym), self.texts.borrow()[*i].clone()));
                    }
                }
            }
        }
        keys
    }

    /// `f` with these type parameters, of which some stand for literals.
    pub(super) fn with_types<T>(&self, env: Env, literals: HashMap<String, Vec<String>>, f: impl FnOnce() -> T) -> T {
        self.type_env.borrow_mut().push(env);
        let depth = self.type_env.borrow().len();
        self.literal_env.borrow_mut().push((depth, literals));
        let r = f();
        self.literal_env.borrow_mut().pop();
        self.type_env.borrow_mut().pop();
        r
    }

    /// `f` where `name` stands for `ty` and `literals` too.
    fn with_type<T>(&self, name: &str, ty: Ty, literals: Vec<String>, f: impl FnOnce() -> T) -> T {
        let mut env = self.env();
        let depth = self.type_env.borrow().len();
        let mut all = self.literal_env.borrow().last().filter(|(d, _)| *d == depth).map(|(_, l)| l.clone()).unwrap_or_default();
        env.insert(name.into(), ty);
        all.insert(name.into(), literals);
        self.with_types(env, all, f)
    }

    /// `f` where the `infer`s stand for what was found.
    fn with_found<T>(&self, found: Found, f: impl FnOnce() -> T) -> T {
        if found.types.is_empty() {
            return f();
        }
        let mut env = self.env();
        let depth = self.type_env.borrow().len();
        let mut all = self.literal_env.borrow().last().filter(|(d, _)| *d == depth).map(|(_, l)| l.clone()).unwrap_or_default();
        for name in found.types.keys() {
            all.remove(name);
        }
        env.extend(found.types);
        all.extend(found.literals);
        self.with_types(env, all, f)
    }

    /// The literals of the types that only `literals` knows by name.
    pub(super) fn made_literals(&self, name: &str, args: &[Box<ast::TsType>], depth: usize) -> Vec<String> {
        match (name, args) {
            ("Exclude" | "Extract", [t, u]) => {
                let (mut all, other) = (self.literals(t, depth), self.literals(u, depth));
                let every = matches!(self.ty(u), Ok(Ty::Str)) && other.is_empty();
                all.retain(|l| (other.contains(l) || every && l.starts_with('s')) == (name == "Extract"));
                all
            }
            (_, [t]) if cased(name, "").is_some() => {
                self.literals(t, depth).iter().filter_map(|l| Some(format!("s{}", cased(name, l.strip_prefix('s')?)?))).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The literals of `` `on${K}` ``.
    pub(super) fn template_literals(&self, t: &ast::TsTplLitType, depth: usize) -> Vec<String> {
        let mut all = vec![String::from("s")];
        for (i, q) in t.quasis.iter().enumerate() {
            let text = q.cooked.as_ref().map_or_else(|| q.raw.to_string(), |c| c.to_string_lossy().into_owned());
            all.iter_mut().for_each(|s| s.push_str(&text));
            let Some(t) = t.types.get(i) else { continue };
            let parts = self.literals(t, depth);
            if parts.is_empty() || all.len() * parts.len() > 1000 {
                return Vec::new();
            }
            all = all.iter().flat_map(|s| parts.iter().map(move |p| format!("{s}{}", &p[1..]))).collect();
        }
        all
    }

    /// `{ [K in C]: T }`
    pub(super) fn mapped_type(&self, t: &ast::TsMappedType) -> R<Ty> {
        let name = &*t.type_param.name.sym;
        let (Some(over), Some(of)) = (&t.type_param.constraint, &t.type_ann) else { return self.err(t.span, "this type is not supported yet") };
        let deep = self.type_env.borrow().len() > 100;
        if deep {
            return self.err(t.span, "this type has no end");
        }
        // Fields that can be left out of the object that it is made from.
        let mut left_out = Vec::new();
        // Over the keys of something else than an object, it is that of its
        // elements, or itself.
        if let ast::TsType::TsTypeOperator(o) = strip_ts(over) {
            if o.op == ast::TsTypeOperatorOp::KeyOf {
                match self.ty(&o.type_ann)? {
                    Ty::Arr(k) if k >= super::typed::STORES.len() => {
                        let e = self.with_type(name, Ty::Num, Vec::new(), || self.ty(of))?;
                        return Ok(self.array(e));
                    }
                    Ty::Obj(c) => {
                        let all = if self.record_value(Ty::Obj(c)).is_some() { Vec::new() } else { self.members_of(c, t.span)? };
                        let can = |m: &Member| self.takes_undefined(m.ty) && !self.is_unknown(m.ty) && !self.required(c, &m.name);
                        left_out.extend(all.into_iter().filter(can).map(|m| format!("s{}", m.name)));
                    }
                    Ty::Union(u) if named(&o.type_ann).is_some() => {
                        let (param, _) = named(&o.type_ann).expect("just seen");
                        let all: R<Vec<Ty>> = self.members(u).into_iter().map(|m| self.with_type(param, m, Vec::new(), || self.mapped_type(t))).collect();
                        return Ok(self.union_of(all?));
                    }
                    same => return Ok(same),
                }
            }
        }
        let names = self.literals(over, 0);
        if !names.is_empty() && t.name_type.is_none() && self.spec.wide_maps.contains(&t.span.lo.0) {
            let v = self.with_types(self.env(), HashMap::new(), || self.with_type(name, Ty::Str, Vec::new(), || self.ty(of)))?;
            return self.record(t.span, if t.optional.is_some() { self.optional(v) } else { v });
        }
        // `{ [E in Event as E["type"]]: (e: E) => void }`: a member for each
        // object of the union.
        if let (true, Some(n)) = (names.is_empty(), &t.name_type) {
            let all = match self.ty(over)? {
                Ty::Union(u) if !self.is_unknown(Ty::Union(u)) => self.members(u),
                one => vec![one],
            };
            if all.iter().all(|m| matches!(m, Ty::Obj(c) if self.record_value(*m).is_none() && !self.classes[*c].literals.is_empty())) {
                let mut out: Vec<Member> = Vec::new();
                for one in all {
                    let (names, ty) = self.with_type(name, one, Vec::new(), || -> R<(Vec<String>, Ty)> { Ok((self.literals(n, 0), self.ty(of)?)) })?;
                    let ty = if t.optional.is_some() { self.optional(ty) } else { ty };
                    for l in names {
                        if !out.iter().any(|o| o.name == l[1..]) {
                            out.push(Member { name: l[1..].to_string(), ty, literals: Vec::new(), strings: Vec::new(), given: t.optional.is_none() });
                        }
                    }
                }
                return self.shape(t.span, out);
            }
        }
        if names.is_empty() {
            // Of any name.
            let any = match strip_ts(over) {
                ast::TsType::TsTypeOperator(o) => matches!(self.ty(&o.type_ann)?, Ty::Obj(c) if self.record_value(Ty::Obj(c)).is_some()),
                t => matches!(self.ty(t)?, Ty::Str),
            };
            if !any {
                return match self.ty(over) {
                    Ok(_) => self.shape(t.span, Vec::new()),
                    Err(e) => Err(e),
                };
            }
            if matches!(named(over), Some((n, [])) if self.env().contains_key(n)) && !(self.at)(t.span).starts_with("library.ts:") {
                self.wide_maps.borrow_mut().insert(t.span.lo.0);
            }
            let v = self.with_type(name, Ty::Str, Vec::new(), || self.ty(of))?;
            return self.record(t.span, if t.optional.is_some() { self.optional(v) } else { v });
        }
        let mut out: Vec<Member> = Vec::new();
        for l in names {
            let member = self.with_type(name, if l.starts_with('n') { Ty::Num } else { Ty::Str }, vec![l.clone()], || -> R<Option<Member>> {
                let shown = match &t.name_type {
                    None => l[1..].to_string(),
                    Some(n) => match &self.literals(n, 0)[..] {
                        [one] => one[1..].to_string(),
                        _ => return Ok(None),
                    },
                };
                Ok(Some(Member { name: shown, ty: self.ty(of)?, literals: self.literals(of, 0), strings: Vec::new(), given: false }))
            })?;
            let Some(mut m) = member else { continue };
            match t.optional {
                Some(ast::TruePlusMinus::Minus) => m.ty = self.non_nullish_undefined(m.ty),
                None if !left_out.contains(&l) => {}
                _ => (m.ty, m.literals) = (self.optional(m.ty), Vec::new()),
            }
            // `{ [K in keyof T]: V }` has all of the keys.
            m.given = !matches!(t.optional, Some(ast::TruePlusMinus::True | ast::TruePlusMinus::Plus)) && !left_out.contains(&l);
            if self.takes_undefined(m.ty) {
                m.literals.clear();
            }
            if !out.iter().any(|o| o.name == m.name) {
                out.push(m);
            }
        }
        // `{ [K in keyof T]: ... }` of a tuple.
        if let (ast::TsType::TsTypeOperator(o), None) = (strip_ts(over), &t.name_type) {
            if matches!(self.ty(&o.type_ann), Ok(Ty::Obj(c)) if self.is_tuple(c)) {
                return self.tuple_shape(t.span, out);
            }
        }
        self.shape(t.span, out)
    }

    /// The literals of `A extends B ? K : never`, if it has nothing else.
    pub(super) fn conditional_literals(&self, t: &ast::TsConditionalType, depth: usize) -> Vec<String> {
        let Ok(ty) = self.ty(&t.check_type) else { return Vec::new() };
        let literals = self.literals(&t.check_type, depth);
        let param = named(&t.check_type).filter(|(n, args)| args.is_empty() && self.env().contains_key(*n)).map(|(n, _)| n);
        let parts: Vec<Vec<String>> = match param {
            Some(_) if literals.len() > 1 => literals.into_iter().map(|l| vec![l]).collect(),
            _ => vec![literals],
        };
        let mut out = Vec::new();
        for literals in parts {
            let one = || {
                let mut found = Found::default();
                let yes = self.extends(ty, &literals, &t.extends_type, &mut found).ok()?;
                let of = if yes { &t.true_type } else { &t.false_type };
                if is_never(of) {
                    return Some(Vec::new());
                }
                Some(self.with_found(found, || self.literals(of, depth))).filter(|all| !all.is_empty())
            };
            let all = match param {
                Some(p) => self.with_type(p, ty, literals.clone(), one),
                None => one(),
            };
            let Some(all) = all else { return Vec::new() };
            out.extend(all);
        }
        out
    }

    /// `A extends B ? X : Y`; for a type parameter `A`, that of each member of
    /// the union that it stands for.
    pub(super) fn conditional_type(&self, t: &ast::TsConditionalType) -> R<Ty> {
        if self.type_env.borrow().len() > 100 {
            return self.err(t.span, "this type has no end");
        }
        let param = named(&t.check_type).filter(|(n, args)| args.is_empty() && self.env().contains_key(*n)).map(|(n, _)| n);
        let ty = self.ty(&t.check_type)?;
        // `P extends Point<infer F> ? F : never` of an `any` is an `unknown`.
        // There are no values of the `never` that it would be for others.
        if !self.in_javascript && self.is_unknown(ty) && infers(&t.extends_type) && is_never(&t.false_type) {
            return Ok(self.unknown());
        }
        let literals = self.literals(&t.check_type, 0);
        let mut parts: Vec<(Ty, Vec<String>)> = match ty {
            _ if !literals.is_empty() => literals.into_iter().map(|l| (ty, vec![l])).collect(),
            Ty::Union(u) if param.is_some() => self.members(u).into_iter().map(|m| (m, Vec::new())).collect(),
            Ty::Void if param.is_some() => return Ok(Ty::Void),
            _ => vec![(ty, Vec::new())],
        };
        if param.is_none() && parts.len() > 1 {
            // All of them, or none.
            let all = parts.into_iter().flat_map(|p| p.1).collect();
            parts = vec![(ty, all)];
        }
        let mut out = Vec::new();
        for (ty, literals) in parts {
            // `P extends `${string}:${infer N}`` for a `P` whose text the
            // compiler does not keep: `N` is any string, and an object with
            // such names is a record. Inside of itself, it ends.
            let any = match strip_ts(&t.extends_type) {
                ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Tpl(p), .. }) if param.is_some() && ty == Ty::Str && literals.is_empty() && infers(&t.extends_type) => Some(p),
                _ => None,
            };
            let any = any.filter(|_| self.any_templates.borrow_mut().insert(t.span.lo.0));
            let one = || -> R<Option<Ty>> {
                let mut found = Found::default();
                let yes = match any {
                    Some(p) => {
                        for part in &p.types {
                            if let ast::TsType::TsInferType(i) = strip_ts(part) {
                                found.types.insert(i.type_param.name.sym.to_string(), Ty::Str);
                            }
                        }
                        true
                    }
                    None => self.extends(ty, &literals, &t.extends_type, &mut found)?,
                };
                let of = if yes { &t.true_type } else { &t.false_type };
                if is_never(of) {
                    return Ok(None);
                }
                self.with_found(found, || self.ty(of)).map(Some)
            };
            let got = match param {
                Some(p) => self.with_type(p, ty, literals.clone(), one),
                None => one(),
            };
            if any.is_some() {
                self.any_templates.borrow_mut().remove(&t.span.lo.0);
            }
            let got = got?;
            out.extend(got.filter(|t| *t != Ty::Void));
        }
        Ok(if out.is_empty() { Ty::Void } else { self.union_of(out) })
    }

    /// The same for a part of a type. One of type `any` fits everything, and
    /// so do the types in it.
    fn part_extends(&self, ty: Ty, want: &ast::TsType, found: &mut Found) -> R<bool> {
        if self.is_unknown(ty) && infers(want) {
            struct Names(Vec<String>);
            impl Visit for Names {
                fn visit_ts_infer_type(&mut self, i: &ast::TsInferType) {
                    self.0.push(i.type_param.name.sym.to_string());
                }
            }
            let mut names = Names(Vec::new());
            want.visit_with(&mut names);
            for n in names.0 {
                found.types.entry(n).or_insert(ty);
            }
            return Ok(true);
        }
        self.extends(ty, &[], want, found)
    }

    /// Whether `ty`, or one of these literals, is a `want`, and what the
    /// `infer`s in this stand for.
    fn extends(&self, ty: Ty, literals: &[String], want: &ast::TsType, found: &mut Found) -> R<bool> {
        // The type argument `"id"`
        if let Ty::Lit(i) = ty {
            let text = format!("s{}", self.texts.borrow()[i]);
            return self.extends(Ty::Str, &[text], want, found);
        }
        let want = strip_ts(want);
        let elem = |e: &ast::TsType, found: &mut Found| match ty {
            Ty::Arr(k) => self.extends(self.elem(k), &[], e, found),
            Ty::Obj(c) if self.is_tuple(c) => {
                let all = self.union_of(self.named(c).map(|f| f.1).collect());
                self.extends(all, &[], e, found)
            }
            _ => Ok(false),
        };
        match want {
            ast::TsType::TsInferType(i) => {
                let name = i.type_param.name.sym.to_string();
                if !literals.is_empty() {
                    found.literals.entry(name.clone()).or_default().extend(literals.iter().cloned());
                }
                found.types.insert(name, ty);
                return Ok(true);
            }
            ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Tpl(t), .. }) => {
                for l in literals {
                    let Some(s) = l.strip_prefix('s') else { return Ok(false) };
                    if !self.fits_template(s, t, found)? {
                        return Ok(false);
                    }
                }
                return Ok(!literals.is_empty());
            }
            // `T extends object`: no string, number or boolean.
            ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsObjectKeyword && !self.in_javascript && !(self.at)(k.span).starts_with("library.ts:") => {
                let object = |t: &Ty| matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_));
                return Ok(match ty {
                    Ty::Union(u) if !self.is_unknown(ty) => self.members(u).iter().all(object),
                    t => object(&t),
                });
            }
            _ if self.is_unknown(ty) && infers(want) => return Ok(false),
            // `Iterable<infer T>` of an array, a tuple, text, a `Set` and so on.
            ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(n), type_params: Some(p) })
                if matches!(&*n.sym, "Iterable" | "IterableIterator") && !p.params.is_empty() && infers(want) && !self.in_javascript =>
            {
                let item = match ty {
                    Ty::Arr(k) => Some(self.elem(k)),
                    Ty::Str => Some(Ty::Str),
                    Ty::Obj(c) if self.is_tuple(c) => Some(self.union_of(self.named(c).map(|f| f.1).collect())),
                    Ty::Obj(c) => match &self.classes[c].generic {
                        Some((g, args)) if g == "Set" => Some(args[0]),
                        Some((g, args)) if g == "Map" => Some(self.tuple_of(*span, args)?),
                        _ => self.iterated(ty),
                    },
                    _ => None,
                };
                return match item {
                    Some(t) => self.extends(if t == Ty::Int { Ty::Num } else { t }, &[], &p.params[0], found),
                    None => Ok(false),
                };
            }
            // `O | Promise<infer O>`: the `infer` that stands alone comes last.
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) if infers(want) => {
                let alone = |t: &ast::TsType| matches!(strip_ts(t), ast::TsType::TsInferType(_));
                let (last, first): (Vec<&ast::TsType>, Vec<&ast::TsType>) = u.types.iter().map(|t| &**t).partition(|t| alone(t));
                for t in first.into_iter().chain(last) {
                    if self.extends(ty, literals, t, found)? {
                        return Ok(true);
                    }
                }
                // `{ ok: true; v: infer T } | { ok: false }`: each member of
                // the union for itself.
                let Ty::Union(all) = ty else { return Ok(false) };
                let mut each = found.clone();
                for m in self.members(all) {
                    let mut fits = false;
                    for t in &u.types {
                        let mut one = each.clone();
                        if self.extends(m, &[], t, &mut one)? {
                            (each, fits) = (one, true);
                            break;
                        }
                    }
                    if !fits {
                        return Ok(false);
                    }
                }
                *found = each;
                return Ok(true);
            }
            // `Tag<unknown, infer V>` of an alias that depends on what is given.
            ast::TsType::TsConditionalType(t) if infers(want) => {
                if infers(&t.check_type) || infers(&t.extends_type) {
                    return Ok(false);
                }
                let (of, names) = (self.ty(&t.check_type)?, self.literals(&t.check_type, 0));
                let yes = self.extends(of, &names, &t.extends_type, &mut Found::default())?;
                return self.extends(ty, literals, if yes { &t.true_type } else { &t.false_type }, found);
            }
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)) if infers(want) => {
                for t in &all.types {
                    if !self.extends(ty, literals, t, found)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            // `{ required: true } | { default: unknown }`
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u))
                if matches!(ty, Ty::Obj(_)) && u.types.iter().all(|t| matches!(strip_ts(t), ast::TsType::TsTypeLit(_))) =>
            {
                for t in &u.types {
                    if self.extends(ty, literals, t, found)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            ast::TsType::TsArrayType(a) => return elem(&a.elem_type, found),
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => return self.extends(ty, literals, &o.type_ann, found),
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) => {
                let Ty::Fn(i) = ty else { return Ok(false) };
                let sig = self.sig_of(i);
                for (i, p) in f.params.iter().enumerate() {
                    let (t, rest) = match p {
                        ast::TsFnParam::Ident(p) => (&p.type_ann, false),
                        ast::TsFnParam::Rest(r) => (&r.type_ann, true),
                        _ => return self.err(f.span, "this type is not supported yet"),
                    };
                    let Some(t) = t else { continue };
                    if rest {
                        if infers(&t.type_ann) {
                            // `(f: F, ...options: any[]) => F` leaves an `any[]`.
                            let left = &sig.params[i.min(sig.params.len())..];
                            let all = match left.split_last() {
                                Some((last, [])) if sig.rest => *last,
                                Some((Ty::Arr(k), before)) if sig.rest && !self.in_javascript => {
                                    let types = before.iter().copied().chain([self.elem(*k)]).collect();
                                    self.array(self.union_of(types))
                                }
                                _ => self.tuple_of(f.span, left)?,
                            };
                            if !self.extends(all, &[], &t.type_ann, found)? {
                                return Ok(false);
                            }
                        }
                        break;
                    }
                    if let Some(p) = sig.params.get(i) {
                        if infers(&t.type_ann) && !self.part_extends(*p, &t.type_ann, found)? {
                            return Ok(false);
                        }
                    }
                }
                // `(x: unknown) => x is infer T`
                if let ast::TsType::TsTypePredicate(p) = &*f.type_ann.type_ann {
                    if let Some(t) = p.type_ann.as_ref().filter(|t| infers(&t.type_ann)) {
                        return sig.tells.map_or(Ok(false), |of| self.extends(of, &[], &t.type_ann, found));
                    }
                }
                return self.part_extends(sig.ret, &f.type_ann.type_ann, found);
            }
            ast::TsType::TsTupleType(p) if infers(want) => {
                let Ty::Obj(c) = ty else { return Ok(false) };
                if !self.is_tuple(c) {
                    return Ok(false);
                }
                let fields = self.classes[c].fields.clone();
                // `[infer H, ...infer T]`, `[...any, infer L]`
                if let Some(at) = p.elem_types.iter().position(|e| matches!(&*e.ty, ast::TsType::TsRestType(_))) {
                    let after = p.elem_types.len() - at - 1;
                    let Some(end) = fields.len().checked_sub(after).filter(|end| *end >= at) else { return Ok(false) };
                    let ast::TsType::TsRestType(r) = &*p.elem_types[at].ty else { unreachable!("found above") };
                    let any = matches!(strip_ts(&r.type_ann), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
                    let rest: Vec<Ty> = fields[at..end].iter().map(|f| f.1).collect();
                    if !any && !self.extends(self.tuple_of(p.span, &rest)?, &[], &r.type_ann, found)? {
                        return Ok(false);
                    }
                    let ends = p.elem_types[..at].iter().zip(&fields[..at]).chain(p.elem_types[at + 1..].iter().zip(&fields[end..]));
                    for (e, f) in ends {
                        if !self.extends(f.1, &[], &e.ty, found)? {
                            return Ok(false);
                        }
                    }
                    return Ok(true);
                }
                if fields.len() != p.elem_types.len() {
                    return Ok(false);
                }
                for (e, f) in p.elem_types.iter().zip(fields) {
                    if !self.extends(f.1, &[], &e.ty, found)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            ast::TsType::TsTypeLit(l) if infers(want) => {
                let Ty::Obj(c) = ty else { return Ok(false) };
                let all = self.members_of(c, l.span)?;
                for m in &l.members {
                    let (key, optional, t) = match m {
                        ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { key, optional, type_ann: Some(t), .. }) => (key, *optional, Cow::Borrowed(&*t.type_ann)),
                        // `run(x: infer I): infer O`
                        ast::TsTypeElement::TsMethodSignature(ast::TsMethodSignature { span, key, optional, params, type_ann: Some(t), type_params: None, .. }) => {
                            let f = ast::TsFnType { span: *span, params: params.clone(), type_params: None, type_ann: t.clone() };
                            (key, *optional, Cow::Owned(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f))))
                        }
                        _ => return self.err(l.span, "this type is not supported yet"),
                    };
                    let ast::Expr::Ident(i) = &**key else { return self.err(l.span, "this type is not supported yet") };
                    match all.iter().find(|m| *m.name == *i.sym) {
                        Some(m) if self.extends(m.ty, &m.literals, &t, found)? => {}
                        // `{ x: infer T }` of a class with a `get x(): T`.
                        None if self.classes[c].methods.contains_key(&format!("get.{}", i.sym)) => {
                            let got = self.classes[c].methods[&format!("get.{}", i.sym)].0.ret;
                            if !self.extends(got, &[], &t, found)? {
                                return Ok(false);
                            }
                        }
                        None if optional => {}
                        // `{ toJSON(): infer R }` of a class with that method.
                        None => {
                            let Some((sig, _)) = self.classes[c].methods.get(&*i.sym) else { return Ok(false) };
                            let mut sig = sig.clone();
                            // The one of a date without a time is `null`, which
                            // its type does not say.
                            if self.classes[c].name == "Date" && &*i.sym == "toJSON" {
                                sig.ret = Ty::Str;
                            }
                            if !self.extends(self.fn_type(sig), &[], &t, found)? {
                                return Ok(false);
                            }
                        }
                        _ => return Ok(false),
                    }
                }
                return Ok(true);
            }
            _ => {}
        }
        if let Some((name, args)) = named(want) {
            match (name, args) {
                ("Array" | "ReadonlyArray", [e]) => return elem(e, found),
                ("Function", []) => return Ok(matches!(ty, Ty::Fn(_))),
                (_, args) if !args.is_empty() && infers(want) => {
                    let given = match ty {
                        // Or one that a class extends.
                        Ty::Obj(c) => std::iter::successors(Some(c), |c| self.classes[*c].parent)
                            .find_map(|c| self.classes[c].generic.clone().filter(|(g, given)| g == name && given.len() == args.len())),
                        _ => None,
                    };
                    let Some((_, given)) = given else {
                        let Some(body) = self.written_out(name, args) else { return Ok(false) };
                        // One that names itself has no end.
                        if self.type_env.borrow().len() > 50 {
                            return Ok(false);
                        }
                        return self.with_types(self.env(), HashMap::new(), || self.extends(ty, literals, &body, found));
                    };
                    for (a, t) in args.iter().zip(given) {
                        if !self.extends(t, &[], a, found)? {
                            return Ok(false);
                        }
                    }
                    return Ok(true);
                }
                _ => {}
            }
        }
        let names = self.literals(want, 0);
        if !names.is_empty() {
            return Ok(!literals.is_empty() && literals.iter().all(|l| names.contains(l)));
        }
        if is_never(want) {
            return Ok(ty == Ty::Void);
        }
        let want = self.ty(want)?;
        Ok(self.is_unknown(want) || match (want, ty) {
            (Ty::Any, _) => matches!(ty, Ty::Any | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)),
            (_, Ty::Null) => want == Ty::Null || matches!(want, Ty::Union(u) if self.members(u).contains(&Ty::Null)),
            (Ty::Void, _) => matches!(ty, Ty::Void | Ty::Undef),
            (Ty::Obj(w), Ty::Obj(g)) if w != g && !self.may_extend(w, g)? => false,
            _ => self.assignable(want, ty),
        })
    }

    /// `Box<infer T>` of `type Box<T> = { v: T }` as `{ v: infer T }`.
    fn written_out(&self, name: &str, args: &[Box<ast::TsType>]) -> Option<ast::TsType> {
        let (params, mut body) = match (self.aliases.get(name), self.generic_objects.get(name)) {
            (Some(a), _) => (&a.type_params, (*a.type_ann).clone()),
            (None, Some(o)) if o.extends.is_empty() && o.members.iter().all(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(_) | ast::TsTypeElement::TsMethodSignature(_))) => {
                (o.type_params, ast::TsType::TsTypeLit(ast::TsTypeLit { span: Span::default(), members: o.members.to_vec() }))
            }
            _ => return None,
        };
        let given = args.iter().map(|a| Some(&**a)).chain(std::iter::repeat(None));
        let types = params.iter().flat_map(|p| &p.params).zip(given).filter_map(|(p, a)| Some((p.name.sym.to_string(), a.or(p.default.as_deref())?))).collect();
        body.visit_mut_with(&mut Put(types));
        Some(body)
    }

    /// Whether `s` is a `` `${string}:${infer A}` ``. As in TypeScript, each
    /// type takes as little as it can: up to where the next text is first, or
    /// one character if no text comes next.
    fn fits_template(&self, s: &str, t: &ast::TsTplLitType, found: &mut Found) -> R<bool> {
        let text = |q: &ast::TplElement| q.cooked.as_ref().map_or_else(|| q.raw.to_string(), |c| c.to_string_lossy().into_owned());
        let Some((first, rest)) = t.quasis.split_first() else { return Ok(false) };
        let Some(mut s) = s.strip_prefix(&*text(first)) else { return Ok(false) };
        for (i, (part, q)) in t.types.iter().zip(rest).enumerate() {
            let next = text(q);
            let end = if i + 1 == rest.len() {
                s.len().checked_sub(next.len()).filter(|_| s.ends_with(&*next))
            } else if next.is_empty() {
                s.chars().next().map(char::len_utf8)
            } else {
                s.find(&*next)
            };
            let Some(end) = end else { return Ok(false) };
            if !self.fits_part(&s[..end], part, found)? {
                return Ok(false);
            }
            s = &s[end + next.len()..];
        }
        Ok(s.is_empty())
    }

    fn fits_part(&self, s: &str, part: &ast::TsType, found: &mut Found) -> R<bool> {
        let number = || s.parse::<f64>().ok().filter(|n| n.is_finite() && n.to_string() == s);
        let part = strip_ts(part);
        if let ast::TsType::TsInferType(i) = part {
            return match i.type_param.constraint.as_deref().map(|c| self.ty(c)).transpose()? {
                // `${infer N extends number}`
                Some(Ty::Num) => match number() {
                    Some(n) => self.extends(Ty::Num, &[format!("n{n}")], part, found),
                    None => Ok(false),
                },
                Some(_) if !self.fits_part(s, i.type_param.constraint.as_deref().expect("it has one"), found)? => Ok(false),
                _ => self.extends(Ty::Str, &[format!("s{s}")], part, found),
            };
        }
        let names = self.literals(part, 0);
        if !names.is_empty() {
            return Ok(names.iter().any(|n| n[1..] == *s));
        }
        Ok(match self.ty(part)? {
            Ty::Num => number().is_some(),
            Ty::Bool => matches!(s, "true" | "false"),
            _ => true,
        })
    }

    /// Whether object type `g` has the members of `w`, by their names and
    /// literals. While types are declared, `assignable` sees no fields yet.
    fn may_extend(&self, w: usize, g: usize) -> R<bool> {
        if [w, g].iter().any(|c| self.classes[*c].object.is_none() || self.record_value(Ty::Obj(*c)).is_some()) {
            return Ok(true);
        }
        let got = self.members_of(g, Span::default())?;
        Ok(self.members_of(w, Span::default())?.iter().all(|m| match got.iter().find(|o| o.name == m.name) {
            Some(o) => m.literals.is_empty() || !o.literals.is_empty() && o.literals.iter().all(|l| m.literals.contains(l)),
            // `{ default: unknown }` needs the field, whatever it holds.
            None => self.takes_undefined(m.ty) && !self.always_there(w, &m.name),
        }) && !self.members_of(w, Span::default())?.iter().any(|m| self.is_unknown(m.ty) && self.always_there(w, &m.name) && got.iter().any(|o| o.name == m.name && self.takes_undefined(o.ty) && !self.is_unknown(o.ty) && !self.always_there(g, &m.name))))
    }

    /// The tuple type `[A, B]`.
    pub(super) fn tuple_of(&self, span: Span, types: &[Ty]) -> R<Ty> {
        if types.is_empty() {
            // `[]` is an array with nothing in it.
            return Ok(self.array(self.unknown()));
        }
        let of = |(i, t): (usize, &Ty)| Member { name: i.to_string(), ty: if *t == Ty::Int { Ty::Num } else { *t }, literals: Vec::new(), strings: Vec::new(), given: false };
        self.tuple_shape(span, types.iter().enumerate().map(of).collect())
    }

    /// The parameters of `typeof f` for a function that is declared, whose
    /// result need not be known.
    fn declared_params(&self, t: &ast::TsType) -> R<Option<Vec<Ty>>> {
        let ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(f)), .. }) = strip_ts(t) else { return Ok(None) };
        let Some(d) = self.decls.get(&*f.sym).filter(|d| !self.in_javascript && d.type_params.is_none() && !d.params.iter().any(|p| matches!(p.pat, ast::Pat::Rest(_)))) else { return Ok(None) };
        d.params.iter().map(|p| Ok(self.binding(&p.pat)?.1)).collect()
    }

    /// `Exclude`, `Extract`, `Parameters`, `ConstructorParameters` and
    /// `InstanceType`; `None` for others.
    /// The function in a type such as `{ (x: number): number; label: string }`.
    pub(super) fn called(&self, ty: Ty) -> Ty {
        let Ty::Obj(c) = ty else { return ty };
        let class = &self.classes[c];
        let own = if class.object.is_some() {
            self.object_members(c, swc_common::DUMMY_SP).ok()
        } else if class.name.ends_with(super::static_values::WHOLE) {
            self.class_members(c, swc_common::DUMMY_SP).ok()
        } else {
            None
        };
        own.and_then(|m| m.into_iter().find(|m| m.name == super::objects::CALL)).map_or(ty, |m| m.ty)
    }

    pub(super) fn picked_type(&self, span: Span, name: &str, args: &[Box<ast::TsType>]) -> R<Option<Ty>> {
        Ok(Some(match (name, args) {
            ("Exclude" | "Extract", [t, u]) => {
                let ty = self.ty(t)?;
                let parts = match ty {
                    // Which strings it can be does not change what it is.
                    _ if !self.literals(t, 0).is_empty() => return Ok(Some(ty)),
                    Ty::Union(u) => self.members(u),
                    t => vec![t],
                };
                let mut out = Vec::new();
                for p in parts {
                    if self.extends(p, &[], u, &mut Found::default())? == (name == "Extract") {
                        out.push(p);
                    }
                }
                if out.is_empty() { Ty::Void } else { self.union_of(out) }
            }
            ("Parameters", [t]) if self.declared_params(t)?.is_some() => {
                let params = self.declared_params(t)?.expect("just checked");
                self.tuple_of(span, &params)?
            }
            ("ConstructorParameters", [t]) => match strip_ts(t) {
                ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(c)), .. }) => {
                    let mut at = Some(self.class_named(c, None)?);
                    let make = |k: usize| self.classes[k].decl.body.iter().find_map(|m| if let ast::ClassMember::Constructor(m) = m { m.body.is_some().then_some(m) } else { None });
                    while let Some(k) = at.filter(|k| make(*k).is_none()) {
                        at = self.classes[k].parent;
                    }
                    let mut params = Vec::new();
                    for p in at.and_then(make).iter().flat_map(|m| &m.params) {
                        match p {
                            ast::ParamOrTsParamProp::Param(p) if !matches!(p.pat, ast::Pat::Rest(_)) => params.push(self.binding(&p.pat)?.1),
                            _ => return self.err(span, "`ConstructorParameters` of this class is not supported yet"),
                        }
                    }
                    match params.into_iter().collect::<Option<Vec<Ty>>>() {
                        Some(all) => self.tuple_of(span, &all)?,
                        None => return self.err(span, "`ConstructorParameters` needs types for the parameters"),
                    }
                }
                t => match self.called(self.ty(t)?) {
                    Ty::Fn(f) if !self.sig_of(f).rest => self.tuple_of(span, &self.sig_of(f).params)?,
                    t => return self.err(span, format!("{} is not a class", self.tn(t))),
                },
            },
            ("Parameters", [t]) => match self.called(self.ty(t)?) {
                Ty::Fn(f) => {
                    let sig = self.sig_of(f);
                    match (sig.rest, &sig.params[..]) {
                        (true, [all]) => *all,
                        (true, _) => return self.err(span, "`Parameters` of a function with `...` is not supported yet"),
                        (_, all) => self.tuple_of(span, all)?,
                    }
                }
                t => return self.err(span, format!("{} is not a function", self.tn(t))),
            },
            ("InstanceType", [t]) => match strip_ts(t) {
                ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(c)), .. }) => Ty::Obj(self.class_named(c, None)?),
                t => match self.called(self.ty(t)?) {
                    Ty::Fn(f) => self.sig_of(f).ret,
                    t => return self.err(span, format!("{} is not a class", self.tn(t))),
                },
            },
            // The type of a function does not keep that of its `this`.
            ("ThisParameterType", [_]) => self.unknown(),
            ("OmitThisParameter", [t]) => self.ty(t)?,
            (_, [_]) if cased(name, "").is_some() => Ty::Str,
            _ => return Ok(None),
        }))
    }
}
