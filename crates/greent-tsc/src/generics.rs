//! Generic functions and classes, made once per list of type arguments:
//! `id<number>` and `id<string>` are two functions, `Box<number>` and
//! `Box<string>` two classes. The type arguments are given, or inferred from
//! the arguments' types, closures last.
//!
//! Every class is declared before anything is compiled, so an instance of a
//! generic class that is first met later is kept for the next compile
//! (`Spec::class_instances`). Instances of generic methods are too: each is
//! one more method of its class, which subclasses inherit and override.

use std::collections::{BTreeSet, HashMap};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::objects::Object;
use super::{Compiler, Func, R, Sig, Ty};

const NEEDS_RETURN: &str = "the function needs a return type";

/// More instances of generic classes than this are taken for a class that
/// names ever larger instances of itself.
pub(super) const MAX_CLASS_INSTANCES: usize = 2000;

/// From this many on, types that are too deep are looked for.
const MANY: usize = 500;

/// How many levels type arguments have at most where those of a program would
/// have more and more (`Compiler::not_too_deep`).
const KEPT: usize = 2;

/// How many levels say that they are more and more.
const DEEP: usize = 5;

/// A type that means the same in every compile: `Ty` numbers arrays,
/// functions and unions in the order one compile meets them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum TyKey {
    Plain(&'static str),
    /// A string literal.
    Lit(String),
    Obj(String),
    Arr(Box<TyKey>),
    /// Parameters, whether the last is a rest parameter, and the result.
    Fn(Vec<TyKey>, bool, Box<TyKey>),
    /// A function whose first parameter is `this` (`Sig::this`).
    Given(Box<TyKey>),
    /// A function, and what it tells of its argument (`Sig::tells`).
    Tells(Box<TyKey>, Box<TyKey>),
    Union(Vec<TyKey>),
}

/// The generic declarations of a program, and the names in each.
#[derive(Default)]
struct Declared(Vec<(String, BTreeSet<String>, Span)>);

impl Declared {
    fn add<N: VisitWith<super::generic_members::Used>>(&mut self, name: &str, types: bool, span: Span, n: &N) {
        if types {
            let mut used = super::generic_members::Used::default();
            n.visit_with(&mut used);
            self.0.push((name.to_string(), used.0, span));
        }
    }
}

impl Visit for Declared {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.add(&f.ident.sym, f.function.type_params.is_some(), f.function.span, f);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(&c.ident.sym, c.class.type_params.is_some(), c.class.span, c);
        c.visit_children_with(self);
    }
    fn visit_ts_interface_decl(&mut self, i: &ast::TsInterfaceDecl) {
        self.add(&i.id.sym, i.type_params.is_some(), i.span, i);
    }
    fn visit_ts_type_alias_decl(&mut self, a: &ast::TsTypeAliasDecl) {
        self.add(&a.id.sym, a.type_params.is_some(), a.span, a);
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.add(&super::generic_members::type_of(a.span), a.type_params.is_some(), a.span, a);
        a.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.add(&super::generic_members::type_of(f.function.span), f.function.type_params.is_some(), f.function.span, f);
        f.visit_children_with(self);
    }
}

/// Adds the generic declarations of `module` that name one of `all`: the types
/// of both have to agree.
pub(super) fn with_users(module: &ast::Module, all: &mut BTreeSet<String>, library: &dyn Fn(Span) -> bool) {
    if all.is_empty() {
        return;
    }
    let mut declared = Declared::default();
    module.visit_with(&mut declared);
    declared.0.retain(|d| !library(d.2));
    loop {
        let before = all.len();
        for (name, used, _) in &declared.0 {
            if !all.contains(name) && used.iter().any(|u| all.contains(u)) {
                all.insert(name.clone());
            }
        }
        if all.len() == before {
            return;
        }
    }
}

/// What compiling an argument only to learn its type leaves behind, to be
/// put back afterwards.
pub(super) struct Snapshot {
    lifted: usize,
    closure_types: usize,
    fn_table: usize,
}

/// Whether `e` is `(x) => ({ .. })`, or a function whose last statement returns
/// such a literal.
fn gives_literal(e: &ast::Expr) -> bool {
    let ast::Expr::Arrow(a) = super::strip(e) else { return false };
    a.return_type.is_none()
        && match &*a.body {
            ast::ArrowFunctionBody::Expr(b) => is_literal(b),
            ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.last().is_some_and(ends_with_literal),
        }
}

/// Whether `e` is `() => []`.
fn gives_nothing_yet(e: &ast::Expr) -> bool {
    let ast::Expr::Arrow(a) = super::strip(e) else { return false };
    let given = match &*a.body {
        ast::ArrowFunctionBody::Expr(e) => Some(e),
        ast::ArrowFunctionBody::FunctionBody(b) => match &b.stmts[..] {
            [ast::Stmt::Return(r)] => r.arg.as_ref(),
            _ => None,
        },
    };
    a.return_type.is_none() && given.is_some_and(|e| matches!(super::strip(e), ast::Expr::Array(l) if l.elems.is_empty()))
}

/// Whether `s`, the last statement of a function, returns such a literal, also
/// in a `switch` or an `if`.
fn ends_with_literal(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Return(r) => r.arg.as_ref().is_some_and(|e| is_literal(e)),
        ast::Stmt::Block(b) => b.stmts.last().is_some_and(ends_with_literal),
        ast::Stmt::If(i) => ends_with_literal(&i.cons) || i.alt.as_ref().is_some_and(|s| ends_with_literal(s)),
        ast::Stmt::Switch(s) => s.cases.iter().any(|c| c.cons.last().is_some_and(ends_with_literal)),
        ast::Stmt::Try(t) => t.block.stmts.last().is_some_and(ends_with_literal),
        _ => false,
    }
}

fn is_literal(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Object(_) => true,
        ast::Expr::Cond(c) => is_literal(&c.cons) || is_literal(&c.alt),
        _ => false,
    }
}

/// `T`.
fn bare_name(t: &ast::TsType) -> Option<&str> {
    match super::strip_ts(t) {
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) => Some(&i.sym),
        _ => None,
    }
}

/// `Box` in `Box<T>`.
pub(super) fn generic_name(t: &ast::TsType) -> Option<&str> {
    match super::strip_ts(t) {
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(_), .. }) => Some(&i.sym),
        _ => None,
    }
}

/// The instances of generic functions that compiles have found. A new one is
/// no reason to compile again.
#[derive(Clone, Default)]
pub(super) struct Numbers(Vec<(String, Vec<TyKey>)>);

impl PartialEq for Numbers {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<'a> Compiler<'a> {
    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot { lifted: self.lifted.len(), closure_types: self.closure_types.len(), fn_table: self.fn_table.len() }
    }

    pub(super) fn restore(&mut self, s: Snapshot) {
        self.lifted.truncate(s.lifted);
        self.method_objects.retain(|_, m| m.1 <= s.lifted);
        self.closure_types.truncate(s.closure_types);
        self.fn_table.truncate(s.fn_table);
        self.given.retain(|&n| n < s.fn_table);
        self.bound.retain(|_, m| m.1 <= s.lifted);
        self.own_this.retain(|m| m.closure < s.closure_types);
    }

    /// Whether `name` here calls a generic function.
    pub(super) fn is_generic(&self, func: &Func, name: &str) -> bool {
        func.binding(name).is_none() && !self.globals.contains_key(name) && self.generics.contains_key(name)
    }

    pub(super) fn type_params(f: &ast::Function) -> Vec<String> {
        Self::type_param_names(&f.type_params)
    }

    pub(super) fn type_param_names(t: &Option<Box<ast::TsTypeParamDecl>>) -> Vec<String> {
        t.as_ref().map_or(Vec::new(), |t| t.params.iter().map(|p| p.name.sym.to_string()).collect())
    }

    pub(super) fn ty_key(&self, ty: Ty) -> TyKey {
        match ty {
            Ty::Int | Ty::Num => TyKey::Plain("number"),
            Ty::Opt => TyKey::Plain(super::opt::NAME),
            Ty::Bool => TyKey::Plain("boolean"),
            Ty::Void => TyKey::Plain("void"),
            Ty::Null => TyKey::Plain("null"),
            Ty::Undef => TyKey::Plain("undefined"),
            Ty::Any => TyKey::Plain("object"),
            Ty::Str => TyKey::Plain("string"),
            Ty::Lit(i) => TyKey::Lit(self.texts.borrow()[i].clone()),
            Ty::Obj(c) => TyKey::Obj(self.classes[c].name.clone()),
            Ty::Arr(a) if a < super::typed::STORES.len() => TyKey::Plain(super::typed::STORES[a].0),
            Ty::Arr(a) => TyKey::Arr(Box::new(self.ty_key(self.elem(a)))),
            Ty::Fn(f) => {
                let sig = self.sig_of(f);
                let f = TyKey::Fn(sig.params.iter().map(|t| self.ty_key(*t)).collect(), sig.rest, Box::new(self.ty_key(sig.ret)));
                let f = if sig.this { TyKey::Given(Box::new(f)) } else { f };
                match sig.tells {
                    Some(t) => TyKey::Tells(Box::new(f), Box::new(self.ty_key(t))),
                    None => f,
                }
            }
            Ty::Union(u) => TyKey::Union(self.members(u).into_iter().map(|t| self.ty_key(t)).collect()),
        }
    }

    pub(super) fn key_ty(&self, key: &TyKey) -> Ty {
        match key {
            TyKey::Plain("number") => Ty::Num,
            TyKey::Plain(super::opt::NAME) => Ty::Opt,
            TyKey::Plain("boolean") => Ty::Bool,
            TyKey::Plain("void") => Ty::Void,
            TyKey::Plain("null") => Ty::Null,
            TyKey::Plain("undefined") => Ty::Undef,
            TyKey::Plain("object" | super::objects::SELF) => Ty::Any,
            TyKey::Plain(name) => match super::typed::STORES.iter().position(|s| s.0 == *name) {
                Some(k) => Ty::Arr(k),
                None => Ty::Str,
            },
            TyKey::Lit(s) => self.literal(s),
            TyKey::Obj(name) => Ty::Obj(self.taken_as(self.class_ids[name])),
            TyKey::Arr(e) => self.array(self.key_ty(e)),
            TyKey::Fn(params, rest, ret) => {
                let params = params.iter().map(|t| self.key_ty(t)).collect();
                self.fn_type(Sig { params, ret: self.key_ty(ret), rest: *rest, infer: false, this: false, tells: None })
            }
            TyKey::Given(f) => {
                let Ty::Fn(f) = self.key_ty(f) else { unreachable!("it is of a function") };
                self.fn_type(Sig { this: true, ..self.sig_of(f) })
            }
            TyKey::Tells(f, t) => {
                let Ty::Fn(f) = self.key_ty(f) else { unreachable!("it is of a function") };
                self.fn_type(Sig { tells: Some(self.key_ty(t)), ..self.sig_of(f) })
            }
            TyKey::Union(m) => self.union_of(m.iter().map(|t| self.key_ty(t)).collect()),
        }
    }

    /// Adds the instances of generic classes that earlier compiles met.
    pub(super) fn declare_instances(&mut self) {
        for (i, (name, keys)) in self.spec.class_instances.clone().into_iter().enumerate() {
            let mut args: Vec<Ty> = keys.iter().map(|k| self.key_ty(k)).collect();
            let shown: Vec<String> = args.iter().map(|t| self.tn(*t)).collect();
            self.class_instances.insert((name.clone(), keys.clone()), self.classes.len());
            if name.starts_with('{') {
                let shown = self.shape_shown(&Self::shape_members(&name, &args));
                for (t, k) in args.iter_mut().zip(&keys) {
                    let itself = matches!(k, TyKey::Fn(_, _, ret) if **ret == TyKey::Plain(super::objects::SELF));
                    if let (Ty::Fn(f), true) = (*t, itself) {
                        *t = self.fn_type(Sig { ret: Ty::Obj(self.classes.len()), ..self.sig_of(f) });
                    }
                }
                let members = Self::shape_members(&name, &args);
                // `is_tuple` goes by this name.
                let class = if name.starts_with(super::objects::NUMBERED) { "numbered__c" } else { "shape__c" };
                self.add_object(format!("{class}{i}"), shown, Object::Shape(members), None);
                continue;
            }
            let shown = match name.as_str() {
                "__Record" => format!("Record<string, {}>", shown.join(", ")),
                _ => format!("{name}<{}>", shown.join(", ")),
            };
            match (self.generic_classes.get(&name), self.generic_objects.get(&name)) {
                (Some(decl), _) => self.add_class(format!("{name}__c{i}"), shown, decl, Some((name, args))),
                (_, Some(decl)) => self.add_object(format!("{name}__c{i}"), shown, Object::Decl(*decl), Some((name, args))),
                _ => unreachable!("only generic types have instances, not `{name}`"),
            }
        }
    }

    /// The class `i` names, with the type arguments `ta` if it is generic.
    pub(super) fn class_named(&self, i: &ast::Ident, ta: Option<&ast::TsTypeParamInstantiation>) -> R<usize> {
        let class = self.generic_classes.get(&*i.sym).map(|d| &d.type_params);
        let Some(params) = class.or_else(|| self.generic_objects.get(&*i.sym).map(|d| d.type_params)) else {
            return match (self.class_ids.get(&*i.sym), ta) {
                (Some(&c), None) => Ok(self.taken_as(c)),
                // `Uint8Array<ArrayBuffer>`: the kind of the buffer changes nothing.
                (Some(&c), Some(_)) if super::typed::over_buffer(&i.sym) && self.classes[c].object.is_none() => Ok(self.taken_as(c)),
                (Some(_), Some(_)) => self.err(i.span, format!("`{}` takes no type arguments", i.sym)),
                (None, _) => self.err(i.span, format!("`{}` is not a type", i.sym)),
            };
        };
        let given = ta.map_or(&[][..], |ta| &ta.params[..]);
        let mut args = self.with_defaults(i, params, given)?;
        if self.generic_objects.contains_key(&*i.sym) {
            // `Action<"add">` knows its one string.
            for (a, t) in args.iter_mut().zip(given) {
                if let (Ty::Str, [one]) = (*a, &self.literals(t, 0)[..]) {
                    *a = one.strip_prefix('s').map_or(*a, |s| self.literal(s));
                }
            }
        }
        if self.generic_classes.contains_key(&*i.sym) {
            // A field cannot be `void`.
            args.iter_mut().filter(|t| **t == Ty::Void).for_each(|t| *t = Ty::Undef);
        }
        self.class_instance(i, args)
    }

    /// Whether all instances of the generic class `name` are its `Box<any>`, as
    /// in a program that takes a `Box<never>` or a `Box<any>` as another one.
    fn erased(&self, name: &str) -> bool {
        self.any_classes.0 == ERASED && self.generic_classes.contains_key(name) && !self.of_library(name)
    }

    /// Whether this is the last way to compile a program (`erased`).
    pub(super) fn erases(&self) -> bool {
        self.any_classes.0 == ERASED && !self.in_javascript
    }

