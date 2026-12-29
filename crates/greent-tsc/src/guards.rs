//! Functions that tell a type: `function isCat(a: Animal): a is Cat`,
//! `function assert(x: unknown): asserts x`, and `xs.filter((x) => x !== null)`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use swc_common::{BytePos, EqIgnoreSpan, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{strip, Compiler, Func, R, Ty};

/// `return !!(v && v instanceof C)` for `return v && v instanceof C` in a
/// function that tells a type: `v` can be an `any` that is `undefined`, and
/// only whether the result is true counts.
#[derive(Default)]
pub(super) struct Truths(bool);

impl Truths {
    fn tells(t: &Option<Box<ast::TsTypeAnn>>) -> bool {
        matches!(t.as_ref().map(|t| &*t.type_ann), Some(ast::TsType::TsTypePredicate(p)) if !p.asserts)
    }

    /// Whether `e` can only be a boolean, whatever is in it.
    fn boolean(e: &ast::Expr) -> bool {
        use ast::BinaryOp as B;
        match strip(e) {
            ast::Expr::Lit(ast::Lit::Bool(_)) => true,
            ast::Expr::Unary(u) => u.op == ast::UnaryOp::Bang,
            ast::Expr::Bin(b) => match b.op {
                B::LogicalAnd | B::LogicalOr => Self::boolean(&b.left) && Self::boolean(&b.right),
                op => matches!(op, B::EqEq | B::NotEq | B::EqEqEq | B::NotEqEq | B::Lt | B::LtEq | B::Gt | B::GtEq | B::In | B::InstanceOf),
            },
            _ => false,
        }
    }

    fn value(e: &mut Box<ast::Expr>) {
        if !matches!(strip(e), ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr)) || Self::boolean(e) {
            return;
        }
        let span = e.span();
        for _ in 0..2 {
            let arg = std::mem::replace(e, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
            **e = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg });
        }
    }
}

impl VisitMut for Truths {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = std::mem::replace(&mut self.0, Self::tells(&f.return_type));
        f.visit_mut_children_with(self);
        self.0 = before;
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let before = std::mem::replace(&mut self.0, Self::tells(&a.return_type));
        a.visit_mut_children_with(self);
        if let (true, ast::ArrowFunctionBody::Expr(e)) = (self.0, &mut *a.body) {
            Self::value(e);
        }
        self.0 = before;
    }
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.visit_mut_children_with(self);
        if let (true, Some(e)) = (self.0, &mut r.arg) {
            Self::value(e);
        }
    }
}

/// A function that tells a type, as it is written.
struct Written {
    says: ast::TsTypePredicate,
    /// The names and types of its parameters.
    params: Vec<Option<(String, Option<ast::TsType>)>>,
    type_params: Option<Box<ast::TsTypeParamDecl>>,
}

#[derive(Clone)]
enum Source {
    Written(Rc<Written>),
    /// `Guard<string>`, a name for the type of one.
    Named(Rc<ast::TsTypeRef>),
}

/// A guard, and what the type parameters around it are.
struct Guard {
    of: Rc<Written>,
    env: Option<HashMap<String, Ty>>,
}

fn param(p: &ast::Pat) -> Option<(String, Option<ast::TsType>)> {
    let p = if let ast::Pat::Assign(a) = p { &*a.left } else { p };
    p.as_ident().map(|b| (b.id.sym.to_string(), b.type_ann.as_ref().map(|t| (*t.type_ann).clone())))
}

fn type_param(p: &ast::TsFnParam) -> Option<(String, Option<ast::TsType>)> {
    if let ast::TsFnParam::Ident(b) = p { Some((b.id.sym.to_string(), b.type_ann.as_ref().map(|t| (*t.type_ann).clone()))) } else { None }
}

impl Source {
    fn of(ret: Option<&ast::TsTypeAnn>, type_params: &Option<Box<ast::TsTypeParamDecl>>, params: impl FnOnce() -> Vec<Option<(String, Option<ast::TsType>)>>) -> Option<Self> {
        let ast::TsType::TsTypePredicate(says) = &*ret?.type_ann else { return None };
        Some(Source::Written(Rc::new(Written { says: says.clone(), params: params(), type_params: type_params.clone() })))
    }

    fn function(f: &ast::Function) -> Option<Self> {
        Self::of(f.return_type.as_deref(), &f.type_params, || f.params.iter().map(|p| param(&p.pat)).collect())
    }