    /// The type parameters of the program's object type `name` in such a program.
    fn erases_object(&self, name: &str) -> Option<&'a Option<Box<ast::TsTypeParamDecl>>> {
        let d = self.generic_objects.get(name).filter(|_| self.any_classes.0 == ERASED)?;
        d.type_params.as_ref().filter(|p| !(self.at)(p.span).starts_with("library.ts:"))?;
        Some(d.type_params)
    }

    /// The type arguments `args` for `params` in such a program: `unknown`, but
    /// where a parameter says what it extends.
    fn erase(&self, params: &Option<Box<ast::TsTypeParamDecl>>, args: &mut [Ty]) {
        let names = Self::type_param_names(params);
        let any = |p: &ast::TsTypeParam| p.constraint.as_ref().is_none_or(|c| bare_name(c).is_some_and(|c| names.iter().any(|n| n == c)));
        for (_, t) in params.iter().flat_map(|p| &p.params).zip(args).filter(|(p, _)| any(p)) {
            *t = self.unknown();
        }
    }

    /// Whether class `c` is the one instance of a generic class.
    pub(super) fn is_erased(&self, c: usize) -> bool {
        self.any_classes.0 == ERASED && self.classes.get(c).is_some_and(|c| c.object.is_none() && c.generic.as_ref().is_some_and(|(g, _)| self.erased(g)))
    }

    /// Class `c`, or `any` for a `Box<any>`: its instances differ from those
    /// of `Box<number>`, which TypeScript takes as one. This is only for
    /// programs that do not compile otherwise, as `any` is slower.
    pub(super) fn or_any(&self, c: usize) -> Ty {
        const LIBRARY: [&str; 7] = ["library.ts:", "reflect.ts:", "url.ts:", "buffer.ts:", "list.ts:", "bigint.ts:", "events.ts:"];
        let any = matches!(&self.classes[c].generic, Some((g, args)) if self.classes[c].object.is_none() && !g.starts_with("__") && args.iter().any(|t| self.is_unknown(*t)));
        if !any || LIBRARY.iter().any(|f| (self.at)(self.classes[c].decl.span).starts_with(f)) {
            return Ty::Obj(c);
        }
        self.any_classes.1.set(true);
        if (1..ERASED).contains(&self.any_classes.0) { self.unknown() } else { Ty::Obj(c) }
    }

    /// `unknown[]` for a type parameter `K extends unknown[] = unknown[]`.
    fn any_list(&self, p: &ast::TsTypeParam) -> Option<Ty> {
        p.constraint.as_ref().filter(|_| !self.in_javascript)?;
        match self.ty(p.default.as_ref()?) {
            Ok(list @ Ty::Arr(k)) if self.is_unknown(self.elem(k)) => Some(list),
            _ => None,
        }
    }

    /// The type arguments `given`, and the defaults of those left out.
    pub(super) fn with_defaults(&self, i: &ast::Ident, params: &Option<Box<ast::TsTypeParamDecl>>, given: &[Box<ast::TsType>]) -> R<Vec<Ty>> {
        let params = params.as_ref().map_or(&[][..], |p| &p.params[..]);
        let n = params.len();
        let least = params.iter().rposition(|p| p.default.is_none()).map_or(0, |i| i + 1);
        // `class A extends Map`
        if given.is_empty() && matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "WeakSet") {
            return Ok(vec![self.unknown(); n]);
        }
        if given.len() < least || given.len() > n {
            return self.err(i.span, format!("`{}` takes {n} type argument{}", i.sym, if n == 1 { "" } else { "s" }));
        }
        // Fields of type `void` hold `undefined`; `never` stays apart.
        let field = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsVoidKeyword);
        let values = !self.generic_classes.contains_key(&*i.sym);
        let arg = |t: &ast::TsType| if values && field(t) { Ok(Ty::Undef) } else { self.ty(t) };
        let mut args: Vec<Ty> = given.iter().map(|t| arg(t)).collect::<R<_>>()?;
        // `Filters<any>` of a `Filters<K extends unknown[] = unknown[]>`
        let any = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
        for (at, p) in params.iter().enumerate().take(given.len()).filter(|(at, _)| !self.in_javascript && any(&given[*at])) {
            if let Some(list) = self.any_list(p) {
                args[at] = list;
            }
        }
        for p in &params[given.len()..] {
            let env = params.iter().map(|p| p.name.sym.to_string()).zip(args.iter().copied()).collect();
            self.type_env.borrow_mut().push(env);
            let ty = self.ty(p.default.as_ref().expect("checked above"));
            self.type_env.borrow_mut().pop();
            args.push(ty?);
        }
        Ok(args)
    }

    /// The instance of generic class `i` with these type arguments. If there
    /// is none, the next compile has it, and this one fails.
    fn class_instance(&self, i: &ast::Ident, mut args: Vec<Ty>) -> R<usize> {
        if self.erased(&i.sym) {
            args.fill(self.unknown());
            let params = self.generic_classes.get(&*i.sym).and_then(|c| c.type_params.as_ref());
            for (at, p) in params.iter().flat_map(|p| &p.params).enumerate() {
                if let (Some(list), Some(to)) = (self.any_list(p), args.get_mut(at)) {
                    *to = list;
                }
            }
        } else if let Some(params) = self.erases_object(&i.sym) {
            self.erase(params, &mut args);
            if self.spec.any_instances.contains(&*i.sym) {
                args.fill(self.unknown());
            }
        }
        for (at, t) in args.iter_mut().enumerate() {
            if *t == Ty::Void && !i.sym.starts_with("__") && self.keeps(&i.sym, at, 0) {
                *t = Ty::Undef;
            }
        }
        self.not_too_deep(&i.sym, &mut args);
        // `buffer(): Obs<T[]>; pairs(): Obs<[T, T]>` makes many before they
        // are that deep.
        if !self.spec.shallow.contains(&*i.sym) && args.iter().any(|t| self.depth(*t, DEEP + 1) > DEEP) && self.class_instances.keys().filter(|k| k.0 == *i.sym).count() > 40 {
            self.note_deep();
        }
        let key = (i.sym.to_string(), args.iter().map(|t| self.ty_key(*t)).collect::<Vec<_>>());
        self.instance_with(i.span, &format!("`{}`", i.sym), key)
    }

    /// `many(): Parser<T[]>` in a `Parser<T>` needs a `Parser<T[]>`, that a
    /// `Parser<T[][]>`, and so on. The arguments of what a program has such
    /// types of are `unknown` if they have more than a few levels.
    pub(super) fn not_too_deep(&self, of: &str, args: &mut [Ty]) {
        const MOST: usize = 8;
        let cut = self.spec.shallow.contains(of);
        for t in args {
            if cut && self.depth(*t, KEPT + 1) > KEPT {
                *t = self.unknown();
            } else if !cut && self.depth(*t, MOST + 1) > MOST && !self.of_library(of) {
                self.too_deep.borrow_mut().insert(of.to_string());
                self.note_deep();
            }
        }
    }

    /// Notes the generic classes and functions of the program that have
    /// instances with deep type arguments.
    fn note_deep(&self) {
        let classes = self.class_instances.keys().map(|(n, args)| (n, args.iter().map(|k| self.key_ty(k)).collect::<Vec<_>>()));
        let functions = self.instances.iter().map(|(n, args)| (n, args.clone()));
        let mut all = self.too_deep.borrow_mut();
        for (name, args) in classes.chain(functions) {
            if !all.contains(name) && !name.starts_with('{') && args.iter().any(|t| self.depth(*t, DEEP + 1) > DEEP) && !self.of_library(name) {
                all.insert(name.clone());
            }
        }
    }

    /// Whether the generic class, object type or function `name` is one of the
    /// library.
    pub(super) fn of_library(&self, name: &str) -> bool {
        let span = match (self.generic_classes.get(name), self.aliases.get(name), self.generics.get(name)) {
            (Some(c), ..) => c.span,
            (_, Some(a), _) => a.span,
            (.., Some(f)) => f.span,
            _ => return name.starts_with("__"),
        };
        (self.at)(span).starts_with("library.ts:")
    }

    /// For `deepest`: whether the instance of `name` with these type arguments
    /// can call something that would be too deep, or was that itself.
    pub(super) fn at_the_deepest(&self, name: &str, args: &[Ty]) -> bool {
        self.spec.shallow.contains(name) && args.iter().any(|t| self.is_unknown(*t) || self.depth(*t, KEPT) == KEPT)
    }

    /// The name of class or object type `c` without its type arguments.
    pub(super) fn generic_name(&self, c: usize) -> String {
        self.classes[c].generic.as_ref().map_or_else(|| self.classes[c].name.clone(), |g| g.0.clone())
    }

    pub(super) fn class_is_deepest(&self, c: usize) -> bool {
        self.classes[c].generic.as_ref().is_some_and(|(name, args)| self.at_the_deepest(name, args))
    }

    /// How many types there are around the innermost one in `ty`, up to `most`.
    fn depth(&self, ty: Ty, most: usize) -> usize {
        self.depth_in(ty, most, &mut Vec::new())
    }

    /// The same inside of the classes `around`: one that has itself again adds
    /// nothing.
    fn depth_in(&self, ty: Ty, most: usize, around: &mut Vec<usize>) -> usize {
        if most == 0 {
            return 0;
        }
        match ty {
            Ty::Arr(a) => 1 + self.depth_in(self.elem(a), most - 1, around),
            Ty::Union(u) if !self.is_unknown(ty) => self.members(u).into_iter().map(|t| self.depth_in(t, most, around)).max().unwrap_or(0),
            Ty::Fn(f) => {
                let sig = self.sig_of(f);
                1 + sig.params.into_iter().chain([sig.ret]).map(|t| self.depth_in(t, most - 1, around)).max().unwrap_or(0)
            }
            Ty::Obj(c) if !around.contains(&c) => {
                let mut inner: Vec<Ty> = self.classes[c].env.iter().filter(|(k, _)| *k != "this").map(|e| *e.1).collect();
                if let (true, Some(Object::Shape(members))) = (inner.is_empty(), &self.classes[c].object) {
                    inner.extend(members.iter().map(|m| m.ty));
                }
                if inner.is_empty() {
                    return 0;
                }
                around.push(c);
                let deepest = inner.into_iter().map(|t| self.depth_in(t, most - 1, around)).max().unwrap_or(0);
                around.pop();
                1 + deepest
            }
            _ => 0,
        }
    }

    /// Whether generic class `name` or one that it extends has a field of the
    /// type of its type parameter `at`. A `void` there is an `undefined`.
    fn keeps(&self, name: &str, at: usize, depth: usize) -> bool {
        let Some(decl) = self.generic_classes.get(name) else { return false };
        let tps = Self::type_param_names(&decl.type_params);
        let Some(p) = tps.get(at) else { return false };
        let is = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if *i.sym == **p));
        decl.body.iter().any(|m| matches!(m, ast::ClassMember::ClassProp(f) if !f.is_static && f.type_ann.as_ref().is_some_and(|t| is(&t.type_ann))))
            || depth < 20
                && matches!(decl.super_class.as_deref(), Some(ast::Expr::Ident(s)) if decl.super_type_params.iter().flat_map(|a| &a.params).enumerate().any(|(k, t)| is(t) && self.keeps(&s.sym, k, depth + 1)))
    }

    /// Keeps `e` in `first` if it is only that an instance of a generic class
    /// is new: the next compile has it, and this one goes on to find others.
    pub(super) fn is_new(e: String, first: &mut Option<String>) -> R<()> {
        if !e.contains(": a new instance of ") {
            return Err(first.take().unwrap_or(e));
        }
        first.get_or_insert(e);
        Ok(())
    }

    /// The class for `key`, which errors call `what`.
    pub(super) fn instance_with(&self, span: Span, what: &str, key: (String, Vec<TyKey>)) -> R<usize> {
        if let Some(&c) = self.class_instances.get(&key) {
            return Ok(self.taken_as(c));
        }
        let n = self.class_instances.len();
        let mut more = n < MAX_CLASS_INSTANCES;
        if n >= MANY && self.spec.shallow.is_empty() {
            // With types that are less deep there may be fewer. And what is
            // compiled again in another way does not go on for long.
            self.note_deep();
            more &= self.too_deep.borrow().is_empty() && self.any_classes.0 == 0;
        }
        if !more {
            return self.err(span, format!("{what} needs more than {MAX_CLASS_INSTANCES} instances of generic classes"));
        }
        let mut new = self.new_instances.borrow_mut();
        if !new.contains(&key) {
            new.push(key);
        }
        self.err(span, format!("a new instance of {what}"))
    }

    /// The instance that `new C(...)` makes of generic class `c` without type
    /// arguments: the one expected here, or what the arguments say.
    pub(super) fn infer_class(&mut self, func: &mut Func, n: &ast::NewExpr, c: &ast::Ident, hint: Option<Ty>) -> R<usize> {
        if let Some(Ty::Obj(h)) = hint {
            if matches!(&self.classes[h].generic, Some((g, _)) if *g == *c.sym) {
                return Ok(h);
            }
        }
        // `const r: Repo<User> = new Mem()`, where `Mem<T> implements Repo<T>`.
        if let Some((name, given)) = hint.and_then(|h| if let Ty::Obj(h) = h { self.classes[h].generic.clone() } else { None }) {
            let decl: &'a ast::Class = self.generic_classes[&*c.sym];
            let tps = Self::type_param_names(&decl.type_params);
            let Some(Ty::Obj(h)) = hint else { unreachable!() };
            let env = self.heir_env(decl, (&name, &given), h);
            if let Some(args) = tps.iter().map(|p| env.get(p).copied()).collect::<Option<Vec<Ty>>>().filter(|a| !a.is_empty()) {
                // `new Opt(this)` where a `Parser<T | null>` is expected, of an
                // `Opt<T> extends Parser<T | null>`: a `T` can have the `null`.
                let types: Vec<&ast::TsType> = decl.super_type_params.iter().flat_map(|a| &a.params).map(|t| super::strip_ts(t)).collect();
                if types.iter().any(|t| matches!(t, ast::TsType::TsUnionOrIntersectionType(_))) && !self.in_javascript {
                    let own = self.infer_ctor(func, decl, n.args.as_deref().unwrap_or(&[])).unwrap_or_default();
                    let own: Option<Vec<Ty>> = tps.iter().map(|p| own.get(p).copied().filter(|t| *t != Ty::Null)).collect();
                    if let Some(own) = own.filter(|own| *own != args) {
                        let env = tps.iter().cloned().zip(own.iter().copied()).collect();
                        let same = self.with_types(env, HashMap::new(), || types.iter().zip(&given).all(|(t, want)| self.ty(t).is_ok_and(|t| t == *want)));
                        if same {
                            return self.class_instance(c, own);
                        }
                    }
                }
                return self.class_instance(c, args);
            }
        }
        if &*c.sym == "Promise" {
            return self.class_instance(c, vec![self.unknown()]);
        }
        let decl: &'a ast::Class = self.generic_classes[&*c.sym];
        let tps = Self::type_param_names(&decl.type_params);
        let env = match self.infer_ctor(func, decl, n.args.as_deref().unwrap_or(&[])) {
            // `return new Observable((s) => ...)` where any value is expected:
            // nothing tells what the function gets.
            Err(e) if !self.in_javascript && hint.is_none_or(|h| self.is_unknown(h)) && self.nothing_tells(&e) => tps.iter().map(|p| (p.clone(), self.unknown())).collect(),
            env => env?,
        };
        let mut args = Vec::new();
        for p in &tps {
            match env.get(p) {
                Some(Ty::Null) | None if self.in_javascript => args.push(self.unknown()),
                // Nothing can say what it is.
                None if n.args.as_ref().is_none_or(|a| a.is_empty()) || !self.told_by_ctor(decl, p, n.args.as_deref().map_or(0, |a| if a.iter().any(|a| a.spread.is_some()) { usize::MAX } else { a.len() })) => args.push(self.unknown()),
                Some(Ty::Null) if matches!(&*c.sym, "Map" | "Set") => args.push(self.unknown()),
                // `new Set(x)` of an `any`
                None if matches!(&*c.sym, "Map" | "Set") && matches!(n.args.as_deref(), Some([a]) if self.type_aside(func, &a.expr).is_ok_and(|t| self.is_unknown(t) || matches!(t, Ty::Arr(k) if self.is_unknown(self.elem(k))))) => args.push(self.unknown()),
                // `new Safe(x)` of an `any`
                None if n.args.iter().flatten().any(|a| a.spread.is_none() && !matches!(super::strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) && self.type_aside(func, &a.expr).is_ok_and(|t| self.is_unknown(t))) => args.push(self.unknown()),
                _ if self.erased(&c.sym) => args.push(self.unknown()),
                // In an `Observable<null>`, whose own `T` is `null`.
                Some(Ty::Null) if self.env().iter().any(|(k, t)| k != "this" && *t == Ty::Null) => args.push(Ty::Null),
                Some(Ty::Null) | None => {
                    return self.err(n.span, format!("cannot infer `{p}` of `{}`; give it as `new {}<...>(...)`", c.sym, c.sym));
                }
                Some(t) => args.push(*t),
            }
        }
        self.class_instance(c, args)
    }

    /// What the type parameters of class `decl` are where a `name<given>`, the
    /// class or interface `h`, is expected, as far as that can be told.
    fn heir_env(&self, decl: &'a ast::Class, (name, given): (&str, &[Ty]), h: usize) -> HashMap<String, Ty> {
        let tps = Self::type_param_names(&decl.type_params);
        let mut env = HashMap::new();
        for i in decl.implements.iter().filter(|i| matches!(&*i.expr, ast::Expr::Ident(n) if &*n.sym == name)) {
            for (t, got) in i.type_args.iter().flat_map(|a| &a.params).zip(given) {
                self.unify(t, *got, &tps, &mut env);
            }
        }
        if self.in_javascript {
            return env;
        }
        if let Some(ast::Expr::Ident(n)) = decl.super_class.as_deref() {
            let types = decl.super_type_params.iter().flat_map(|a| &a.params);
            if &*n.sym == name {
                // `const r: Result<User> = new Bad()`, where `Bad<T> extends Result<T>`.
                for (t, got) in types.zip(given) {
                    self.unify(t, *got, &tps, &mut env);
                }
            } else if let Some(&parent) = self.generic_classes.get(&*n.sym) {
                // `Lru<K, V> extends Bounded<K, V>`, which implements `Cache<K, V>`.
                let of = self.heir_env(parent, (name, given), h);
                for (t, p) in types.zip(Self::type_param_names(&parent.type_params)) {
                    if let Some(got) = of.get(&p) {
                        self.unify(t, *got, &tps, &mut env);
                    }
                }
            }
        }
        if tps.iter().all(|p| env.contains_key(p)) || self.classes[h].object.is_none() {
            return env;
        }
        // It does not say that it implements this, but has the same methods.
        for m in &decl.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let (ast::PropName::Ident(k), ast::MethodKind::Method, false) = (&m.key, m.kind, m.is_static) else { continue };
            let sig = match (self.classes[h].methods.get(&*k.sym), self.field(h, &k.sym)) {
                (Some((sig, _)), _) => sig.clone(),
                (_, Some((_, Ty::Fn(f)))) => self.sig_of(f),
                _ => continue,
            };
            for (p, got) in m.function.params.iter().zip(&sig.params) {
                let ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }) = &p.pat else { continue };
                if !self.is_unknown(*got) {
                    self.unify(&t.type_ann, *got, &tps, &mut env);
                }
            }
            if let (Some(t), false) = (&m.function.return_type, sig.ret == Ty::Void || self.is_unknown(sig.ret)) {
                self.unify(&t.type_ann, sig.ret, &tps, &mut env);
            }
        }
        env
    }

    /// Whether an argument of `new` could say what type parameter `p` is.
    fn told_by_ctor(&self, decl: &'a ast::Class, p: &str, given: usize) -> bool {
        struct Names<'p>(&'p str, bool);
        impl Visit for Names<'_> {
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.1 |= &*i.sym == self.0;
            }
        }
        let own = decl.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None });
        let mut names = Names(p, false);
        match own {
            Some(k) => k.params.iter().enumerate().filter(|(i, p)| *i < given || matches!(p, ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Rest(_), .. }))).for_each(|(_, p)| p.visit_with(&mut names)),
            None => {
                // The one that it inherits.
                let parent = match decl.super_class.as_deref() {
                    Some(ast::Expr::Ident(n)) if !self.in_javascript => self.generic_classes.get(&*n.sym).copied(),
                    _ => None,
                };
                let Some(parent) = parent else { return decl.super_class.is_some() };
                let types = decl.super_type_params.iter().flat_map(|a| &a.params);
                return types.zip(Self::type_param_names(&parent.type_params)).any(|(t, q)| {
                    let mut names = Names(p, false);
                    t.visit_with(&mut names);
                    names.1 && self.told_by_ctor(parent, &q, given)
                });
            }
        }
        names.1
    }

    /// The name of instance `idx`. Its number is the same in the compiles that
    /// follow, whatever order the instances are found in then, as what a
    /// compile learns is kept by name.
    fn instance_name(&mut self, idx: usize) -> String {
        let (name, args) = &self.instances[idx];
        let key = (name.clone(), args.iter().map(|t| self.ty_key(*t)).collect::<Vec<_>>());
        let all = &mut self.spec.numbers.0;
        let known = all.iter().position(|k| *k == key);
        let n = known.unwrap_or_else(|| {
            all.push(key);
            all.len() - 1
        });
        format!("{name}__g{n}")
    }

    /// The name of the instance of generic `name` that call `c` calls,
    /// declaring it if it is new.
    pub(super) fn instance(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str, span: Span) -> R<String> {
        let f: &'a ast::Function = self.generics[name];
        let args = self.type_args(func, c, f, name, span, HashMap::new())?;
        self.instance_for(name, args)
    }

    /// The same for the instance with these type arguments.
    pub(super) fn instance_for(&mut self, name: &str, mut args: Vec<Ty>) -> R<String> {
        self.not_too_deep(name, &mut args);
        let f: &'a ast::Function = self.generics[name];
        let env = Self::type_params(f).into_iter().zip(args.iter().copied()).collect();
        let key = (name.to_string(), args);
        let idx = match self.instances.iter().position(|i| *i == key) {
            Some(i) => i,
            None => {
                self.instances.push(key);
                self.instances.len() - 1
            }
        };
        let inst = self.instance_name(idx);
        if !self.fns.contains_key(&inst) {
            self.type_env.borrow_mut().push(env);
            let sig = self.signature(f);
            self.type_env.borrow_mut().pop();
            self.fns.insert(inst.clone(), sig?);
        }
        if self.fns[&inst].infer {
            let env = Self::type_params(f).into_iter().zip(self.instances[idx].1.iter().copied()).collect();
            self.type_env.borrow_mut().push(env);
            let now = self.at_the_deepest(name, &self.instances[idx].1);
            let deepest = std::mem::replace(&mut self.deepest, now);
            let r = self.infer_fn(&inst, f);
            self.deepest = deepest;
            self.type_env.borrow_mut().pop();
            r?;
        }
        Ok(inst)
    }

    /// Whether `e` says that a function's parameter has no type, where the last
    /// compiles take it as `unknown`, as TypeScript does. The first one does
    /// not, as it also asks for types before all that tells them is known.
    fn nothing_tells(&self, e: &str) -> bool {
        let untyped = e.contains("needs a type") || e.contains("`this` outside a class");
        if untyped {
            self.any_classes.1.set(true);
        }
        untyped && self.any_classes.0 > 0
    }

    /// Those type parameters of `f` that nothing tells, after the error `e`.
    fn left_open(&self, f: &ast::Function, known: &HashMap<String, Ty>, e: &str) -> Option<HashMap<String, Ty>> {
        if self.in_javascript || !self.nothing_tells(e) {
            return None;
        }
        let open = f.type_params.iter().flat_map(|t| &t.params).filter(|p| p.constraint.is_none() && !known.contains_key(&*p.name.sym));
        Some(open.map(|p| (p.name.sym.to_string(), self.unknown())).collect::<HashMap<_, _>>()).filter(|o| !o.is_empty())
    }

    /// `find(["k", 1])` of a `find<K extends readonly unknown[]>(key: K): Item`:
    /// if only `key` is a `K`, it is any such list, so that `{ key }` can go
    /// where a list of anything is wanted.
    fn widen_keys(&self, f: &ast::Function, pats: &[&ast::Pat], args: &[ast::ExprOrSpread], env: &mut HashMap<String, Ty>) {
        for p in f.type_params.iter().flat_map(|t| &t.params) {
            let name = &*p.name.sym;
            let (Some(of), Some(Ty::Arr(now))) = (&p.constraint, env.get(name)) else { continue };
            if self.is_unknown(self.elem(*now)) || f.return_type.as_ref().is_none_or(|t| names_type(&**t, name)) {
                continue;
            }
            // `Told<D, K>`, which looks for a mark that a list may have, asks
            // nothing of its elements.
            let marks = |q: &ast::Pat| {
                struct Asks<'c, 'a>(&'c Compiler<'a>, &'c str, bool);
                impl swc_ecma_visit::Visit for Asks<'_, '_> {
                    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
                        let alias = r.type_name.as_ident().and_then(|i| self.0.aliases.get(&*i.sym));
                        let marked = alias.is_some_and(|a| matches!(super::strip_ts(&a.type_ann), ast::TsType::TsConditionalType(c) if matches!(super::strip_ts(&c.extends_type), ast::TsType::TsTypeRef(e) if generic_name(&c.extends_type).is_none_or(|n| !matches!(n, "Array" | "ReadonlyArray")) && e.type_name.is_ident())));
                        self.2 |= r.type_name.as_ident().is_some_and(|i| *i.sym == *self.1);
                        if !marked {
                            swc_ecma_visit::VisitWith::visit_children_with(r, self);
                        }
                    }
                }
                let mut asks = Asks(self, name, false);
                swc_ecma_visit::VisitWith::visit_with(q, &mut asks);
                asks.2
            };
            let mut its = pats.iter().zip(args).filter(|(q, _)| marks(q));
            let (Some((ast::Pat::Ident(q), a)), None) = (its.next(), its.next()) else { continue };
            let bare = q.type_ann.as_ref().is_some_and(|t| bare_name(&t.type_ann) == Some(name));
            if bare && matches!(super::strip(&a.expr), ast::Expr::Array(_)) {
                if let Ok(list @ Ty::Arr(k)) = self.ty(of) {
                    if self.is_unknown(self.elem(k)) {
                        env.insert(name.to_string(), list);
                    }
                }
            }
        }
    }

    /// The type arguments of call `c` of `f`, given or inferred. `env` is
    /// what the type parameters around `f` stand for.
    pub(super) fn type_args(
        &mut self,
        func: &mut Func,
        c: &ast::CallExpr,
        f: &'a ast::Function,
        name: &str,
        span: Span,
        mut env: HashMap<String, Ty>,
    ) -> R<Vec<Ty>> {
        let tps = Self::type_params(f);
        for p in &tps {
            env.remove(p);
        }
        if let Some(ta) = &c.type_args {
            let own = f.type_params.iter().flat_map(|p| &p.params);
            let defaults: Vec<&ast::TsType> = own.skip(ta.params.len()).map_while(|p| p.default.as_deref()).collect();
            if ta.params.len() + defaults.len() != tps.len() {
                return self.err(span, format!("`{name}` takes {} type argument{}", tps.len(), if tps.len() == 1 { "" } else { "s" }));
            }
            for (p, t) in tps.iter().zip(&ta.params) {
                let ty = self.ty(t)?;
                env.insert(p.clone(), if ty == Ty::Int { Ty::Num } else { ty });
            }
            // `get<number>(key)` of a `get<D, E = Error, F = D>`
            for (p, t) in tps[ta.params.len()..].iter().zip(defaults) {
                let ty = self.with_types(env.clone(), HashMap::new(), || self.ty(t))?;
                env.insert(p.clone(), if ty == Ty::Int { Ty::Num } else { ty });
            }
        } else {
            let pats: Vec<&ast::Pat> = f.params.iter().map(|p| &p.pat).collect();
            // A type that what is expected of the call gives is taken instead
            // of a narrower one.
            let hint = func.expected.filter(|(at, _)| *at == c.span).map(|(_, h)| h);
            // `xs.map(f)` where a `string | Node | (string | Node)[]` is.
            let hint = match (hint, f.return_type.as_ref().map(|t| super::strip_ts(&t.type_ann))) {
                (Some(Ty::Union(u)), Some(ast::TsType::TsArrayType(_))) if !self.in_javascript => {
                    let lists: Vec<Ty> = self.members(u).into_iter().filter(|t| matches!(t, Ty::Arr(_))).collect();
                    if let [one] = lists[..] { Some(one) } else { hint }
                }
                _ => hint,
            };
            self.bind_literals(f, &c.args, &mut env);
            if !self.in_javascript {
                self.bind_tables(func, (&f.type_params, &pats), &c.args, &mut env);
                self.bind_keys((&f.type_params, &pats), &c.args, &mut env);
            }
            // A tuple that is expected says that `[a, b]` is one, and a
            // `{ t: "n"; v: number } | { t: "s"; v: string }` that an object
            // is one of those.
            if let (Some(h), Some(ret), false) = (hint, &f.return_type, self.in_javascript) {
                let mut wide = HashMap::new();
                self.unify(&ret.type_ann, h, &tps, &mut wide);
                env.extend(wide.into_iter().filter(|(_, t)| match *t {
                    Ty::Obj(c) => self.is_tuple(c) || self.has_tuple(c),
                    // `batch(() => keys.map((k) => [k, get(k)]))`
                    Ty::Arr(k) => !name.starts_with("__") && matches!(self.elem(k), Ty::Obj(c) if self.is_tuple(c)) && c.args.iter().any(|a| matches!(super::strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_))),
                    Ty::Union(u) => self.members(u).iter().any(|t| matches!(t, Ty::Obj(c) if self.classes[*c].object.is_some() && !self.classes[*c].literals.is_empty())),
                    _ => false,
                }));
            }
            // What a generic function that returns a function gives, as far as
            // its parameters show it.
            let shown = f.return_type.as_ref().map(|r| (*r.type_ann).clone()).or_else(|| returned_function(f));
            if !self.in_javascript && !name.starts_with("__") {
                self.bind_functions(func, (&f.type_params, &pats), &c.args, &tps, &mut env);
            }
            let before = env.clone();
            let outer = std::mem::replace(&mut self.inferred, f.type_params.clone());
            let inferred = self.infer(func, &pats, &c.args, &tps, &mut env);
            self.inferred = outer;
            if let Err(e) = inferred {
                // `xs.sort(by((x) => x.v))`: the type of `x` comes from what
                // `sort` takes.
                let mut wide = HashMap::new();
                if let (Some(h), Some(ret), false) = (hint, &shown, self.in_javascript) {
                    self.unify(ret, h, &tps, &mut wide);
                }
                wide.retain(|p, t| !before.contains_key(p) && *t != Ty::Null && !self.is_unknown(*t));
                if wide.is_empty() {
                    wide = match self.left_open(f, &before, &e) {
                        Some(open) => open,
                        None if e.ends_with(NEEDS_RETURN) => HashMap::new(),
                        None => return Err(e),
                    };
                }
                env = before;
                env.extend(wide);
                // Nothing says more than the `() => null` does.
                let outer = std::mem::replace(&mut self.null_tells, e.ends_with(NEEDS_RETURN));
                let inferred = self.infer(func, &pats, &c.args, &tps, &mut env);
                self.null_tells = outer;
                inferred?;
            }
            if !self.in_javascript {
                self.widen_keys(f, &pats, &c.args, &mut env);
                self.bind_arms(func, &f.type_params, &pats, &c.args, &mut env);
                // `keyof T` is known once `T` is.
                self.bind_literals(f, &c.args, &mut env);
            }
            if let (Some(h), Some(ret)) = (hint, shown.as_ref().filter(|_| f.return_type.is_some() || !self.in_javascript)) {
                let mut wide = HashMap::new();
                self.unify(ret, h, &tps, &mut wide);
                // `C & P`, where what is expected can be called with less
                // than what `C` is.
                if let (false, ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(i)), want @ Ty::Fn(_)) = (self.in_javascript, super::strip_ts(ret), self.called(h)) {
                    for p in i.types.iter().filter_map(|t| bare_name(t)) {
                        if matches!(env.get(p), Some(got @ Ty::Fn(_)) if *got != want && self.assignable(want, *got)) {
                            env.insert(p.to_string(), want);
                        }
                        // `{ aad: true }`, given as a literal, where `aad` is
                        // always `true`.
                        if let (Some(Ty::Obj(g)), Ty::Obj(h), true) = (env.get(p).copied(), h, c.args.iter().any(|a| super::strip(&a.expr).is_object())) {
                            if self.classes[g].object.is_some() {
                                let all = self.object_members(h, span)?;
                                let own = self.members_of(g, span)?.into_iter().map(|m| match all.iter().find(|w| w.name == m.name && w.ty == m.ty && m.literals.is_empty()) {
                                    Some(w) => w.clone(),
                                    None => m,
                                });
                                let own = self.shape(span, own.collect())?;
                                env.insert(p.to_string(), own);
                            }
                        }
                    }
                }
                // `return xs.reduce((a, b) => a + b, 0)` where `number |
                // string` is expected: the sum is a number.
                if let (Some(p), false) = (bare_name(ret), self.in_javascript) {
                    if matches!((env.get(p), wide.get(p)), (Some(Ty::Num | Ty::Str | Ty::Bool), Some(Ty::Union(_) | Ty::Opt))) {
                        wide.remove(p);
                    }
                    // The same for a `Map` where a `Map | Promise<Map>` is.
                    if let (Some(got), Some(Ty::Union(u))) = (env.get(p), wide.get(p)) {
                        let all = self.members(*u);
                        if all.len() == 2 && all.contains(got) && all.iter().any(|t| t != got && self.awaited(*t) == *got) {
                            wide.remove(p);
                        }
                    }
                }
                // `xs.map((x) => ({ id: x }))` where a `Record<string, V>[]`
                // is expected: the literal makes a record.
                let is_literal = |a: &ast::ExprOrSpread| gives_literal(&a.expr) || super::strip(&a.expr).is_object();
                let literal = !self.in_javascript && c.args.iter().any(is_literal);
                for (p, w) in wide {
                    // `Uint8Array.from(same(bytes))`, which takes other lists too,
                    // for a `same<T extends Uint8Array>(x: T): T`.
                    let bound = f.type_params.iter().flat_map(|t| &t.params).find(|t| *t.name.sym == *p).and_then(|t| t.constraint.as_ref()).filter(|_| !self.in_javascript && !name.starts_with("__"));
                    let outside = bound.is_some_and(|c| {
                        let of = self.with_types(env.clone(), HashMap::new(), || self.ty(c));
                        of.is_ok_and(|of| !self.is_unknown(of) && !self.assignable(of, w) && env.get(&p).is_some_and(|got| self.assignable(of, *got)))
                    });
                    let fits = match env.get(&p) {
                        None | Some(Ty::Null) => true,
                        Some(_) if outside => false,
                        // `get(CLOCK)` of a `Token<Clock>` gives a `Clock`,
                        // though a `Clock | null` is expected.
                        Some(_) if !self.in_javascript && f.params.iter().any(|q| self.held_by_class(super::ctors::annotation(&q.pat), &p, 0)) => false,
                        // `return xs.reduce((a, b) => ...)` of a `number[]` where
                        // a `number | null` is expected, and `xs.find(f)`.
                        Some(_) if !self.in_javascript && matches!(&*name, "__array_reduce1" | "__array_reduceRight1" | "__array_find" | "__array_findLast" | "__array_at" | "__array_pop" | "__array_shift") => false,
                        // `xs.map((n) => ({ n, more: 1 }))` where a `{ n: string }[]`
                        // is expected has all of the fields (`fresh_as`).
                        Some(&Ty::Obj(g)) if literal && matches!(&*name, "__array_map" | "__array_make") && matches!(w, Ty::Obj(c) if self.has_more(g, c)) => false,
                        // The elements of the array whose method this is. The
                        // new array becomes another one later (`fresh_as`).
                        Some(Ty::Obj(_)) if !self.in_javascript && matches!(w, Ty::Obj(_)) && name.starts_with("__array_") && matches!(super::ctors::annotation(&f.params[0].pat).map(super::strip_ts), Some(ast::TsType::TsArrayType(a)) if bare_name(&a.elem_type) == Some(&p)) => false,
                        Some(Ty::Obj(g)) if literal && self.record_value(w).is_some() && self.classes[*g].object.is_some() => true,
                        // `{ kind: "a" | "b" }`: the literal's strings are such.
                        Some(Ty::Obj(g)) if literal && matches!(w, Ty::Obj(c) if self.fits_literal(c, *g)) => true,
                        // `F extends (...a: any[]) => any` is a function, also
                        // where an `(() => void) | undefined` is expected.
                        Some(Ty::Fn(_)) if !self.in_javascript && !matches!(w, Ty::Fn(_)) && f.type_params.iter().flat_map(|t| &t.params).any(|t| *t.name.sym == *p && t.constraint.as_ref().is_some_and(|c| self.takes_function(c))) => false,
                        // `xs.map(() => [])` where a `string[][]` is expected
                        Some(Ty::Arr(_)) if !self.in_javascript && matches!(w, Ty::Arr(_)) && c.args.iter().any(|a| gives_nothing_yet(&a.expr)) => true,
                        // `run(() => xs.map((x) => ({ x })))`, where all objects
                        // of the array can have more fields.
                        Some(&got @ Ty::Arr(_)) if !self.in_javascript && !name.starts_with("__") && matches!(w, Ty::Arr(_)) && !self.assignable(w, got) && self.fits_within(w, got) => true,
                        // One of the objects that are expected, found from a
                        // literal without the types of its strings.
                        Some(Ty::Obj(g)) if !self.in_javascript && matches!(w, Ty::Union(u) if !self.is_unknown(w) && self.members(u).iter().any(|m| matches!(m, Ty::Obj(c) if self.fits_literal(*c, *g)))) => true,
                        Some(got) => *got != w && !self.is_unknown(w) && self.assignable(w, *got),
                    };
                    if fits && w != Ty::Null {
                        env.insert(p, w);
                    }
                }
            }
        }
        let mut args = Vec::new();
        for p in &tps {
            match env.get(p) {
                Some(Ty::Null) | None if self.in_javascript => args.push(self.unknown()),
                // The elements of a `null[]`.
                Some(Ty::Null) if name.starts_with("__array_") => args.push(Ty::Null),
                // What an `async` function gives, as long as only its `return
                // null` has been read.
                Some(Ty::Null) if c.type_args.is_some() && name == "__async_new" => args.push(self.unknown()),
                Some(Ty::Null) if c.type_args.is_some() => args.push(Ty::Null),
                // `keys.map((k) => [k, null])`
                Some(Ty::Null) if name == "__pair" => args.push(Ty::Null),
                Some(Ty::Null) if matches!(&*name, "__Object_fromEntries" | "__recordAs") => args.push(self.unknown()),
                Some(Ty::Null) | None => {
                    let of = f.type_params.as_ref().and_then(|t| t.params.iter().find(|t| *t.name.sym == **p));
                    // One that no parameter names, as in `get<T>(k: string): T`,
                    // is what it extends, or `unknown`.
                    // Neither can one that only arguments that are left out
                    // would tell.
                    let given = if c.args.iter().any(|a| a.spread.is_some()) { usize::MAX } else { c.args.len() };
                    // `null` or `"a"` for a `string | Component<P>` does not.
                    let tells = |i: usize| self.in_javascript || !c.args.get(i).is_some_and(|a| match super::strip(&a.expr) {
                        ast::Expr::Lit(_) => true,
                        ast::Expr::Ident(i) => &*i.sym == "undefined",
                        _ => false,
                    });
                    // `(n) => { ... }` for a `(n: T) => void` takes its types
                    // from there.
                    let takes = |i: usize| {
                        let Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(t))) = f.params.get(i).and_then(|q| super::ctors::annotation(&q.pat)).map(super::strip_ts) else { return false };
                        let plain = |q: &ast::Pat| matches!(q, ast::Pat::Ident(b) if b.type_ann.is_none());
                        !self.in_javascript && !names_type(&t.type_ann, p) && c.args.get(i).is_some_and(|a| match super::strip(&a.expr) {
                            ast::Expr::Arrow(a) => a.params.iter().all(plain),
                            ast::Expr::Fn(f) => f.function.params.iter().all(|q| plain(&q.pat)),
                            _ => false,
                        })
                    };
                    let nowhere = !f.params.iter().take(given).enumerate().any(|(i, q)| names_type(&q.pat, p) && tells(i) && !takes(i));
                    // `noop` for an `(x: T) => void`. The compiles before the last
                    // one tell where that is a mistake.
                    let nowhere = nowhere || !self.in_javascript && self.any_classes.0 == ERASED;
                    if nowhere && of.is_some_and(|t| t.default.is_none() && t.constraint.is_none()) && !name.starts_with("__") {
                        args.push(self.unknown());
                        continue;
                    }
                    // `f(x as any)` for `f<T>(g: (x: T) => void)`
                    let open = !self.in_javascript && env.get(p).is_none() && of.is_some_and(|t| t.constraint.is_none()) && !name.starts_with("__");
                    let mut any = |i: usize| c.args.get(i).is_some_and(|a| a.spread.is_none() && !matches!(super::strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_)))
                        && self.type_aside(func, &c.args[i].expr).is_ok_and(|t| self.is_unknown(t));
                    if open && (0..f.params.len().min(given)).any(|i| names_type(&f.params[i].pat, p) && any(i)) {
                        args.push(self.unknown());
                        continue;
                    }
                    // `K` of `f<K extends Kind>(s: Extract<Shape, { kind: K }>)`
                    // is any `Kind`: a type that is chosen tells nothing.
                    let chosen = env.get(p).is_none() && !self.in_javascript && !name.starts_with("__");
                    // `S` of `filter<S extends T>(f: (x: T) => x is S)`, where
                    // `f` is no guard: another version of the method takes it.
                    // `O` of `f<T, O extends R>(x: T[] | [O])`, where `x` is a `T[]`.
                    let other = |q: &ast::Param| matches!(super::ctors::annotation(&q.pat).map(super::strip_ts), Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)))
                        if u.types.iter().any(|t| !names_type(&**t, p) && tps.iter().any(|q| env.contains_key(q) && names_type(&**t, q))));
                    let nowhere = nowhere || chosen && f.params.iter().filter(|q| names_type(&q.pat, p)).all(other);
                    let nowhere = nowhere || chosen && f.params.iter().filter(|q| names_type(&q.pat, p)).all(|q| tells_by_guard(&q.pat, p));
                    // `enhancer(createStore)` for a `next: Creator<Ext>` with an
                    // `Ext extends {}`: a generic function tells nothing.
                    let empty = of.and_then(|t| t.constraint.as_deref()).is_some_and(|t| matches!(super::strip_ts(t), ast::TsType::TsTypeLit(l) if l.members.is_empty()));
                    let nowhere = nowhere || chosen && empty && f.params.iter().zip(&c.args).filter(|(q, _)| names_type(&q.pat, p)).all(|(_, a)| matches!(super::strip(&a.expr), ast::Expr::Ident(i) if self.is_generic(func, &i.sym)));
                    let Some(default) = of.and_then(|t| t.default.as_ref().or(t.constraint.as_ref().filter(|c| nowhere || chosen && (!self.literals(c, 0).is_empty() || self.ty(c) == Ok(Ty::Str))))) else {
                        return self.err(span, format!("cannot infer `{p}` of `{name}`; give it as `{name}<...>(...)`"));
                    };
                    let mut known = env.clone();
                    known.retain(|n, _| !tps.contains(n));
                    known.extend(tps.iter().cloned().zip(args.iter().copied()));
                    self.type_env.borrow_mut().push(known);
                    let ty = self.ty(default);
                    self.type_env.borrow_mut().pop();
                    let ty = ty?;
                    // `sleep(1, null)` for `sleep<T = void>(ms: number, v?: T)`
                    let null = env.get(p) == Some(&Ty::Null) && !self.assignable(ty, Ty::Null) && !name.starts_with("__");
                    args.push(if null { self.unknown() } else { ty });
                }
                Some(t) => args.push(*t),
            }
        }
        // `...args: T[]`, a new array, is an `any[]` for those that take one.
        if let (ERASED, Some(rest), false) = (self.any_classes.0, f.params.last().filter(|p| p.pat.is_rest()), self.in_javascript || name.starts_with("__")) {
            for (p, t) in tps.iter().zip(&mut args).filter(|(p, _)| names_type(&rest.pat, p)) {
                if f.type_params.iter().flat_map(|t| &t.params).any(|q| *q.name.sym == **p && q.constraint.is_none()) {
                    *t = self.unknown();
                }
            }
        }
        // `nap<void>(1)` of `nap<T>(ms: number, v?: T)`: `v` is a value.
        if !self.in_javascript && !name.starts_with("__") {
            for (p, t) in tps.iter().zip(&mut args) {
                if *t == Ty::Void && f.params.iter().any(|q| matches!(&q.pat, ast::Pat::Ident(b) if b.type_ann.as_ref().and_then(|t| super::generics::bare_name(&t.type_ann)) == Some(p))) {
                    *t = Ty::Undef;
                }
            }
        }
        Ok(args)
    }

    /// Adds the instances that earlier compiles met of method `name`, which
    /// class `id` declares with type parameters.
    pub(super) fn declare_generic_method(
        &self,
        id: usize,
        m: &ast::ClassMethod,
        name: &str,
        methods: &mut HashMap<String, (Sig, usize)>,
        generic: &mut HashMap<String, (usize, usize)>,
    ) -> R<()> {
        let tps = Self::type_params(&m.function);
        let root = match generic.get(name) {
            Some(&(_, def)) if def == id => return self.err(m.span, format!("`{name}` is declared twice")),
            Some(&(root, def)) => {
                if self.method_decl(def, name).is_some_and(|f| Self::type_params(f).len() != tps.len()) {
                    return self.err(m.span, format!("`{name}` overrides a method with another signature"));
                }
                root
            }
            None if methods.contains_key(name) => {
                return self.err(m.span, format!("`{name}` overrides a method with another signature"));
            }
            None => id,
        };
        generic.insert(name.to_string(), (root, id));
        for (inst, env) in self.method_envs(id, root, name, &tps) {
            self.type_env.borrow_mut().push(env);
            let sig = self.signature(&m.function);
            self.type_env.borrow_mut().pop();
            let mut sig = sig?;
            self.int_params(&format!("{}.{inst}", self.classes[root].name), &mut sig.params);
            if let Some((old, _)) = methods.get(&inst).filter(|_| sig.infer) {
                (sig.ret, sig.infer) = (old.ret, old.infer);
            }
            if methods.get(&inst).is_some_and(|(old, _)| *old != sig) {
                return self.err(m.span, format!("`{name}` overrides a method with another signature"));
            }
            methods.insert(inst, (sig, id));
        }
        Ok(())
    }

    /// The instances of method `name`, first declared by class `root`: their
    /// names, and what the type parameters in class `id`'s version stand for.
    fn method_envs(&self, id: usize, root: usize, name: &str, tps: &[String]) -> Vec<(String, HashMap<String, Ty>)> {
        let root = &self.classes[root].name;
        let all = self.spec.method_instances.iter().enumerate();
        let of = self.method_decl(id, name).and_then(|f| f.type_params.as_deref());
        all.filter(|(_, (c, m, k))| (c == root || c == super::generic_members::ANY_CLASS && k.len() == tps.len()) && m == name)
            .filter_map(|(i, (c, _, keys))| {
                let mut env = self.classes[id].env.clone();
                env.extend(tps.iter().cloned().zip(keys.iter().map(|k| self.key_ty(k))));
                (c == root || self.names_fit(of, &env)).then(|| (format!("{name}__g{i}"), env))
            })
            .collect()
    }

    /// Whether the names that type parameters stand for are among those of
    /// `K extends keyof Events`. Other types can have a method of the same
    /// name for the names of theirs.
    pub(super) fn names_fit(&self, of: Option<&ast::TsTypeParamDecl>, env: &HashMap<String, Ty>) -> bool {
        of.into_iter().flat_map(|d| &d.params).all(|p| {
            let (Some(c), Some(&given)) = (&p.constraint, env.get(&*p.name.sym)) else { return true };
            let never = matches!(given, Ty::Num | Ty::Int | Ty::Bool | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_));
            if !never && !matches!(given, Ty::Lit(_)) {
                return true;
            }
            let names = self.with_types(env.clone(), Default::default(), || self.literals(c, 0));
            match given {
                Ty::Lit(i) => names.is_empty() || names.contains(&format!("s{}", self.texts.borrow()[i])),
                // An `{ n: number }` where names are asked for.
                _ => names.is_empty() || !names.iter().all(|n| n.starts_with('s')),
            }
        })
    }

    /// The versions to compile of method `name` that class `id` declares:
    /// itself, or its instances.
    pub(super) fn method_versions(&self, id: usize, name: &str) -> Vec<(String, HashMap<String, Ty>)> {
        match self.classes[id].generic_methods.get(name) {
            Some(&(root, _)) => {
                let tps = Self::type_params(self.method_decl(id, name).expect("declares it"));
                self.method_envs(id, root, name, &tps)
            }
            None => vec![(name.to_string(), self.classes[id].env.clone())],
        }
    }

    /// The name in the source of a method or of an instance of one.
    pub(super) fn method_base<'n>(&'n self, name: &'n str) -> &'n str {
        let i = name.rsplit_once("__g").and_then(|(_, i)| i.parse::<usize>().ok());
        match i.and_then(|i| self.spec.method_instances.get(i)) {
            Some((_, base, _)) if name.starts_with(&**base) => base,
            _ => name,
        }
    }

    /// The method that call `c` calls on class `cid`: `m`, or the instance of
    /// it with the type arguments given or inferred.
    pub(super) fn method_called(&mut self, func: &mut Func, c: &ast::CallExpr, cid: usize, m: &ast::IdentName) -> R<String> {
        let name = m.sym.to_string();
        let Some(&(root, def)) = self.classes[cid].generic_methods.get(&name) else {
            self.infer_method(cid, &name)?;
            return Ok(name);
        };
        let f = self.method_decl(def, &name).expect("declares it");
        let mut args = self.type_args(func, c, f, &name, m.span, self.classes[def].env.clone())?;
        self.not_too_deep(&self.generic_name(root), &mut args);
        let key = (self.classes[root].name.clone(), name, args.iter().map(|t| self.ty_key(*t)).collect::<Vec<_>>());
        if let Some(i) = self.spec.method_instances.iter().position(|k| *k == key) {
            let name = format!("{}__g{i}", key.1);
            self.infer_method(cid, &name)?;
            return Ok(name);
        }
        if self.spec.method_instances.len() >= MAX_CLASS_INSTANCES {
            return self.err(m.span, format!("`{}` needs more than {MAX_CLASS_INSTANCES} instances of generic methods", m.sym));
        }
        let mut new = self.new_methods.borrow_mut();
        if !new.contains(&key) {
            new.push(key);
        }
        self.err(m.span, format!("a new instance of `{}`", m.sym))
    }

    /// Method `name` of class `cid` for values of any type, by the name that
    /// it is compiled as: a generic one with `any` for its type parameters.
    pub(super) fn method_of_any(&mut self, cid: usize, name: &str) -> R<Option<String>> {
        if self.classes[cid].methods.contains_key(name) {
            return Ok(Some(name.to_string()));
        }
        let Some(&(root, def)) = self.classes[cid].generic_methods.get(name) else { return Ok(None) };
        let f = self.method_decl(def, name).expect("declares it");
        let Some(tps) = &f.type_params else { return Ok(None) };
        self.type_env.borrow_mut().push(self.classes[def].env.clone());
        let args: R<Vec<TyKey>> = tps.params.iter().map(|p| match &p.constraint {
            Some(t) => self.ty(t).map(|t| self.ty_key(t)),
            None => Ok(self.ty_key(self.unknown())),
        }).collect();
        self.type_env.borrow_mut().pop();
        let key = (self.classes[root].name.clone(), name.to_string(), args?);
        if let Some(i) = self.spec.method_instances.iter().position(|k| *k == key) {
            let name = format!("{name}__g{i}");
            return Ok(self.classes[cid].methods.contains_key(&name).then_some(name));
        }
        let mut new = self.new_methods.borrow_mut();
        if !new.contains(&key) {
            new.push(key);
        }
        Ok(None)
    }

    /// What the arguments of `new` say of `decl`'s type parameters. Without a
    /// constructor of its own, its parent's says it of the parent's, which
    /// `extends` gives in terms of `decl`'s.
    fn infer_ctor(&mut self, func: &mut Func, decl: &'a ast::Class, args: &[ast::ExprOrSpread]) -> R<HashMap<String, Ty>> {
        let tps = Self::type_param_names(&decl.type_params);
        let mut env = HashMap::new();
        let own = decl.body.iter().find_map(|m| match m {
            ast::ClassMember::Constructor(k) => Some(k),
            _ => None,
        });
        if let Some(k) = own {
            let pats: Vec<&ast::Pat> = k
                .params
                .iter()
                .filter_map(|p| match p {
                    ast::ParamOrTsParamProp::Param(p) => Some(&p.pat),
                    _ => None,
                })
                .collect();
            if !self.in_javascript {
                self.bind_tables(func, (&decl.type_params, &pats), args, &mut env);
            }
            self.infer(func, &pats, args, &tps, &mut env)?;
            self.bind_arms(func, &decl.type_params, &pats, args, &mut env);
        } else if let (Some(ast::Expr::Ident(p)), Some(given)) = (decl.super_class.as_deref(), &decl.super_type_params) {
            if let Some(&parent) = self.generic_classes.get(&*p.sym) {
                let parents = self.infer_ctor(func, parent, args)?;
                for (name, t) in Self::type_param_names(&parent.type_params).iter().zip(&given.params) {
                    if let Some(got) = parents.get(name) {
                        self.unify(t, *got, &tps, &mut env);
                    }
                }
            }
        }
        Ok(env)
    }

    /// The type parameter `T` of a `T | A | B`, and the types of the others,
    /// which are names of types without parameters.
    fn own_or_named<'t>(&self, u: &'t ast::TsUnionType, tps: &[String]) -> Option<(&'t ast::TsType, Vec<Ty>)> {
        let is_own = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if tps.iter().any(|p| *p == *i.sym)));
        let (own, others): (Vec<&ast::TsType>, Vec<&ast::TsType>) = u.types.iter().map(|t| &**t).partition(|t| is_own(t));
        let named = |t: &&ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none());
        let [own] = own[..] else { return None };
        (!others.is_empty() && others.iter().all(named)).then_some(())?;
        Some((own, others.into_iter().map(|t| self.ty(t)).collect::<R<_>>().ok()?))
    }

    /// Whether `t` is a type of functions, or stands for one.
    fn takes_function(&self, t: &ast::TsType) -> bool {
        match super::strip_ts(t) {
            ast::TsType::TsFnOrConstructorType(_) => true,
            ast::TsType::TsTypeRef(r) => match &r.type_name {
                ast::TsEntityName::Ident(i) => self.lifted(r).is_some() || self.aliases.get(&*i.sym).is_some_and(|a| !names_type(&a.type_ann, &i.sym) && self.takes_function(&a.type_ann)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `e` calls a generic function with a type parameter that its
    /// arguments do not tell, and that is in what it returns.
    pub(super) fn told_by_hint(&self, func: &Func, e: &ast::Expr) -> bool {
        let ast::Expr::Call(c) = super::strip(e) else { return false };
        let ast::Callee::Expr(f) = &c.callee else { return false };
        let ast::Expr::Ident(i) = super::strip(f) else { return false };
        if self.in_javascript || c.type_args.is_some() || i.sym.starts_with("__") || c.args.iter().any(|a| a.spread.is_some()) || !self.is_generic(func, &i.sym) {
            return false;
        }
        let Some(f) = self.generics.get(&*i.sym) else { return false };
        let Some(ret) = &f.return_type else { return false };
        Self::type_param_names(&f.type_params).iter().any(|p| names_type(&ret.type_ann, p) && !f.params.iter().take(c.args.len()).any(|q| names_type(&q.pat, p)))
    }

    /// Of `c ? f(1) : g` where one of the two gets its type from what is
    /// expected (`told_by_hint`): the one that says the most,
    /// after the condition and whether that is false there.
    pub(super) fn hinted_arm<'e>(&self, func: &Func, e: &'e ast::Expr) -> Option<(&'e ast::Expr, bool, &'e ast::Expr)> {
        let ast::Expr::Cond(c) = super::strip(e) else { return None };
        let arms = [&c.cons, &c.alt].map(|e| super::strip(e));
        let named = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if self.is_generic(func, &i.sym));
        if !arms.iter().any(|e| named(e) || self.told_by_hint(func, e)) {
            return None;
        }
        let at = arms.iter().position(|e| e.is_call() && !self.told_by_hint(func, e)).or_else(|| arms.iter().position(|e| e.is_call()))?;
        Some((&c.test, at == 1, arms[at]))
    }

    /// Binds the type parameters from the arguments' types: first those that
    /// are not closures, then closures typed by what is known so far.
    fn infer(&mut self, func: &mut Func, params: &[&ast::Pat], args: &[ast::ExprOrSpread], tps: &[String], env: &mut HashMap<String, Ty>) -> R<()> {
        // `p ? filter((v) => p(v)) : identity`: what the call says.
        if self.in_javascript || args.iter().all(|a| self.hinted_arm(func, &a.expr).is_none()) {
            return self.infer_args(func, params, args, tps, env);
        }
        let before = func.narrow.clone();
        let mut chosen = args.to_vec();
        for a in &mut chosen {
            let Some((test, negate, e)) = self.hinted_arm(func, &a.expr) else { continue };
            let (told, e) = (self.narrowings(func, test, negate), Box::new(e.clone()));
            func.narrow_to(told);
            a.expr = e;
        }
        let r = self.infer_args(func, params, &chosen, tps, env);
        func.narrow = before;
        r
    }

    fn infer_args(&mut self, func: &mut Func, params: &[&ast::Pat], args: &[ast::ExprOrSpread], tps: &[String], env: &mut HashMap<String, Ty>) -> R<()> {
        let snap = self.snapshot();
        // A generic function by its name takes its types from what is expected.
        let generic: Vec<Span> = args.iter().filter(|a| !self.in_javascript && matches!(super::strip(&a.expr), ast::Expr::Ident(i) if self.is_generic(func, &i.sym))).map(|a| swc_common::Spanned::span(&a.expr)).collect();
        let typed = !self.in_javascript;
        let built_in = |e: &ast::Expr| typed && matches!(e, ast::Expr::Member(m) if super::desugar::names_built_in(m));
        let is_closure = |a: &ast::ExprOrSpread| matches!(super::strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) || typed && super::overloads::written(&a.expr) || built_in(super::strip(&a.expr)) || generic.contains(&swc_common::Spanned::span(&a.expr));
        fn ann(p: &ast::Pat) -> Option<&ast::TsType> {
            match p {
                ast::Pat::Ident(b) => b.type_ann.as_ref().map(|t| &*t.type_ann),
                ast::Pat::Rest(r) => r.type_ann.as_ref().map(|t| &*t.type_ann),
                _ => None,
            }
        }
        // `...ps: { [K in keyof T]: P<T[K]> }`: each argument is a `P` of one
        // element of the tuple `T`.
        let given = |i: usize| args.get(i..).filter(|a| typed && !a.is_empty() && a.iter().all(|a| a.spread.is_none())).unwrap_or_default().len();
        let each = params.last().filter(|p| matches!(p, ast::Pat::Rest(_))).and_then(|p| of_each(ann(p)?, tps, given(params.len() - 1)));
        // `ps: [...T]` and `ps: [...{ [K in keyof T]: P<T[K]> }]` say that a
        // literal is a tuple: the same for its elements.
        let listed = (params.iter().zip(args).enumerate()).find_map(|(i, (p, a))| {
            let ast::TsType::TsTupleType(t) = super::strip_ts(ann(p).filter(|_| typed && a.spread.is_none())?) else { return None };
            let [ast::TsTupleElement { ty, .. }] = &t.elem_types[..] else { return None };
            let ast::TsType::TsRestType(r) = &**ty else { return None };
            let elems: Option<Vec<&ast::ExprOrSpread>> = match super::strip(&a.expr) {
                ast::Expr::Array(l) => l.elems.iter().map(|e| e.as_ref().filter(|e| e.spread.is_none())).collect(),
                _ => None,
            };
            Some((i, &*r.type_ann, elems.filter(|e| !e.is_empty())))
        });
        let in_list = each.is_none();
        let each = each.or_else(|| listed.as_ref().and_then(|(_, t, elems)| of_each(t, tps, elems.as_ref()?.len())));
        let items: Vec<String> = each.iter().flat_map(|(_, all)| (0..all.len()).map(item_name)).collect();
        let whole = tps;
        let tps = &[tps, &items[..]].concat()[..];
        let mut pairs: Vec<(&ast::TsType, &ast::ExprOrSpread)> = Vec::new();
        let mut gathered = None;
        for (i, p) in params.iter().enumerate() {
            let Some(t) = ann(p) else { continue };
            if let Some((_, of, elems)) = listed.as_ref().filter(|l| l.0 == i && in_list) {
                match (&each, elems) {
                    (Some(e), Some(elems)) => pairs.extend(e.1.iter().zip(elems.iter().copied())),
                    (None, Some(_)) => {}
                    _ => pairs.push((*of, &args[i])),
                }
                continue;
            }
            match (p, super::strip_ts(t)) {
                (ast::Pat::Rest(_), _) if each.is_some() => pairs.extend(each.iter().flat_map(|e| &e.1).zip(&args[i..])),
                // Each argument is an element, but one that is spread.
                (ast::Pat::Rest(_), ast::TsType::TsArrayType(of)) => {
                    pairs.extend(args.iter().skip(i).map(|a| (if a.spread.is_some() { t } else { &*of.elem_type }, a)));
                }
                // `...args: Array<T | Scheduler>`
                (ast::Pat::Rest(_), of @ ast::TsType::TsTypeRef(r)) if typed && matches!(generic_name(of), Some("Array" | "ReadonlyArray")) && r.type_params.as_ref().is_some_and(|p| p.params.len() == 1) => {
                    let one = &*r.type_params.as_ref().expect("just seen").params[0];
                    pairs.extend(args.iter().skip(i).map(|a| (if a.spread.is_some() { t } else { one }, a)));
                }
                // `...args: A`: all of them are the tuple `A`.
                (ast::Pat::Rest(_), ast::TsType::TsTypeRef(r)) if matches!(&r.type_name, ast::TsEntityName::Ident(n) if tps.iter().any(|p| *p == *n.sym)) => {
                    let ast::TsEntityName::Ident(n) = &r.type_name else { unreachable!() };
                    if env.get(&*n.sym).is_none_or(|t| *t == Ty::Null) {
                        gathered = Some((n.sym.to_string(), i, t));
                    }
                }
                // `...args: [...first: I, last: (...xs: Of<I>) => R]`: the last
                // ones have their types, and those before are the tuple `I`.
                (ast::Pat::Rest(_), ast::TsType::TsTupleType(l)) if typed && first_rest(l, tps).is_some_and(|(_, last)| given(i) >= last.len()) => {
                    let (name, last) = first_rest(l, tps).expect("just seen");
                    let (before, after) = args[i..].split_at(given(i) - last.len());
                    pairs.extend(last.iter().map(|e| &*e.ty).zip(after));
                    if !env.contains_key(name) {
                        let mut types = Vec::new();
                        for a in before {
                            types.push(self.aside(func, &a.expr)?.0);
                        }
                        env.insert(name.to_string(), self.tuple_of(l.span, &types)?);
                    }
                }
                _ => pairs.extend(args.get(i).map(|a| (t, a))),
            }
        }
        // The values of a `type Tree<T> = Map<string, T | Tree<T>>` are
        // `unknown`: what another argument says of `T` comes first.
        let nested = |t: &ast::TsType| match super::strip_ts(t) {
            ast::TsType::TsTypeRef(r) => r.type_name.as_ident().and_then(|i| self.aliases.get(&*i.sym)).is_some_and(|a| has_cut(&a.type_ann)),
            _ => false,
        };
        if typed && pairs.len() > 1 {
            pairs.sort_by_key(|(t, _)| nested(t));
        }
        let mut result = Ok(());
        let mut late = None;
        // Calls that give a function, as `by((x) => x.v)` in `xs.map(by(...))`.
        let mut calls = Vec::new();
        let mut objects = Vec::new();
        for (t, a) in pairs.iter().filter(|(_, a)| is_closure(a)) {
            self.infer_told(func, t, &a.expr, tps, env);
        }
        // `reduce((o: any, k) => o?.[k], start)`: the type of `start` is not
        // that of what the function gives.
        for (t, a) in pairs.iter().filter(|_| typed) {
            let (ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)), ast::Expr::Arrow(a)) = (super::strip_ts(t), super::strip(&a.expr)) else { continue };
            for (p, own) in f.params.iter().zip(&a.params) {
                let (ast::TsFnParam::Ident(p), ast::Pat::Ident(own)) = (p, own) else { continue };
                let any = own.type_ann.as_ref().is_some_and(|t| !t.span.is_dummy() && matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword));
                let Some(name) = p.type_ann.as_ref().and_then(|t| bare_name(&t.type_ann)).filter(|n| any && tps.iter().any(|p| p == n)) else { continue };
                let mut others = pairs.iter().filter(|(_, a)| !is_closure(a));
                if others.clone().any(|(t, _)| bare_name(t) == Some(name)) && others.all(|(t, _)| bare_name(t) == Some(name) || !names_type(*t, name)) {
                    env.entry(name.to_string()).or_insert(self.unknown());
                }
            }
        }
        for (t, a) in pairs.iter().filter(|(_, a)| !is_closure(a)) {
            // `match(x, { a: (x) => ..., b: ... })` with an
            // `arms: { [K in T["type"]]: (x: ...) => R }`.
            if let (ast::Expr::Object(o), Some((_, over, _)), false) = (super::strip(&a.expr), mapped_over(t), self.in_javascript) {
                if !matches!(over, ast::TsType::TsTypeOperator(_)) {
                    objects.push((*t, o));
                    continue;
                }
            }
            // `take(2)` for an `Op<T, A>`: only what is expected tells of what.
            if self.told_by_hint(func, &a.expr) && self.takes_function(t) {
                calls.push(swc_common::Spanned::span(&a.expr));
                continue;
            }
            if let Err(e) = self.infer_from(func, t, &a.expr, tps, env) {
                if !self.in_javascript && matches!(super::strip(&a.expr), ast::Expr::Call(_)) {
                    calls.push(swc_common::Spanned::span(&a.expr));
                }
                if let (ast::Expr::Object(o), false) = (super::strip(&a.expr), self.in_javascript) {
                    objects.push((*t, o));
                    continue;
                }
                // `table(rows, [{ key: "id", show: (v) => ... }])`
                if let (ast::Expr::Array(a), ast::TsType::TsArrayType(of), false) = (super::strip(&a.expr), super::strip_ts(t), self.in_javascript) {
                    let of_one: Vec<_> = a.elems.iter().flatten().filter_map(|e| if let ast::Expr::Object(o) = super::strip(&e.expr) { Some((&*of.elem_type, o)) } else { None }).collect();
                    if !of_one.is_empty() && of_one.len() == a.elems.len() {
                        objects.extend(of_one);
                        continue;
                    }
                }
                // It may need the types that the others give, as the function
                // in `f(rows, [{ show: (v) => ... }])` does.
                late.get_or_insert(e);
            }
        }
        // `memo([a, b], (x, y) => ...)`: the function takes what `[...D]` is.
        if let (Some((_, of, Some(elems))), true) = (&listed, in_list && typed) {
            let name = bare_name(of).filter(|n| tps.iter().any(|p| p == n) && !env.contains_key(*n));
            // Of a function, if all of its parameters have a type.
            let open = |a: &ast::ExprOrSpread| match super::strip(&a.expr) {
                ast::Expr::Arrow(f) => !f.params.iter().all(|p| ann(p).is_some()),
                _ => is_closure(a),
            };
            let name = name.filter(|_| !elems.iter().any(|a| open(a)));
            let types: Option<Vec<Ty>> = name.and_then(|_| elems.iter().map(|a| self.aside(func, &a.expr).ok().map(|t| t.0)).collect());
            if let (Some(name), Some(types)) = (name, types) {
                env.insert(name.to_string(), self.tuple_of(swc_common::Spanned::span(*of), &types)?);
            }
        }
        let is_closure = |a: &ast::ExprOrSpread| is_closure(a) || calls.contains(&swc_common::Spanned::span(&a.expr));
        if let Some(e) = late.filter(|_| calls.is_empty() && !whole.iter().all(|p| env.contains_key(p))) {
            result = Err(e);
        }
        for (t, o) in objects {
            if result.is_ok() {
                result = self.infer_object(func, t, o, tps, env);
            }
        }
        if result.is_ok() {
            for (t, a) in pairs.iter().filter(|(_, a)| is_closure(a)) {
                // The closure's parameters as far as they are known.
                let mut known = env.clone();
                if self.erases() {
                    // The type arguments of a class do not say what `T` is.
                    whole.iter().for_each(|p| _ = known.entry(p.clone()).or_insert(self.unknown()));
                }
                self.type_env.borrow_mut().push(known);
                // `((x: T) => U) | null`.
                let of = match super::strip_ts(t) {
                    ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => {
                        let is_fn = |t: &&Box<ast::TsType>| matches!(super::strip_ts(t), ast::TsType::TsFnOrConstructorType(_));
                        u.types.iter().find(is_fn).map_or(super::strip_ts(t), |t| super::strip_ts(t))
                    }
                    t => t,
                };
                let hint = match of {
                    ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)) => {
                        let params = self.ts_params(&ft.params);
                        let this = !self.in_javascript && matches!(ft.params.first(), Some(ast::TsFnParam::Ident(b)) if &*b.id.sym == "this");
                        params.ok().map(|(params, rest)| self.fn_type(Sig { params, ret: Ty::Void, rest, infer: false, this, tells: None }))
                    }
                    ast::TsType::TsTypeRef(r) if self.lifted(r).is_some() => {
                        let params = self.lifted_params(r);
                        params.map(|(params, rest)| self.fn_type(Sig { params, ret: Ty::Void, rest, infer: false, this: false, tells: None }))
                    }
                    ast::TsType::TsTypeRef(r) => self.alias_params(r).map(|(params, rest)| self.fn_type(Sig { params, ret: Ty::Void, rest, infer: false, this: false, tells: None })),
                    _ => None,
                };
                self.type_env.borrow_mut().pop();
                self.hint_params_only = true;
                // `(w) => [[w, 1]]` for a `(w: T) => Iterable<[K, V]>`.
                let given = match of {
                    ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)) if !self.in_javascript => super::pairs::fixed(&a.expr, &ft.type_ann.type_ann),
                    _ => None,
                };
                // `() => null` tells less than what is expected of the call.
                let null = !self.in_javascript && !self.null_tells && matches!(super::strip(&a.expr), ast::Expr::Arrow(a) if a.return_type.is_none() && matches!(&*a.body, ast::ArrowFunctionBody::Expr(e) if matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Null(_)))));
                let got = match null {
                    true => self.err(swc_common::Spanned::span(&a.expr), NEEDS_RETURN),
                    false => self.aside_hint(func, given.as_ref().unwrap_or(&a.expr), hint),
                };
                self.hint_params_only = false;
                match got {
                    Ok((got, _)) => {
                        match of {
                            ast::TsType::TsTypeRef(r) if self.lifted(r).is_some() => self.unify_lifted(r, got, tps, env),
                            _ => self.unify(of, got, tps, env),
                        }
                        self.widen(func, of, got, &pairs, env);
                    }
                    // What it gives may need the types that the others gave,
                    // as in `provide(token, () => ({ log: (s) => ... }))`.
                    Err(_) if !self.in_javascript && tps.iter().all(|p| env.contains_key(p)) => {}
                    Err(e) => {
                        result = Err(e);
                        break;
                    }
                }
            }
        }
        if let Some((p, all)) = each {
            let types: Vec<Option<Ty>> = items.iter().map(|n| env.remove(n)).collect();
            if let (Some(types), false, true) = (types.into_iter().collect::<Option<Vec<Ty>>>(), env.contains_key(&p), result.is_ok()) {
                env.insert(p, self.tuple_of(swc_common::Spanned::span(&all[0]), &types)?);
            }
        }
        if let (Some((_, of, Some(elems))), true) = (&listed, in_list && result.is_ok()) {
            if let Some(name) = bare_name(of).filter(|n| tps.iter().any(|p| p == n) && !env.contains_key(*n)) {
                let mut types = Vec::new();
                for a in elems {
                    types.push(self.aside(func, &a.expr)?.0);
                }
                env.insert(name.to_string(), self.tuple_of(swc_common::Spanned::span(*of), &types)?);
            }
        }
        if let (Some((name, i, t)), true) = (gathered.filter(|g| !env.contains_key(&g.0)), result.is_ok()) {
            let given = args.get(i..).unwrap_or_default();
            let ty = match given {
                [one] if one.spread.is_some() => self.aside(func, &one.expr)?.0,
                all => {
                    let mut types = Vec::new();
                    for a in all {
                        types.push(self.aside(func, &a.expr)?.0);
                    }
                    self.tuple_of(swc_common::Spanned::span(t), &types)?
                }
            };
            env.insert(name, ty);
        }
        self.restore(snap);
        result
    }

    /// The parameters of `F<T>`, where `type F<T> = (x: T) => ...`, as far as
    /// the type arguments are known.
    fn alias_params(&self, r: &ast::TsTypeRef) -> Option<(Vec<Ty>, bool)> {
        let ast::TsEntityName::Ident(i) = &r.type_name else { return None };
        let alias = self.aliases.get(&*i.sym)?;
        let ft = match super::strip_ts(&alias.type_ann) {
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)) => Ok(ft),
            // `type Op<T, R> = Unary<Box<T>, Box<R>>`
            ast::TsType::TsTypeRef(of) if !self.in_javascript && matches!(&of.type_name, ast::TsEntityName::Ident(n) if n.sym != i.sym) => Err(of),
            _ => return None,
        };
        let given = r.type_params.iter().flat_map(|g| &g.params).map(|t| self.ty(t).ok());
        let env = Self::type_param_names(&alias.type_params).into_iter().zip(given).filter_map(|(n, t)| Some((n, t?))).collect();
        self.type_env.borrow_mut().push(env);
        let ft = match ft {
            Ok(ft) => ft,
            Err(of) => {
                let params = self.alias_params(of);
                self.type_env.borrow_mut().pop();
                return params;
            }
        };
        let params = self.ts_params(&ft.params);
        self.type_env.borrow_mut().pop();
        params.ok()
    }

    /// The function of `G<T, U>`, which stands for a parameter's type such as
    /// `<K extends keyof T>(v: T[K], k: K) => U` (`generic_members.rs`).
    fn lifted(&self, r: &ast::TsTypeRef) -> Option<(Vec<String>, &'a ast::TsMethodSignature)> {
        let ast::TsEntityName::Ident(i) = &r.type_name else { return None };
        let d = self.generic_objects.get(&*i.sym).filter(|_| !self.in_javascript)?;
        let [ast::TsTypeElement::TsMethodSignature(m)] = d.members else { return None };
        let call = m.type_params.is_some() && matches!(&*m.key, ast::Expr::Ident(k) if &*k.sym == super::objects::CALL);
        call.then(|| (Self::type_param_names(d.type_params), m))
    }

    /// Its parameters, as far as the types are known: its own type parameters
    /// are any of what they extend.
    fn lifted_params(&self, r: &ast::TsTypeRef) -> Option<(Vec<Ty>, bool)> {
        let (names, m) = self.lifted(r)?;
        let given = r.type_params.iter().flat_map(|g| &g.params).map(|t| self.ty(t).ok());
        let env = names.into_iter().zip(given).filter_map(|(n, t)| Some((n, t?))).collect();
        self.type_env.borrow_mut().push(env);
        for p in m.type_params.iter().flat_map(|t| &t.params) {
            let ty = p.constraint.as_ref().and_then(|c| self.ty(c).ok()).unwrap_or_else(|| self.unknown());
            if let Some(known) = self.type_env.borrow_mut().last_mut() {
                known.insert(p.name.sym.to_string(), ty);
            }
        }
        let params = self.ts_params(&m.params);
        self.type_env.borrow_mut().pop();
        params.ok()
    }

    /// What the result of a `got` for it tells of the type arguments.
    fn unify_lifted(&self, r: &ast::TsTypeRef, got: Ty, tps: &[String], env: &mut HashMap<String, Ty>) {
        let (Some((names, m)), Ty::Fn(f)) = (self.lifted(r), got) else { return };
        let Some(ret) = &m.type_ann else { return };
        let mut inner = HashMap::new();
        self.unify(&ret.type_ann, self.sig_of(f).ret, &names, &mut inner);
        for (name, t) in names.iter().zip(r.type_params.iter().flat_map(|g| &g.params)) {
            if let Some(got) = inner.get(name) {
                self.unify(t, *got, tps, env);
            }
        }
    }

    /// In JavaScript a closure's parameter has the type of all that comes into
    /// it. If an argument alone gave its type parameter, as `init` does in
    /// `xs.reduce(f, init)`, that can be a narrower type.
    fn widen(&self, func: &Func, of: &ast::TsType, got: Ty, pairs: &[(&ast::TsType, &ast::ExprOrSpread)], env: &mut HashMap<String, Ty>) {
        let (ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)), Ty::Fn(f)) = (of, got) else { return };
        if !self.loose_arrays(func) {
            return;
        }
        let name = |t: &ast::TsType| match super::strip_ts(t) {
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) => Some(i.sym.to_string()),
            _ => None,
        };
        let given = |p: &String| pairs.iter().any(|(t, _)| name(t).as_ref() == Some(p));
        let sig = self.sig_of(f);
        for (q, ty) in ft.params.iter().zip(sig.params) {
            let ast::TsFnParam::Ident(ast::BindingIdent { type_ann: Some(t), .. }) = q else { continue };
            if let Some(p) = name(&t.type_ann).filter(|p| env.contains_key(p) && given(p)) {
                env.insert(p, if ty == Ty::Int { Ty::Num } else { ty });
            }
        }
        // What it gives comes back in.
        if let Some(p) = name(&ft.type_ann.type_ann).filter(given) {
            if env.get(&p).is_some_and(|t| sig.ret != Ty::Void && (self.is_unknown(sig.ret) || !self.assignable(*t, sig.ret))) {
                env.insert(p, self.unknown());
            }
        }
    }

    /// The type of `{ add: (s, n: number) => ... }` for an `A extends
    /// Record<string, (s: S, ...args: any[]) => S>`: the types of parameters
    /// without one come from there, with the `S` that other arguments give.
    fn bind_functions(&mut self, func: &mut Func, (types, params): (&Option<Box<ast::TsTypeParamDecl>>, &[&ast::Pat]), args: &[ast::ExprOrSpread], tps: &[String], env: &mut HashMap<String, Ty>) {
        for p in types.iter().flat_map(|t| &t.params) {
            let Some(of) = p.constraint.as_ref().filter(|_| !env.contains_key(&*p.name.sym)) else { continue };
            let Some(i) = params.iter().position(|q| super::ctors::annotation(q).and_then(bare_name) == Some(&*p.name.sym)) else { continue };
            let Some(ast::Expr::Object(o)) = args.get(i).filter(|a| a.spread.is_none()).map(|a| super::strip(&a.expr)) else { continue };
            if self.type_aside(func, &args[i].expr).is_ok() {
                continue;
            }
            let mut known = env.clone();
            let others = |k: &usize| *k != i && *k < args.len();
            let pats: Vec<&ast::Pat> = (0..params.len()).filter(others).map(|k| params[k]).collect();
            let rest: Vec<ast::ExprOrSpread> = (0..params.len()).filter(others).map(|k| args[k].clone()).collect();
            let _ = self.infer(func, &pats, &rest, tps, &mut known);
            let Ok(of) = self.with_types(known, HashMap::new(), || self.ty(of)) else { continue };
            let mut inner = self.type_env.borrow().last().cloned().unwrap_or_default();
            let mut o = o.clone();
            for prop in &mut o.props {
                let ast::PropOrSpread::Prop(prop) = prop else { continue };
                let (key, pats, returns): (_, Vec<&mut ast::Pat>, _) = match &mut **prop {
                    ast::Prop::KeyValue(kv) => match &mut *kv.value {
                        ast::Expr::Arrow(a) => (&kv.key, a.params.iter_mut().collect(), Some(&mut a.return_type).filter(|_| !a.is_async)),
                        ast::Expr::Fn(f) => (&kv.key, f.function.params.iter_mut().map(|p| &mut p.pat).collect(), None),
                        _ => continue,
                    },
                    ast::Prop::Method(m) => (&m.key, m.function.params.iter_mut().map(|p| &mut p.pat).collect(), None),
                    _ => continue,
                };
                let Some(name) = super::objects::prop_name(key) else { continue };
                let value = self.record_value(of).or_else(|| if let Ty::Obj(c) = of { self.field(c, &name).map(|f| f.1) } else { None });
                let Some(Ty::Fn(f)) = value.map(|t| self.non_nullish(t)) else { continue };
                let sig = self.sig_of(f);
                let given = sig.params.len() - usize::from(sig.rest);
                // `(s) => ({ ...s, n: 1 })` gives an `S`.
                if let (Some(slot @ None), Ty::Obj(_), false) = (returns, sig.ret, self.is_unknown(sig.ret)) {
                    let name = format!("%c{}", inner.len());
                    *slot = Some(Box::new(ast::TsTypeAnn { span: o.span, type_ann: Box::new(super::library::type_named(&name, o.span)) }));
                    inner.insert(name, sig.ret);
                }
                for (pat, ty) in pats.into_iter().zip(&sig.params[..given]) {
                    let slot = match pat {
                        ast::Pat::Ident(b) => &mut b.type_ann,
                        ast::Pat::Object(o) => &mut o.type_ann,
                        ast::Pat::Array(a) => &mut a.type_ann,
                        _ => continue,
                    };
                    if slot.is_none() {
                        let name = format!("%c{}", inner.len());
                        *slot = Some(Box::new(ast::TsTypeAnn { span: o.span, type_ann: Box::new(super::library::type_named(&name, o.span)) }));
                        inner.insert(name, *ty);
                    }
                }
            }
            self.type_env.borrow_mut().push(inner);
            let got = self.type_aside(func, &ast::Expr::Object(o));
            self.type_env.borrow_mut().pop();
            if let Ok(t) = got {
                env.insert(p.name.sym.to_string(), t);
            }
        }
    }

    /// Binds what the object literal `o` says of the type parameters, where a
    /// `ts` is expected: each property as an argument for the type of the
    /// member, so that `{ map: (x) => x + 1 }` can leave out the type of `x`.
    fn infer_object(&mut self, func: &mut Func, ts: &ast::TsType, o: &ast::ObjectLit, tps: &[String], env: &mut HashMap<String, Ty>) -> R<()> {
        // The members, and for `Visitor<R>`, its type parameters and arguments.
        let mapped = mapped_over(ts);
        let (members, given, types): (&[ast::TsTypeElement], Vec<(String, &ast::TsType)>, Option<&Option<Box<ast::TsTypeParamDecl>>>) = match super::strip_ts(ts) {
            _ if mapped.is_some() => (&[], Vec::new(), None),
            ast::TsType::TsTypeLit(l) => (&l.members, Vec::new(), None),
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(ta), .. }) => {
                let (params, members) = match (self.generic_objects.get(&*i.sym), self.aliases.get(&*i.sym).map(|a| (&a.type_params, super::strip_ts(&a.type_ann)))) {
                    (Some(d), _) => (d.type_params, d.members),
                    (None, Some((params, ast::TsType::TsTypeLit(l)))) => (params, &l.members[..]),
                    _ => return Ok(()),
                };
                (members, Self::type_param_names(params).into_iter().zip(ta.params.iter().map(|t| &**t)).collect(), Some(params))
            }
            _ => return Ok(()),
        };
        let (mut pats, mut args) = (Vec::new(), Vec::new());
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let (key, value) = match &**p {
                ast::Prop::KeyValue(kv) => (&kv.key, (*kv.value).clone()),
                ast::Prop::Method(m) => (&m.key, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                _ => continue,
            };
            let Some(name) = super::objects::prop_name(key) else { continue };
            let is = |k: &ast::Expr| matches!(k, ast::Expr::Ident(k) if *k.sym == *name);
            let ty = members.iter().find_map(|m| match m {
                ast::TsTypeElement::TsPropertySignature(p) if is(&p.key) => p.type_ann.as_ref().map(|t| (*t.type_ann).clone()),
                ast::TsTypeElement::TsMethodSignature(m) if is(&m.key) && m.type_params.is_none() => m.type_ann.as_ref().map(|ret| {
                    ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ast::TsFnType { span: m.span, params: m.params.clone(), type_params: None, type_ann: ret.clone() }))
                }),
                _ => None,
            });
            let ty = ty.or_else(|| {
                let (key, _, of) = mapped?;
                let mut of = of.clone();
                swc_ecma_visit::VisitMutWith::visit_mut_with(&mut of, &mut KeyAs { key, name: &name });
                Some(of)
            });
            let Some(ty) = ty else { continue };
            let span = swc_common::Spanned::span(&ty);
            let id = ast::Ident::new_no_ctxt("%p".into(), span);
            pats.push(ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty) })) }));
            args.push(super::records::arg(value));
        }
        let pats: Vec<&ast::Pat> = pats.iter().collect();
        if given.is_empty() {
            if let (Some(types), false) = (self.inferred.clone(), self.in_javascript) {
                self.bind_functions(func, (&Some(types), &pats), &args, tps, env);
            }
            return self.infer(func, &pats, &args, tps, env);
        }
        // What is known of the type parameters that the arguments name.
        let mut inner = HashMap::new();
        for (name, t) in &given {
            self.type_env.borrow_mut().push(env.clone());
            let ty = self.ty(t);
            self.type_env.borrow_mut().pop();
            if let Ok(ty) = ty {
                inner.insert(name.clone(), ty);
            }
        }
        let names: Vec<String> = given.iter().map(|g| g.0.clone()).collect();
        if let (Some(types), false) = (types, self.in_javascript) {
            self.bind_functions(func, (types, &pats), &args, &names, &mut inner);
        }
        self.infer(func, &pats, &args, &names, &mut inner)?;
        for (name, t) in given {
            if let Some(got) = inner.get(&name) {
                self.unify(t, *got, tps, env);
            }
        }
        Ok(())
    }

    /// Binds what `ts` (a parameter's declared type) says of the type
    /// parameters, given the argument `e`. An array literal where tuples are
    /// expected is one.
    pub(super) fn infer_from(&mut self, func: &mut Func, ts: &ast::TsType, e: &ast::Expr, tps: &[String], env: &mut HashMap<String, Ty>) -> R<()> {
        let mut ts = super::strip_ts(ts);
        let whole = ts;
        if let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) = ts {
            let array = |t: &&Box<ast::TsType>| matches!(super::strip_ts(t), ast::TsType::TsArrayType(_) | ast::TsType::TsTupleType(_));
            if let Some(t) = u.types.iter().find(array) {
                ts = super::strip_ts(t);
            }
        }
        if let ast::Expr::Array(a) = super::strip(e) {
            let plain = a.elems.iter().flatten().filter(|e| e.spread.is_none());
            match ts {
                ast::TsType::TsTupleType(t) => {
                    for (t, e) in t.elem_types.iter().zip(plain) {
                        self.infer_from(func, &t.ty, &e.expr, tps, env)?;
                    }
                    return Ok(());
                }
                ast::TsType::TsArrayType(t) if matches!(super::strip_ts(&t.elem_type), ast::TsType::TsTupleType(_)) && a.elems.iter().flatten().all(|e| e.spread.is_none()) => {
                    // In `[["a", []], ["b", ["x"]]]` the second pair says more.
                    let (last, first): (Vec<_>, Vec<_>) = plain.partition(|e| !self.in_javascript && super::filled::has_empty(&e.expr));
                    for e in first.into_iter().chain(last) {
                        self.infer_from(func, &t.elem_type, &e.expr, tps, env)?;
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
        self.infer_phantom(func, ts, e, tps, env);
        self.infer_told(func, ts, e, tps, env);
        let (got, _) = self.aside(func, e)?;
        // `list(x)` for a `T | T[]`, where `x` is one or an array of them.
        let several = matches!(got, Ty::Union(_)) && !self.is_unknown(got);
        // A `Set` for an `Iterable<T> | T[]`.
        let iterated = matches!(got, Ty::Obj(_)) && matches!(whole, ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) if u.types.iter().any(|t| generic_name(t) == Some("Iterable")));
        let several = !self.in_javascript && (several || iterated);
        self.unify(if several { whole } else { ts }, got, tps, env);
        Ok(())
    }

    /// `list(x)` for a `list<T>(x: T | T[] | undefined)`, where `x` is a
    /// `number | string | string[]`: no `T` fits an array of one of several
    /// types as it is, so there is a call for each that `x` can be.
    pub(super) fn call_for_each(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let (ast::Callee::Expr(callee), None, false) = (&c.callee, &c.type_args, self.in_javascript || func.name.starts_with("__")) else { return Ok(None) };
        let ast::Expr::Ident(i) = &**callee else { return Ok(None) };
        let Some(f) = self.generics.get(&*i.sym).copied().filter(|_| func.binding(&i.sym).is_none()) else { return Ok(None) };
        let tps = Self::type_params(f);
        let ([p], Some(a)) = (&tps[..], c.args.first()) else { return Ok(None) };
        let Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u))) = f.params.first().and_then(|q| super::ctors::annotation(&q.pat)).map(super::strip_ts) else { return Ok(None) };
        let list = u.types.iter().any(|t| matches!(super::strip_ts(t), ast::TsType::TsArrayType(a) if bare_name(&a.elem_type) == Some(p)));
        if !list || a.spread.is_some() || f.params.iter().skip(1).any(|q| names_type(&q.pat, p)) || matches!(super::strip(&a.expr), ast::Expr::Lit(_) | ast::Expr::Array(_) | ast::Expr::Object(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
            return Ok(None);
        }
        let Ok(Ty::Union(m)) = self.type_aside(func, &a.expr) else { return Ok(None) };
        let Some((_, of)) = self.one_or_more(u, &tps, m) else { return Ok(None) };
        let all = self.members(m);
        let lists: Vec<Ty> = all.iter().filter_map(|t| if let Ty::Arr(k) = t { Some(self.elem(*k)) } else { None }).collect();
        if lists.iter().all(|t| *t == of) {
            return Ok(None);
        }
        let got = self.expr(func, &a.expr)?;
        let ty = self.each_member(func, c.span, got, all, |this, func, one, t| {
            let of = match t {
                Ty::Arr(k) => this.elem(k),
                Ty::Null | Ty::Undef => lists[0],
                t => t,
            };
            let mut c = c.clone();
            c.args[0] = super::records::arg(one);
            let name = "%each";
            let params = vec![Box::new(super::library::type_named(name, c.span))];
            c.type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: c.span, params }));
            let mut env = this.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert(name.into(), of);
            this.type_env.borrow_mut().push(env);
            let r = this.call_one(func, &c);
            this.type_env.borrow_mut().pop();
            r
        })?;
        self.forget_assigned(func, &c.args);
        super::narrow::forget_elements(func);
        Ok(Some(ty))
    }

    /// For a `T | T[] | undefined`, `T` and what it is where a value of one of
    /// the types `m` is given.
    fn one_or_more(&self, u: &ast::TsUnionType, tps: &[String], m: usize) -> Option<(String, Ty)> {
        let left: Vec<&ast::TsType> = u.types.iter().filter(|t| nullish_keyword(t).is_none()).map(|t| super::strip_ts(t)).collect();
        let [a, b] = left[..] else { return None };
        let list = |t: &ast::TsType| match t {
            ast::TsType::TsArrayType(a) => bare_name(&a.elem_type).map(str::to_string),
            _ => None,
        };
        let (one, of) = if let Some(of) = list(b) { (a, of) } else { (b, list(a)?) };
        if bare_name(one) != Some(&of) || !tps.contains(&of) {
            return None;
        }
        let mut all = Vec::new();
        let mut lists = 0;
        for t in self.members(m) {
            match t {
                _ if u.types.iter().any(|x| nullish_keyword(x) == Some(t)) => {}
                Ty::Arr(k) => {
                    lists += 1;
                    match self.elem(k) {
                        Ty::Union(e) if !self.is_unknown(Ty::Union(e)) => all.extend(self.members(e)),
                        t => all.push(t),
                    }
                }
                t => all.push(t),
            }
        }
        if lists == 0 || all.iter().any(|t| self.is_unknown(*t)) {
            return None;
        }
        Some((of, self.union_of(all)))
    }

    /// Binds what `ts` (a parameter's declared type) says of the type
    /// parameters, given the argument's type `got`.
    pub(super) fn unify(&self, ts: &ast::TsType, got: Ty, tps: &[String], env: &mut HashMap<String, Ty>) {
        let got = if let Ty::Lit(_) = got { Ty::Str } else { got };
        // A function with fields of its own, where a function is expected.
        let got = match super::strip_ts(ts) {
            ast::TsType::TsFnOrConstructorType(_) => self.call_type(got).unwrap_or(got),
            _ => got,
        };
        // An `any` where a function is expected gives anything, and a function
        // that may be missing gives what it gives.
        if let Ty::Union(u) = got {
            let function = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(_)));
            let of = match super::strip_ts(ts) {
                ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().map(|t| &**t).find(|t| function(t)),
                t => Some(t).filter(|t| function(t)),
            };
            if let Some(of) = of {
                if let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) = super::strip_ts(of) {
                    if self.is_unknown(got) {
                        return self.unify(&f.type_ann.type_ann, got, tps, env);
                    }
                }
                if let Some(f) = self.members(u).into_iter().find(|m| matches!(m, Ty::Fn(_))) {
                    return self.unify(of, f, tps, env);
                }
            }
        }
        // A `Stack<T>`, which extends `Array<T>`, where a `T[]` is expected.
        let array = |t: &ast::TsType| match super::strip_ts(t) {
            ast::TsType::TsArrayType(_) => true,
            ast::TsType::TsTypeRef(r) => matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Array" | "ReadonlyArray")),
            _ => false,
        };
        let got = match self.list_of(got) {
            Some((_, items)) if array(ts) => items,
            _ => got,
        };
        match (super::strip_ts(ts), got) {
            // `Tree<T>` of a `Tree<number> | undefined`.
            (ast::TsType::TsTypeRef(ast::TsTypeRef { type_params: Some(_), type_name: ast::TsEntityName::Ident(i), .. }), Ty::Union(_))
                if !self.aliases.contains_key(&*i.sym) && matches!(self.non_nullish(got), Ty::Obj(_) | Ty::Arr(_)) =>
            {
                self.unify(ts, self.non_nullish(got), tps, env)
            }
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
                    let Some(ta) = &r.type_params else { return };
                    if let ("Record", [_, value], Some(v)) = (&*i.sym, &ta.params[..], self.record_value(got)) {
                        return self.unify(value, v, tps, env);
                    }
                    // `{ a: 1 }` for a `Record<K, number>`: `K` is a string.
                    if let ("Record", [key, value], Ty::Obj(c)) = (&*i.sym, &ta.params[..], got) {
                        if self.classes[c].object.is_some() && !self.is_tuple(c) && !self.class_ids.contains_key("Record") {
                            self.unify(key, Ty::Str, tps, env);
                            let types: Vec<Ty> = self.named(c).map(|f| f.1).collect();
                            // `[]` alone says less than the others.
                            let empty = |t: &Ty| matches!(t, Ty::Arr(k) if self.is_unknown(self.elem(*k)));
                            let first = types.iter().find(|t| !empty(t)).or(types.first());
                            if let Some(t) = first {
                                self.unify(value, *t, tps, env);
                            }
                            return;
                        }
                    }
                    if let ("Partial" | "Required", [of], false) = (&*i.sym, &ta.params[..], self.aliases.contains_key(&*i.sym)) {
                        return self.unify(of, got, tps, env);
                    }
                    // An alias or object type with type parameters: what its
                    // declaration says of them, and that of what stands for them.
                    let alias = self.aliases.get(&*i.sym).map(|t| (&t.type_params, Err(&*t.type_ann)));
                    let decl = alias.or_else(|| self.generic_objects.get(&*i.sym).map(|d| (d.type_params, Ok(d.members))));
                    let same = matches!(got, Ty::Obj(c) if matches!(&self.classes[c].generic, Some((g, _)) if *g == *i.sym));
                    let iterates = matches!(&*i.sym, "Iterable" | "Iterator" | "IterableIterator");
                    if let (Some((params, body)), false) = (decl, same || iterates) {
                        let (names, mut inner) = (Self::type_param_names(params), HashMap::new());
                        match body {
                            Err(t) => self.unify(t, got, &names, &mut inner),
                            Ok(members) => self.unify_members(members, got, &names, &mut inner),
                        }
                        // `const t: Table<Events>` says what the fields do not.
                        if let Some((_, Some(args))) = self.alias_args.borrow().get(&*i.sym).and_then(|all| all.iter().find(|a| a.0 == got)) {
                            for (name, t) in names.iter().zip(args) {
                                inner.entry(name.clone()).or_insert(*t);
                            }
                        }
                        for (name, t) in names.iter().zip(&ta.params) {
                            if let Some(got) = inner.get(name) {
                                self.unify(t, *got, tps, env);
                            }
                        }
                        return;
                    }
                    let (1, "Array" | "ReadonlyArray" | "ArrayLike" | "Readonly") = (ta.params.len(), &*i.sym) else {
                        return self.unify_class(&i.sym, &ta.params, got, tps, env);
                    };
                    match (&*i.sym, got) {
                        ("Readonly", got) => self.unify(&ta.params[0], got, tps, env),
                        (_, Ty::Arr(k)) => self.unify(&ta.params[0], self.elem(k), tps, env),
                        _ => {}
                    }
                }
            }
            // `O extends undefined ? () => T : (o?: O) => T` of a function.
            (ast::TsType::TsConditionalType(c), Ty::Fn(_)) => {
                for of in [&c.true_type, &c.false_type] {
                    if matches!(super::strip_ts(of), ast::TsType::TsFnOrConstructorType(_)) {
                        self.unify(of, got, tps, env);
                    }
                }
            }
            (ast::TsType::TsTypeLit(l), got) => self.unify_members(&l.members, got, tps, env),
            (ts @ ast::TsType::TsMappedType(_), got) if !self.in_javascript => {
                if let Some((p, of)) = self.unmapped(ts, got, tps) {
                    // `A` of `{ [K in keyof S]: Reducer<S[K], A> }`
                    let others: Vec<String> = tps.iter().filter(|t| **t != p).cloned().collect();
                    if let (ast::TsType::TsMappedType(ast::TsMappedType { type_ann: Some(value), .. }), Ty::Obj(c), false) = (ts, got, others.is_empty()) {
                        for (_, t) in self.named(c).cloned().collect::<Vec<_>>() {
                            self.unify(value, t, &others, env);
                        }
                    }
                    if matches!(env.get(&p), None | Some(Ty::Null)) {
                        env.insert(p, of);
                    }
                }
            }
            // `T | Promise<T>`, for a value or a promise of one.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got)
                if matches!(&u.types[..], [t, p] if is_promise_of(p, t) || is_promise_of(t, p)) =>
            {
                let value = usize::from(is_promise_of(&u.types[0], &u.types[1]));
                let got = match self.awaited(got) {
                    Ty::Void => Ty::Undef,
                    t => t,
                };
                self.unify(&u.types[value], got, tps, env);
            }
            // `T | null` for a number, and `T | Promise<T> | undefined` or
            // `Awaitable<T> | undefined`: without what can be missing.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got) if self.or_missing(u, got, tps) => {
                let left: Vec<Ty> = match got {
                    Ty::Union(m) => self.members(m).into_iter().filter(|m| !u.types.iter().any(|t| nullish_keyword(t) == Some(*m))).collect(),
                    one => vec![one],
                };
                let types: Vec<Box<ast::TsType>> = u.types.iter().filter(|t| nullish_keyword(t).is_none()).cloned().collect();
                if !left.is_empty() {
                    let rest = match <[Box<ast::TsType>; 1]>::try_from(types) {
                        Ok([one]) => *one,
                        Err(types) => ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span: u.span, types })),
                    };
                    self.unify(&rest, self.union_of(left), tps, env);
                }
            }
            // `T | T[] | undefined` for a `number | string | string[]`: one of
            // them, or an array of them.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), Ty::Union(m)) if !self.in_javascript && self.one_or_more(u, tps, m).is_some() => {
                let (p, of) = self.one_or_more(u, tps, m).expect("just checked");
                if matches!(env.get(&p), None | Some(Ty::Null)) {
                    env.insert(p, of);
                }
            }
            // `Iterable<T> | T[]` for a `Set<number>`.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), Ty::Obj(_))
                if !self.in_javascript && u.types.iter().any(|t| super::strip_ts(t).is_ts_array_type()) && u.types.iter().any(|t| generic_name(t) == Some("Iterable")) =>
            {
                u.types.iter().filter(|t| generic_name(t) == Some("Iterable")).for_each(|t| self.unify(t, got, tps, env));
            }
            // An `any` for an `ArrayLike<T> | Iterable<T>`: `T` is any type.
            (t @ ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got)
                if !self.in_javascript && self.is_unknown(got) && u.types.iter().filter(|t| generic_name(t).is_some()).count() > 1 =>
            {
                for p in tps.iter().filter(|p| names_type(t, p)) {
                    env.entry(p.clone()).or_insert(got);
                }
            }
            // `A<T> | B<T> | T | null`: each member for what it can be.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got)
                if matches!(got, Ty::Union(_)) || u.types.iter().filter(|t| generic_name(t).is_some() || matches!(super::strip_ts(t), ast::TsType::TsTypeLit(_))).count() > 1 =>
            {
                use ast::TsKeywordTypeKind as K;
                let mut left = if let Ty::Union(m) = got { self.members(m) } else { vec![got] };
                let mut own = None;
                for t in &u.types {
                    let takes = |m: &Ty| match super::strip_ts(t) {
                        ast::TsType::TsKeywordType(k) => matches!(
                            (k.kind, m),
                            (K::TsNullKeyword, Ty::Null)
                                | (K::TsUndefinedKeyword, Ty::Undef)
                                | (K::TsNumberKeyword, Ty::Num | Ty::Int)
                                | (K::TsStringKeyword, Ty::Str)
                                | (K::TsBooleanKeyword, Ty::Bool)
                        ),
                        ast::TsType::TsArrayType(_) => matches!(m, Ty::Arr(_)),
                        t if self.is_function_type(t) => matches!(m, Ty::Fn(_)),
                        ast::TsType::TsTypeLit(l) => matches!(m, Ty::Obj(c) if self.like(&l.members, *c)),
                        t if matches!(generic_name(t), Some("AsyncIterable" | "AsyncIterableIterator")) => matches!(m, Ty::Obj(c) if self.classes[*c].methods.contains_key("@asyncIterator") || self.field(*c, "@asyncIterator").is_some()),
                        t if matches!(generic_name(t), Some("Iterable" | "IterableIterator")) => matches!(m, Ty::Arr(_) | Ty::Str) || self.iterated(*m).is_some(),
                        t @ ast::TsType::TsTypeRef(r) if r.type_params.is_none() && !self.in_javascript && !tps.iter().any(|p| names_type(t, p)) => matches!(m, Ty::Obj(_)) && self.ty(t).is_ok_and(|t| t == *m),
                        t => matches!((generic_name(t), m), (Some(n), Ty::Obj(c)) if matches!(&self.classes[*c].generic, Some((g, _)) if *g == *n)),
                    };
                    if let Some(i) = left.iter().position(takes) {
                        self.unify(t, left.remove(i), tps, env);
                    } else if matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if tps.iter().any(|p| *p == *i.sym))) {
                        own = Some(t);
                    }
                }
                if let (Some(t), false) = (own, left.is_empty()) {
                    self.unify(t, self.union_of(left), tps, env);
                }
            }
            // `(() => T) | (new () => T) | null` for a function or a class.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), Ty::Fn(_)) if u.types.iter().any(|t| self.is_function_type(t)) => {
                u.types.iter().filter(|t| self.is_function_type(t)).for_each(|t| self.unify(t, got, tps, env));
            }
            // `T | Scheduler` for a number, or for any object but a `Scheduler`.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got) if !self.in_javascript && (!got.nullish() || got == Ty::Undef) && self.own_or_named(u, tps).is_some() => {
                let (own, others) = self.own_or_named(u, tps).expect("just seen");
                if !others.contains(&got) {
                    self.unify(own, got, tps, env);
                }
            }
            // `Node<T> | null` for a `Node<number>`.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), got @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))) => {
                let mut rest = u.types.iter().filter(|t| {
                    use ast::TsKeywordTypeKind as K;
                    !matches!(&***t, ast::TsType::TsKeywordType(k) if matches!(k.kind, K::TsNullKeyword | K::TsUndefinedKeyword | K::TsStringKeyword | K::TsNumberKeyword | K::TsBooleanKeyword))
                });
                if let (Some(t), None) = (rest.next(), rest.next()) {
                    self.unify(t, got, tps, env);
                }
            }
            // `P & { key?: string }`: all of the object is a `P`.
            (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(all)), Ty::Obj(_)) => {
                all.types.iter().for_each(|t| self.unify(t, got, tps, env));
            }
            (ast::TsType::TsArrayType(a), Ty::Arr(k)) => self.unify(&a.elem_type, self.elem(k), tps, env),
            // `[...D]` is the tuple `D`.
            (ast::TsType::TsTupleType(t), got) if !self.in_javascript && matches!(&t.elem_types[..], [one] if one.ty.is_ts_rest_type()) => {
                if let ast::TsType::TsRestType(r) = &*t.elem_types[0].ty {
                    self.unify(&r.type_ann, got, tps, env);
                }
            }
            // `[w.length, 1]` where nothing said yet that it is a pair.
            (ast::TsType::TsTupleType(t), Ty::Arr(k)) => t.elem_types.iter().for_each(|t| self.unify(&t.ty, self.elem(k), tps, env)),
            (ast::TsType::TsTupleType(t), Ty::Obj(c)) => {
                for (i, t) in t.elem_types.iter().enumerate() {
                    if let Some((_, ty)) = self.field(c, &i.to_string()) {
                        self.unify(&t.ty, ty, tps, env);
                    }
                }
            }
            (ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ft)), Ty::Fn(g)) => {
                let mut sig = self.sig_of(g);
                // One of the two has a `this`.
                let this = matches!(ft.params.first(), Some(ast::TsFnParam::Ident(b)) if &*b.id.sym == "this");
                let skipped = (!self.in_javascript && this && !sig.this) as usize;
                if !self.in_javascript && sig.this && !this {
                    sig.params.remove(0);
                }
                // `(...args: A) => R`: `A` is the tuple of all.
                if let Some((ast::TsFnParam::Rest(r), before)) = ft.params.split_last() {
                    let left = sig.params.get(before.len() - skipped.min(before.len())..).unwrap_or_default();
                    let all = match left {
                        [one] if sig.rest => Ok(*one),
                        _ if sig.rest => Err(String::new()),
                        all => self.tuple_of(r.span, all),
                    };
                    if let (Some(ta), Ok(all)) = (&r.type_ann, all) {
                        self.unify(&ta.type_ann, all, tps, env);
                    }
                }
                // `(a: A, b: B) => C` of a `(...xs: number[]) => number`: both
                // are numbers.
                let last = sig.params.len().saturating_sub(1);
                let taken = |i: usize| match (sig.rest, sig.params.get(i.min(last))) {
                    (true, Some(Ty::Arr(k))) if i >= last => Some(self.elem(*k)),
                    _ => sig.params.get(i).copied(),
                };
                for (q, t) in ft.params.iter().skip(skipped).enumerate().filter_map(|(i, q)| Some((q, taken(i)?))) {
                    if let ast::TsFnParam::Ident(b) = q {
                        if let Some(ta) = &b.type_ann {
                            // `(o?: T) => R`: the `undefined` is not of `T`.
                            let t = if b.id.optional && !self.is_unknown(t) { self.non_nullish_undefined(t) } else { t };
                            self.unify(&ta.type_ann, t, tps, env);
                        }
                    }
                }
                self.unify(&ft.type_ann.type_ann, sig.ret, tps, env);
            }
            _ => {}
        }
    }

    /// Whether the object type `g` is a `c` with more fields.
    fn has_more(&self, g: usize, c: usize) -> bool {
        let plain = |c: usize| self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none();
        let more = |f: &(String, Ty)| self.field(c, &f.0).is_none() && !self.classes[c].methods.contains_key(&f.0);
        plain(g) && plain(c) && self.assignable(Ty::Obj(c), Ty::Obj(g)) && self.named(g).any(more)
    }

    /// For `ts`, a `{ [K in keyof T]: Schema<T[K]> }`, `T` and what it is
    /// where a `got` is given: each field of `got` says what `T[K]` is.
    fn unmapped(&self, ts: &ast::TsType, got: Ty, tps: &[String]) -> Option<(String, Ty)> {
        const ITEM: &str = "%item";
        let (key, ast::TsType::TsTypeOperator(o), of) = mapped_over(ts)? else { return None };
        let p = bare_name(&o.type_ann).filter(|n| o.op == ast::TsTypeOperatorOp::KeyOf && tps.iter().any(|p| p == n))?;
        let mut of = of.clone();
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut of, &mut ItemAs { object: p, key, name: ITEM });
        let names = [ITEM.to_string()];
        let one = |ty: Ty| {
            let mut env = HashMap::new();
            self.unify(&of, ty, &names, &mut env);
            env.remove(ITEM)
        };
        let made = match got {
            Ty::Arr(k) => self.array(one(self.elem(k))?),
            Ty::Obj(c) if self.is_tuple(c) => {
                let types: Option<Vec<Ty>> = self.named(c).map(|f| one(f.1)).collect();
                self.tuple_of(swc_common::Spanned::span(ts), &types?).ok()?
            }
            Ty::Obj(c) if self.classes[c].object.is_some() && self.record_value(got).is_none() => {
                let mut members = self.members_of(c, swc_common::Spanned::span(ts)).ok()?;
                for m in &mut members {
                    (m.ty, m.literals, m.strings) = (one(m.ty)?, Vec::new(), Vec::new());
                }
                self.shape(swc_common::Spanned::span(ts), members).ok()?
            }
            _ => return None,
        };
        Some((p.to_string(), made))
    }

    /// Whether union `u` in TypeScript is a type parameter, a type and its
    /// promise, or an alias with type arguments, or else `null` or `undefined`.
    fn or_missing(&self, u: &ast::TsUnionType, got: Ty, tps: &[String]) -> bool {
        let rest: Vec<&ast::TsType> = u.types.iter().map(|t| &**t).filter(|t| nullish_keyword(t).is_none()).collect();
        !self.in_javascript && rest.len() < u.types.len() && !matches!(got, Ty::Null | Ty::Undef | Ty::Void) && !self.is_unknown(got)
            && match rest[..] {
                [t] => bare_name(t).is_some_and(|n| tps.iter().any(|p| p == n)) && !matches!(got, Ty::Union(_)) || generic_name(t).is_some_and(|n| self.aliases.contains_key(n)),
                [t, p] => is_promise_of(p, t) || is_promise_of(t, p),
                _ => false,
            }
    }

    /// Whether `t` is a `Token<p>` or a union with one, where `Token` is a
    /// generic class: its instances for two types are not the same.
    fn held_by_class(&self, t: Option<&ast::TsType>, p: &str, depth: usize) -> bool {
        match t.map(super::strip_ts) {
            Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u))) => u.types.iter().any(|t| self.held_by_class(Some(t), p, depth)),
            Some(ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(given), .. })) => {
                let Some(at) = given.params.iter().position(|t| bare_name(t) == Some(p)) else { return false };
                if self.generic_classes.contains_key(&*i.sym) {
                    return !(self.at)(self.generic_classes[&*i.sym].span).starts_with("library.ts:");
                }
                let alias = self.aliases.get(&*i.sym).filter(|_| depth < 5);
                alias.and_then(|a| Some((a, a.type_params.as_ref()?.params.get(at)?))).is_some_and(|(a, q)| self.held_by_class(Some(&a.type_ann), &q.name.sym, depth + 1))
            }
            _ => false,
        }
    }

    /// Whether `t` is a type of functions, or an alias of one.
    fn is_function_type(&self, t: &ast::TsType) -> bool {
        let function = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsFnOrConstructorType(_));
        function(t) || matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_name.as_ident().and_then(|i| self.aliases.get(&*i.sym)).is_some_and(|a| function(&a.type_ann)))
    }

    /// `Box<T>` for a `Box<number>` or a subclass of it.
    fn unify_class(&self, name: &str, params: &[Box<ast::TsType>], got: Ty, tps: &[String], env: &mut HashMap<String, Ty>) {
        // It is a `Box<any>`, whatever the program says that it is of.
        let own = |c: usize| self.classes[c].object.is_some() && self.classes[c].generic.as_ref().is_some_and(|(g, _)| self.erases_object(g).is_some());
        if matches!(got, Ty::Obj(c) if self.is_erased(c) || own(c)) {
            return;
        }
        if let ("Iterable" | "Iterator" | "IterableIterator" | "__Iterable" | "__Iterator", Some(t)) = (name, params.first()) {
            let item = match got {
                Ty::Arr(k) => Some(self.elem(k)),
                Ty::Str => Some(Ty::Str),
                t => self.iterated(t).or_else(|| self.next_value(t)),
            };
            if let Some(item) = item {
                self.unify(t, item, tps, env);
            }
            return;
        }
        let Ty::Obj(c) = got else { return };
        let mut c = Some(c);
        while let Some(k) = c {
            if let Some((g, args)) = &self.classes[k].generic {
                if g == name {
                    for (t, a) in params.iter().zip(args) {
                        self.unify(t, *a, tps, env);
                    }
                    return;
                }
            }
            c = self.classes[k].parent;
        }
    }

    /// Whether class `c` has all these fields, with the same literals.
    fn like(&self, members: &[ast::TsTypeElement], c: usize) -> bool {
        members.iter().all(|m| {
            let ast::TsTypeElement::TsPropertySignature(p) = m else { return true };
            let (ast::Expr::Ident(k), Some(t)) = (&*p.key, &p.type_ann) else { return true };
            let literals = self.literals(&t.type_ann, 0);
            self.field(c, &k.sym).is_some() && (literals.is_empty() || self.classes[c].literals.get(&*k.sym).is_none_or(|l| *l == literals))
        })
    }

    /// The fields and methods of an object type, for a `got` that has them.
    fn unify_members(&self, members: &[ast::TsTypeElement], got: Ty, tps: &[String], env: &mut HashMap<String, Ty>) {
        if let (Some(value), Some(v)) = (super::records::index_signature(members), self.record_value(got)) {
            return self.unify(value, v, tps, env);
        }
        let Ty::Obj(c) = got else { return };
        for m in members {
            match m {
                ast::TsTypeElement::TsPropertySignature(p) => {
                    let (ast::Expr::Ident(k), Some(t)) = (&*p.key, &p.type_ann) else { continue };
                    if let Some((_, ty)) = self.field(c, &k.sym) {
                        self.unify(&t.type_ann, ty, tps, env);
                    }
                }
                ast::TsTypeElement::TsMethodSignature(m) => {
                    let (ast::Expr::Ident(k), Some(ret)) = (&*m.key, &m.type_ann) else { continue };
                    let sig = match (self.classes[c].methods.get(&*k.sym), self.field(c, &k.sym)) {
                        (Some((sig, _)), _) => sig.clone(),
                        (_, Some((_, Ty::Fn(f)))) => self.sig_of(f),
                        _ => continue,
                    };
                    self.unify(&ret.type_ann, sig.ret, tps, env);
                }
                _ => {}
            }
        }
    }

    /// The instances asked for so far from number `i` on, and those they
    /// ask for. `i` becomes the number of the next one.
    pub(super) fn compile_instances(&mut self, out: &mut String, i: &mut usize) -> R<()> {
        while *i < self.instances.len() {
            let (name, args) = self.instances[*i].clone();
            let inst = self.instance_name(*i);
            let f: &'a ast::Function = self.generics[&*name];
            self.deepest = self.at_the_deepest(&name, &args);
            let env: HashMap<String, Ty> = Self::type_params(f).into_iter().zip(args).collect();
            let state = self.compiling();
            self.type_env.borrow_mut().push(env);
            let code = self.compile_fn(&inst, f);
            self.deepest = false;
            self.type_env.borrow_mut().pop();
            match code {
                Ok(code) => out.push_str(&code),
                Err(e) => self.leave_out(e, state)?,
            }
            *i += 1;
        }
        Ok(())
    }
}

/// The type of `null` and `undefined`, if `t` is one of them.
fn nullish_keyword(t: &ast::TsType) -> Option<Ty> {
    match super::strip_ts(t) {
        ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNullKeyword => Some(Ty::Null),
        ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsUndefinedKeyword => Some(Ty::Undef),
        _ => None,
    }
}

/// Whether `p` is `Promise<t>` for a name `t`.
fn is_promise_of(p: &ast::TsType, t: &ast::TsType) -> bool {
    let name = |t: &ast::TsType| match t {
        ast::TsType::TsTypeRef(r) => match &r.type_name {
            ast::TsEntityName::Ident(i) => Some(i.sym.clone()),
            _ => None,
        },
        _ => None,
    };
    let ast::TsType::TsTypeRef(r) = p else { return false };
    let args = r.type_params.as_ref().map_or(&[][..], |a| &a.params[..]);
    name(p).is_some_and(|n| &*n == "Promise") && matches!(args, [a] if name(a).is_some() && name(a) == name(t))
}

/// The type of the function that `f` returns, if that is all it does. What
/// that one returns is not known.
fn returned_function(f: &ast::Function) -> Option<ast::TsType> {
    let [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] = &f.body.as_ref()?.stmts[..] else { return None };
    let nothing = |span| ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsVoidKeyword });
    match super::strip(e) {
        ast::Expr::Arrow(a) if a.type_params.is_none() => super::desugar::fn_type(a.params.iter(), &nothing(a.span), a.span),
        ast::Expr::Fn(g) if g.function.type_params.is_none() => super::desugar::fn_type(g.function.params.iter().map(|p| &p.pat), &nothing(g.function.span), g.function.span),
        _ => None,
    }
}