    fn method(m: &ast::TsMethodSignature) -> Option<Self> {
        Self::of(m.type_ann.as_deref(), &m.type_params, || m.params.iter().map(type_param).collect())
    }

    fn value(e: &ast::Expr) -> Option<Self> {
        match strip(e) {
            ast::Expr::Arrow(a) => Self::of(a.return_type.as_deref(), &a.type_params, || a.params.iter().map(param).collect()),
            ast::Expr::Fn(f) => Self::function(&f.function),
            _ => None,
        }
    }

    fn ty(t: &ast::TsType) -> Option<Self> {
        match super::strip_ts(t) {
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) => Self::of(Some(&f.type_ann), &f.type_params, || f.params.iter().map(type_param).collect()),
            ast::TsType::TsTypeRef(r) if r.type_name.is_ident() => Some(Source::Named(Rc::new(r.clone()))),
            _ => None,
        }
    }

    /// The function in `name: T = e`, if it can be a guard.
    fn declared(ann: Option<&ast::TsTypeAnn>, e: Option<&ast::Expr>) -> Option<Self> {
        e.and_then(Self::value).or_else(|| Self::ty(&ann?.type_ann))
    }

    fn member(m: &ast::TsTypeElement) -> Option<(&str, Self)> {
        match m {
            ast::TsTypeElement::TsPropertySignature(p) => Some((&p.key.as_ident()?.sym, Self::ty(&p.type_ann.as_ref()?.type_ann)?)),
            ast::TsTypeElement::TsMethodSignature(m) => Some((&m.key.as_ident()?.sym, Self::method(m)?)),
            _ => None,
        }
    }

    fn class_member(m: &ast::ClassMember) -> Option<(&str, Self)> {
        match m {
            ast::ClassMember::Method(m) => Some((&m.key.as_ident()?.sym, Self::function(&m.function)?)),
            ast::ClassMember::ClassProp(p) => Some((&p.key.as_ident()?.sym, Self::declared(p.type_ann.as_deref(), p.value.as_deref())?)),
            _ => None,
        }
    }

    /// Whether the other says the same of the same parameter.
    fn same(&self, other: &Self) -> bool {
        let (Source::Written(a), Source::Written(b)) = (self, other) else { return false };
        a.at() == b.at() && a.says.type_ann.eq_ignore_span(&b.says.type_ann)
    }
}

impl Written {
    /// Which parameter it tells about.
    fn at(&self) -> Option<usize> {
        let ast::TsThisTypeOrIdent::Ident(name) = &self.says.param_name else { return None };
        self.params.iter().position(|p| p.as_ref().is_some_and(|p| *p.0 == *name.sym))
    }
}

/// The guards of a program that are not functions at the top.
#[derive(Default)]
pub(super) struct Guards {
    /// By name, what each variable with it holds, and the code that sees it.
    names: HashMap<String, Vec<(Span, Option<Source>)>>,
    /// By name, the members, if all say the same.
    members: HashMap<String, Option<Source>>,
    /// The types that are guards, by name.
    types: HashSet<String>,
    /// Whether the program asks what a function tells, with a conditional
    /// type such as `F extends Guard<infer T> ? T : never`.
    asked: bool,
    around: Vec<Span>,
    /// `const isText = isText_;`: the names, and the code that sees the first.
    others: Vec<(String, String, Span)>,
}

/// `const isText: typeof isText_ = isText_;` without the type, which says
/// nothing.
pub(super) fn other_names(m: &mut ast::Module) {
    struct Names;
    impl swc_ecma_visit::VisitMut for Names {
        fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
            swc_ecma_visit::VisitMutWith::visit_mut_children_with(d, self);
            let (ast::Pat::Ident(b), Some(ast::Expr::Ident(of))) = (&mut d.name, d.init.as_deref()) else { return };
            let itself = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(n)), type_args: None, .. }) if n.sym == of.sym);
            if b.type_ann.as_ref().is_some_and(|t| itself(&t.type_ann)) {
                b.type_ann = None;
            }
        }
    }
    swc_ecma_visit::VisitMutWith::visit_mut_with(m, &mut Names);
}