struct Names<'n>(&'n str, bool);

impl swc_ecma_visit::Visit for Names<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 |= *i.sym == *self.0;
    }
}

/// Whether it is a `(x: T) => x is p`, with `p` nowhere else.
fn tells_by_guard(q: &ast::Pat, p: &str) -> bool {
    let ast::Pat::Ident(ast::BindingIdent { type_ann: Some(t), .. }) = q else { return false };
    let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) = super::strip_ts(&t.type_ann) else { return false };
    matches!(&*f.type_ann.type_ann, ast::TsType::TsTypePredicate(g) if g.type_ann.as_ref().is_some_and(|t| matches!(&*t.type_ann, ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if &*i.sym == p))))
}

/// Whether the type of parameter `p` names `t`.
/// The last way to compile a program, in `Compiler::any_classes`.
pub(super) const ERASED: u8 = 3;

fn names_type<N>(p: &N, t: &str) -> bool
where
    N: for<'n> swc_ecma_visit::VisitWith<Names<'n>>,
{
    let mut n = Names(t, false);
    p.visit_with(&mut n);
    n.1
}

/// Whether `cycles.rs` made one of several types in it `unknown`.
fn has_cut(t: &ast::TsType) -> bool {
    struct Unknown(bool);
    impl swc_ecma_visit::Visit for Unknown {
        fn visit_ts_union_type(&mut self, u: &ast::TsUnionType) {
            self.0 |= u.types.iter().any(|t| matches!(&**t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsUnknownKeyword));
            swc_ecma_visit::VisitWith::visit_children_with(u, self);
        }
    }
    let mut found = Unknown(false);
    swc_ecma_visit::VisitWith::visit_with(t, &mut found);
    found.0
}

/// `K`, `X` and `T` of `{ [K in X]: T }`.
fn mapped_over(t: &ast::TsType) -> Option<(&str, &ast::TsType, &ast::TsType)> {
    let ast::TsType::TsMappedType(m) = super::strip_ts(t) else { return None };
    Some((&m.type_param.name.sym, super::strip_ts(m.type_param.constraint.as_ref()?), m.type_ann.as_ref()?))
}

/// The name of the type of argument `i` in `of_each`.
fn item_name(i: usize) -> String {
    format!("%item{i}")
}

/// Of `[...first: I, last: A, ...]`, where `I` is one of `tps`: `I` and the
/// elements after it.
fn first_rest<'t>(t: &'t ast::TsTupleType, tps: &[String]) -> Option<(&'t str, &'t [ast::TsTupleElement])> {
    let (first, last) = t.elem_types.split_first().filter(|(_, last)| !last.is_empty())?;
    let ast::TsType::TsRestType(r) = &*first.ty else { return None };
    let name = bare_name(&r.type_ann).filter(|n| tps.iter().any(|p| p == n))?;
    let plain = |e: &ast::TsTupleElement| !matches!(&*e.ty, ast::TsType::TsRestType(_) | ast::TsType::TsOptionalType(_));
    last.iter().all(plain).then_some((name, last))
}