impl Guards {
    pub(super) fn of(module: &ast::Module) -> Self {
        let mut all = Guards { around: vec![Span::new(BytePos(0), BytePos(u32::MAX))], ..Default::default() };
        // A name for a name of a guard is found the next time.
        for _ in 0..2 {
            for i in &module.body {
                if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(t))) = i {
                    if Source::ty(&t.type_ann).is_some_and(|s| all.is_guard(&s)) {
                        all.types.insert(t.id.sym.to_string());
                    }
                }
            }
        }
        module.visit_with(&mut all);
        for (name, of, span) in std::mem::take(&mut all.others) {
            let Some(s) = all.named(&of, span).cloned() else { continue };
            // The last says what it holds: nothing was known of it.
            if let Some(known) = all.names.get_mut(&name).and_then(|n| n.iter_mut().rev().find(|n| n.0 == span)) {
                known.1.get_or_insert(s);
            }
        }
        let mut asks = Asks(&all.types, false);
        module.visit_with(&mut asks);
        all.asked = asks.1;
        all.names.retain(|_, all| all.iter().any(|s| s.1.is_some()));
        all
    }

    fn is_guard(&self, s: &Source) -> bool {
        match s {
            Source::Written(_) => true,
            Source::Named(r) => r.type_name.as_ident().is_some_and(|n| self.types.contains(&*n.sym)),
        }
    }

    /// What the `name` that `at` sees holds.
    fn named(&self, name: &str, at: Span) -> Option<&Source> {
        let sees = self.names.get(name)?.iter().filter(|(s, _)| s.lo <= at.lo && at.hi <= s.hi);
        sees.min_by_key(|(s, _)| s.hi.0 - s.lo.0)?.1.as_ref()
    }

    fn name(&mut self, name: &str, s: Option<Source>) {
        let s = s.filter(|s| self.is_guard(s));
        let around = *self.around.last().expect("the program is around");
        self.names.entry(name.into()).or_default().push((around, s));
    }

    fn member(&mut self, name: &str, s: Source) {
        if !self.is_guard(&s) {
            return;
        }
        match self.members.get_mut(name) {
            None => _ = self.members.insert(name.into(), Some(s)),
            Some(known) => {
                if !known.as_ref().is_some_and(|k| k.same(&s)) {
                    *known = None;
                }
            }
        }
    }

    fn within(&mut self, span: Span, f: impl FnOnce(&mut Self)) {
        // What is made from other code has no place of its own.
        let span = if span.is_dummy() { *self.around.last().expect("the program is around") } else { span };
        self.around.push(span);
        f(self);
        self.around.pop();
    }
}

/// Whether a conditional type asks what a guard tells.
struct Asks<'g>(&'g HashSet<String>, bool);

impl Visit for Asks<'_> {
    fn visit_ts_conditional_type(&mut self, t: &ast::TsConditionalType) {
        struct Names<'g>(&'g HashSet<String>, bool, bool);
        impl Visit for Names<'_> {
            fn visit_ts_type_predicate(&mut self, p: &ast::TsTypePredicate) {
                self.1 = true;
                p.visit_children_with(self);
            }
            fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
                self.1 |= r.type_name.as_ident().is_some_and(|n| self.0.contains(&*n.sym));
                r.visit_children_with(self);
            }
            fn visit_ts_infer_type(&mut self, _: &ast::TsInferType) {
                self.2 = true;
            }
        }
        let mut names = Names(self.0, false, false);
        t.extends_type.visit_with(&mut names);
        self.1 |= names.1 && names.2;
        t.visit_children_with(self);
    }
}

impl Visit for Guards {
    fn visit_function(&mut self, f: &ast::Function) {
        self.within(f.span, |s| f.visit_children_with(s));
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.within(a.span, |s| a.visit_children_with(s));
    }
    fn visit_constructor(&mut self, c: &ast::Constructor) {
        self.within(c.span, |s| c.visit_children_with(s));
    }
    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        self.within(b.span, |s| b.visit_children_with(s));
    }
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        self.within(f.span, |s| f.visit_children_with(s));
    }
    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        self.within(f.span, |s| f.visit_children_with(s));
    }
    // The names in types are of no variables.
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
    fn visit_ts_type_ann(&mut self, _: &ast::TsTypeAnn) {}
    fn visit_ts_type_alias_decl(&mut self, t: &ast::TsTypeAliasDecl) {
        if let ast::TsType::TsTypeLit(l) = &*t.type_ann {
            l.members.iter().filter_map(Source::member).for_each(|(n, s)| self.member(n, s));
        }
    }
    fn visit_ts_interface_decl(&mut self, i: &ast::TsInterfaceDecl) {
        i.body.body.iter().filter_map(Source::member).for_each(|(n, s)| self.member(n, s));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        c.body.iter().filter_map(Source::class_member).for_each(|(n, s)| self.member(n, s));
        c.visit_children_with(self);
    }
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        for p in &o.props {
            let found = match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(k) => k.key.as_ident().zip(Source::value(&k.value)),
                    ast::Prop::Method(m) => m.key.as_ident().zip(Source::function(&m.function)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((name, s)) = found {
                self.member(&name.sym, s);
            }
        }
        o.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.name(&f.ident.sym, Source::function(&f.function));
        f.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        match &d.name {
            ast::Pat::Ident(b) => {
                self.name(&b.id.sym, Source::declared(b.type_ann.as_deref(), d.init.as_deref()));
                if let Some(ast::Expr::Ident(of)) = d.init.as_deref() {
                    self.others.push((b.id.sym.to_string(), of.sym.to_string(), *self.around.last().expect("the program is around")));
                }
            }
            p => p.visit_with(self),
        }
        d.init.visit_with(self);
    }
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.name(&b.id.sym, Source::declared(b.type_ann.as_deref(), None));
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.name(&p.key.id.sym, None);
        p.visit_children_with(self);
    }
}

impl<'a> Compiler<'a> {
    /// `T` of the result `x is T`, where `first` is the name of the first
    /// parameter, for `Sig::tells`.
    pub(super) fn tells_of(&self, ret: &ast::TsType, first: Option<&str>) -> R<Option<Ty>> {
        let ast::TsType::TsTypePredicate(p) = ret else { return Ok(None) };
        let named = matches!(&p.param_name, ast::TsThisTypeOrIdent::Ident(i) if first == Some(&*i.sym));
        match &p.type_ann {
            Some(t) if self.guards.asked && named && !p.asserts && !self.in_javascript => self.ty(&t.type_ann).map(Some),
            _ => Ok(None),
        }
    }