/// `T` of `{ [K in keyof T]: P<T[K]> }`, and `P<%item0>`, `P<%item1>`, ... for
/// `count` arguments that are the tuple `T`.
fn of_each(ts: &ast::TsType, tps: &[String], count: usize) -> Option<(String, Vec<ast::TsType>)> {
    let (key, ast::TsType::TsTypeOperator(o), of) = mapped_over(ts)? else { return None };
    let p = bare_name(&o.type_ann).filter(|n| count > 0 && o.op == ast::TsTypeOperatorOp::KeyOf && tps.iter().any(|p| p == n))?;
    let one = |i: usize| {
        let mut of = of.clone();
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut of, &mut ItemAs { object: p, key, name: &item_name(i) });
        of
    };
    Some((p.to_string(), (0..count).map(one).collect()))
}

/// Puts the type `name` for `object[key]`.
struct ItemAs<'n> {
    object: &'n str,
    key: &'n str,
    name: &'n str,
}

impl swc_ecma_visit::VisitMut for ItemAs<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsIndexedAccessType(i) = super::strip_ts(t) {
            if bare_name(&i.obj_type) == Some(self.object) && bare_name(&i.index_type) == Some(self.key) {
                *t = super::library::type_named(self.name, i.span);
                return;
            }
        }
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(t, self);
    }
}

/// Puts the literal type `"name"` for type parameter `key`.
struct KeyAs<'n> {
    key: &'n str,
    name: &'n str,
}

impl swc_ecma_visit::VisitMut for KeyAs<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsTypeRef(r) = t {
            if matches!(&r.type_name, ast::TsEntityName::Ident(i) if *i.sym == *self.key) {
                *t = ast::TsType::TsLitType(ast::TsLitType { span: r.span, lit: ast::TsLit::Str(self.name.into()) });
                return;
            }
        }
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(t, self);
    }
}