    /// The argument that the call `c` tells about, and the guard that it calls.
    fn told_by<'c>(&self, func: &Func, c: &'c ast::CallExpr) -> Option<(&'c ast::Expr, Guard)> {
        let ast::Callee::Expr(callee) = &c.callee else { return None };
        let (guard, this) = match strip(callee) {
            ast::Expr::Ident(i) => {
                let f = if func.binding(&i.sym).is_none() || i.sym.contains('%') { self.decls.get(&*i.sym) } else { None };
                let of = match f {
                    Some(f) => Source::function(f)?,
                    None => self.guards.named(&i.sym, c.span)?.clone(),
                };
                (self.guard_from(&of)?, None)
            }
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => (self.member_guard(func, obj, &p.sym)?, Some(&**obj)),
            _ => return None,
        };
        // `isRound(): this is Round`
        if let ast::TsThisTypeOrIdent::TsThisType(_) = &guard.of.says.param_name {
            return this.map(|t| (t, guard));
        }
        let arg = c.args.get(guard.of.at()?).filter(|_| c.args.iter().all(|a| a.spread.is_none()))?;
        Some((&arg.expr, guard))
    }

    /// The guard that `s` is: also `is: Guard<T>` for a `type Guard<T> = (x:
    /// unknown) => x is T`.
    fn guard_from(&self, s: &Source) -> Option<Guard> {
        let r = match s {
            Source::Written(of) => return Some(Guard { of: of.clone(), env: None }),
            Source::Named(r) => r,
        };
        let alias = *self.aliases.get(&*r.type_name.as_ident()?.sym)?;
        let mut env = HashMap::new();
        for (i, p) in alias.type_params.iter().flat_map(|a| &a.params).enumerate() {
            let given = r.type_params.as_ref().and_then(|a| a.params.get(i)).or(p.default.as_ref())?;
            env.insert(p.name.sym.to_string(), self.ty(given).ok()?);
        }
        self.with_types(env.clone(), HashMap::new(), || {
            let mut guard = self.guard_from(&Source::ty(&alias.type_ann)?)?;
            guard.env.get_or_insert(env);
            Some(guard)
        })
    }

    /// The guard `name` of `obj`.
    fn member_guard(&self, func: &Func, obj: &ast::Expr, name: &str) -> Option<Guard> {
        let any = self.guards.members.get(name)?;
        let mut at = match strip(obj) {
            ast::Expr::This(_) => func.this,
            _ => match self.path(func, obj).map(|(k, t)| func.narrowed(&k).unwrap_or(t)) {
                Some(Ty::Obj(c)) => Some(c),
                _ => None,
            },
        };
        while let Some(c) = at {
            let k = &self.classes[c];
            let own = match &k.object {
                None => k.decl.body.iter().filter_map(Source::class_member).find(|m| m.0 == name),
                Some(super::objects::Object::Decl(d)) => d.members.iter().filter_map(Source::member).find(|m| m.0 == name),
                Some(super::objects::Object::Shape(_)) => None,
            };
            if let Some((_, s)) = own {
                let mut guard = self.with_types(k.env.clone(), HashMap::new(), || self.guard_from(&s))?;
                guard.env.get_or_insert_with(|| k.env.clone());
                return Some(guard);
            }
            at = k.parent;
        }
        // An object without a declared type: if all members of this name say
        // the same.
        self.guard_from(any.as_ref()?)
    }

    /// What the function `e`, a guard, tells of its argument.
    pub(super) fn tells(&mut self, func: &mut Func, e: &ast::Expr) -> Option<Ty> {
        if let Some(t) = self.tells_as_written(func, e) {
            return Some(t);
        }
        if !self.guards.asked {
            return None;
        }
        match self.type_aside(func, e) {
            Ok(Ty::Fn(f)) => self.sig_of(f).tells,
            _ => None,
        }
    }

    fn tells_as_written(&mut self, func: &mut Func, e: &ast::Expr) -> Option<Ty> {
        let guard = match strip(e) {
            ast::Expr::Arrow(_) | ast::Expr::Fn(_) => self.guard_from(&Source::value(e)?)?,
            ast::Expr::Ident(i) => {
                let f = if func.binding(&i.sym).is_none() || i.sym.contains('%') { self.decls.get(&*i.sym).copied() } else { None };
                match f {
                    Some(f) => self.guard_from(&Source::function(f)?)?,
                    None => self.guard_from(&self.guards.named(&i.sym, i.span)?.clone())?,
                }
            }
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => self.member_guard(func, obj, &p.sym)?,
            // `listOf(isText)`, where `listOf` gives a `Guard<T[]>`.
            ast::Expr::Call(c) => {
                let ast::Callee::Expr(f) = &c.callee else { return None };
                let ast::Expr::Ident(name) = strip(f) else { return None };
                if func.binding(&name.sym).is_some() {
                    return None;
                }
                let f = self.generics.get(&*name.sym).or_else(|| self.decls.get(&*name.sym)).copied()?;
                let of = Source::ty(&f.return_type.as_ref()?.type_ann)?;
                let tps = Self::type_params(f);
                let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                for (i, p) in tps.iter().enumerate() {
                    match c.type_args.as_ref().and_then(|a| a.params.get(i)) {
                        Some(t) => _ = env.insert(p.clone(), self.ty(t).ok()?),
                        None => _ = env.remove(p),
                    }
                }
                for (p, a) in f.params.iter().zip(&c.args) {
                    if let Some(t) = super::ctors::annotation(&p.pat) {
                        self.infer_from(func, t, &a.expr, &tps, &mut env).ok()?;
                    }
                }
                self.with_types(env, HashMap::new(), || self.guard_from(&of))?
            }
            _ => return None,
        };
        if guard.of.type_params.is_some() || guard.of.says.asserts {
            return None;
        }
        let t = guard.of.says.type_ann.as_ref()?;
        match guard.env {
            Some(env) => self.with_types(env, HashMap::new(), || self.ty(&t.type_ann)),
            None => self.ty(&t.type_ann),
        }
        .ok()
    }

    /// What argument `e` says of `T`, where the parameter is a `(x: unknown)
    /// => x is T` or has a name for that type.
    pub(super) fn infer_told(&mut self, func: &mut Func, ts: &ast::TsType, e: &ast::Expr, tps: &[String], env: &mut HashMap<String, Ty>) {
        if self.in_javascript {
            return;
        }
        let Some(of) = Source::ty(ts).filter(|s| self.guards.is_guard(s)) else { return };
        let Some(ty) = self.tells(func, e) else { return };
        let says = |w: &Written| w.says.type_ann.as_ref().map(|t| (*t.type_ann).clone());
        let r = match of {
            Source::Written(w) => return says(&w).into_iter().for_each(|t| self.unify(&t, ty, tps, env)),
            Source::Named(r) => r,
        };
        // Of a `Guard<T[]>`, first what the `T` of `Guard` is.
        let Some(alias) = r.type_name.as_ident().and_then(|n| self.aliases.get(&*n.sym)).copied() else { return };
        let own = Self::type_param_names(&alias.type_params);
        let Some(Source::Written(w)) = Source::ty(&alias.type_ann) else { return };
        let mut found = HashMap::new();
        says(&w).into_iter().for_each(|t| self.unify(&t, ty, &own, &mut found));
        for (p, t) in own.iter().zip(r.type_params.iter().flat_map(|a| &a.params)) {
            if let Some(ty) = found.get(p) {
                self.unify(t, *ty, tps, env);
            }
        }
    }

    /// The type parameters of `f`, if the call `c` says all of them with
    /// parameters that are literals: `is(t, "word")`.
    fn by_literals(&self, f: &Guard, c: &ast::CallExpr) -> Option<(HashMap<String, Ty>, HashMap<String, Vec<String>>)> {
        let (mut env, mut literals) = (self.type_env.borrow().last().cloned().unwrap_or_default(), HashMap::new());
        for p in f.of.type_params.iter().flat_map(|t| &t.params) {
            let at = f.of.params.iter().position(|q| match q.as_ref().and_then(|q| q.1.as_ref()).map(super::strip_ts) {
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
        // `x is Iterable<any>` for an `Iterable<string>`
        let any_of = |w: Ty, m: Ty| match (w, m) {
            (Ty::Arr(w), Ty::Arr(_)) => self.is_unknown(self.elem(w)),
            (Ty::Obj(w), Ty::Obj(m)) => match (&self.classes[w].generic, &self.classes[m].generic) {
                (Some((a, args)), Some((b, _))) => a == b && args.iter().all(|t| self.is_unknown(*t)),
                _ => false,
            },
            _ => false,
        };
        // Arrays, strings, sets and maps are an `Iterable<any>` too.
        let iterates = |w: Ty, m: Ty| {
            let item = match m {
                Ty::Arr(k) => self.elem(k),
                Ty::Str => Ty::Str,
                m => return self.iteration(w).is_some_and(|(it, of)| !it && self.is_unknown(of)) && self.iterated(m).is_some(),
            };
            self.iteration(w).is_some_and(|(it, of)| !it && (self.is_unknown(of) || self.assignable(of, item)))
        };
        let is = |m: Ty| want.iter().any(|w| *w == m || !self.in_javascript && iterates(*w, m) || (m != Ty::Null && self.assignable(*w, m)) || !self.in_javascript && any_of(*w, m));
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

    /// The members of `now` for which the generic guard `f`, which says `t`,
    /// can be true, if `t` is an array or a generic object type.
    fn of_kind(&self, f: &Guard, t: &ast::TsType, now: Ty) -> Option<Vec<Ty>> {
        let (Ty::Union(u), false) = (now, self.in_javascript) else { return None };
        let own: Vec<_> = f.of.type_params.iter().flat_map(|p| &p.params).collect();
        let t = super::strip_ts(t);
        let name = super::generics::generic_name(t);
        if !t.is_ts_array_type() && name.is_none() {
            return None;
        }
        let env = own.iter().map(|p| (p.name.sym.to_string(), self.unknown())).collect();
        let want = self.with_types(env, HashMap::new(), || self.ty(t)).ok()?;
        let of = |c: usize| self.classes[c].generic.as_ref().map(|g| g.0.clone());
        let is = |m: &Ty| match (want, *m) {
            (Ty::Arr(_), Ty::Arr(_)) => true,
            // A string has a length and characters too.
            (Ty::Arr(_), Ty::Str | Ty::Lit(_)) => name.as_deref() == Some("ArrayLike"),
            // Arrays, sets and maps can be iterated.
            (Ty::Obj(_), m) if self.iteration(want).is_some_and(|i| !i.0) => matches!(m, Ty::Arr(_) | Ty::Str) || self.iterated(m).is_some(),
            (Ty::Obj(w), Ty::Obj(m)) => w == m || of(w).is_some() && of(w) == of(m),
            _ => false,
        };
        let found: Vec<Ty> = self.members(u).into_iter().filter(is).collect();
        (!found.is_empty()).then_some(found)
    }

    /// What the call `c` tells when it is true, or with `negate` when false.
    pub(super) fn guard_narrowing(&self, func: &Func, c: &ast::CallExpr, negate: bool, now: impl Fn(&ast::Expr) -> Option<(String, Ty)>) -> Option<(String, Ty)> {
        let Some((x, f)) = self.told_by(func, c) else {
            // `const isUser = object({ .. })`: its type tells.
            let (ast::Callee::Expr(callee), Some(x)) = (&c.callee, c.args.first().filter(|a| a.spread.is_none())) else { return None };
            let (key, ty) = self.path(func, callee)?;
            let Ty::Fn(f) = func.narrowed(&key).unwrap_or(ty) else { return None };
            let want = self.sig_of(f).tells?;
            let (key, ty) = now(&x.expr)?;
            return self.told(ty, want, negate).filter(|t| *t != ty).map(|t| (key, t));
        };
        let (key, ty) = now(x)?;
        let told = match &f.of.says.type_ann {
            // `t is Extract<Token, { kind: K }>` for a `kind: K` that is given
            // as a literal.
            Some(t) if self.by_literals(&f, c).is_some() => {
                let (env, literals) = self.by_literals(&f, c).expect("just seen");
                let want = self.with_types(env, literals, || self.ty(&t.type_ann)).ok()?;
                self.told(ty, want, negate)
            }
            // `x is Sub<T>` of a generic class: its instances, whatever `T` is.
            Some(t) if f.of.type_params.is_some() && !self.in_javascript && super::generics::generic_name(super::strip_ts(&t.type_ann)).is_some_and(|n| self.generic_classes.contains_key(n)) => {
                let t = super::strip_ts(&t.type_ann);
                let name = super::generics::generic_name(t).expect("just seen");
                let made = |c: usize| {
                    let mut at = Some(c);
                    while let Some(c) = at {
                        if matches!(&self.classes[c].generic, Some((g, _)) if g == name) {
                            return true;
                        }
                        at = self.classes[c].parent;
                    }
                    false
                };
                let is = |m: &Ty| matches!(m, Ty::Obj(c) if made(*c));
                let now = if let Ty::Union(u) = ty { self.members(u) } else { vec![ty] };
                let found: Vec<Ty> = now.iter().copied().filter(|m| is(m) != negate).collect();
                if !found.is_empty() {
                    Some(self.union_of(found))
                } else if negate {
                    None
                } else {
                    // A `T` of this function is taken for the `T` of the guard.
                    let known = self.env();
                    let env = f.of.type_params.iter().flat_map(|p| &p.params).map(|p| (p.name.sym.to_string(), known.get(&*p.name.sym).copied().unwrap_or_else(|| self.unknown()))).collect();
                    let want = self.with_types(env, HashMap::new(), || self.ty(t)).ok()?;
                    // A class can be in what is said to be a function.
                    let other = matches!(ty, Ty::Union(_)) && !now.iter().all(|m| m.nullish());
                    let fits = other || self.is_unknown(want) || now.contains(&Ty::Any) || now.iter().any(|m| self.is_unknown(*m) || self.assignable(*m, want));
                    if let (true, Ty::Obj(c)) = (fits, want) {
                        if self.has_siblings(c) {
                            // It can be one of those.
                            self.any_classes.2.set(true);
                        }
                    }
                    fits.then_some(want)
                }
            }
            // `x is ArrayLike<T>` and `x is AsyncIterable<T>`: the arrays, or
            // the instances of that type, whatever `T` is.
            Some(t) if f.of.type_params.is_some() && self.of_kind(&f, &t.type_ann, ty).is_some() => {
                let now = if let Ty::Union(u) = ty { self.members(u) } else { vec![ty] };
                let kind = self.of_kind(&f, &t.type_ann, ty)?;
                let found: Vec<Ty> = now.into_iter().filter(|m| kind.contains(m) != negate).collect();
                (!found.is_empty()).then(|| self.union_of(found))
            }
            // `x is T` for a `T | null`.
            _ if f.of.type_params.is_some() => {
                let Ty::Union(u) = ty else { return None };
                let left: Vec<Ty> = self.members(u).into_iter().filter(|m| m.nullish() == negate).collect();
                (!left.is_empty()).then(|| self.union_of(left))
            }
            Some(t) => {
                let want = match f.env {
                    Some(env) => self.with_types(env, HashMap::new(), || self.ty(&t.type_ann)),
                    None => self.ty(&t.type_ann),
                };
                let want = want.ok()?;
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
        let Some((x, guard)) = self.told_by(func, c).filter(|g| g.1.of.says.asserts) else { return };
        let all = match guard.of.says.type_ann {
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
            e @ (ast::Expr::Ident(_) | ast::Expr::Member(_)) => {
                let arg = ast::ExprOrSpread { spread: None, expr: Box::new(e.clone()) };
                let c = ast::CallExpr { span: e.span(), callee: ast::Callee::Expr(Box::new(f.clone())), args: vec![arg], ..Default::default() };
                self.guard_narrowing(func, &c, false, |_| Some((String::new(), elem))).map(|(_, t)| t)
            }
            _ => None,
        };
        Ok(told.filter(|t| *t != elem))
    }
}

/// `flag && (() => 1)`, where `flag` is a parameter whose type is only `true`
/// and `undefined`, or only `true` and `null`: `flag ? () => 1 : undefined`.
/// To the compiler `true` is a boolean, which would leave a `false`.
#[derive(Default)]
pub(super) struct OnlyTrue {
    /// The parameters, and whether they can be `null`.
    params: Vec<(String, Option<bool>)>,
}

impl OnlyTrue {
    /// Whether such a value is `null` where it is not `true`.
    fn kind(b: &ast::BindingIdent) -> Option<bool> {
        let t = super::strip_ts(&b.type_ann.as_ref()?.type_ann);
        let all: Vec<&ast::TsType> = match t {
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().map(|t| super::strip_ts(t)).collect(),
            t => vec![t],
        };
        let (mut yes, mut null, mut undefined) = (false, false, b.id.optional);
        for t in all {
            match t {
                ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Bool(b), .. }) if b.value => yes = true,
                ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNullKeyword => null = true,
                ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsUndefinedKeyword => undefined = true,
                _ => return None,
            }
        }
        (yes && null != undefined).then_some(null)
    }

    fn within(&mut self, params: Vec<&ast::Pat>, body: impl FnOnce(&mut Self)) {
        let before = self.params.len();
        for p in params {
            let mut names = Bound(Vec::new());
            p.visit_with(&mut names);
            let kind = if let ast::Pat::Ident(b) = p { Self::kind(b) } else { None };
            self.params.extend(names.0.into_iter().map(|n| (n, kind)));
        }
        body(self);
        self.params.truncate(before);
    }
}

/// The names that patterns bind.
struct Bound(Vec<String>);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.push(b.id.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.push(p.key.id.sym.to_string());
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

impl VisitMut for OnlyTrue {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let params = f.params.clone();
        self.within(params.iter().map(|p| &p.pat).collect(), |v| f.visit_mut_children_with(v));
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let params = a.params.clone();
        self.within(params.iter().collect(), |v| a.visit_mut_children_with(v));
    }
    // A variable of a block hides a parameter from there on.
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        let before = self.params.len();
        for s in &b.stmts {
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                let mut names = Bound(Vec::new());
                v.decls.iter().for_each(|d| d.name.visit_with(&mut names));
                self.params.extend(names.0.into_iter().map(|n| (n, None)));
            }
        }
        b.visit_mut_children_with(self);
        self.params.truncate(before);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = e else { return };
        let (ast::BinaryOp::LogicalAnd, ast::Expr::Ident(i)) = (b.op, strip(&b.left)) else { return };
        // As a condition it would narrow both sides.
        if !matches!(strip(&b.right), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_) | ast::Expr::New(_) | ast::Expr::Tpl(_) | ast::Expr::Lit(ast::Lit::Str(_))) {
            return;
        }
        let Some((_, Some(null))) = self.params.iter().rev().find(|(n, _)| *n == *i.sym) else { return };
        let span = b.span;
        let nothing = if *null { ast::Expr::Lit(ast::Lit::Null(ast::Null { span })) } else { super::records::ident("undefined", span) };
        *e = ast::Expr::Cond(ast::CondExpr { span, test: b.left.clone(), cons: b.right.clone(), alt: Box::new(nothing) });
    }
}
