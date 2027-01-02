//! Classes, `null` and arrays: WasmGC structs and arrays.

use std::fmt::Write as _;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::names::inside;
use super::objects::field_name;
use super::records::Missing;
use super::{Class, Compiler, Func, Kind, R, Slot, Ty, Var};

/// The backing array a growable array gets on its first `push` when full.
const MIN_CAPACITY: u32 = 4;

/// Where an assignment stores: the code that pushes the object (and index)
/// is kept so it can go before the value.
pub(super) enum Place {
    Var(Var),
    /// `get` reads the field of the object on the stack, `set` stores in it.
    Field {
        obj: String,
        get: String,
        set: String,
        class: usize,
        idx: usize,
    },
    Elem {
        arr: String,
        ty: String,
        index: String,
    },
}

/// Whether the constructor of `class` gives its field `name` a value in a
/// statement of its own.
fn set_at_once(class: &ast::Class, name: &str) -> bool {
    let sets = |s: &ast::Stmt| {
        let ast::Stmt::Expr(e) = s else { return false };
        let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) = &*e.expr else { return false };
        m.obj.is_this() && matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *name)
    };
    class.body.iter().any(|m| matches!(m, ast::ClassMember::Constructor(c) if c.body.as_ref().is_some_and(|b| b.stmts.iter().any(sets))))
}

impl<'a> Compiler<'a> {
    /// Whether class `c` of the language has instances whose other properties
    /// the library keeps apart: `__opaque` there.
    pub(super) fn is_opaque(&self, c: usize) -> bool {
        let class = &self.classes[c];
        let name = class.generic.as_ref().map_or(&*class.name, |g| &*g.0);
        matches!(name, "Promise" | "Map" | "Set" | "Date" | "RegExp" | "Generator" | "AsyncGenerator" | "WeakMap" | "WeakSet" | "WeakRef" | "ArrayBuffer" | "DataView") || super::grown::TYPED.contains(&name)
    }

    pub(super) fn wt(&self, ty: Ty) -> String {
        match ty {
            Ty::Int | Ty::Bool => "i32".into(),
            Ty::Num | Ty::Opt => "f64".into(),
            Ty::Void => String::new(),
            Ty::Lit(_) => self.wt(Ty::Str),
            Ty::Null => "nullref".into(),
            Ty::Undef => "(ref null $Und)".into(),
            Ty::Obj(c) if self.open(c) => "(ref null $O)".into(),
            Ty::Obj(c) => format!("(ref null ${})", self.cname(c)),
            Ty::Str => "(ref null $S)".into(),
            Ty::Arr(a) if self.grows(a) => format!("(ref null $V{a})"),
            Ty::Arr(a) => format!("(ref null {})", super::typed::array_name(a)),
            Ty::Fn(_) => "(ref null $CL)".into(),
            Ty::Union(_) | Ty::Any => "eqref".into(),
        }
    }

    /// Whether arrays of type `Ty::Arr(a)` can grow (see `Spec::grow`).
    pub(super) fn grows(&self, a: usize) -> bool {
        (self.spec.array_ids && a >= super::typed::STORES.len()) || self.spec.grow.contains(&self.tn(Ty::Arr(a)))
    }

    /// Makes a `$V{k}` of the elements and the length on the stack.
    pub(super) fn new_growing(&self, k: usize) -> String {
        format!("{}struct.new $V{k}", if self.spec.array_ids { "i32.const 0\n" } else { "" })
    }

    pub(super) fn zero(&self, ty: Ty) -> &'static str {
        match ty {
            Ty::Int | Ty::Bool => "i32.const 0",
            Ty::Num => "f64.const 0",
            Ty::Opt => super::opt::UNDEFINED,
            _ if self.takes_undefined(ty) => "global.get $undef",
            _ => "ref.null none",
        }
    }

    /// A type as TypeScript writes it, for errors.
    pub(super) fn tn(&self, ty: Ty) -> String {
        match ty {
            Ty::Int | Ty::Num => "number".into(),
            Ty::Lit(i) => format!("{:?}", self.texts.borrow()[i]),
            Ty::Opt => "number | undefined".into(),
            Ty::Bool => "boolean".into(),
            Ty::Void => "void".into(),
            Ty::Null => "null".into(),
            Ty::Undef => "undefined".into(),
            Ty::Obj(c) => self.classes[c].shown.clone(),
            Ty::Arr(a) if a < super::typed::STORES.len() => super::typed::STORES[a].0.into(),
            Ty::Arr(a) => match self.elem(a) {
                t @ (Ty::Union(_) | Ty::Fn(_)) if !self.is_unknown(t) => format!("({})[]", self.tn(t)),
                t => format!("{}[]", self.tn(t)),
            },
            Ty::Str => "string".into(),
            Ty::Fn(f) => self.fn_type_name(f),
            Ty::Any => "object".into(),
            Ty::Union(u) if self.members(u).len() == 6 && self.members(u).contains(&Ty::Any) => "unknown".into(),
            Ty::Union(u) => self.members(u).iter().map(|m| self.tn(*m)).collect::<Vec<_>>().join(" | "),
        }
    }

    pub(super) fn subclass(&self, mut c: usize, of: usize) -> bool {
        loop {
            if c == of {
                return true;
            }
            match self.classes[c].parent {
                Some(p) => c = p,
                None => return false,
            }
        }
    }

    pub(super) fn assignable(&self, want: Ty, got: Ty) -> bool {
        want == got
            || (want.numeric() && got.numeric())
            || match (want, got) {
                (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_), Ty::Null) => true,
                (Ty::Obj(a), Ty::Obj(b)) => self.subclass(b, a) || self.wasm_class(a) == self.wasm_class(b) || self.conforms(a, b) || self.promise_goes(want, got).is_some(),
                (Ty::Union(u), g) => self.in_union(u, g),
                // `Circle | Square` as a `Shape`.
                (Ty::Obj(_), Ty::Union(u)) if !self.in_javascript => self.members(u).iter().all(|m| matches!(m, Ty::Obj(_) | Ty::Null) && self.assignable(want, *m)),
                (Ty::Opt, Ty::Union(u)) => self.members(u).iter().all(|m| matches!(m, Ty::Num | Ty::Undef)),
                (Ty::Opt, Ty::Num | Ty::Int | Ty::Undef) | (Ty::Num, Ty::Opt) => true,
                (Ty::Any, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) => true,
                (Ty::Arr(_), Ty::Obj(_)) => self.list_of(got).is_some_and(|(_, items)| items == want),
                (Ty::Fn(w), Ty::Fn(g)) => self.fn_fits(w, g),
                (Ty::Fn(_), Ty::Obj(_)) => self.call_type(got).is_some_and(|f| self.assignable(want, f)),
                _ => false,
            }
    }

    /// What `setTimeout` gives.
    fn timer(&self, span: Span) -> R<Ty> {
        self.wanted.borrow_mut().insert("__Timer".into());
        match self.class_ids.get("__Timer") {
            Some(c) => Ok(Ty::Obj(*c)),
            None => self.err(span, "the class of timers is in the next compile"),
        }
    }

    pub(super) fn array(&self, elem: Ty) -> Ty {
        // `Json[]` made of a `Json`, which has the member `unknown[]` for it.
        let elem = match elem {
            Ty::Union(u) if self.any_classes.0 > 1 && self.members(u).iter().any(|m| matches!(m, Ty::Arr(k) if self.is_unknown(self.elem(*k)))) => self.unknown(),
            // An `any[]` goes where a `Box<any>[]` is, and the other way round.
            Ty::Obj(c) if self.is_erased(c) => self.unknown(),
            // `R[]` of a function that gives nothing.
            Ty::Void => Ty::Undef,
            t => t,
        };
        let mut arrays = self.arrays.borrow_mut();
        let own = super::typed::STORES.len();
        let i = match arrays.iter().skip(own).position(|t| *t == elem) {
            Some(i) => i + own,
            None => {
                arrays.push(elem);
                arrays.len() - 1
            }
        };
        Ty::Arr(i)
    }

    pub(super) fn elem(&self, a: usize) -> Ty {
        self.arrays.borrow()[a]
    }

    pub(super) fn ty(&self, t: &ast::TsType) -> R<Ty> {
        use ast::TsKeywordTypeKind as K;
        let unsupported =
            "this type is not supported yet";
        match t {
            ast::TsType::TsKeywordType(k) => match k.kind {
                K::TsNumberKeyword => Ok(Ty::Num),
                K::TsBooleanKeyword => Ok(Ty::Bool),
                K::TsStringKeyword => Ok(Ty::Str),
                // `desugar.rs` ends what calls a function that gives `never`.
                K::TsVoidKeyword | K::TsNeverKeyword => Ok(Ty::Void),
                K::TsNullKeyword => Ok(Ty::Null),
                K::TsUndefinedKeyword => Ok(Ty::Undef),
                K::TsUnknownKeyword | K::TsAnyKeyword => Ok(self.unknown()),
                K::TsObjectKeyword => Ok(Ty::Any),
                _ => self.err(k.span, unsupported),
            },
            // `x is T` is a boolean, and `asserts x` nothing.
            ast::TsType::TsTypePredicate(p) => Ok(if p.asserts { Ty::Void } else { Ty::Bool }),
            ast::TsType::TsThisType(t) => match self.type_env.borrow().last().and_then(|e| e.get("this")) {
                Some(this) => Ok(*this),
                None => self.err(t.span, "`this` outside a class"),
            },
            ast::TsType::TsTypeRef(r) => match &r.type_name {
                ast::TsEntityName::Ident(i) if i.sym.starts_with(super::generic_members::RESULT) => Ok(self.result_type(r)?.unwrap_or(Ty::Undef)),
                ast::TsEntityName::Ident(i) if i.sym.starts_with(super::resume::GUESS) => {
                    let known = self.guess(&i.sym);
                    if known.is_none() && i.sym.starts_with(super::captures::OUTER) {
                        self.unlearned.set(true);
                    }
                    Ok(known.unwrap_or(Ty::Undef))
                }
                ast::TsEntityName::Ident(i) if r.type_params.is_none() => {
                    if let Some(t) = self.type_env.borrow().last().and_then(|env| env.get(&*i.sym).copied()) {
                        return Ok(if let Ty::Lit(_) = t { Ty::Str } else { t });
                    }
                    if *i.sym == *super::opt::NAME {
                        return Ok(Ty::Opt);
                    }
                    if let Some(k) = super::typed::STORES.iter().position(|s| *s.0 == *i.sym) {
                        self.stores.set(true);
                        return Ok(Ty::Arr(k));
                    }
                    // Any function, which only a call as the program runs checks.
                    if &*i.sym == "Function" && !self.aliases.contains_key("Function") && !self.class_ids.contains_key("Function") {
                        return Ok(self.unknown());
                    }
                    self.alias(i, None).unwrap_or_else(|| self.class_named(i, None).map(Ty::Obj))
                }
                ast::TsEntityName::Ident(i) => {
                    let known = self.class_ids.contains_key(&*i.sym) || self.generic_classes.contains_key(&*i.sym) || self.generic_objects.contains_key(&*i.sym);
                    match (&*i.sym, r.type_params.as_deref().map(|ta| &ta.params[..])) {
                        ("Array" | "ReadonlyArray" | "ArrayLike", Some([t])) if !known => Ok(self.array(self.ty(t)?)),
                        ("Readonly", Some([t])) if !known => self.ty(t),
                        ("Awaited", Some([t])) if !known => Ok(self.awaited(self.ty(t)?)),
                        // `ReturnType<typeof f>`.
                        ("ReturnType", Some([t])) if !known => match &**t {
                            ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(f)), .. }) => {
                                if let "setTimeout" | "setInterval" | "setImmediate" = &*f.sym {
                                    return self.timer(r.span);
                                }
                                // It may be declared further down.
                                let found = |sig: &super::Sig| !sig.infer;
                                match self.fns.get(&*f.sym) {
                                    // Found by this compile, for the next one.
                                    sig if !self.in_javascript && self.decls.get(&*f.sym).is_some_and(|d| d.return_type.is_none()) && !sig.is_some_and(found) => {
                                        let known = self.named_guess(&format!("%returns {}", f.sym));
                                        // That of an `async` function grows while the
                                        // values that it gives are being found.
                                        if known.is_none_or(|t| self.promise_item(t).is_some()) {
                                            self.asked_returns.borrow_mut().insert(f.sym.to_string());
                                        }
                                        Ok(known.unwrap_or_else(|| self.unknown()))
                                    }
                                    Some(sig) => Ok(sig.ret),
                                    // A constant, such as an `async` arrow function.
                                    None if !self.in_javascript => match self.ty(t) {
                                        Ok(Ty::Fn(f)) => Ok(self.sig_of(f).ret),
                                        Ok(_) => self.err(f.span, format!("the return type of `{}` is not known here", f.sym)),
                                        Err(e) => Err(e),
                                    },
                                    None => self.err(f.span, format!("the return type of `{}` is not known here", f.sym)),
                                }
                            }
                            t => match self.called(self.ty(t)?) {
                                Ty::Fn(f) => Ok(self.sig_of(f).ret),
                                // Of one of several functions.
                                Ty::Union(u) if self.members(u).iter().all(|t| matches!(t, Ty::Fn(_))) => {
                                    let all = self.members(u).into_iter().filter_map(|t| if let Ty::Fn(f) = t { Some(self.sig_of(f).ret) } else { None });
                                    Ok(self.union_of(all.collect()))
                                }
                                // `ReturnType<any>`
                                t if !self.in_javascript && self.is_unknown(t) => Ok(t),
                                // `ReturnType<F[0]>` of an empty list
                                t if self.erases() && t.nullish() => Ok(self.unknown()),
                                t => self.err(r.span, format!("{} is not a function", self.tn(t))),
                            },
                        },
                        (name, Some(args)) if !known && !self.aliases.contains_key(name) && Self::makes_type(name, args.len()) => self.made_type(r.span, name, args),
                        (name, Some(args)) if !known && !self.aliases.contains_key(name) => match self.picked_type(r.span, name, args)? {
                            Some(t) => Ok(t),
                            None => self.class_named(i, r.type_params.as_deref()).map(Ty::Obj),
                        },
                        _ => self
                            .alias(i, r.type_params.as_deref())
                            .unwrap_or_else(|| self.class_named(i, r.type_params.as_deref()).map(|c| self.or_any(c))),
                    }
                }
                ast::TsEntityName::TsQualifiedName(q)
                    if matches!(&q.left, ast::TsEntityName::Ident(n) if &*n.sym == "NodeJS") && matches!(&*q.right.sym, "Timeout" | "Timer" | "Immediate") =>
                {
                    self.timer(r.span)
                }
                _ => self.err(r.span, unsupported),
            },
            ast::TsType::TsArrayType(a) => Ok(self.array(self.ty(&a.elem_type)?)),
            ast::TsType::TsParenthesizedType(p) => self.ty(&p.type_ann),
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)) => self.ts_fn_type(f),
            ast::TsType::TsUnionOrIntersectionType(
                ast::TsUnionOrIntersectionType::TsUnionType(u),
            ) => {
                let mut members = Vec::new();
                for t in &u.types {
                    if self.has_never(t) {
                        continue;
                    }
                    match self.ty(t)? {
                        // That of a condition is `never`.
                        Ty::Void if self.is_condition(t) => {}
                        Ty::Void => members.push(Ty::Undef),
                        ty => members.push(ty),
                    }
                }
                let null = members.contains(&Ty::Null);
                let ty = if members.is_empty() { Ty::Void } else { self.union_of(members) };
                if matches!(ty, Ty::Union(_)) && !self.in_javascript && !(self.at)(u.span).starts_with("library.ts:") {
                    let no = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Bool(b), .. }) if !b.value);
                    // `T` can be a boolean too. A union in it has its own note.
                    let is = |t: &ast::TsType| self.ty(t) == Ok(Ty::Bool);
                    if u.types.iter().any(|t| is(t) && !no(t)) {
                        self.note_booleans(ty, true);
                    } else if u.types.iter().any(|t| no(t)) {
                        self.note_booleans(ty, false);
                    }
                }
                if null {
                    self.with_null_too(ty);
                }
                Ok(ty)
            }
            ast::TsType::TsTypeLit(l) => self.type_lit(l),
            ast::TsType::TsTupleType(t) => self.tuple(t),
            ast::TsType::TsLitType(l) => match &l.lit {
                ast::TsLit::Number(_) => Ok(Ty::Num),
                ast::TsLit::Bool(_) => Ok(Ty::Bool),
                ast::TsLit::Str(_) | ast::TsLit::Tpl(_) => Ok(Ty::Str),
                _ => self.err(l.span, unsupported),
            },
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => self.ty(&o.type_ann),
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::KeyOf => Ok(Ty::Str),
            ast::TsType::TsIndexedAccessType(t) => self.indexed_type(t),
            ast::TsType::TsMappedType(t) => self.mapped_type(t),
            ast::TsType::TsConditionalType(t) => self.conditional_type(t),
            ast::TsType::TsUnionOrIntersectionType(
                ast::TsUnionOrIntersectionType::TsIntersectionType(t),
            ) => self.intersection(t),
            // Of one in a function: `Compiler::with_queried`.
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(x)), type_args: None, .. })
                if self.type_env.borrow().last().is_some_and(|env| env.contains_key(&format!("%typeof {}", x.sym))) =>
            {
                Ok(self.type_env.borrow().last().expect("just checked")[&format!("%typeof {}", x.sym)])
            }
            // `typeof x` of a variable whose value does not show its type.
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(x)), type_args: None }) if self.top_vars.contains_key(&*x.sym) => {
                if let Some(ty) = self.globals.get(&*x.sym).copied().or_else(|| self.named_guess(&x.sym)) {
                    return Ok(ty);
                }
                self.used_early.borrow_mut().insert(x.sym.to_string());
                self.err(*span, format!("the type of `{}` is not known here", x.sym))
            }
            // Of a function of JavaScript.
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(x)), type_args: None, .. })
                if self.decls.get(&*x.sym).or_else(|| self.generics.get(&*x.sym)).is_some_and(|f| self.javascript.iter().any(|j| j.contains(super::modules::original(f.span)))) =>
            {
                Ok(self.unknown())
            }
            // `typeof identity` of a generic function, in the last way to
            // compile a program: one of values of any type.
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(x)), type_args: None }) if self.erases() && self.generics.contains_key(&*x.sym) => {
                let f = self.generics[&*x.sym];
                // What it gives, where that is not written, can be anything.
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                let ret = f.return_type.as_ref().map_or(&any, |t| &*t.type_ann);
                let written = super::desugar::fn_type(f.params.iter().map(|p| &p.pat), ret, *span);
                let Some(t) = written else { return self.err(*span, unsupported) };
                let env = Self::type_param_names(&f.type_params).into_iter().map(|n| (n, self.unknown())).collect();
                self.with_types(env, Default::default(), || self.ty(&t))
            }
            t => self.err(t.span(), unsupported),
        }
    }

    pub(super) fn add_class(&mut self, name: String, shown: String, decl: &'a ast::Class, generic: Option<(String, Vec<Ty>)>) {
        let mut env: std::collections::HashMap<String, Ty> = match &generic {
            Some((_, args)) => Self::type_param_names(&decl.type_params).into_iter().zip(args.iter().copied()).collect(),
            None => Default::default(),
        };
        self.class_ids.insert(name.clone(), self.classes.len());
        env.insert("this".into(), Ty::Obj(self.classes.len()));
        self.classes.push(Class {
            name,
            shown,
            generic,
            env,
            decl,
            object: None,
            literals: Default::default(),
            strings: Default::default(),
            narrower: Default::default(),
            parent: None,
            fields: Vec::new(),
            methods: Default::default(),
            generic_methods: Default::default(),
            ctor: Vec::new(),
            ctor_rest: false,
        });
    }

    pub(super) fn declare_classes(&mut self, stmts: &[&'a ast::Stmt]) -> R<()> {
        let decls: Vec<&'a ast::ClassDecl> = stmts
            .iter()
            .filter_map(|s| match s {
                ast::Stmt::Decl(ast::Decl::Class(c)) => Some(c),
                _ => None,
            })
            .collect();
        for d in &decls {
            let name = d.ident.sym.to_string();
            if self.class_ids.contains_key(&name) || self.generic_classes.contains_key(&name) {
                return self.err(d.ident.span, format!("`{name}` is declared twice"));
            }
            if d.class.type_params.is_some() {
                self.generic_classes.insert(name, &d.class);
            } else {
                self.add_class(name.clone(), name, &d.class, None);
            }
        }
        self.declare_objects(stmts)?;
        self.declare_instances();
        let mut new = None;
        for id in 0..self.classes.len() {
            let class = self.classes[id].decl;
            if let Some(sc) = &class.super_class {
                let ast::Expr::Ident(p) = &**sc else {
                    return self.err(sc.span(), "only a class name can be extended");
                };
                self.type_env.borrow_mut().push(self.classes[id].env.clone());
                let pid = self.class_named(p, class.super_type_params.as_deref());
                self.type_env.borrow_mut().pop();
                match pid {
                    Ok(p) => self.classes[id].parent = Some(p),
                    Err(e) => Self::is_new(e, &mut new)?,
                }
            }
        }
        if let Some(e) = new {
            return Err(e);
        }
        // Parents before children.
        let n = self.classes.len();
        let (mut state, mut order) = (vec![0u8; n], Vec::new());
        for id in 0..n {
            let (mut chain, mut c) = (Vec::new(), id);
            loop {
                match state[c] {
                    2 => break,
                    1 => return self.err(self.classes[c].decl.span, "a class extends itself"),
                    _ => {}
                }
                state[c] = 1;
                chain.push(c);
                match self.classes[c].parent {
                    Some(p) => c = p,
                    None => break,
                }
            }
            for c in chain.into_iter().rev() {
                state[c] = 2;
                order.push(c);
            }
        }
        for id in order {
            let depth = self.type_env.borrow().len();
            match self.declare_members(id) {
                // `f!: typeof x`: the other classes help to find the type.
                Err(e) if self.asks_early() => {
                    self.type_env.borrow_mut().truncate(depth);
                    self.late_error.get_or_insert(e);
                }
                Err(e) => {
                    self.type_env.borrow_mut().truncate(depth);
                    Self::is_new(e, &mut new)?;
                }
                Ok(()) => {}
            }
        }
        if let Some(e) = new {
            return Err(e);
        }
        for id in 0..self.classes.len() {
            if let Err(e) = self.check_implements(id) {
                if !self.unlearned.get() {
                    return Err(e);
                }
                // What its fields have is learned where the class is made.
                self.postponed.get_or_insert(e);
            }
        }
        Ok(())
    }

    /// Whether field `name` of the parent of class `id` is one that it only
    /// asks for: `abstract name: string`.
    fn is_abstract_field(&self, id: usize, name: &str) -> bool {
        let mut at = self.classes[id].parent;
        while let Some(c) = at {
            let of = |m: &&ast::ClassMember| matches!(m, ast::ClassMember::ClassProp(p) if matches!(&p.key, ast::PropName::Ident(k) if *k.sym == *name));
            if let Some(ast::ClassMember::ClassProp(p)) = self.classes[c].decl.body.iter().find(of) {
                return p.is_abstract;
            }
            at = self.classes[c].parent;
        }
        false
    }

    /// The fields and methods of class `id`, whose parent has its own.
    fn declare_members(&mut self, id: usize) -> R<()> {
        if self.classes[id].object.is_some() {
            return self.declare_object_fields(id);
        }
        let class = self.classes[id].decl;
        if let Some(p) = self.classes[id].parent {
            self.classes[id].literals = self.classes[p].literals.clone();
            self.classes[id].strings = self.classes[p].strings.clone();
            self.classes[id].narrower = self.classes[p].narrower.clone();
        }
        self.type_env.borrow_mut().push(self.classes[id].env.clone());
        let mut ctor_rest = self.classes[id].parent.is_some_and(|p| self.classes[p].ctor_rest);
        let (mut fields, mut methods, mut generic, mut ctor) = match self.classes[id].parent {
            Some(p) => {
                let p = &self.classes[p];
                (p.fields.clone(), p.methods.clone(), p.generic_methods.clone(), p.ctor.clone())
            }
            None => (Vec::new(), Default::default(), Default::default(), Vec::new()),
        };
        for m in &class.body {
            match m {
                ast::ClassMember::ClassProp(p) => {
                    let ast::PropName::Ident(key) = &p.key else {
                        return self.err(p.span, "a field needs a plain name");
                    };
                    if p.is_static {
                        return self.err(p.span, "static fields are not supported yet");
                    }
                    // `readonly kind = "a"` for the parent's `kind: string`:
                    // the same field, which gets another value.
                    let old = self.classes[id].parent.and_then(|k| self.named(k).find(|(f, _)| *f == *key.sym)).map(|f| f.1);
                    // An earlier compile has not found the type of that one yet.
                    if old == Some(Ty::Undef) && p.value.is_some() && !self.in_javascript {
                        continue;
                    }
                    if let (Some(old), true) = (old, p.value.is_some() || p.declare || self.is_abstract_field(id, &key.sym) || !self.in_javascript && set_at_once(class, &key.sym)) {
                        let mut new = match &p.type_ann {
                            Some(t) => self.ty(&t.type_ann)?,
                            None => old,
                        };
                        // `code;`, which only the constructor gives a value.
                        if self.is_unknown(new) && !self.is_unknown(old) && p.value.is_none() {
                            new = old;
                        }
                        if new == old || (new.numeric() && old.numeric()) || self.assignable(old, new) {
                            if let Some(t) = &p.type_ann {
                                let literals = self.literals(&t.type_ann, 0);
                                self.classes[id].literals.insert(key.sym.to_string(), literals);
                            }
                            if self.narrows(old, new) && !p.is_optional {
                                self.classes[id].narrower.insert(key.sym.to_string(), new);
                            }
                            continue;
                        }
                    }
                    // `x = new C(y)`, whose text does not say what type
                    // arguments the generic class `C` gets.
                    let inferred = matches!(p.value.as_deref().map(super::strip), Some(ast::Expr::New(n))
                        if n.type_args.is_none() && matches!(&*n.callee, ast::Expr::Ident(c) if self.generic_classes.contains_key(&*c.sym)
                            && matches!(p.type_ann.as_ref().map(|t| &*t.type_ann), Some(ast::TsType::TsTypeRef(r)) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(t) if t.span == c.span))));
                    let mut ty = match (p.type_ann.as_ref().filter(|_| !inferred), &p.value) {
                        (Some(t), _) => self.ty(&t.type_ann)?,
                        // What its initializer is, once an earlier compile has found it.
                        (None, Some(init)) => {
                            let name = format!("{}.{}", self.classes[id].name, key.sym);
                            let known = self.named_guess(&name);
                            // One with a promise may have been found before
                            // what the promise gives.
                            if known.is_none_or(|t| self.relearn && self.tn(t).contains("Promise<")) {
                                self.untyped_fields.push((id, name, init));
                            }
                            known.unwrap_or(Ty::Undef)
                        }
                        (None, None) => return self.err(p.span, "a field needs a type"),
                    };
                    if p.is_optional {
                        ty = self.optional(ty);
                    }
                    if matches!(ty, Ty::Void | Ty::Null)
                        || fields.iter().any(|(f, _)| *f == *key.sym)
                    {
                        return self.err(
                            p.span,
                            format!("the field `{}` cannot be declared here", key.sym),
                        );
                    }
                    let literals = p.type_ann.as_ref().map_or(Vec::new(), |t| self.literals(&t.type_ann, 0));
                    if !p.is_optional && !literals.is_empty() {
                        self.classes[id].literals.insert(key.sym.to_string(), literals);
                    }
                    let strings = p.type_ann.as_ref().map_or(Vec::new(), |t| self.only_strings(&t.type_ann));
                    if !strings.is_empty() {
                        self.classes[id].strings.insert(key.sym.to_string(), strings);
                    }
                    // An int32 until a store shows otherwise (`Spec::num_fields`).
                    let key = (self.classes[id].name.clone(), key.sym.to_string());
                    let ty = if ty == Ty::Num && !self.spec.num_fields.contains(&key) { Ty::Int } else { ty };
                    fields.push((key.1, ty));
                }
                ast::ClassMember::Method(m) if m.function.body.is_none() && !m.is_abstract => {}
                ast::ClassMember::Method(m) => {
                    let ast::PropName::Ident(key) = &m.key else {
                        return self.err(m.span, "a method needs a plain name");
                    };
                    if m.is_static || m.kind != ast::MethodKind::Method {
                        return self.err(
                            m.span,
                            "static methods, getters and setters are not supported yet",
                        );
                    }
                    let name = key.sym.to_string();
                    // `heirs::arrows` makes a method of such a field.
                    let both = class.body.iter().any(|o| matches!(o, ast::ClassMember::ClassProp(p) if p.span == m.span));
                    if !both && fields.iter().any(|(f, _)| *f == name) {
                        return self.err(m.span, format!("`{name}` is a field"));
                    }
                    if m.function.type_params.is_some() {
                        self.declare_generic_method(id, m, &name, &mut methods, &mut generic)?;
                        continue;
                    }
                    if generic.contains_key(&name) {
                        return self.err(m.span, format!("`{name}` overrides a method with another signature"));
                    }
                    let mut sig = match self.signature(&m.function) {
                        // `typeof x`, as for functions (`lib.rs`).
                        Err(e) if self.asks_early() => {
                            self.late_error.get_or_insert(e);
                            continue;
                        }
                        sig => sig?,
                    };
                    let root = match self.classes[id].parent {
                        Some(p) if methods.contains_key(&name) => self.method_root(p, &name),
                        _ => id,
                    };
                    self.int_params(&format!("{}.{name}", self.classes[root].name), &mut sig.params);
                    if let Some((old, def)) = methods.get(&name) {
                        if *def == id {
                            return self.err(m.span, format!("`{name}` is declared twice"));
                        }
                        if gives_this(&m.function) {
                            sig.ret = old.ret;
                        }
                        // `any` for something with a type, which it has to be.
                        if self.is_unknown(sig.ret) && !self.is_unknown(old.ret) && old.ret != Ty::Void && !self.in_javascript {
                            sig.ret = old.ret;
                        }
                        // `[number, number]` for the parent's `number[]`: an
                        // array, as that is what is read through the parent.
                        let none = matches!(m.function.return_type.as_ref().map(|t| super::strip_ts(&t.type_ann)), Some(ast::TsType::TsTupleType(t)) if t.elem_types.is_empty());
                        if none && matches!(old.ret, Ty::Arr(_)) {
                            sig.ret = old.ret;
                        }
                        if let (Ty::Arr(k), Ty::Obj(c)) = (old.ret, sig.ret) {
                            if self.is_tuple(c) && self.members_of(c, m.span)?.iter().all(|m| self.assignable(self.elem(k), m.ty)) {
                                sig.ret = old.ret;
                            }
                        }
                        if sig.infer {
                            (sig.ret, sig.infer) = (old.ret, old.infer);
                        }
                        // What is overridden does not say what it gives,
                        // and this does: it is the type of them all.
                        let own = matches!(sig.ret, Ty::Obj(c) if self.classes[c].object.is_none() && self.classes[c].generic.is_none());
                        if old.infer && !sig.infer && old.params == sig.params && sig.ret != Ty::Void && !own && !self.in_javascript {
                            for k in 0..self.classes.len() {
                                if self.classes[k].methods.get(&name).is_some_and(|(s, _)| s.infer) && self.method_root(k, &name) == root {
                                    let (s, _) = self.classes[k].methods.get_mut(&name).expect("just seen");
                                    (s.ret, s.infer) = (sig.ret, false);
                                }
                            }
                            methods.insert(name, (sig, id));
                            continue;
                        }
                        if (old.params != sig.params || old.ret != sig.ret) && !self.stands_for(&sig, old) {
                            let (old, new) = (self.tn(self.fn_type(old.clone())), self.tn(self.fn_type(sig.clone())));
                            return self.err(m.span, format!("`{name}` overrides a method with another signature: {new} for {old}"));
                        }
                    }
                    methods.insert(name, (sig, id));
                }
                ast::ClassMember::Constructor(c) => {
                    ctor.clear();
                    ctor_rest = matches!(c.params.last(), Some(ast::ParamOrTsParamProp::Param(p)) if matches!(p.pat, ast::Pat::Rest(_)));
                    for p in &c.params {
                        let ast::ParamOrTsParamProp::Param(p) = p else {
                            return self
                                .err(c.span, "parameter properties are not supported yet");
                        };
                        let bound = match self.binding(&p.pat) {
                            // As for methods.
                            Err(e) if self.asks_early() => {
                                self.late_error.get_or_insert(e);
                                ctor.push(self.unknown());
                                continue;
                            }
                            bound => bound?,
                        };
                        match bound {
                            (_, Some(ty)) if !matches!(ty, Ty::Void | Ty::Null) => {
                                ctor.push(ty)
                            }
                            _ => return self.err(p.span, "a parameter needs a type"),
                        }
                    }
                    self.int_params(&format!("{}.constructor", self.classes[id].name), &mut ctor);
                }
                ast::ClassMember::Empty(_) => {}
                m => return self.err(m.span(), "this class member is not supported yet"),
            }
        }
        // `o.x = 1` through an interface with an `x?: number`.
        for (name, key) in self.spec.more_fields.get(&self.classes[id].name).cloned().unwrap_or_default() {
            if !fields.iter().any(|f| f.0 == name) && !methods.contains_key(&name) {
                fields.push((name, self.key_ty(&key)));
            }
        }
        let c = &mut self.classes[id];
        (c.fields, c.methods, c.generic_methods, c.ctor, c.ctor_rest) = (fields, methods, generic, ctor, ctor_rest);
        self.type_env.borrow_mut().pop();
        Ok(())
    }

    /// The struct and array types, in one recursive group.
    pub(super) fn types(&self) -> String {
        let mut out = String::from("(rec\n");
        out.push_str(Self::string_types());
        out.push_str(&self.closure_type_defs());
        out.push_str(self.union_type_defs());
        for (i, e) in self.arrays.borrow().iter().enumerate() {
            match super::typed::STORES.get(i) {
                Some(s) if !self.stores.get() || s.1.is_empty() => continue,
                Some((_, t, _)) => _ = writeln!(out, "(type $A{i} (array (mut {t})))"),
                None => _ = writeln!(out, "(type $A{i} (array (mut {})))", self.wt(*e)),
            }
            if self.grows(i) {
                // With `Spec::array_ids`, a number that tells it from others,
                // or 0 before it is asked for.
                let id = if self.spec.array_ids { " (field (mut i32))" } else { "" };
                let _ = writeln!(out, "(type $V{i} (struct (field (mut (ref $A{i}))) (field (mut i32)){id}))");
            }
        }
        // Supertypes first (`Error` comes after the program that extends it).
        let depth = |mut c: usize| {
            let mut d = 0;
            while let Some(p) = self.classes[c].parent {
                c = p;
                d += 1;
            }
            d
        };
        let mut order: Vec<usize> = (0..self.classes.len()).collect();
        order.sort_by_key(|&c| depth(c));
        // What every object is, for the open object types.
        let rooted = self.any_open() || self.spec.identity || self.views;
        let root = if rooted { " $O" } else { "" };
        // The class's number; with `Spec::identity`, above it a number that
        // tells the object from others, or 0 before it is asked for.
        let number = if self.spec.identity { "(mut i32)" } else { "i32" };
        if rooted {
            let _ = writeln!(out, "(type $O (sub (struct (field {number}))))");
        }
        for (id, c) in order.into_iter().map(|id| (id, &self.classes[id])) {
            let has_sub = self.classes.iter().any(|k| k.parent == Some(id));
            let sub = match (c.parent, has_sub) {
                (Some(p), true) => format!("sub ${}", self.cname(p)),
                (Some(p), false) => format!("sub final ${}", self.cname(p)),
                (None, true) => format!("sub{root}"),
                (None, false) => format!("sub final{root}"),
            };
            let _ = write!(out, "(type $C_{} ({sub} (struct (field {number})", c.name);
            for (_, t) in &c.fields {
                // A field of type `never`, as in types that are made to pick
                // from: no object has it.
                let t = if *t == Ty::Void { Ty::Undef } else { *t };
                let _ = write!(out, " (field (mut {}))", self.wt(t));
            }
            out.push_str(")))\n");
        }
        out.push_str(")\n");
        out
    }

    /// How many bits a class's number takes.
    pub(super) fn class_bits(&self) -> u32 {
        usize::BITS - self.classes.len().leading_zeros()
    }

    /// Takes the class's number out of an object's first field.
    pub(super) fn class_number(&self) -> String {
        if self.spec.identity { format!("\ni32.const {}\ni32.and", (1u32 << self.class_bits()) - 1) } else { String::new() }
    }

    pub(super) fn cname(&self, c: usize) -> String {
        format!("C_{}", self.classes[self.wasm_class(c)].name)
    }

    pub(super) fn method_decl(&self, c: usize, name: &str) -> Option<&'a ast::Function> {
        let name = self.method_base(name);
        self.classes[c].decl.body.iter().find_map(|m| match m {
            ast::ClassMember::Method(m) if matches!(&m.key, ast::PropName::Ident(k) if *k.sym == *name) && (m.function.body.is_some() || m.is_abstract) => {
                Some(&*m.function)
            }
            _ => None,
        })
    }

    /// Makes `number` parameters of a method or constructor i32s, but those
    /// a call or an assignment has shown hold other numbers (`Spec::num_params`).
    pub(super) fn int_params(&self, key: &str, params: &mut [Ty]) {
        for (i, t) in params.iter_mut().enumerate() {
            if *t == Ty::Num && !self.spec.num_params.contains(&(key.to_string(), i)) {
                *t = Ty::Int;
            }
        }
    }

    /// `write(chunk: Buffer)` for a `write(chunk: any)`: an argument that is
    /// something else throws or traps.
    fn from_unknown(&self, want: Ty, got: Ty) -> bool {
        !self.in_javascript && self.is_unknown(got) && !self.is_unknown(want) && want != Ty::Void
    }

    /// `copy(to?: Circle)` for a `copy(to?: Shape)`, which TypeScript allows
    /// for methods: another shape traps.
    fn narrower(&self, want: Ty, got: Ty) -> bool {
        let object = |t: Ty| match t {
            Ty::Obj(_) => true,
            Ty::Union(u) => self.members(u).iter().all(|m| matches!(m, Ty::Obj(_)) || m.nullish()),
            _ => false,
        };
        !self.in_javascript && object(want) && object(got) && !self.assignable(want, got) && self.assignable(got, want)
    }

    /// Whether a method like `sig` can be called where one like `old` is
    /// expected: it can take more and give less, and have more parameters if
    /// they are optional. `dispatcher` converts the values.
    fn stands_for(&self, sig: &super::Sig, old: &super::Sig) -> bool {
        let takes = |(i, t): (usize, &Ty)| old.params.get(i).map_or(self.takes_undefined(*t), |o| self.assignable(*t, *o) || self.from_unknown(*t, *o) || self.narrower(*t, *o));
        !sig.rest && !old.rest && !old.infer && sig.params.iter().enumerate().all(takes) && (old.ret == sig.ret || old.ret == Ty::Void || (sig.ret != Ty::Void && self.assignable(old.ret, sig.ret)))
    }

    /// The class that first declares the method `name` that `c` has.
    pub(super) fn method_root(&self, mut c: usize, name: &str) -> usize {
        while let Some(p) = self.classes[c].parent.filter(|&p| self.classes[p].methods.contains_key(name)) {
            c = p;
        }
        c
    }

    /// The class whose constructor `new C(...)` runs with the arguments.
    fn ctor_owner(&self, mut c: usize) -> usize {
        loop {
            let own = self.classes[c].decl.body.iter().any(|m| matches!(m, ast::ClassMember::Constructor(_)));
            match self.classes[c].parent {
                Some(p) if !own => c = p,
                _ => return c,
            }
        }
    }

    /// Records that the field at struct index `idx` of class `c` holds
    /// non-int32s, for the next compile.
    pub(super) fn demote_field(&mut self, mut c: usize, idx: usize) {
        while let Some(p) = self.classes[c].parent.filter(|&p| self.classes[p].fields.len() >= idx) {
            c = p;
        }
        let key = (self.classes[c].name.clone(), self.classes[c].fields[idx - 1].0.clone());
        self.spec.num_fields.insert(key);
    }

    pub(super) fn field(&self, c: usize, name: &str) -> Option<(usize, Ty)> {
        self.classes[c]
            .fields
            .iter()
            .position(|(f, _)| f == name)
            .map(|i| (i + 1, self.classes[c].fields[i].1))
    }

    /// The instances that no constructor made.
    pub(super) fn bare_funcs(&self) -> String {
        let mut out = String::new();
        for &id in &self.bare {
            let name = &self.classes[id].name;
            let _ = writeln!(out, "(func $bare_{name} (result (ref null $C_{name}))\ni32.const {id}");
            for (_, t) in &self.classes[id].fields {
                let zero = if self.is_unknown(*t) { "global.get $undef" } else { self.zero(*t) };
                let _ = writeln!(out, "{zero}");
            }
            let _ = writeln!(out, "struct.new $C_{name})");
        }
        out
    }

    /// `$new_<C>`, `$ctor_<C>` and the methods the class defines.
    pub(super) fn class_funcs(&mut self, id: usize) -> R<String> {
        if self.classes[id].object.is_some() {
            return Ok(String::new());
        }
        let class = self.classes[id].decl;
        let name = self.classes[id].name.clone();
        let mut out = String::new();
        let ctor: Vec<Ty> = self.classes[id].ctor.clone();
        if !class.is_abstract {
            let mut methods: Vec<_> = self.classes[id]
                .methods
                .iter()
                .map(|(m, (_, d))| (m.clone(), *d))
                .collect();
            methods.sort();
            for (m, d) in methods {
                if self.method_decl(d, &m).is_none_or(|f| f.body.is_none()) {
                    return self.err(class.span, format!("`{}` does not implement `{m}`", self.classes[id].shown));
                }
            }
            let _ = write!(out, "(func $new_{name}");
            for (i, t) in ctor.iter().enumerate() {
                let _ = write!(out, " (param $a{i} {})", self.wt(*t));
            }
            let _ = writeln!(
                out,
                " (result (ref null $C_{name}))\n(local $o (ref null $C_{name}))\ni32.const {id}"
            );
            for (_, t) in &self.classes[id].fields {
                let _ = writeln!(out, "{}", self.zero(*t));
            }
            let _ = writeln!(out, "struct.new $C_{name}\nlocal.tee $o");
            for i in 0..ctor.len() {
                let _ = writeln!(out, "local.get $a{i}");
            }
            let _ = writeln!(out, "call $ctor_{name}\nlocal.get $o)");
        }
        self.deepest = self.class_is_deepest(id);
        // The constructor.
        let mut func = Func::new(&format!("{name}.constructor"), Kind::Plain, Ty::Void);
        func.this = Some(id);
        func.params_key = Some(format!("{}.constructor", self.classes[self.ctor_owner(id)].name));
        let mut params = vec![("$this".to_string(), Ty::Obj(id))];
        let own = class.body.iter().find_map(|m| match m {
            ast::ClassMember::Constructor(c) => Some(c),
            _ => None,
        });
        match own {
            Some(c) => {
                for (i, p) in c.params.iter().enumerate() {
                    let ast::ParamOrTsParamProp::Param(p) = p else {
                        unreachable!()
                    };
                    let (pname, _) = self.binding(&p.pat)?;
                    let wasm = format!("$p_{pname}");
                    func.scopes[0].insert(pname, (wasm.clone(), ctor[i], Slot::Param(i)));
                    self.note_param(&mut func, &p.pat);
                    params.push((wasm, ctor[i]));
                }
                if let Some(body) = &c.body {
                    self.begin_body(&mut func, &body.stmts);
                }
                if self.classes[id].parent.is_none() {
                    self.field_inits(&mut func, id)?;
                    func.inits_done = true;
                }
                let Some(body) = &c.body else {
                    return self.err(c.span, "a constructor needs a body");
                };
                func.scopes.push(Default::default());
                for s in &body.stmts {
                    self.stmt(&mut func, s)?;
                }
                if !func.inits_done {
                    return self.err(
                        c.span,
                        "the constructor of a subclass must call `super(...)`",
                    );
                }
            }
            None => {
                for (i, t) in ctor.iter().enumerate() {
                    params.push((format!("$a{i}"), *t));
                }
                if let Some(p) = self.classes[id].parent {
                    func.emit("local.get $this");
                    for i in 0..ctor.len() {
                        func.emit(&format!("local.get $a{i}"));
                    }
                    func.emit(&format!("call $ctor_{}", self.classes[p].name));
                }
                self.field_inits(&mut func, id)?;
            }
        }
        out.push_str(&self.render("", &format!("ctor_{name}"), &params, &func));
        // The methods.
        for m in &class.body {
            let ast::ClassMember::Method(m) = m else {
                continue;
            };
            let Some(body) = &m.function.body else {
                continue;
            };
            let ast::PropName::Ident(key) = &m.key else {
                unreachable!()
            };
            for (method, env) in self.method_versions(id, &key.sym) {
                if let Err(e) = self.infer_method(id, &method) {
                    if self.in_javascript || !self.unlearned.get() {
                        return Err(e);
                    }
                    // What its fields have is learned where the class is made.
                    self.postponed.get_or_insert(e);
                    self.skipped += 1;
                    continue;
                }
                let state = self.compiling();
                self.type_env.borrow_mut().push(env);
                match self.method_func(id, &name, &method, m, body) {
                    Ok(code) => {
                        out.push_str(&code);
                        self.type_env.borrow_mut().pop();
                    }
                    Err(e) => self.leave_out(e, state)?,
                }
            }
        }
        self.deepest = false;
        Ok(out)
    }

    /// Method `method` of class `id`, which is called `name` in the module.
    fn method_func(&mut self, id: usize, name: &str, method: &str, m: &ast::ClassMethod, body: &ast::FunctionBody) -> R<String> {
        let sig = self.classes[id].methods[method].0.clone();
        let mut func = Func::new(&format!("{name}.{method}"), Kind::Plain, sig.ret);
        func.this = Some(id);
        func.params_key = Some(format!("{}.{}", self.classes[self.method_root(id, method)].name, method));
        let mut params = vec![("$this".to_string(), Ty::Obj(id))];
        for (i, p) in m.function.params.iter().enumerate() {
            let (pname, _) = self.binding(&p.pat)?;
            let wasm = format!("$p_{pname}");
            func.scopes[0].insert(pname, (wasm.clone(), sig.params[i], Slot::Param(i)));
            self.note_param(&mut func, &p.pat);
            params.push((wasm, sig.params[i]));
        }
        let stmts = self.keyed_body(&m.function, body);
        self.begin_body(&mut func, &*stmts);
        func.scopes.push(Default::default());
        for s in stmts.iter() {
            self.stmt(&mut func, s)?;
            if func.dead {
                break;
            }
        }
        self.fall_off(&mut func);
        Ok(self.render("", &format!("m_{name}_{}", inside(method)), &params, &func))
    }

    /// The initializers of the fields the class declares.
    fn field_inits(&mut self, func: &mut Func, id: usize) -> R<()> {
        // They do not see the constructor's parameters.
        let plain = |n: &String| !self.in_javascript && !func.name.starts_with("__") && !n.contains('%');
        let hidden: Vec<_> = func.scopes[0].iter().filter(|(n, _)| plain(n)).map(|(n, b)| (n.clone(), b.clone())).collect();
        hidden.iter().for_each(|(n, _)| _ = func.scopes[0].remove(n));
        let done = self.field_values(func, id);
        func.scopes[0].extend(hidden);
        done
    }

    fn field_values(&mut self, func: &mut Func, id: usize) -> R<()> {
        let class = self.classes[id].decl;
        for m in &class.body {
            let ast::ClassMember::ClassProp(p) = m else {
                continue;
            };
            let Some(value) = &p.value else { continue };
            let ast::PropName::Ident(key) = &p.key else {
                unreachable!()
            };
            let (idx, ty) = self.field(id, &key.sym).unwrap();
            func.emit("local.get $this");
            let got = if ty == Ty::Int && self.is_int32(func, value) {
                self.operand32(func, value)?;
                Ty::Int
            } else {
                self.expr_hint(func, value, Some(ty))?
            };
            if super::leaves_int(ty, got) {
                self.demote_field(id, idx);
            }
            self.coerce(func, value.span(), ty, got)?;
            func.emit(&format!("struct.set $C_{} {idx}", self.classes[id].name));
        }
        Ok(())
    }

    pub(super) fn super_call(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<()> {
        let parent = func.this.and_then(|id| self.classes[id].parent);
        let (Some(id), Some(p)) = (func.this, parent) else {
            return self.err(c.span, "`super(...)` outside the constructor of a subclass");
        };
        if !func.name.ends_with(".constructor") || func.inits_done {
            return self.err(
                c.span,
                "`super(...)` must be called once, in the constructor",
            );
        }
        // `super(it)` of a `Map` or `Set`, which take anything to iterate.
        let mut args = c.args.clone();
        let of_library = self.classes[p].shown.starts_with("Map<") || self.classes[p].shown.starts_with("Set<");
        if let (true, false, [a]) = (of_library, self.in_javascript, &mut args[..]) {
            if a.spread.is_none() && !matches!(super::strip(&a.expr), ast::Expr::Array(_)) {
                let ty = self.type_aside(func, &a.expr)?;
                let one = self.non_nullish(ty);
                if !matches!(one, Ty::Arr(_)) && !ty.nullish() {
                    let span = a.span();
                    let mut from = a.expr.clone();
                    // It can be `null`.
                    if one != ty || matches!(ty, Ty::Obj(_)) {
                        let right = Box::new(ast::Expr::Array(ast::ArrayLit { span, elems: Vec::new() }));
                        from = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: from, right }));
                    }
                    *a.expr = ast::Expr::Array(ast::ArrayLit { span, elems: vec![Some(ast::ExprOrSpread { spread: Some(span), expr: from })] });
                }
            }
        }
        func.emit("local.get $this");
        let key = format!("{}.constructor", self.classes[self.ctor_owner(p)].name);
        self.args(func, c.span, &args, &self.classes[p].ctor.clone(), self.classes[p].ctor_rest, key)?;
        func.emit(&format!("call $ctor_{}", self.classes[p].name));
        self.field_inits(func, id)?;
        func.inits_done = true;
        Ok(())
    }

    /// `super.m(...)`: the parent's method, whatever overrides it.
    pub(super) fn super_method(&mut self, func: &mut Func, c: &ast::CallExpr, s: &ast::SuperPropExpr) -> R<Ty> {
        let ast::SuperProp::Ident(m) = &s.prop else {
            return self.err(s.span, "only named methods can be called");
        };
        let Some(p) = func.this.and_then(|id| self.classes[id].parent) else {
            return self.err(s.span, "`super` outside a subclass");
        };
        if let (Some((i, items)), true) = (self.list_of(Ty::Obj(p)), self.without(p, &m.sym)) {
            self.this(func, s.span)?;
            func.emit(&self.get_field(p, i));
            return self.with_value(func, s.span, items, |this, func, x| {
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: s.span, obj: Box::new(x), prop: ast::MemberProp::Ident(m.clone()) })));
                this.expr(func, &ast::Expr::Call(ast::CallExpr { callee, ..c.clone() }))
            });
        }
        let name = self.method_called(func, c, p, m)?;
        let Some((sig, d)) = self.classes[p].methods.get(&name).cloned() else {
            return self.err(m.span, format!("`{}` has no method `{}`", self.classes[p].shown, m.sym));
        };
        if self.method_decl(d, &name).is_none_or(|f| f.body.is_none()) {
            return self.err(m.span, format!("`{}` has no body in `{}`", m.sym, self.classes[d].shown));
        }
        self.impure(func);
        self.this(func, s.span)?;
        let key = format!("{}.{}", self.classes[self.method_root(p, &name)].name, name);
        self.args(func, c.span, &c.args, &sig.params, sig.rest, key)?;
        func.emit(&format!("call $m_{}_{}", self.classes[d].name, inside(&name)));
        Ok(sig.ret)
    }

    /// `super.x` or `super.x = v` with the parent's getter or setter.
    pub(super) fn super_accessor(&mut self, func: &mut Func, s: &ast::SuperPropExpr, kind: &str, args: Vec<ast::ExprOrSpread>) -> R<Ty> {
        let mut s = s.clone();
        if let ast::SuperProp::Ident(p) = &mut s.prop {
            let name = format!("{kind}{}", p.sym);
            if !func.this.and_then(|id| self.classes[id].parent).is_some_and(|p| self.classes[p].methods.contains_key(&name)) {
                return self.err(s.span, "only methods, getters and setters of the parent can be used with `super`");
            }
            p.sym = name.into();
        }
        let c = ast::CallExpr { span: s.span, args, ..Default::default() };
        self.super_method(func, &c, &s)
    }

    pub(super) fn args(
        &mut self,
        func: &mut Func,
        span: Span,
        args: &[ast::ExprOrSpread],
        params: &[Ty],
        rest: bool,
        key: String,
    ) -> R<()> {
        // Any array spread into these parameters in JavaScript, where the
        // inference took them to be of any type.
        let mut all = None;
        // Those before a rest parameter; what is left goes there.
        let fixed = params.len() - rest as usize;
        if self.loose_arrays(func) && args.iter().position(|a| a.spread.is_some()).is_some_and(|at| !rest || at < fixed) {
            let name = format!("%s{}", func.label_ids);
            func.label_ids += 1;
            let unknown = self.unknown();
            let list = self.array(unknown);
            let got = self.expr_hint(func, &super::library::array_lit(args, span), Some(list))?;
            self.bind_local(func, &name, got);
            let element = |i: usize| ast::Expr::Member(ast::MemberExpr {
                span,
                obj: Box::new(super::records::ident(&name, span)),
                prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::library::number(i as f64, span)) }),
            });
            let mut each: Vec<ast::ExprOrSpread> = (0..fixed).map(|i| super::records::arg(element(i))).collect();
            if rest {
                let slice = ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span));
                let of = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(super::records::ident(&name, span)), prop: slice });
                let left = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(of)), args: vec![super::records::arg(super::library::number(fixed as f64, span))], ..Default::default() };
                each.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Call(left)) });
            }
            all = Some(each);
        }
        // An array that TypeScript knows as a tuple: `this.set(...this.get())`.
        if let (None, false, false, Some((last, before))) = (&all, rest, self.in_javascript, args.split_last()) {
            let quiet = |a: &ast::ExprOrSpread| a.spread.is_none() && matches!(super::strip(&a.expr), ast::Expr::Ident(_) | ast::Expr::Lit(_) | ast::Expr::This(_));
            if last.spread.is_some() && before.len() < params.len() && before.iter().all(quiet) && !func.name.starts_with("__") && matches!(self.type_aside(func, &last.expr), Ok(Ty::Arr(_))) {
                let name = format!("%s{}", func.label_ids);
                func.label_ids += 1;
                let got = self.expr(func, &last.expr)?;
                self.bind_local(func, &name, got);
                let element = |i: usize| ast::Expr::Member(ast::MemberExpr {
                    span,
                    obj: Box::new(super::records::ident(&name, span)),
                    prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::library::number(i as f64, span)) }),
                });
                all = Some(before.iter().cloned().chain((0..params.len() - before.len()).map(|i| super::records::arg(element(i)))).collect::<Vec<_>>());
            }
        }
        let args = all.as_deref().unwrap_or(args);
        let args = &self.arguments(func, args, params, rest)?[..];
        let least = params.iter().rposition(|t| !self.takes_undefined(*t)).map_or(0, |i| i + 1);
        let args = &self.fitting(func, args, params.len())?[..];
        if args.len() < least || args.len() > params.len() {
            return self.err(span, format!("{} arguments are expected", params.len()));
        }
        for (i, want) in params.iter().enumerate() {
            let Some(a) = args.get(i) else {
                func.emit(self.undefined_of(*want));
                continue;
            };
            if a.spread.is_some() {
                return self.err(a.span(), "only an array literal or a tuple can be spread into these parameters");
            }
            let got = if *want == Ty::Int && self.is_int32(func, &a.expr) {
                self.operand32(func, &a.expr)?;
                Ty::Int
            } else if key.starts_with("__") {
                self.expr_hint(func, &a.expr, Some(*want))?
            } else {
                self.init(func, &a.expr, Some(*want), Missing::Trap)?
            };
            if super::leaves_int(*want, got) {
                self.spec.num_params.insert((key.clone(), i));
            }
            // What the methods of the language do with what is no function.
            if self.loose_arrays(func) && super::dynamic::checks(&key) {
                self.for_language(func, a.span(), &key, *want, got)?;
                continue;
            }
            if key.starts_with("__") || (rest && i + 1 == params.len()) || !self.wide_copy_for(func, a.span(), (&key, i), (*want, got))? {
                self.pass(func, a.span(), *want, got)?;
            }
        }
        Ok(())
    }

    /// The class of typed arrays that `e` names in TypeScript as a value: a
    /// function that makes one, of as many values as `hint` says, or of a
    /// length.
    pub(super) fn typed_class(&self, func: &Func, e: &ast::Expr, hint: Option<Ty>) -> Option<ast::Expr> {
        let ast::Expr::Ident(i) = super::strip(e) else { return None };
        if self.in_javascript || func.name.starts_with("__") || !super::typed::names().any(|n| *n == *i.sym) {
            return None;
        }
        if func.binding(&i.sym).is_some() || self.globals.contains_key(&*i.sym) || self.top_vars.contains_key(&*i.sym) {
            return None;
        }
        let sig = if let Some(Ty::Fn(f)) = hint.map(|t| self.non_nullish(t)) { Some(self.sig_of(f)).filter(|s| !s.rest && !s.this) } else { None };
        let span = i.span;
        let number = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsNumberKeyword });
        let ann = sig.is_none().then(|| Box::new(ast::TsTypeAnn { span, type_ann: Box::new(number) }));
        let names: Vec<ast::Ident> = (0..sig.map_or(1, |s| s.params.len())).map(|k| ast::Ident::new_no_ctxt(format!("%n{k}").into(), span)).collect();
        let args = names.iter().map(|n| super::records::arg(ast::Expr::Ident(n.clone()))).collect();
        let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ast::Expr::Ident(i.clone())), args: Some(args), ..Default::default() });
        let params = names.into_iter().map(|id| ast::Pat::Ident(ast::BindingIdent { id, type_ann: ann.clone() })).collect();
        Some(ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(new))), ..Default::default() }))
    }

    /// `return undefined as T;`, where a `T` cannot be `undefined`; false for
    /// anything else.
    fn missing_as(&mut self, func: &mut Func, a: &ast::TsAsExpr, want: Ty) -> R<bool> {
        let nothing = matches!(super::desugar::uncast(&a.expr), ast::Expr::Ident(i) if &*i.sym == "undefined") && func.binding("undefined").is_none();
        if !nothing || self.in_javascript || func.name.starts_with("__") || self.takes_undefined(want) || self.ty(&a.type_ann)? != want {
            return Ok(false);
        }
        if want == Ty::Str && !self.lose_strings(func) {
            return Ok(false);
        }
        func.emit(if want == Ty::Str { "ref.null none" } else { "global.get $undef" });
        if matches!(want, Ty::Union(_)) {
            self.spec.lost_unions = true;
        } else if want != Ty::Str {
            // Such a value cannot be `undefined`: it traps, as other casts to
            // what a value is not.
            self.take(func, want);
        }
        Ok(true)
    }

    /// An expression whose type may come from where it goes: array literals,
    /// closures and `new` of a generic class.
    pub(super) fn expr_hint(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Ty> {
        // `(x%ready || __early("x"), x)`
        if let ast::Expr::Paren(p) = e {
            if let (Some(name), Some(x)) = (super::tdz::name(p), super::tdz::asked(p)) {
                if self.asked.as_deref() != Some(name) {
                    self.effect(func, &super::tdz::question(name, p.span))?;
                }
                let before = self.asked.replace(name.to_string());
                let r = self.expr_hint(func, x, hint);
                self.asked = before;
                return r;
            }
        }
        if let (Some(want), ast::Expr::Array(_) | ast::Expr::Object(_), false) = (hint, super::strip(e), self.empties.is_empty()) {
            let at = swc_common::Spanned::span(super::strip(e)).lo.0;
            if let Some(ty) = self.empties.get(&at).filter(|_| self.is_unknown(want)).cloned() {
                if let Ok(ty @ (Ty::Arr(_) | Ty::Obj(_))) = self.ty(&ty) {
                    let snap = self.snapshot();
                    let got = self.aside_hint(func, e, Some(ty));
                    self.restore(snap);
                    if matches!(got, Ok((t, _)) if t == ty) {
                        return self.expr_hint(func, e, Some(ty));
                    }
                }
            }
        }
        if let (Some(Ty::Fn(f)), ast::Expr::Ident(i), false) = (hint, super::strip(e), self.in_javascript) {
            // A generic function of this function: `(a, b) => encode(a, b)`.
            let sig = self.sig_of(f);
            if !sig.rest && !sig.this && func.binding(&i.sym).is_some_and(|b| self.is_generic_fn(b.1)) {
                let span = i.span;
                let names: Vec<ast::Ident> = (0..sig.params.len()).map(|k| ast::Ident::new_no_ctxt(format!("%g{k}").into(), span)).collect();
                let args = names.iter().map(|n| super::records::arg(ast::Expr::Ident(n.clone()))).collect();
                let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Ident(i.clone()))), args, ..Default::default() });
                let params = names.into_iter().map(|n| ast::Pat::Ident(n.into())).collect();
                let arrow = ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(call))), ..Default::default() };
                return self.expr_hint(func, &ast::Expr::Arrow(arrow), hint);
            }
        }
        if let (Some(want @ (Ty::Str | Ty::Union(_) | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Bool)), ast::Expr::TsAs(a)) = (hint, super::strip(e)) {
            if self.missing_as(func, a, want)? {
                return Ok(want);
            }
        }
        if let Some(ty) = self.reads_fields(func, e, hint)? {
            return Ok(ty);
        }
        if let Some(made) = self.typed_class(func, e, hint) {
            return self.expr_hint(func, &made, hint);
        }
        if let Some(want) = hint {
            self.wants_record(func, e, want);
            self.wants_filled(func, e, want);
            if self.is_unknown(want) {
                self.fill_unknown(func, e);
            }
            // `const p: any = { id: "7" }; f(p)`: what the variable is known to
            // hold is no `want`, but an `any` can become one.
            if let (ast::Expr::Ident(i), false, false) = (super::strip(e), self.in_javascript, self.is_unknown(want) || func.name.starts_with("__")) {
                let declared = func.binding(&i.sym).map(|b| b.1).or_else(|| self.globals.get(&*i.sym).copied());
                if declared.is_some_and(|t| self.is_unknown(t)) {
                    let now = self.path(func, e).and_then(|(k, _)| func.narrowed(&k));
                    if now.is_some_and(|t| matches!(t, Ty::Obj(_) | Ty::Arr(_)) && !self.assignable(want, t)) {
                        return Ok(self.expr_raw(func, e)?.0);
                    }
                }
            }
        }
        // `const [, a, b] = match;`: `{ b }` as a `{ b?: string }`.
        if let (ast::Expr::Ident(i), Some(want), false) = (super::strip(e), hint, self.in_javascript) {
            if self.is_perhaps(func, &i.sym) && self.takes_undefined(want) {
                return Ok(self.expr_raw(func, e)?.0);
            }
        }
        if let (ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(_), .. }), Some(want), false) = (super::strip(e), hint, self.in_javascript) {
            if self.takes_undefined(want) && !func.name.starts_with("__") && func.missing == super::records::Missing::Trap && self.is_group(func, e)? {
                return self.expr_missing(func, e, super::records::Missing::Undefined);
            }
        }
        let before = self.enter(e.span());
        if matches!(hint, Some(Ty::Opt | Ty::Num)) {
            func.opt = super::opt::id(e);
        }
        let r = self.expr_hint_in(func, e, hint);
        let r = match (r, hint) {
            (Ok(got @ (Ty::Arr(_) | Ty::Obj(_))), Some(want)) if got != want => self.fresh_as(func, e, false, want, got),
            (r, _) => r,
        };
        self.in_javascript = before;
        r
    }

    fn expr_hint_in(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Ty> {
        if let (Some(_), ast::Expr::TsConstAssertion(a)) = (hint, super::strip(e)) {
            return self.expr_hint(func, &a.expr, hint);
        }
        // `this.delay = null!;`, which says that nothing reads it again. There
        // is no `null` among numbers: it is `NaN`, which compares as `null` does.
        if let (Some(h), ast::Expr::TsNonNull(n), false) = (hint, super::strip(e), self.in_javascript) {
            if matches!(super::strip(&n.expr), ast::Expr::Lit(ast::Lit::Null(_))) {
                match h {
                    Ty::Num | Ty::Int => {
                        func.emit("f64.const nan");
                        return Ok(Ty::Num);
                    }
                    Ty::Bool => {
                        func.emit("i32.const 0");
                        return Ok(h);
                    }
                    Ty::Str => {
                        self.spec.null_strings = true;
                        self.spec.null_casts = true;
                        func.emit("ref.null none");
                        return Ok(h);
                    }
                    // `T | undefined`, which has no `null` either
                    Ty::Union(_) if !self.assignable(h, Ty::Null) && self.takes_undefined(h) => {
                        func.emit("global.get $undef");
                        return Ok(h);
                    }
                    _ => {}
                }
            }
        }
        // `while ((x = xs.shift()!))` with an `any[]`: what is not there is
        // `null`, as it is for an array of objects.
        if let (Some(h @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))), ast::Expr::TsNonNull(n), false) = (hint, super::strip(e), self.in_javascript || func.name.starts_with("__")) {
            if self.type_aside(func, &n.expr).is_ok_and(|t| self.is_unknown(t)) {
                let got = self.expr(func, &n.expr)?;
                let unknown = self.unknown();
                self.coerce(func, e.span(), unknown, got)?;
                let t = func.temp(unknown);
                func.emit(&format!("local.tee {t}\nref.test (ref $Und)\nif (result eqref)\nref.null none\nelse\nlocal.get {t}\nend"));
                self.take(func, h);
                return Ok(h);
            }
        }
        // `at = given as Clock` where both can be `undefined`: it stays that.
        if let (Some(h), ast::Expr::TsAs(a), false) = (hint, super::strip(e), self.in_javascript || func.name.starts_with("__")) {
            if self.takes_undefined(h) && !self.is_unknown(h) && matches!(super::strip(&a.expr), ast::Expr::Ident(_) | ast::Expr::Member(_)) {
                let got = self.type_aside(func, &a.expr).ok().filter(|t| matches!(t, Ty::Union(u) if self.in_union(*u, Ty::Undef)) && !self.is_unknown(*t));
                let to = self.ty(&a.type_ann).ok().filter(|t| matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) && self.assignable(h, *t));
                if let (Some(_), Some(to)) = (got, to) {
                    let want = self.union_of(vec![to, Ty::Undef]);
                    let got = self.expr(func, &a.expr)?;
                    return self.cast(func, a.span, want, got);
                }
            }
        }
        // `(r.next(), { kind: "hr" })`
        if let (Some(_), ast::Expr::Seq(s), false) = (hint, super::strip(e), self.in_javascript) {
            let (last, rest) = s.exprs.split_last().expect("a sequence has expressions");
            rest.iter().try_for_each(|e| self.effect(func, e))?;
            return self.expr_hint(func, last, hint);
        }
        // `if (x === undefined) add(y);` after `const x = xs[i], y = ys[i];`
        if let (Some(h), ast::Expr::Ident(i), false) = (hint, super::strip(e), self.in_javascript) {
            if func.past_end.contains(&*i.sym) && !self.takes_undefined(h) {
                let got = self.expr(func, e)?;
                let present = self.non_nullish_undefined(got);
                if present == got || !self.assignable(h, present) {
                    return Ok(got);
                }
                self.from_union(func, present);
                return Ok(present);
            }
        }
        // `({ a: [1, 0], b: [0, 1] } as const)[k]` where a tuple is expected.
        if let (Some(h @ Ty::Obj(c)), ast::Expr::Member(m), false) = (hint, super::strip(e), self.in_javascript) {
            let table = match super::strip(&m.obj) {
                ast::Expr::Ident(i) if func.binding(&i.sym).is_none() => self.top_vars.get(&*i.sym).and_then(|d| super::objects::const_table(d.init.as_deref()?)).is_some(),
                of => super::objects::const_table(of).is_some(),
            };
            if table && self.is_tuple(c) && matches!(self.type_aside(func, e), Ok(Ty::Arr(_))) {
                let got = self.expr(func, e)?;
                let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                env.insert("%kind".into(), h);
                self.type_env.borrow_mut().push(env);
                let r = self.with_value(func, m.span, got, |this, func, x| {
                    let of = ast::TsAsExpr { span: m.span, expr: Box::new(x), type_ann: Box::new(super::library::type_named("%kind", m.span)) };
                    this.expr(func, &ast::Expr::TsAs(of))
                });
                self.type_env.borrow_mut().pop();
                return r;
            }
        }
        // `help(spec)`, where `const spec = { ... } as const` and a record is
        // expected: nothing writes to it, so a copy will do.
        if let (Some(h), ast::Expr::Ident(i), false) = (hint, super::strip(e), self.in_javascript) {
            if self.record_value(h).is_some() && func.binding(&i.sym).is_none() {
                let table = self.top_vars.get(&*i.sym).and_then(|d| super::objects::const_table(d.init.as_deref()?));
                if let Some(table) = table {
                    if matches!(self.type_aside(func, e), Ok(t) if self.record_value(t).is_none()) {
                        return self.expr_hint(func, &ast::Expr::Object(table.clone()), hint);
                    }
                }
            }
        }
        if let (Some(h), ast::Expr::Call(c), false) = (hint, super::strip(e), self.in_javascript) {
            if let Some((c, env)) = self.gives_elements(c, h) {
                self.type_env.borrow_mut().push(env);
                let ty = self.expr_hint(func, &ast::Expr::Call(c), hint);
                self.type_env.borrow_mut().pop();
                return ty;
            }
        }
        if let (Some(h), ast::Expr::Object(o)) = (hint, super::strip(e)) {
            if let Some((_, item)) = self.iteration(h) {
                return self.iterator_lit(func, o, item);
            }
        }
        let ty = match super::strip(e) {
            ast::Expr::Call(c) if hint.is_some() => match self.promise_call(func, c, hint)? {
                Some(t) => t,
                None => {
                    func.expected = hint.map(|h| (c.span, h));
                    self.expr_hinted(func, e, hint)?
                }
            },
            _ => self.expr_hinted(func, e, hint)?,
        };
        if let Some(h) = hint {
            if let Some(t) = self.to_promise(func, e.span(), h, ty)? {
                return Ok(t);
            }
            if let Some(t) = self.to_iteration(func, e.span(), h, ty)? {
                return Ok(t);
            }
        }
        // An i32's store must see that this can be any number.
        if hint == Some(Ty::Int) && self.is_unknown(ty) {
            self.take(func, Ty::Num);
            return Ok(Ty::Num);
        }
        Ok(ty)
    }

    /// `xs.map(() => new Map())` and `Array.from(xs, () => new Map())` where an
    /// array is expected: the call with the type of its elements as the result
    /// type of the function, if that makes something whose type only the array
    /// tells, and the types that names have in it.
    fn gives_elements(&self, c: &ast::CallExpr, want: Ty) -> Option<(ast::CallExpr, super::HashMap<String, Ty>)> {
        // `Object.fromEntries(xs.map((k) => [k, new Set()]))` for a record
        if let (true, Some(v), [from]) = (super::is_member(&c.callee, "Object", "fromEntries"), self.record_value(want), &c.args[..]) {
            let ast::Expr::Call(m) = super::strip(&from.expr) else { return None };
            self.maker(m).filter(|_| !self.is_unknown(v))?;
            let text = ast::TsType::TsKeywordType(ast::TsKeywordType { span: m.span, kind: ast::TsKeywordTypeKind::TsStringKeyword });
            let (m, env) = self.typed_maker(m, v, |v| {
                let of = |ty: ast::TsType| ast::TsTupleElement { span: m.span, label: None, ty: Box::new(ty) };
                ast::TsType::TsTupleType(ast::TsTupleType { span: m.span, elem_types: vec![of(text), of(v)] })
            })?;
            let mut c = c.clone();
            c.args[0].expr = Box::new(ast::Expr::Call(m));
            return Some((c, env));
        }
        let elem = match self.non_nullish(want) {
            Ty::Arr(k) => self.elem(k),
            t => self.iterated(t)?,
        };
        if self.is_unknown(elem) {
            return None;
        }
        self.typed_maker(c, elem, |t| t)
    }

    /// Such a call, whose function gives what `made` makes of the type `elem`.
    fn typed_maker(&self, c: &ast::CallExpr, elem: Ty, made: impl FnOnce(ast::TsType) -> ast::TsType) -> Option<(ast::CallExpr, super::HashMap<String, Ty>)> {
        let (at, a) = self.maker(c)?;
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let name = format!("%elem{}", self.type_env.borrow().len());
        env.insert(name.clone(), elem);
        let type_ann = Box::new(made(super::library::type_named(&name, a.span)));
        let tuple = type_ann.is_ts_tuple_type() || matches!(elem, Ty::Obj(c) if self.is_tuple(c));
        let mut a = ast::ArrowExpr { return_type: Some(Box::new(ast::TsTypeAnn { span: a.span, type_ann })), ..a.clone() };
        if tuple {
            match &mut *a.body {
                ast::ArrowFunctionBody::Expr(e) => super::pairs::unpair(e),
                ast::ArrowFunctionBody::FunctionBody(b) => {
                    if let Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })) = b.stmts.last_mut() {
                        super::pairs::unpair(e);
                    }
                }
            }
        }
        let mut c = c.clone();
        c.args[at].expr = Box::new(ast::Expr::Arrow(a));
        Some((c, env))
    }

    /// The function in such a call, and which argument it is.
    fn maker<'e>(&self, c: &'e ast::CallExpr) -> Option<(usize, &'e ast::ArrowExpr)> {
        let ast::Callee::Expr(callee) = &c.callee else { return None };
        let ast::Expr::Member(m) = super::strip(callee) else { return None };
        let at = if super::is_member(&c.callee, "Array", "from") { 1 } else { 0 };
        if at == 0 && !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "map") || c.type_args.is_some() {
            return None;
        }
        let ast::Expr::Arrow(a) = super::strip(&c.args.get(at)?.expr) else { return None };
        let makes = match &*a.body {
            ast::ArrowFunctionBody::Expr(e) => self.bare_new(e),
            ast::ArrowFunctionBody::FunctionBody(b) => matches!(b.stmts.last(), Some(ast::Stmt::Return(r)) if r.arg.as_ref().is_some_and(|e| self.bare_new(e))),
        };
        (makes && a.return_type.is_none() && !a.is_async).then_some((at, a))
    }

    /// Whether `e` is, or holds, a `new Map()` without the types of it.
    /// In something else, an empty array is one too.
    fn bare_new(&self, e: &ast::Expr) -> bool {
        let part = |e: &ast::Expr| self.bare_new(e) || matches!(super::strip(e), ast::Expr::Array(a) if a.elems.is_empty());
        match super::strip(e) {
            ast::Expr::New(n) => n.type_args.is_none() && n.args.as_ref().is_none_or(|a| a.is_empty()) && matches!(&*n.callee, ast::Expr::Ident(i) if self.generic_classes.contains_key(&*i.sym)),
            // `[k, new Set()]` (`pairs.rs`)
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__pair")) => c.args.iter().any(|a| part(&a.expr)),
            ast::Expr::Call(c) => self.maker(c).is_some(),
            ast::Expr::Cond(c) => self.bare_new(&c.cons) || self.bare_new(&c.alt),
            ast::Expr::Array(a) => a.elems.iter().flatten().any(|e| part(&e.expr)),
            ast::Expr::Object(o) => o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if part(&kv.value)))),
            _ => false,
        }
    }

    fn expr_hinted(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Ty> {
        // `logger: Logger = console`: with what a `Logger` has.
        if let (ast::Expr::Ident(i), Some(want), false) = (super::strip(e), hint, self.in_javascript) {
            if &*i.sym == "console" && self.is_unknown_name(func, "console") {
                let of = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
                let mut names = Vec::new();
                for m in of {
                    if let (Ty::Obj(c), true) = (m, self.record_value(m).is_none()) {
                        let all = self.members_of(c, i.span)?;
                        names.extend(super::desugar::LOGS.into_iter().filter(|n| all.iter().any(|m| m.name == *n)));
                    }
                }
                if !names.is_empty() {
                    return self.expr_hint(func, &ast::Expr::Object(super::desugar::console_object(i.span, &names)), hint);
                }
            }
        }
        // `source.lift(function (this: S, x: T) { ... })` for a `lift(o: { call(s:
        // S, x: T): R })`
        if let (ast::Expr::Arrow(_) | ast::Expr::Fn(_), Some(h), false) = (super::strip(e), hint, self.in_javascript) {
            let members = match h {
                Ty::Union(u) if !self.is_unknown(h) => self.members(u),
                h => vec![h],
            };
            let of = |t: &Ty| match t {
                Ty::Obj(c) if self.classes[*c].object.is_some() => matches!(self.named(*c).collect::<Vec<_>>()[..], [(n, Ty::Fn(_))] if n == "call").then_some(*t),
                _ => None,
            };
            if let (Some(want), false) = (members.iter().find_map(of), members.iter().any(|t| matches!(t, Ty::Fn(_)))) {
                if let Some(made) = super::uncurried::as_call(e) {
                    return self.expr_hint(func, &made, Some(want));
                }
            }
        }
        match super::strip(e) {
            ast::Expr::Cond(c) => return self.conditional(func, c, hint),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd | ast::BinaryOp::NullishCoalescing) => {
                func.hint = hint;
                return self.expr(func, super::strip(e));
            }
            _ => {}
        }
        let undefined = hint.is_some_and(|h| self.takes_undefined(h));
        if let (ast::Expr::Object(o), Some(Ty::Union(u))) = (super::strip(e), hint) {
            if let Some(ty) = self.spread_member(func, o, u)? {
                return Ok(ty);
            }
            if let Some(ty) = self.chosen_literal(func, o, u)? {
                return Ok(ty);
            }
            if self.spreads_union(func, o) {
                if let Some(ty) = self.wide_spread(func, o, hint)? {
                    return Ok(ty);
                }
            }
        }
        // Of a union, the member that such an expression can be.
        let hint = match hint {
            Some(Ty::Union(u)) => {
                let fits = |m: &Ty| match super::strip(e) {
                    ast::Expr::Arrow(_) | ast::Expr::Fn(_) => matches!(m, Ty::Fn(_)),
                    ast::Expr::Member(b) if super::desugar::names_built_in(b) => matches!(m, Ty::Fn(_)),
                    // `identity` for an `((x: A) => B) | undefined`
                    ast::Expr::Ident(i) if !self.in_javascript && self.is_generic(func, &i.sym) => matches!(m, Ty::Fn(_)),
                    ast::Expr::Array(a) => matches!(m, Ty::Arr(_)) || matches!(m, Ty::Obj(c) if self.is_tuple(*c) && self.fits_tuple(a, *c)),
                    ast::Expr::Object(o) => matches!(m, Ty::Obj(c) if self.literal_fits(o, *c)) || self.record_value(*m).is_some(),
                    ast::Expr::New(n) => matches!((m, &*n.callee), (Ty::Obj(c), ast::Expr::Ident(i))
                        if matches!(&self.classes[*c].generic, Some((g, _)) if *g == *i.sym)),
                    _ => false,
                };
                let any = matches!(super::strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Array(_) | ast::Expr::Object(_));
                let mut fit: Vec<Ty> = self.members(u).into_iter().filter(fits).collect();
                // Of several functions, the one that gives what it does, and
                // of several arrays, the one that can hold the elements.
                if fit.len() > 1 && matches!(fit[0], Ty::Fn(_) | Ty::Arr(_)) && !self.in_javascript {
                    let mut best = 0;
                    // `[x]` with an `x: any` is an `any[]` and not a `number[]`.
                    let loose = fit.iter().position(|m| matches!(m, Ty::Arr(k) if self.is_unknown(self.elem(*k))));
                    let loose = loose.filter(|i| self.aside_hint(func, e, None).is_ok_and(|(t, _)| t == fit[*i]));
                    for (i, m) in fit.iter().enumerate() {
                        if loose.is_some_and(|l| l != i) {
                            continue;
                        }
                        if matches!(self.aside_hint(func, e, Some(*m)), Ok((t, _)) if self.assignable(*m, t)) {
                            best = i;
                            break;
                        }
                    }
                    fit.swap(0, best);
                }
                // `[["a", 1]]` for an `Iterable<[string, number]> | undefined`
                let items = |m: &Ty| !self.in_javascript && matches!(super::strip(e), ast::Expr::Array(_)) && self.iterated(*m).is_some_and(|item| !self.is_unknown(item));
                // An `Iterable<any>` takes any.
                let takes_any = self.members(u).iter().any(|m| self.iteration(*m).is_some_and(|i| !i.0 && self.is_unknown(i.1)));
                let list = if fit.is_empty() && !takes_any { self.members(u).into_iter().find(items) } else { None };
                fit.first().copied().or(list).or(hint.filter(|h| any && self.is_unknown(*h)))
            }
            // `object` says nothing of what is in it.
            Some(Ty::Any) if matches!(super::strip(e), ast::Expr::Array(_) | ast::Expr::Object(_)) => None,
            h => h,
        };
        if let (ast::Expr::Arrow(a), Some(Ty::Fn(f))) = (super::strip(e), hint) {
            let (n, rest) = (self.sig_of(f).params.len(), self.sig_of(f).rest);
            if let ([ast::Pat::Ident(p)], ast::ArrowFunctionBody::Expr(body), true) = (&a.params[..], &*a.body, n > 1 || rest) {
                if let (true, ast::Expr::Call(c)) = (p.id.sym.starts_with(super::desugar::CONSOLE), &**body) {
                    let ast::Callee::Expr(log) = &c.callee else { unreachable!() };
                    if rest && n == 1 {
                        return self.closure(func, &super::desugar::console_rest(log, a.span), hint);
                    }
                    return self.closure(func, &super::desugar::console_value(log, n, a.span), hint);
                }
            }
        }
        if let Some(ty) = self.generic_value(func, super::strip(e), hint)? {
            return Ok(ty);
        }
        if let x @ (ast::Expr::Arrow(_) | ast::Expr::Fn(_)) = super::strip(e) {
            return self.closure(func, x, hint);
        }
        if let ast::Expr::New(n) = super::strip(e) {
            return self.new_expr(func, n, hint);
        }
        if let ast::Expr::Object(o) = super::strip(e) {
            return self.object_lit(func, o, hint);
        }
        let ast::Expr::Array(a) = super::strip(e) else {
            if undefined {
                return self.expr_missing(func, e, Missing::Undefined);
            }
            return self.expr(func, e);
        };
        let mut free = false;
        let ty = match hint {
            Some(t @ Ty::Arr(_)) => t,
            Some(Ty::Obj(c)) if self.is_tuple(c) => return self.tuple_lit(func, a, c),
            Some(t) if self.loose && self.is_unknown(t) => self.array(if self.in_javascript { t } else { self.unknown() }),
            // `[[k, 1]]` for an `Iterable<[K, V]>`.
            Some(t) if !self.in_javascript && self.iterated(t).is_some_and(|item| !self.is_unknown(item)) => {
                let item = self.iterated(t).expect("just seen");
                self.array(item)
            }
            // Without a hint, what every element is.
            _ => {
                free = !self.in_javascript && !func.name.starts_with("__");
                self.elements_type(func, a)?
            }
        };
        let Ty::Arr(k) = ty else { unreachable!() };
        let a = match self.long_list(func, a, ty)? {
            Some(Some(all)) => all,
            Some(None) => return Ok(ty),
            None => a,
        };
        if a.elems.iter().any(|e| e.as_ref().is_none_or(|e| e.spread.is_some())) {
            self.spread_lit(func, a, k)?;
            return Ok(ty);
        }
        let elem = self.elem(k);
        for el in &a.elems {
            let Some(el) = el.as_ref().filter(|el| el.spread.is_none()) else {
                return self.err(
                    a.span,
                    "holes and spreads in array literals are not supported yet",
                );
            };
            // `[a, { x: 2, y: 3 }]` for an `a` that is an `{ x: number }`.
            let more = match elem {
                Ty::Obj(c) if free && super::strip(&el.expr).is_object() => match self.type_aside(func, &el.expr) {
                    Ok(Ty::Obj(d)) => d != c && self.named(d).any(|f| self.field(c, &f.0).is_none()),
                    _ => false,
                },
                _ => false,
            };
            let got = self.expr_hint(func, &el.expr, Some(elem).filter(|_| !more))?;
            self.coerce(func, el.span(), elem, got)?;
            if (got == Ty::Opt || matches!(got, Ty::Union(_))) && !func.name.starts_with("__") && super::strip(&el.expr).is_member() {
                self.solid(func, elem);
            }
        }
        if a.elems.is_empty() && !self.grows(k) && !self.loose_arrays(func) && !func.name.starts_with("__") {
            self.spec.empty.insert(self.tn(Ty::Arr(k)));
        }
        func.emit(&format!("array.new_fixed $A{k} {}", a.elems.len()));
        if self.grows(k) {
            func.emit(&format!("i32.const {}\n{}", a.elems.len(), self.new_growing(k)));
        }
        Ok(ty)
    }

    /// `(a, b) => ...` where a function of type `f` is wanted, which gives
    /// them in a rest parameter: `(...r) => { let a = r[0], b = r[1]; ... }`.
    pub(super) fn with_rest(&self, e: &ast::Expr, f: usize) -> Option<ast::Expr> {
        let sig = self.sig_of(f);
        let first = sig.params.len().checked_sub(1).filter(|_| sig.rest)?;
        let mut e = e.clone();
        let (params, span) = match &e {
            ast::Expr::Arrow(a) => (a.params.clone(), a.span),
            ast::Expr::Fn(f) => (f.function.params.iter().map(|p| p.pat.clone()).collect(), f.function.span),
            _ => return None,
        };
        let ends = matches!(params.last(), Some(ast::Pat::Rest(r)) if matches!(&*r.arg, ast::Pat::Ident(_))) && !self.in_javascript;
        if params.len() <= first + ends as usize || !ends && params.iter().any(|p| matches!(p, ast::Pat::Rest(_))) {
            return None;
        }
        let id = |n: &str| ast::Ident::new_no_ctxt(n.into(), span);
        let all = || Box::new(ast::Expr::Ident(id("%rest")));
        let number = |i: usize| Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None })));
        let mut decls = Vec::new();
        for (i, mut name) in params[first..].iter().cloned().enumerate() {
            // `(a, b = 0) => ...`: the type is that of the elements, and there
            // may be no element.
            let mut optional = false;
            if let ast::Pat::Ident(b) = &mut name {
                optional = std::mem::take(&mut b.id.optional) && !self.in_javascript;
                if b.type_ann.as_ref().is_some_and(|t| t.span.is_dummy()) {
                    b.type_ann = None;
                }
            }
            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: number(i) });
            let mut given = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: all(), prop }));
            if let ast::Pat::Rest(r) = name {
                // `(sep, ...a) => ...`
                let slice = ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span));
                let slice = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: all(), prop: slice })));
                let from = ast::Expr::Call(ast::CallExpr { span, callee: slice, args: vec![ast::ExprOrSpread { spread: None, expr: number(i) }], ..Default::default() });
                decls.push(ast::VarDeclarator { span, name: *r.arg, init: Some(Box::new(from)), definite: false });
                break;
            }
            let Ty::Arr(k) = sig.params[first] else { return None };
            if self.takes_undefined(self.elem(k)) || optional {
                let length = ast::MemberProp::Ident(ast::IdentName::new("length".into(), span));
                let length = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: all(), prop: length }));
                let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::Gt, left: length, right: number(i) }));
                given = Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons: given, alt: Box::new(ast::Expr::Ident(id("undefined"))) }));
            }
            decls.push(ast::VarDeclarator { span, name, init: Some(given), definite: false });
        }
        let set = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() })));
        let rest = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(id("%rest").into())), type_ann: None });
        match &mut e {
            ast::Expr::Arrow(a) => {
                a.params.truncate(first);
                a.params.push(rest);
                self.starts_with(a, set, sig.ret);
            }
            ast::Expr::Fn(f) => {
                f.function.params.truncate(first);
                f.function.params.push(ast::Param { span, decorators: Vec::new(), pat: rest });
                f.function.body.as_mut()?.stmts.insert(0, set);
            }
            _ => return None,
        }
        Some(e)
    }

    /// Puts a statement before the body of an arrow function.
    fn starts_with(&self, a: &mut ast::ArrowExpr, first: ast::Stmt, ret: Ty) {
        match &mut *a.body {
            ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.insert(0, first),
            ast::ArrowFunctionBody::Expr(x) => {
                let (span, x) = (x.span(), x.clone());
                let gives = match ret {
                    Ty::Void if !self.hint_params_only => ast::Stmt::Expr(ast::ExprStmt { span, expr: x }),
                    _ => ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(x) }),
                };
                *a.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts: vec![first, gives], ..Default::default() });
            }
        }
    }

    /// `(...xs) => ...` where a function of type `f` is wanted, which has no
    /// rest parameter: `(a, b) => { const xs = [a, b]; ... }`.
    pub(super) fn without_rest(&self, e: &ast::Expr, f: usize) -> Option<ast::Expr> {
        let sig = self.sig_of(f);
        let last = match e {
            ast::Expr::Arrow(a) => a.params.last(),
            ast::Expr::Fn(f) => f.function.params.last().map(|p| &p.pat),
            _ => None,
        };
        let Some(ast::Pat::Rest(rest)) = last else { return None };
        let before = match e {
            ast::Expr::Arrow(a) => a.params.len() - 1,
            ast::Expr::Fn(f) => f.function.params.len() - 1,
            _ => unreachable!("just checked"),
        };
        // How many are given is not known if some can be left out. In
        // JavaScript that shows only in elements that can be undefined.
        let given = sig.params.get(before..)?;
        if sig.rest || !self.in_javascript && given.iter().any(|t| self.takes_undefined(*t) && !self.is_unknown(*t)) {
            return None;
        }
        let span = rest.span;
        let names: Vec<ast::Ident> = (0..given.len()).map(|i| ast::Ident::new_no_ctxt(format!("%r{i}").into(), span)).collect();
        let elems = names.iter().map(|n| Some(ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Ident(n.clone())) })).collect();
        let mut to = (*rest.arg).clone();
        if let ast::Pat::Ident(b) = &mut to {
            b.type_ann = b.type_ann.take().or(rest.type_ann.clone());
        }
        let init = Some(Box::new(ast::Expr::Array(ast::ArrayLit { span, elems })));
        let decls = vec![ast::VarDeclarator { span, name: to, init, definite: false }];
        let all = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() })));
        let params = names.into_iter().map(|n| ast::Pat::Ident(n.into()));
        let mut e = e.clone();
        match &mut e {
            ast::Expr::Arrow(a) => {
                a.params.pop();
                a.params.extend(params);
                self.starts_with(a, all, sig.ret);
            }
            ast::Expr::Fn(f) => {
                f.function.params.pop();
                f.function.params.extend(params.map(|pat| ast::Param { span, decorators: Vec::new(), pat }));
                f.function.body.as_mut()?.stmts.insert(0, all);
            }
            _ => unreachable!("just checked"),
        }
        Some(e)
    }

    /// The type of an array literal by its elements.
    /// The type of the elements of tuple `id` together.
    pub(super) fn tuple_elem(&self, id: usize) -> Option<Ty> {
        self.named(id).map(|f| f.1).reduce(|a, b| self.joined(a, b))
    }

    /// The elements of the tuple in the variable `name`, as an array.
    pub(super) fn tuple_items(&self, name: &str, id: usize, span: Span) -> ast::Expr {
        let tuple = || Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span)));
        let elem = |i: usize| {
            let at = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None })));
            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: at });
            Some(ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: tuple(), prop })) })
        };
        let (n, least) = (self.classes[id].fields.len(), self.tuple_least(id));
        let items = ast::Expr::Array(ast::ArrayLit { span, elems: (0..n).map(elem).collect() });
        if least == n {
            return items;
        }
        // Those that were left out are not there.
        let least = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: least as f64, raw: None }));
        let callee = ast::Callee::Expr(Box::new(super::records::ident("__trimmed", span)));
        ast::Expr::Call(ast::CallExpr { span, callee, args: vec![super::records::arg(items), super::records::arg(least)], ..Default::default() })
    }

    /// A method of the tuple on the stack: that of an array of its elements.
    fn tuple_method(&mut self, func: &mut Func, c: &ast::CallExpr, m: &ast::MemberExpr, id: usize) -> R<Ty> {
        let name = if let ast::MemberProp::Ident(p) = &m.prop { p.sym.to_string() } else { String::new() };
        if matches!(&*name, "push" | "pop" | "shift" | "unshift" | "splice" | "sort" | "reverse" | "fill" | "copyWithin") {
            return self.err(m.prop.span(), format!("`{name}` would change a tuple, which is not supported yet"));
        }
        func.scopes.push(Default::default());
        self.bind_local(func, "%tuple", Ty::Obj(id));
        let span = m.span;
        let obj = Box::new(self.tuple_items("%tuple", id, span));
        let m = ast::MemberExpr { span, obj, prop: m.prop.clone() };
        let c = ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(m.clone()))), ..c.clone() };
        let r = self.method_call(func, &c, &m);
        func.scopes.pop();
        r
    }

    /// Whether it is one of several types of arrays, or nothing.
    fn lists_or_none(&self, u: usize) -> bool {
        let (none, some): (Vec<Ty>, Vec<Ty>) = self.members(u).into_iter().partition(|t| t.nullish());
        !none.is_empty() && some.len() > 1 && some.iter().all(|t| matches!(t, Ty::Arr(_)))
    }

    /// A type for all of these functions: it takes what they all take, and
    /// gives what any of them does.
    pub(super) fn joined_fns(&self, all: &[Ty]) -> Option<Ty> {
        let sigs: Option<Vec<super::Sig>> = all.iter().map(|t| if let Ty::Fn(f) = t { Some(self.sig_of(*f)) } else { None }).collect();
        let sigs = sigs?;
        let longest = sigs.iter().max_by_key(|s| s.params.len())?;
        if sigs.iter().any(|s| s.rest || s.infer) {
            return None;
        }
        let ret = if sigs.iter().any(|s| s.ret == Ty::Void) { Ty::Void } else { sigs.iter().map(|s| s.ret).reduce(|a, b| self.joined(a, b))? };
        let to = self.fn_type(super::Sig { params: longest.params.clone(), ret, rest: false, infer: false, this: false, tells: None });
        all.iter().all(|t| self.assignable(to, *t)).then_some(to)
    }

    /// Whether arrays take values of any type, and can be read and stored in
    /// past their ends: in JavaScript, but not in the library.
    pub(super) fn loose_arrays(&self, func: &Func) -> bool {
        self.in_javascript && !func.name.starts_with("__")
    }

    /// The arguments that a function with `n` parameters takes: JavaScript
    /// leaves out the others, once they are computed.
    pub(super) fn fitting<'e>(&mut self, func: &mut Func, args: &'e [ast::ExprOrSpread], n: usize) -> R<std::borrow::Cow<'e, [ast::ExprOrSpread]>> {
        if !self.loose_arrays(func) || args.len() <= n || args[..n].iter().any(|a| a.spread.is_some()) {
            return Ok(args.into());
        }
        for a in &args[n..] {
            self.effect(func, &a.expr)?;
        }
        Ok(args[..n].into())
    }

    fn elements_type(&mut self, func: &mut Func, a: &ast::ArrayLit) -> R<Ty> {
        if self.loose_arrays(func) {
            return Ok(self.array(self.unknown()));
        }
        let mut all: Option<Ty> = None;
        let mut literals = !self.in_javascript && !func.name.starts_with("__");
        let mut wider = false;
        let mut seen = Vec::new();
        // `[{ tags: [] }, { tags: ["x"] }]`: what is in the first `tags` is
        // seen in the second.
        let mut elems: Vec<&ast::ExprOrSpread> = a.elems.iter().flatten().collect();
        let empty = |el: &ast::ExprOrSpread| el.spread.is_none() && super::filled::has_empty(&el.expr);
        let some_empty = !self.in_javascript && elems.len() > 1 && !func.name.starts_with("__") && elems.iter().any(|e| empty(e));
        if some_empty {
            elems.sort_by_key(|e| (empty(e), std::cmp::Reverse(e.span().hi.0 - e.span().lo.0)));
        }
        for el in elems {
            if let (true, Some(t @ (Ty::Obj(_) | Ty::Arr(_)))) = (some_empty && empty(el), all) {
                if matches!(self.aside_hint(func, &el.expr, Some(t)), Ok((got, _)) if got == t) {
                    continue;
                }
            }
            let ty = match (super::strip(&el.expr), el.spread) {
                (ast::Expr::Lit(ast::Lit::Num(_)), None) => Ty::Num,
                (ast::Expr::Lit(ast::Lit::Str(_)), None) => Ty::Str,
                (e, None) => self.aside(func, e)?.0,
                (e, Some(_)) => match if let Some((_, one)) = self.or_none(func, e)? { one } else { self.aside(func, e)?.0 } {
                    Ty::Arr(k) => self.elem(k),
                    Ty::Str => Ty::Str,
                    Ty::Obj(c) if self.is_tuple(c) && self.named(c).next().is_some() => self.tuple_elem(c).expect("it has elements"),
                    t if self.iterated(t).is_some() => self.iterated(t).expect("just checked"),
                    t if self.is_unknown(t) => t,
                    t if self.any_item(t).is_some() => self.any_item(t).expect("just checked"),
                    t => return self.err(el.span(), format!("{} cannot be spread into an array yet", self.tn(t))),
                },
            };
            let ty = if ty == Ty::Int { Ty::Num } else { ty };
            if !seen.contains(&ty) {
                seen.push(ty);
            }
            literals &= el.spread.is_none() && super::strip(&el.expr).is_object();
            // `[{ v: 1 }, { v: 2, kids: [] }]`
            if let (true, Some(so_far)) = (literals, all) {
                if let Some(t) = self.with_literal(el.span(), so_far, ty, wider)? {
                    wider = true;
                    all = Some(t);
                    continue;
                }
            }
            all = Some(match all {
                Some(t) if t == ty => t,
                Some(t) => self.joined(t, ty),
                None => ty,
            });
        }
        if seen.len() > 1 {
            if let Some(f) = self.joined_fns(&seen) {
                return Ok(self.array(f));
            }
        }
        Ok(match all {
            Some(Ty::Null | Ty::Undef) if !self.in_javascript && !func.name.starts_with("__") => {
                // `[undefined]` alone: nothing says what else is in it.
                self.array(self.unknown())
            }
            None | Some(Ty::Null | Ty::Undef | Ty::Void) => self.array(Ty::Num),
            Some(t @ Ty::Union(_)) if !self.spec.above.is_empty() => {
                let above = self.spec.above.get(&self.ty_key(t)).cloned();
                self.array(above.map_or(t, |k| self.key_ty(&k)))
            }
            Some(t) => self.array(t),
        })
    }

    /// Whether `x` in `new Map(x)` is an array of what goes into the `Map`, but
    /// of a narrower type: it takes a copy, as it only reads the array.
    fn wider_items(&mut self, func: &mut Func, n: &ast::NewExpr, c: &ast::Ident, x: &ast::Expr, hint: Option<Ty>) -> bool {
        if self.in_javascript || func.name.starts_with("__") {
            return false;
        }
        let id = match &n.type_args {
            Some(t) => self.class_named(c, Some(t)).ok(),
            None => hint.and_then(|h| if let Ty::Obj(h) = h { Some(h) } else { None }).filter(|h| matches!(&self.classes[*h].generic, Some((g, _)) if *g == *c.sym)),
        };
        let want = id.and_then(|id| self.classes[id].ctor.first().copied()).map(|t| self.non_nullish(t));
        let (Some(Ty::Arr(w)), Ok(Ty::Arr(g))) = (want, self.type_aside(func, x)) else { return false };
        w != g && !self.is_unknown(self.elem(g)) && self.assignable(self.elem(w), self.elem(g))
    }

    pub(super) fn new_expr(&mut self, func: &mut Func, n: &ast::NewExpr, hint: Option<Ty>) -> R<Ty> {
        // `new c()`, where `c` is a variable that holds a class.
        let held = match super::strip(&n.callee) {
            ast::Expr::Ident(c) => func.binding(&c.sym).is_some() || self.globals.contains_key(&*c.sym),
            _ => true,
        };
        if held && !self.loose_arrays(func) {
            // A class of JavaScript is no function that makes its instance.
            let opens = super::base::on() && self.functions.contains_key(&super::this::AROUND.lo.0) && !func.name.starts_with("__");
            if opens && self.type_aside(func, &n.callee).is_ok_and(|t| self.is_unknown(t)) {
                let elems = n.args.clone().unwrap_or_default().into_iter().map(Some).collect();
                let list = ast::Expr::Array(ast::ArrayLit { span: n.span, elems });
                return self.expr(func, &super::this::call("__construct", vec![(*n.callee).clone(), list], n.span));
            }
            let callee = ast::Callee::Expr(n.callee.clone());
            return self.call(func, &ast::CallExpr { span: n.span, callee, args: n.args.clone().unwrap_or_default(), ..Default::default() });
        }
        let ast::Expr::Ident(c) = &*n.callee else {
            return self.err(n.span, "only classes can be constructed");
        };
        if self.is_absent(func, &c.sym) {
            return self.absent(func, c.span, &c.sym);
        }
        if &*c.sym == "Array" && !self.class_ids.contains_key("Array") && !self.generic_classes.contains_key("Array") {
            return self.new_array(func, n, hint);
        }
        if &*c.sym == "Proxy" {
            if let Some(ty) = self.new_proxy(func, n)? {
                return Ok(ty);
            }
            if !self.loose_arrays(func) && !self.class_ids.contains_key("Proxy") {
                return self.typed_proxy(func, n, hint);
            }
        }
        // `new Map(x)` and `new Set(x)` take anything that can be iterated.
        let spread;
        let mut n = n;
        if let ("Map" | "Set" | "WeakMap" | "WeakSet", Some([a])) = (&*c.sym, n.args.as_deref()) {
            // `new Map([1])`, which throws
            let odd = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Array(l) if l.elems.iter().flatten().any(|e| e.spread.is_none() && matches!(super::strip(&e.expr), ast::Expr::Lit(_))));
            let mut odd = self.in_javascript && c.sym.ends_with("Map") && a.spread.is_none() && odd(&a.expr);
            if !odd && self.in_javascript && c.sym.ends_with("Map") && a.spread.is_none() && !matches!(super::strip(&a.expr), ast::Expr::Array(_)) {
                let ty = self.type_aside(func, &a.expr)?;
                odd = self.is_unknown(ty) || matches!(ty, Ty::Arr(k) if self.is_unknown(self.elem(k)));
            }
            if odd {
                let entries = super::this::call("__entriesFor", vec![(*a.expr).clone()], a.span());
                spread = ast::NewExpr { args: Some(vec![super::records::arg(entries)]), ..n.clone() };
                n = &spread;
            } else if !matches!(super::strip(&a.expr), ast::Expr::Array(_)) && a.spread.is_none() {
                let mut from = a.expr.clone();
                let mut all_of = self.or_none(func, &a.expr)?.is_some();
                if !all_of {
                    let ty = self.aside(func, &a.expr)?.0;
                    all_of = ty == Ty::Str || self.iterated(ty).is_some() || self.found_later(func, ty);
                    // `new Set(m.get(k)?.keys())`
                    let one = self.non_nullish(ty);
                    if !all_of && !self.in_javascript && matches!(ty, Ty::Union(_)) && (matches!(one, Ty::Arr(_)) || self.iterated(one).is_some()) {
                        all_of = true;
                        let (span, right) = (a.span(), Box::new(ast::Expr::Array(ast::ArrayLit { span: a.span(), elems: Vec::new() })));
                        from = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: from, right }));
                    }
                }
                if !all_of && !self.in_javascript && &*c.sym == "Map" && matches!(self.type_aside(func, &a.expr)?, Ty::Arr(k) if self.is_unknown(self.elem(k))) {
                    // The elements are pairs, or it traps.
                    let any = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: a.span(), kind: ast::TsKeywordTypeKind::TsUnknownKeyword }));
                    let taken = ast::Expr::TsAs(ast::TsAsExpr { span: a.span(), expr: from.clone(), type_ann: any });
                    spread = ast::NewExpr { args: Some(vec![ast::ExprOrSpread { spread: None, expr: Box::new(taken) }]), ..n.clone() };
                    n = &spread;
                } else if &*c.sym == "Map" && !self.in_javascript && matches!(self.type_aside(func, &a.expr)?, Ty::Arr(k) if matches!(self.elem(k), Ty::Arr(e) if matches!(self.elem(e), Ty::Num | Ty::Str))) {
                    // `[n, n * n] as const`: an array of two numbers.
                    let callee = ast::Callee::Expr(Box::new(super::records::ident("__pairsOf", a.span())));
                    let pairs = ast::Expr::Call(ast::CallExpr { span: a.span(), callee, args: vec![super::records::arg((*from).clone())], ..Default::default() });
                    spread = ast::NewExpr { args: Some(vec![super::records::arg(pairs)]), ..n.clone() };
                    n = &spread;
                } else if !all_of && self.in_javascript && { let t = self.type_aside(func, &a.expr)?; self.is_unknown(t) } {
                    let items = ast::Expr::Call(ast::CallExpr {
                        span: a.span(),
                        callee: ast::Callee::Expr(Box::new(super::records::ident("__itemsFor", a.span()))),
                        args: vec![super::records::arg((*from).clone())],
                        ..Default::default()
                    });
                    spread = ast::NewExpr { args: Some(vec![super::records::arg(items)]), ..n.clone() };
                    n = &spread;
                } else if all_of || self.wider_items(func, n, c, &a.expr, hint) {
                    let all = ast::ExprOrSpread { spread: Some(a.span()), expr: from };
                    let all = ast::Expr::Array(ast::ArrayLit { span: a.span(), elems: vec![Some(all)] });
                    spread = ast::NewExpr { args: Some(vec![ast::ExprOrSpread { spread: None, expr: Box::new(all) }]), ..n.clone() };
                    n = &spread;
                }
            }
        }
        let id = if self.generic_classes.contains_key(&*c.sym) && n.type_args.is_none() {
            self.infer_class(func, n, c, hint)?
        } else {
            let id = self.class_named(c, n.type_args.as_deref())?;
            // `const m: Map<string, unknown> = new Map<string, number>()`:
            // nothing else has it, so it can be the wider one at once.
            let wider = hint.and_then(|h| if let Ty::Obj(h) = h { Some(h) } else { None }).filter(|h| *h != id && !self.in_javascript);
            wider.filter(|h| match (&self.classes[*h].generic, &self.classes[id].generic) {
                (Some((a, to)), Some((b, from))) => a == b && matches!(a.as_str(), "Map" | "Set") && to.iter().zip(from).all(|(t, f)| self.assignable(*t, *f)),
                _ => false,
            }).unwrap_or(id)
        };
        if self.classes[id].object.is_some() {
            return self.err(n.span, format!("`{}` is not a class", c.sym));
        }
        if self.classes[id].decl.is_abstract {
            return self.err(n.span, format!("`{}` is abstract", c.sym));
        }
        self.impure(func);
        let params = self.classes[id].ctor.clone();
        let key = format!("{}.constructor", self.classes[self.ctor_owner(id)].name);
        self.args(func, n.span, n.args.as_deref().unwrap_or(&[]), &params, self.classes[id].ctor_rest, key)?;
        func.emit(&format!("call $new_{}", self.classes[id].name));
        Ok(Ty::Obj(id))
    }

    pub(super) fn this(&self, func: &mut Func, span: Span) -> R<Ty> {
        let Some(id) = func.this else {
            return self.err(span, "`this` outside a class");
        };
        func.emit("local.get $this");
        Ok(Ty::Obj(id))
    }

    /// An array index as an i32; a number that is not an index traps.
    pub(super) fn index(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        if self.int_index(func, e)? {
            return Ok(());
        }
        let mut ty = self.expr(func, e)?;
        if self.is_unknown(ty) || self.in_javascript {
            ty = self.to_number(func, e.span(), ty)?;
        }
        match ty {
            Ty::Int => {}
            Ty::Num => {
                // Out of range traps in array.get/array.set; a fraction traps here.
                let (x, i) = (func.temp(Ty::Num), func.temp(Ty::Int));
                func.emit(&format!(
                    "local.tee {x}\ni32.trunc_sat_f64_u\nlocal.tee {i}\nf64.convert_i32_u\nlocal.get {x}\nf64.ne\nif\nunreachable\nend\nlocal.get {i}"
                ));
            }
            t => {
                return self.err(
                    e.span(),
                    format!("an index must be a number, not {}", self.tn(t)),
                );
            }
        }
        Ok(())
    }

    pub(super) fn member(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Ty> {
        if let Some(ty) = self.cast_member(func, m)? {
            return Ok(ty);
        }
        // `xs[i].text` after `xs[i] !== undefined` and a call, which most often
        // leaves it as it was: if not, this throws as in JavaScript.
        if let (false, ast::Expr::Member(of)) = (func.narrow.is_empty() || self.in_javascript, super::strip(&m.obj)) {
            if let Some((k, Ty::Union(u))) = of.prop.is_computed().then(|| self.member_path(func, of)).flatten() {
                let nullish = |t: &Ty| matches!(t, Ty::Undef | Ty::Null);
                let was = func.narrowed(&format!("{}{k}", super::narrow::WAS));
                let sure = was.is_some_and(|t| match t {
                    Ty::Union(u) => !self.members(u).iter().any(nullish),
                    t => !nullish(&t),
                });
                if sure && func.narrowed(&k).is_none() && self.members(u).iter().any(nullish) {
                    let obj = Box::new(ast::Expr::TsNonNull(ast::TsNonNullExpr { span: of.span, expr: m.obj.clone() }));
                    return self.member(func, &ast::MemberExpr { obj, ..m.clone() });
                }
            }
        }
        // `xs[0].text` after `xs[0].kind === "text"`.
        let element = match &m.prop {
            ast::MemberProp::Computed(_) | ast::MemberProp::Ident(_) if !func.raw && !func.narrow.is_empty() => self.member_path(func, m).filter(|(k, _)| k.ends_with(']') || k.rsplit('.').next().is_some_and(|f| f.starts_with('@'))),
            _ => None,
        };
        // The library's functions that read it change nothing.
        let before = element.is_some().then(|| func.narrow.clone());
        let raw = func.raw;
        let got = self.member_as_it_is(func, m)?;
        let got = match self.narrower_field(func, m, got).filter(|_| !raw) {
            Some(t) => {
                self.from_union(func, t);
                t
            }
            None => got,
        };
        if let Some(before) = before {
            func.narrow = before;
        }
        match element.map(|(k, ty)| (func.narrowed(&k), ty)) {
            Some((Some(t), ty)) if ty == got => {
                self.from_union(func, t);
                Ok(t)
            }
            _ => Ok(got),
        }
    }

    /// `(x as { a?: A }).a`, where `x` is no such object because of its `a`:
    /// that is taken as an `A`.
    fn cast_member(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<Ty>> {
        let (ast::Expr::TsAs(a), ast::MemberProp::Ident(p), false) = (super::strip(&m.obj), &m.prop, self.in_javascript || func.name.starts_with("__")) else { return Ok(None) };
        // `(values as ArrayLike<any>).length` of a `bigint[]`, or of a string:
        // reading the length makes no other list of it.
        if &*p.sym == "length" && matches!(self.ty(&a.type_ann)?, Ty::Arr(_)) {
            if matches!(self.type_aside(func, &a.expr), Ok(Ty::Arr(_) | Ty::Str)) {
                return self.member(func, &ast::MemberExpr { obj: a.expr.clone(), ..m.clone() }).map(Some);
            }
        }
        if !a.type_ann.is_ts_type_lit() {
            return Ok(None);
        }
        let Ty::Obj(w) = self.ty(&a.type_ann)? else { return Ok(None) };
        let Some((_, want)) = self.field(w, &p.sym) else { return Ok(None) };
        let Ok(Ty::Obj(g)) = self.type_aside(func, &a.expr) else { return Ok(None) };
        let Some((_, got)) = self.field(g, &p.sym) else { return Ok(None) };
        if want == got || self.conforms(w, g) || self.assignable(want, got) {
            return Ok(None);
        }
        let read = ast::MemberExpr { obj: a.expr.clone(), ..m.clone() };
        let got = self.member(func, &read)?;
        self.cast(func, m.span, want, got).map(Some)
    }

    /// Whether a field of type `old` is read as a `new` in a class that says so.
    fn narrows(&self, old: Ty, new: Ty) -> bool {
        // `scheduler: VirtualScheduler` for the parent's `scheduler: Scheduler`
        if let (Ty::Obj(o), Ty::Obj(n)) = (old, new) {
            return !self.in_javascript && o != n && self.classes[o].object.is_none() && self.classes[n].object.is_none() && self.wasm_class(o) != self.wasm_class(n) && self.subclass(n, o);
        }
        let Ty::Union(u) = old else { return false };
        !self.in_javascript && !self.is_unknown(old) && self.members(u).contains(&new) && !matches!(new, Ty::Undef | Ty::Null)
    }

    /// The type that the class of `m.obj` gives the field that `m` reads, of
    /// which `got` is on the stack.
    fn narrower_field(&mut self, func: &mut Func, m: &ast::MemberExpr, got: Ty) -> Option<Ty> {
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        if !matches!(got, Ty::Union(_) | Ty::Obj(_)) || !self.classes.iter().any(|c| c.narrower.contains_key(&*p.sym)) {
            return None;
        }
        let Ok(Ty::Obj(c)) = self.type_aside(func, &m.obj) else { return None };
        let new = self.classes[c].narrower.get(&*p.sym).copied()?;
        self.narrows(got, new).then_some(new)
    }

    fn member_as_it_is(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Ty> {
        let raw = std::mem::take(&mut func.raw);
        let missing = std::mem::take(&mut func.missing);
        // `C.name`, where `C` has no such member of its own.
        if let (ast::Expr::Ident(c), ast::MemberProp::Ident(p), false) = (&*m.obj, &m.prop, self.in_javascript) {
            let class = self.class_ids.contains_key(&*c.sym) || self.generic_classes.contains_key(&*c.sym);
            if &*p.sym == "name" && class && func.binding(&c.sym).is_none() && !self.globals.contains_key(&*c.sym) && !self.top_vars.contains_key(&*c.sym) {
                let name = self.own.get(&*c.sym).cloned().unwrap_or(c.sym.to_string());
                return Ok(self.string_units(func, name.encode_utf16().collect()));
            }
        }
        // `f.name` for a generic function, which is no value by itself.
        if let (ast::Expr::Ident(f), ast::MemberProp::Ident(p), None) = (&*m.obj, &m.prop, m.obj.as_ident().and_then(|f| func.binding(&f.sym))) {
            if matches!(&*p.sym, "name" | "length") && self.generics.contains_key(&*f.sym) && !self.globals.contains_key(&*f.sym) {
                if &*p.sym == "length" {
                    let own = self.own.get(&*f.sym).map_or(&*f.sym, |n| n);
                    let n = self.fn_lengths.get(&*f.sym).or_else(|| self.fn_lengths.get(own)).map_or(0, |n| n & 0xffff);
                    return Ok(Self::number(func, n as f64));
                }
                let name = self.own.get(&*f.sym).cloned().unwrap_or(f.sym.to_string());
                return Ok(self.string_units(func, name.encode_utf16().collect()));
            }
        }
        if let Some(v) = self.static_value(func, m) {
            return Ok(Self::number(func, v));
        }
        if let Some(ty) = self.node_method(func, m)? {
            return Ok(ty);
        }
        let key = self.member_path(func, m).map(|(k, _)| k);
        // Something is asked of what this reads.
        let asked = func.receiver == super::opt::of_member(m);
        func.receiver = super::opt::receiver(&m.obj);
        let obj = self.expr(func, &m.obj)?;
        if let Some(ty) = self.shapes_read(func, m, obj)? {
            return Ok(ty);
        }
        let obj = self.holder(func, &m.obj, obj, &m.prop, false)?;
        if let (true, Ty::Str, ast::MemberProp::Computed(c)) = (self.loose_arrays(func), obj, &m.prop) {
            if let Some(ty) = self.char_read(func, &c.expr)? {
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, ty)?;
                return Ok(unknown);
            }
        }
        if let (true, Ty::Obj(c), ast::MemberProp::Ident(p)) = (self.loose_arrays(func), obj, &m.prop) {
            if self.only_in_table(c, &p.sym) {
                return self.table_read(func, m.span, c, &p.sym);
            }
        }
        let grown = |c: usize, x: &str| self.field(c, super::grown::MORE).is_some() && self.field(c, x).is_none() && !self.classes[c].methods.contains_key(x) && !self.has_accessor(c, &format!("get.{x}"));
        if self.loose_arrays(func) && matches!((obj, &m.prop), (Ty::Obj(c), ast::MemberProp::Ident(p)) if grown(c, &p.sym)) {
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_member(func, m.span, &m.prop, unknown);
        }
        if self.loose_arrays(func) && (self.is_unknown(obj) || obj.nullish() || matches!((obj, &m.prop), (Ty::Str, ast::MemberProp::Computed(_)))) {
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_member(func, m.span, &m.prop, unknown);
        }
        if let (true, Ty::Arr(k), ast::MemberProp::Computed(c)) = (self.loose_arrays(func), obj, &m.prop) {
            if k >= super::typed::STORES.len() {
                if let Some(ty) = self.element_read(func, k, &c.expr, missing)? {
                    return Ok(ty);
                }
            }
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_member(func, m.span, &m.prop, unknown);
        }
        // `x[k as keyof T]`, where `T` turns out to be an array and `k` text.
        if let (Ty::Arr(_), ast::MemberProp::Computed(c)) = (obj, &m.prop) {
            if let ast::Expr::TsAs(a) = super::strip(&c.expr) {
                let key = matches!(super::strip_ts(&a.type_ann), ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::KeyOf);
                if key && !matches!(self.type_aside(func, &a.expr)?, Ty::Int | Ty::Num) {
                    return self.any_element(func, m.span, &a.expr, obj);
                }
            }
        }
        if let (true, ast::MemberProp::Computed(c)) = (self.is_big_typed(obj), &m.prop) {
            return self.big_item(func, m.span, obj, &c.expr, missing);
        }
        if let (true, true, ast::MemberProp::Computed(c)) = (self.loose_arrays(func), self.is_typed(obj), &m.prop) {
            return match self.typed_opt(func, m.span, obj, &m.obj, &c.expr)? {
                Some(ty) => Ok(ty),
                None => self.any_element(func, m.span, &c.expr, obj),
            };
        }
        // `m[1]` and `m.length` of a match are those of its groups.
        if self.is_match(obj) && (matches!(m.prop, ast::MemberProp::Computed(_)) || matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length")) {
            let items = self.match_items(func, obj);
            func.scopes.push(Default::default());
            self.bind_local(func, "%items", items);
            func.missing = if missing == Missing::Key { Missing::Undefined } else { missing };
            let of = ast::MemberExpr { obj: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("%items".into(), m.span))), ..m.clone() };
            let ty = self.member(func, &of);
            func.scopes.pop();
            let ty = ty?;
            if let (Ty::Union(u), Missing::Trap) = (ty, missing) {
                let there = self.union_of(self.members(u).into_iter().filter(|t| *t != Ty::Undef).collect());
                self.take(func, there);
                return Ok(there);
            }
            return Ok(ty);
        }
        // The library's own fields.
        if let (Some(value), false) = (self.record_value(obj), super::records::own_field(&m.prop)) {
            return self.record_read(func, m, obj, value, missing);
        }
        if let (Ty::Obj(c), Some(name), false) = (obj, field_name(&m.prop), self.is_typed(obj) && matches!(m.prop, ast::MemberProp::Computed(_))) {
            // An error has a message only if it was given one: `get message()`
            // of a class that extends it is asked.
            let of_error = matches!(&*name, "message" | "name") && self.has_accessor(c, &format!("get.{name}"));
            if let Some((idx, ty)) = self.field(c, &name).filter(|_| !of_error) {
                func.emit(&self.get_field(c, idx));
                if self.begun(c, &name) {
                    if matches!(missing, Missing::Undefined | Missing::Flag | Missing::Key) {
                        if ty == Ty::Num {
                            return Ok(Ty::Opt);
                        }
                        func.code.push_str(Self::begun_code(ty));
                        return Ok(self.optional(ty));
                    }
                    if ty == Ty::Bool {
                        func.emit("i32.const 1\ni32.and");
                    }
                }
                // What a generator returned: nothing if it had ended before.
                if let (Some((g, args)), "value", Missing::Trap) = (&self.classes[c].generic, &*name, missing) {
                    if g == "__Done" && !self.takes_undefined(args[0]) {
                        self.take(func, args[0]);
                        return Ok(args[0]);
                    }
                }
                return Ok(self.narrowed_read(func, raw, key.as_deref(), ty));
            }
            if self.has_accessor(c, &format!("get.{name}")) {
                return self.accessor(func, m.span, obj, &format!("get.{name}"), Vec::new());
            }
            if name == "length" && self.is_tuple(c) {
                if self.tuple_least(c) < self.classes[c].fields.len() {
                    let (x, end) = (func.temp(obj), format!("$length{}", func.label_ids));
                    func.label_ids += 1;
                    let code = self.tuple_length(c, &format!("local.get {x}"), &|n| format!("f64.const {n}\nbr {end}"));
                    func.emit(&format!("local.set {x}\nblock {end} (result f64)\n{code}\nend"));
                    return Ok(Ty::Num);
                }
                func.emit("drop");
                return Ok(Self::number(func, self.classes[c].fields.len() as f64));
            }
            if self.loose_arrays(func) && self.classes[c].methods.contains_key(&name) {
                let ty = self.method_object(func, m.span, c, &name)?;
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, ty)?;
                return Ok(unknown);
            }
            if !self.in_javascript && self.classes[c].methods.contains_key(&name) {
                return self.method_as_value(func, m.span, c, &name);
            }
            // `it.return`, with `it` on the stack
            if self.iterator_end(c, m).is_some() {
                return self.accessor(func, m.span, obj, "__ends", Vec::new());
            }
            // `x.m`, where `x` is of a class of the language and a class of the
            // program has such a method.
            if self.in_javascript && name.ends_with(super::own_methods::OWN) {
                func.emit("drop\nglobal.get $undef");
                return Ok(Ty::Undef);
            }
            // What the program gave a promise, a map, …
            if self.loose_arrays(func) && self.is_opaque(c) {
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, obj)?;
                return self.any_member(func, m.span, &m.prop, unknown);
            }
            // What a type parameter stands for may lack an optional field of
            // the type that the parameter extends.
            if matches!(self.classes[c].object, Some(super::objects::Object::Shape(_))) && !self.in_javascript && (!self.env().is_empty() || self.named(c).next().is_none()) && !self.is_tuple(c) {
                func.emit("drop\nglobal.get $undef");
                return Ok(Ty::Undef);
            }
            // After `"status" in e`, for a class that does not say so.
            let told = self.path(func, &m.obj).and_then(|(key, _)| func.narrowed(&format!("{key}.{}", super::narrow::part(&name))));
            if told.is_some_and(|t| self.is_unknown(t)) && !self.in_javascript {
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, obj)?;
                return self.any_member(func, m.span, &m.prop, unknown);
            }
            return self.err(m.prop.span(), format!("`{}` has no field `{name}`", self.classes[c].shown));
        }
        match (obj, &m.prop) {
            (t, _) if self.is_unknown(t) => self.any_member(func, m.span, &m.prop, obj),
            (Ty::Obj(c), ast::MemberProp::Computed(_)) if Self::dynamic_key(m) && !self.is_typed(obj) => self.field_by_key(func, m, c, missing),
            // `words[i]` past the end, where any string can be.
            (Ty::Arr(k), ast::MemberProp::Computed(c)) if missing == Missing::Trap && self.elem(k) == Ty::Str && !super::records::in_loop(func, m) && !asked && self.lose_strings(func) => {
                let v = func.temp(obj);
                func.emit(&format!("local.set {v}"));
                let i = match self.element_index(func, &c.expr)? {
                    Some((i, _)) => i,
                    None => {
                        self.index(func, &c.expr)?;
                        let i = func.temp(Ty::Int);
                        func.emit(&format!("local.set {i}"));
                        i
                    }
                };
                Ok(self.element_or(func, k, &v, &i, Missing::Lost))
            }
            // Past the end of an array that can hold `undefined`, too.
            (Ty::Arr(k), ast::MemberProp::Computed(c)) if matches!(missing, Missing::Undefined | Missing::NaN | Missing::Mark | Missing::Lost | Missing::False | Missing::True | Missing::Flag) || (self.grows(k) && self.takes_undefined(self.elem(k)) && !func.name.starts_with("__")) => {
                let missing = if missing == Missing::Trap { Missing::Undefined } else { missing };
                let v = func.temp(obj);
                func.emit(&format!("local.set {v}"));
                // Nothing is at -1 or 0.5 either.
                let i = match self.element_index(func, &c.expr)? {
                    Some((i, _)) => i,
                    None => {
                        self.index(func, &c.expr)?;
                        let i = func.temp(Ty::Int);
                        func.emit(&format!("local.set {i}"));
                        i
                    }
                };
                Ok(self.element_or(func, k, &v, &i, missing))
            }
            (t, ast::MemberProp::Computed(c)) if self.is_typed(t) => {
                let e = self.typed_element(func, t, &m.obj, &c.expr)?;
                self.typed_get(func, m.span, &e, missing)
            }
            (Ty::Str, ast::MemberProp::Computed(c)) => {
                let ty = self.expr(func, &c.expr)?;
                self.coerce(func, c.span, Ty::Num, ty)?;
                self.call_str_fn(func, "$str_char_at");
                // Past the end that is "", where JavaScript has undefined.
                if !matches!(missing, Missing::Undefined | Missing::True | Missing::Flag) || func.name.starts_with("__") {
                    if missing == Missing::Trap && !self.in_javascript && !(self.at)(m.span).starts_with("library.ts:") {
                        self.char_reads.set((true, self.char_reads.get().1));
                        if self.spec.no_char {
                            let at = func.temp(Ty::Str);
                            func.emit(&format!("local.tee {at}\nstruct.get $S 0\ni32.eqz\nif (result (ref null $S))\nglobal.get $no_char\nelse\nlocal.get {at}\nend"));
                        }
                    }
                    return Ok(Ty::Str);
                }
                let at = func.temp(Ty::Str);
                func.emit(&format!("local.tee {at}\nstruct.get $S 0\ni32.eqz\nif (result eqref)\nglobal.get $undef\nelse\nlocal.get {at}\nend"));
                Ok(self.optional(Ty::Str))
            }
            (Ty::Fn(_), ast::MemberProp::Ident(p)) if matches!(&*p.sym, "name" | "length") => {
                let name = if &*p.sym == "name" { "__functionName" } else { "__functionLength" };
                self.library_call(func, m.span, name, obj, Vec::new(), None)
            }
            (Ty::Str, ast::MemberProp::Ident(p)) if &*p.sym == "length" => {
                Ok(Self::string_length(func))
            }
            (Ty::Arr(k), ast::MemberProp::Ident(p)) if &*p.sym == "raw" && self.elem(k) == Ty::Str => self.library_call(func, m.span, "__rawOf", obj, Vec::new(), None),
            (Ty::Arr(k), ast::MemberProp::Ident(p)) if &*p.sym == "length" => {
                if self.grows(k) {
                    func.emit(&format!("struct.get $V{k} 1"));
                } else {
                    func.emit("array.len");
                }
                if func.kind == Kind::Int {
                    return Ok(Ty::Int);
                }
                func.emit("f64.convert_i32_s");
                Ok(Ty::Num)
            }
            (Ty::Arr(k), ast::MemberProp::Computed(c)) if self.grows(k) => {
                let v = func.temp(obj);
                func.emit(&format!("local.set {v}"));
                self.index(func, &c.expr)?;
                let i = func.temp(Ty::Int);
                func.emit(&format!("local.set {i}"));
                Self::check_index(func, k, &format!("local.get {v}"), &i);
                func.emit(&format!(
                    "local.get {v}\nstruct.get $V{k} 0\nlocal.get {i}\narray.get $A{k}"
                ));
                Ok(self.elem(k))
            }
            (Ty::Arr(k), ast::MemberProp::Computed(c)) => {
                self.index(func, &c.expr)?;
                func.emit(&format!("array.get{} {}", if k < 2 { "_s" } else { "" }, super::typed::array_name(k)));
                Ok(self.elem(k))
            }
            (Ty::Union(u), ast::MemberProp::Ident(p)) => match self.union_field(func, u, &p.sym) {
                Some(ty) => Ok(ty),
                None if self.loose_arrays(func) => self.any_member(func, m.span, &m.prop, obj),
                // A field of one class and a getter of another.
                None if self.members(u).iter().all(|t| matches!(t, Ty::Obj(c) if self.field(*c, &p.sym).is_some() || self.has_accessor(*c, &format!("get.{}", p.sym)))) => {
                    let all = self.members(u);
                    self.each_member(func, m.span, obj, all, |this, func, one, _| this.expr(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() })))
                }
                None if self.with_member(u, &p.sym).is_some() => {
                    let rest = self.with_member(u, &p.sym).expect("just checked");
                    self.from_union(func, rest);
                    self.with_value(func, m.span, rest, |this, func, x| this.expr(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })))
                }
                // The length of one of several tuples.
                None if &*p.sym == "length" && self.members(u).iter().all(|t| matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.is_tuple(*c))) => {
                    let unknown = self.unknown();
                    self.coerce(func, m.span, unknown, obj)?;
                    self.any_member(func, m.span, &m.prop, unknown)?;
                    self.from_union(func, Ty::Num);
                    Ok(Ty::Num)
                }
                // Of a `number[] | Uint8Array`.
                None if &*p.sym == "length"
                    && !self.in_javascript
                    && self.members(u).iter().filter(|t| matches!(t, Ty::Arr(_))).count() == 1
                    && self.members(u).iter().all(|t| matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.field(*c, "length").is_some() || self.has_accessor(*c, "get.length"))) =>
                {
                    let all = self.members(u);
                    self.each_member(func, m.span, obj, all, |this, func, one, _| this.expr(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() })))
                }
                // Without type arguments, not all that TypeScript knows is known.
                None if self.erases()
                    && self.members(u).iter().any(|t| t.nullish())
                    && self.members(u).iter().any(|t| matches!(t, Ty::Obj(c) if self.classes[*c].generic.as_ref().is_some_and(|g| g.1.iter().any(|a| self.is_unknown(*a))))) =>
                {
                    let rest = self.non_nullish(obj);
                    self.from_union(func, rest);
                    self.with_value(func, m.span, rest, |this, func, x| this.expr(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })))
                }
                None if self.apart_by_typeof(u) => self.by_typeof(func, m.span, u, |x| ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })),
                None => self.err(m.span, format!("this property of {} is not supported yet", self.tn(obj))),
            },
            // `c[0]` of a `["move", number] | ["say", string]`.
            (Ty::Union(u), ast::MemberProp::Computed(_)) if !self.in_javascript && super::objects::field_name(&m.prop).is_some() && self.members(u).iter().all(|t| matches!(t, Ty::Obj(c) if self.is_tuple(*c))) => {
                let name = super::objects::field_name(&m.prop).expect("just checked");
                match self.union_field(func, u, &name) {
                    Some(ty) => Ok(ty),
                    None => self.err(m.span, format!("this property of {} is not supported yet", self.tn(obj))),
                }
            }
            // And of one that may be `undefined`, as `x?.length` elsewhere says.
            (Ty::Union(u), ast::MemberProp::Computed(_)) if !self.in_javascript && self.lists_or_none(u) => {
                let rest = self.non_nullish(obj);
                self.from_union(func, rest);
                let missing = if missing == Missing::Flag { Missing::Undefined } else { missing };
                self.with_value(func, m.span, rest, |this, func, x| this.expr_missing(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() }), missing))
            }
            // `x[i]` of a `number[] | string[]`.
            (Ty::Union(u), ast::MemberProp::Computed(_)) if !self.in_javascript && self.members(u).iter().all(|t| matches!(t, Ty::Arr(_)) || self.typed_kind(*t).is_some()) => {
                let all = self.members(u);
                // What tells whether it was there would be that of one array.
                let missing = if missing == Missing::Flag { Missing::Undefined } else { missing };
                self.each_member(func, m.span, obj, all, |this, func, one, _| {
                    this.expr_missing(func, &ast::Expr::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() }), missing)
                })
            }
            // `x[i]` of a `[number, string] | []`.
            (Ty::Union(u), ast::MemberProp::Computed(_)) if !self.in_javascript && self.members(u).iter().all(|t| matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.is_tuple(*c))) => {
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, obj)?;
                self.any_member(func, m.span, &m.prop, unknown)
            }
            (Ty::Union(u), ast::MemberProp::Computed(_)) if self.apart_by_typeof(u) => self.by_typeof(func, m.span, u, |x| ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })),
            // `x[key]` of one of several objects: what is there can be anything.
            (Ty::Union(u), ast::MemberProp::Computed(_)) if !self.in_javascript && Self::dynamic_key(m) && self.members(u).iter().all(|t| matches!(t, Ty::Undef | Ty::Null) || matches!(t, Ty::Obj(c) if !self.is_tuple(*c))) => self.any_member(func, m.span, &m.prop, obj),
            // A method as a value.
            (Ty::Str | Ty::Int | Ty::Num | Ty::Bool, ast::MemberProp::Ident(p)) if self.loose_arrays(func) && super::by_name::has_method(&p.sym) => self.any_member(func, m.span, &m.prop, obj),
            // One that the program gave it: `f.prototype = C.prototype`.
            (Ty::Fn(_), ast::MemberProp::Ident(p)) if &*p.sym == "prototype" && self.loose_arrays(func) => {
                let unknown = self.unknown();
                self.library_call(func, m.span, "__givenPrototype", obj, Vec::new(), None).map(|_| unknown)
            }
            // One that the program gave it.
            (Ty::Arr(_), ast::MemberProp::Ident(p)) if self.loose_arrays(func) && (!super::by_name::has_method(&p.sym) || super::modules::is_method(&p.sym)) => self.any_member(func, m.span, &m.prop, obj),
            // It has no such property.
            (Ty::Str | Ty::Int | Ty::Num | Ty::Bool, ast::MemberProp::Ident(p)) if self.loose_arrays(func) && !super::by_name::has_method(&p.sym) => {
                func.emit("drop\nglobal.get $undef");
                Ok(Ty::Undef)
            }
            (t, _) => self.err(
                m.span,
                format!("this property of {} is not supported yet", self.tn(t)),
            ),
        }
    }

    /// Whether `[1, "a"]` can be a value of tuple `c`, as far as its length and
    /// its literals tell.
    fn fits_tuple(&self, a: &ast::ArrayLit, c: usize) -> bool {
        if a.elems.iter().any(|e| e.as_ref().is_none_or(|e| e.spread.is_some())) {
            return true;
        }
        let fields = &self.classes[c].fields;
        let can = |t: Ty, e: &ast::Expr| {
            let kind = match super::strip(e) {
                ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_) => Ty::Str,
                ast::Expr::Lit(ast::Lit::Num(_)) => Ty::Num,
                ast::Expr::Lit(ast::Lit::Bool(_)) => Ty::Bool,
                _ => return true,
            };
            self.assignable(t, kind)
        };
        a.elems.len() <= fields.len() && fields[a.elems.len()..].iter().all(|(_, t)| self.takes_undefined(*t)) && fields.iter().zip(&a.elems).all(|((name, t), e)| {
            let Some(e) = e else { return true };
            let one_of = |ls: &Vec<String>| super::objects::literal_text(&e.expr).is_none_or(|l| ls.is_empty() || ls.contains(&l));
            can(*t, &e.expr) && self.classes[c].literals.get(name).is_none_or(one_of)
        })
    }

    /// Union `u` without the strings and numbers, if these have no `name`:
    /// after `if (e === "stop") return`, an `e` of type `"stop" | { msg: M }`
    /// is an object, but the literals of its type are not known here.
    fn with_member(&self, u: usize, name: &str) -> Option<Ty> {
        let all = self.members(u);
        let rest: Vec<Ty> = all.iter().copied().filter(|t| !matches!(t, Ty::Str | Ty::Num | Ty::Bool)).collect();
        let fits = !self.in_javascript && !rest.is_empty() && rest.len() < all.len() && !rest.iter().any(|t| t.nullish());
        (fits && !super::by_name::has_method(name)).then(|| self.union_of(rest))
    }

    /// Whether `typeof` tells the members of union `u` apart, as for a
    /// `string | number[]`.
    fn apart_by_typeof(&self, u: usize) -> bool {
        let all = self.members(u);
        let simple = |t: &Ty| matches!(t, Ty::Str | Ty::Num | Ty::Bool);
        !self.in_javascript && all.iter().any(simple) && all.iter().filter(|t| !simple(t)).count() <= 1 && all.iter().all(|t| simple(t) || matches!(t, Ty::Arr(_) | Ty::Obj(_)))
    }

    /// `make(x)` for the value `x` of such a union on the stack, compiled
    /// for each member.
    fn by_typeof(&mut self, func: &mut Func, span: Span, u: usize, make: impl Fn(ast::Expr) -> ast::Expr) -> R<Ty> {
        let mut all = self.members(u);
        all.sort_by_key(|t| !matches!(t, Ty::Str | Ty::Num | Ty::Bool));
        let names: Vec<String> = all.iter().map(|t| self.type_name(*t).to_string()).collect();
        self.with_value(func, span, Ty::Union(u), |this, func, x| {
            let test = |name: &String| {
                let of = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: Box::new(x.clone()) });
                let name = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.as_str().into(), raw: None }));
                ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(of), right: Box::new(name) })
            };
            let last = make(x.clone());
            let e = names[..names.len() - 1].iter().rev().fold(last, |alt, name| {
                ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test(name)), cons: Box::new(make(x.clone())), alt: Box::new(alt) })
            });
            this.expr(func, &e)
        })
    }

    /// Calls method `name` of the object on the stack, of type `ty`.
    /// Whether class `c` has the getter or setter `name`: a method, or a
    /// field with a function if it is that of an object literal.
    /// `x.m(...)` with `x`, a union of objects that all have an `m`, on the
    /// stack: the call for the one that it is.
    fn each_method(&mut self, func: &mut Func, c: &ast::CallExpr, m: &ast::MemberExpr, of: Ty, all: Vec<Ty>) -> R<Ty> {
        let ty = self.each_member(func, c.span, of, all, |this, func, one, t| {
            // A `Map` with numbers as keys has no text as one.
            if this.never_key(func, t, c, m) {
                this.effect(func, &c.args[0].expr)?;
                let gets = matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *"get");
                func.emit(if gets { "global.get $undef" } else { "i32.const 0" });
                return Ok(if gets { Ty::Undef } else { Ty::Bool });
            }
            let callee = ast::Expr::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() });
            this.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), ..c.clone() })
        })?;
        self.forget_assigned(func, &c.args);
        Ok(ty)
    }

    /// What `make(one, t)` gives for the value on the stack, a union `of` the
    /// types `all`: `one` is the value as the `t` that it is.
    pub(super) fn each_member(&mut self, func: &mut Func, span: Span, of: Ty, all: Vec<Ty>, mut make: impl FnMut(&mut Self, &mut Func, ast::Expr, Ty) -> R<Ty>) -> R<Ty> {
        let n = func.label_ids;
        func.label_ids += 1;
        let (any, one) = (format!("%any{n}"), format!("%one{n}"));
        func.scopes.push(Default::default());
        self.bind_local(func, &any, of);
        let value = super::records::ident(&any, span);
        let state = func.narrow.clone();
        let mut arms = Vec::new();
        let mut new = None;
        for t in &all {
            let before = std::mem::take(&mut func.code);
            let depths = (func.labels.len(), func.finally.len(), func.scopes.len(), func.loops.len(), func.bounds.len(), func.each_of.len());
            let envs = self.type_env.borrow().len();
            func.scopes.push(Default::default());
            func.narrow = state.clone();
            let r = self.expr(func, &value).and_then(|_| {
                self.from_union(func, *t);
                self.bind_local(func, &one, *t);
                self.one_of += 1;
                let r = make(self, func, super::records::ident(&one, span), *t);
                self.one_of -= 1;
                r
            });
            func.scopes.truncate(depths.2);
            let code = std::mem::replace(&mut func.code, before);
            match r {
                Ok(got) => arms.push((*t, code, got)),
                Err(e) => {
                    // It stopped inside of these.
                    Self::is_new(e, &mut new)?;
                    func.labels.truncate(depths.0);
                    func.finally.truncate(depths.1);
                    func.loops.truncate(depths.3);
                    func.bounds.truncate(depths.4);
                    func.each_of.truncate(depths.5);
                    self.type_env.borrow_mut().truncate(envs);
                }
            }
        }
        if let Some(e) = new {
            return Err(e);
        }
        let nothing = arms.iter().all(|a| a.2 == Ty::Void);
        let gives: Vec<Ty> = arms.iter().map(|a| match a.2 {
            Ty::Void => Ty::Undef,
            Ty::Int => Ty::Num,
            t => t,
        }).collect();
        let ty = if nothing { Ty::Void } else { self.union_of(gives) };
        let (last, count) = (arms.len() - 1, arms.len());
        for (i, (t, code, got)) in arms.into_iter().enumerate() {
            if i < last {
                self.expr(func, &value)?;
                self.test_any(func, &[t]);
                func.emit(&if nothing { "if".to_string() } else { format!("if (result {})", self.wt(ty)) });
            }
            func.code.push_str(&code);
            if !nothing {
                let got = if got == Ty::Void { func.emit("global.get $undef"); Ty::Undef } else { got };
                self.coerce(func, span, ty, got)?;
            }
            if i < last {
                func.emit("else");
            }
        }
        (1..count).for_each(|_| func.emit("end"));
        func.scopes.pop();
        Ok(ty)
    }

    /// Whether the key of `m.get(k)`, `m.has(k)` or `m.delete(k)` cannot be
    /// one of a `ty`, which is a `Map` or a `Set`.
    fn never_key(&mut self, func: &mut Func, ty: Ty, c: &ast::CallExpr, m: &ast::MemberExpr) -> bool {
        let (Ty::Obj(k), ast::MemberProp::Ident(p), [ast::ExprOrSpread { spread: None, expr }], false) = (ty, &m.prop, &c.args[..], self.in_javascript) else { return false };
        let of = match &self.classes[k].generic {
            Some((name, args)) if (name == "Map" || name == "Set" && *p.sym != *"get") && matches!(&*p.sym, "get" | "has" | "delete") => args[0],
            _ => return false,
        };
        let plain = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
        self.type_aside(func, expr).is_ok_and(|t| {
            let (t, of) = (plain(t), plain(of));
            let simple = |t: Ty| matches!(t, Ty::Num | Ty::Str | Ty::Bool);
            (simple(t) || simple(of)) && !matches!(t, Ty::Union(_) | Ty::Any | Ty::Opt) && !self.assignable(of, t) && !self.assignable(t, of)
        })
    }

    /// Whether field `name` is the setter of an object literal that has no
    /// getter with it.
    pub(super) fn only_sets(&self, c: usize, name: &str) -> bool {
        name.strip_prefix("set.").is_some_and(|n| self.classes[c].object.is_some() && self.field(c, &format!("get.{n}")).is_none())
    }

    pub(super) fn has_accessor(&self, c: usize, name: &str) -> bool {
        self.classes[c].methods.contains_key(name) || self.field(c, name).is_some()
    }

    pub(super) fn accessor(&mut self, func: &mut Func, span: Span, ty: Ty, name: &str, args: Vec<ast::ExprOrSpread>) -> R<Ty> {
        const OF: &str = "%of";
        func.scopes.push(Default::default());
        self.bind_local(func, OF, ty);
        let obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(OF.into(), span)));
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
        let callee = ast::Expr::Member(ast::MemberExpr { span, obj, prop });
        let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() };
        let r = self.call(func, &call);
        func.scopes.pop();
        r
    }

    /// Traps unless index local `i` is below the length of the growable
    /// array that `arr` pushes; its backing array may be longer.
    fn check_index(func: &mut Func, k: usize, arr: &str, i: &str) {
        func.emit(&format!(
            "local.get {i}\n{arr}\nstruct.get $V{k} 1\ni32.ge_u\nif\nunreachable\nend"
        ));
    }

    /// `arr.push(x)` and `arr.pop()`. The first use makes the array type
    /// growable, which takes effect in the next compile.
    /// `$push_A<k>` and `$pop_A<k>` for each growable array type. A full
    /// backing array is replaced by one twice as long (at least 4).
    pub(super) fn array_helpers(&self) -> String {
        let mut out = String::new();
        for (k, e) in self.arrays.borrow().iter().enumerate() {
            if !self.grows(k) {
                continue;
            }
            let t = self.wt(*e);
            let clear = if e.is_ref() {
                format!("local.get $d\nlocal.get $n\n{}\narray.set $A{k}\n", self.zero(*e))
            } else {
                String::new()
            };
            let _ = write!(
                out,
                "(func $push_A{k} (param $v (ref null $V{k})) (param $x {t}) (result i32)
(local $n i32) (local $d (ref $A{k})) (local $nd (ref $A{k}))
local.get $v
struct.get $V{k} 1
local.set $n
local.get $v
struct.get $V{k} 0
local.tee $d
array.len
local.get $n
i32.eq
if
local.get $n
i32.const 1
i32.shl
i32.const {MIN_CAPACITY}
local.get $n
i32.const {half}
i32.ge_u
select
array.new_default $A{k}
local.tee $nd
i32.const 0
local.get $d
i32.const 0
local.get $n
array.copy $A{k} $A{k}
local.get $v
local.get $nd
struct.set $V{k} 0
local.get $nd
local.set $d
end
local.get $d
local.get $n
local.get $x
array.set $A{k}
local.get $v
local.get $n
i32.const 1
i32.add
local.tee $n
struct.set $V{k} 1
local.get $n)
(func $pop_A{k} (param $v (ref null $V{k})) (result {t})
(local $n i32) (local $d (ref $A{k})) (local $x {t})
local.get $v
struct.get $V{k} 1
local.tee $n
i32.eqz
if
unreachable
end
local.get $v
local.get $n
i32.const 1
i32.sub
local.tee $n
struct.set $V{k} 1
local.get $v
struct.get $V{k} 0
local.tee $d
local.get $n
array.get $A{k}
local.set $x
{clear}local.get $x)
",
                half = MIN_CAPACITY / 2,
            );
        }
        out
    }

    /// Whether something of type `ty` can be one of several functions, or
    /// something else in JavaScript.
    pub(super) fn either_fn(&self, func: &Func, ty: Ty) -> bool {
        let none = matches!(ty, Ty::Union(_) | Ty::Num | Ty::Int | Ty::Opt | Ty::Bool | Ty::Str | Ty::Lit(_) | Ty::Arr(_) | Ty::Null | Ty::Undef) || matches!(ty, Ty::Obj(_)) && self.call_type(ty).is_none();
        self.loose_arrays(func) && none || self.given_by_any(func, ty).is_some()
    }

    /// What one of the functions of the union `ty` gives, in TypeScript.
    fn given_by_any(&self, func: &Func, ty: Ty) -> Option<Ty> {
        let Ty::Union(u) = ty else { return None };
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        let one = |t: Ty| if let Some(Ty::Fn(f)) = self.call_type(t).or(Some(t)) { Some(self.sig_of(f).ret) } else { None };
        let all: Vec<Ty> = self.members(u).into_iter().map(one).collect::<Option<_>>()?;
        Some(if all.contains(&Ty::Void) { Ty::Void } else { all.into_iter().reduce(|a, b| self.joined(a, b))? })
    }

    /// `f(args)` with `f`, one of the functions of `ty`, on the stack.
    pub(super) fn either_call(&mut self, func: &mut Func, span: Span, ty: Ty, args: &[ast::ExprOrSpread]) -> R<Ty> {
        let unknown = self.unknown();
        self.coerce(func, span, unknown, ty)?;
        let got = self.any_call(func, span, args)?;
        match self.given_by_any(func, ty) {
            None => Ok(got),
            Some(Ty::Void) => {
                func.emit("drop");
                Ok(Ty::Void)
            }
            Some(ret) => {
                let ret = if ret == Ty::Int { Ty::Num } else { ret };
                self.take(func, ret);
                Ok(ret)
            }
        }
    }

    /// `obj.method(args)`.
    pub(super) fn method_call(
        &mut self,
        func: &mut Func,
        c: &ast::CallExpr,
        m: &ast::MemberExpr,
    ) -> R<Ty> {
        let ast::MemberProp::Ident(p) = &m.prop else {
            // `o["name"](x)` and `fs[i](x)`: what is there is a function.
            let any = self.takes_this() && !super::untyped::plain(&m.obj) && !matches!(&*m.obj, ast::Expr::SuperProp(_) | ast::Expr::This(_));
            if any && self.type_aside(func, &m.obj).is_ok_and(|t| self.is_unknown(t)) {
                // `f()[k](x)`: the object is also the `this`.
                let of = self.expr(func, &m.obj)?;
                return self.with_value(func, c.span, of, |me, func, x| {
                    let m = ast::MemberExpr { obj: Box::new(x), ..m.clone() };
                    me.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(m))), ..c.clone() })
                });
            }
            if self.takes_this() && super::untyped::plain(&m.obj) {
                func.receiver = super::opt::receiver(&m.obj);
                let ty = self.expr(func, &m.obj)?;
                self.keep_this(func, ty);
                func.emit("drop");
            }
            let this = func.this_given.take();
            let ty = self.expr(func, &ast::Expr::Member(m.clone()))?;
            func.this_given = this;
            if self.is_unknown(ty) {
                return self.any_call(func, c.span, &c.args);
            }
            if self.either_fn(func, ty) {
                return self.either_call(func, c.span, ty, &c.args);
            }
            let Ty::Fn(f) = ty else { return self.err(m.span, format!("{} cannot be called", self.tn(ty))) };
            return self.call_closure(func, c.span, f, "", &c.args);
        };
        if let Some(ty) = self.method_of_cast(func, c, m)? {
            return Ok(ty);
        }
        if let Some(ty) = self.loop_char_code(func, c, m, p)? {
            return Ok(ty);
        }
        // `(bytes as any).toHex()`: a method that older types do not have.
        if let (ast::Expr::TsAs(a), "toHex" | "toBase64" | "setFromHex" | "setFromBase64", false) = (super::strip(&m.obj), &*p.sym, self.in_javascript) {
            let ty = self.type_aside(func, &a.expr)?;
            if self.is_typed(ty) {
                let m = ast::MemberExpr { obj: a.expr.clone(), ..m.clone() };
                return self.method_call(func, c, &m);
            }
        }
        let non_null = std::mem::take(&mut func.non_null);
        // `new Array(n).fill(x)`: an array of what it is filled with.
        let hint = match (super::strip(&m.obj), c.args.first()) {
            (ast::Expr::New(n), Some(a)) if &*p.sym == "fill" && n.type_args.is_none() && matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Array") => {
                let expected = func.expected.filter(|e| e.0 == c.span && matches!(e.1, Ty::Arr(_))).map(|e| e.1);
                match self.aside(func, &a.expr)?.0 {
                    _ if expected.is_some() => expected,
                    Ty::Int => Some(self.array(Ty::Num)),
                    // `new Array(n).fill(null).map(f)`
                    t if t.nullish() => Some(self.array(self.unknown())),
                    t => Some(self.array(t)),
                }
            }
            _ => None,
        };
        if let Some(ty) = self.applied_method(func, c, &m.obj, &p.sym)? {
            return Ok(ty);
        }
        let start = func.code.len();
        func.receiver = super::opt::receiver(&m.obj);
        // Calls in the object have a type of their own that is expected.
        let expected = func.expected;
        let obj = self.expr_hint(func, &m.obj, hint)?;
        func.expected = expected;
        let named;
        let mut p = p;
        if let Ty::Obj(cid) = obj {
            if let Some(end) = self.iterator_end(cid, m) {
                func.code.truncate(start);
                let callee = ast::Expr::TsNonNull(ast::TsNonNullExpr { span: m.span, expr: Box::new(end) });
                return self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), ..c.clone() });
            }
            if let Some(name) = self.member_called(func, c, cid, &p.sym, p.span)? {
                named = ast::IdentName::new(name.into(), p.span);
                p = &named;
            } else if self.field(cid, &p.sym).is_some_and(|(_, t)| self.is_generic_fn(t)) {
                func.code.truncate(start);
                return self.generic_call(func, c, &ast::Expr::Member(m.clone()));
            }
        }
        let obj = if &*p.sym == "hasOwnProperty" { obj } else { self.holder(func, &m.obj, obj, &m.prop, false)? };
        // `x[Symbol.iterator]()` of what is not a class of the library.
        let values = ast::IdentName::new("values".into(), p.span);
        let one = ast::IdentName::new("reduce1".into(), p.span);
        let p = match obj {
            Ty::Arr(_) | Ty::Str if &*p.sym == "@iterator" => &values,
            Ty::Obj(cid) if &*p.sym == "@iterator" && self.field(cid, "@iterator").is_none() && !self.classes[cid].methods.contains_key("@iterator") && self.iterated(obj).is_some() => {
                return Ok(obj);
            }
            _ if &*p.sym == "reduce" && c.args.len() == 1 && self.has_elements(obj) => &one,
            _ => p,
        };
        // What a pattern is tried on becomes a string.
        let mut on_text = None;
        if let ([a], "test" | "exec", true) = (&c.args[..], &*p.sym, self.loose_arrays(func)) {
            if a.spread.is_none() && self.library_class(obj, "RegExp").is_some() && self.type_aside(func, &a.expr)? != Ty::Str {
                let span = a.expr.span();
                let string = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("String".into(), span)));
                let text = ast::CallExpr { span, callee: ast::Callee::Expr(string), args: vec![a.clone()], ..Default::default() };
                let args = vec![ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Call(text)) }];
                on_text = Some(ast::CallExpr { args, ..c.clone() });
            }
        }
        // What a date is set to becomes a number: `date.setHours("14")`.
        if p.sym.starts_with("set") && !c.span.is_dummy() && self.loose_arrays(func) && self.library_class(obj, "Date").is_some() && c.args.iter().all(|a| a.spread.is_none()) {
            let mut args = c.args.clone();
            for a in &mut args {
                if !matches!(self.type_aside(func, &a.expr)?, Ty::Num | Ty::Int) {
                    a.expr = Box::new(super::this::call("__valueToNumber", vec![(*a.expr).clone()], a.expr.span()));
                }
            }
            on_text = Some(ast::CallExpr { args, ..c.clone() });
        }
        let c = on_text.as_ref().unwrap_or(c);
        // These also take what is no array.
        let other = !super::by_name::has_method(&p.sym) && !p.sym.starts_with(['@', '_']);
        if matches!(obj, Ty::Arr(_)) && (other || matches!(&*p.sym, "concat" | "flat" | "flatMap" | "hasOwnProperty" | "propertyIsEnumerable")) && self.loose_arrays(func) {
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_method(func, c.span, &p.sym, &c.args);
        }
        if let Ty::Arr(k) = obj {
            func.non_null = non_null;
            return self.array_method(func, c, k, p);
        }
        // `map.get(xs[i])`, where nothing need be at `i`.
        if let ("has" | "get" | "delete", [a], false) = (&*p.sym, &c.args[..], self.in_javascript) {
            let of = if let Ty::Obj(o) = obj { self.classes[o].generic.as_ref().filter(|g| matches!(&*g.0, "Map" | "Set")).map(|g| (o, g.1[0])) } else { None };
            let key = of.filter(|(o, _)| (self.at)(self.classes[*o].decl.span).starts_with("library.ts:")).map(|(_, k)| k);
            if a.spread.is_none() && key.is_some_and(|k| !self.takes_undefined(k)) && self.may_be_past_end(func, &a.expr, false) && !(key == Some(Ty::Str) && self.lost_strings()) {
                return self.search_missing(func, obj, p, &a.expr);
            }
        }
        if obj == Ty::Str {
            // These turn what they get into numbers or text themselves.
            let gives = match &*p.sym {
                "padStart" | "padEnd" | "substr" => Some(Ty::Str),
                "localeCompare" | "charCodeAt" => Some(Ty::Num),
                "at" | "codePointAt" => Some(self.unknown()),
                "replace" | "replaceAll" if c.args.len() == 2 => Some(Ty::Str),
                _ => None,
            };
            if let Some(gives) = gives.filter(|_| self.loose_arrays(func) && c.args.iter().all(|a| a.spread.is_none())) {
                let from = p.sym.starts_with("replace") as usize;
                let mut other = false;
                for a in &c.args[from..] {
                    let ty = self.type_aside(func, &a.expr)?;
                    other |= ty == Ty::Any || self.is_unknown(ty) || matches!(ty, Ty::Union(_));
                }
                if other {
                    let unknown = self.unknown();
                    self.coerce(func, m.span, unknown, obj)?;
                    let ty = self.any_method(func, c.span, &p.sym, &c.args)?;
                    self.coerce(func, c.span, gives, ty)?;
                    return Ok(gives);
                }
            }
            return self.string_method(func, c, p);
        }
        if obj.numeric() || obj == Ty::Bool {
            return self.primitive_method(func, c, p, obj);
        }
        // `untyped.rs` leaves these if the program has methods of that name.
        let calls = matches!(obj, Ty::Fn(_)) && matches!(&*p.sym, "call" | "apply" | "bind");
        if self.is_unknown(obj) || ((matches!(obj, Ty::Union(_)) || calls || obj.nullish()) && self.loose_arrays(func)) {
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_method(func, c.span, &p.sym, &c.args);
        }
        if matches!(obj, Ty::Fn(_)) && self.loose_arrays(func) && &*p.sym == "toString" {
            return self.library_call(func, c.span, "__text", obj, Vec::new(), None);
        }
        if let (Ty::Fn(f), "call" | "apply" | "bind") = (obj, &*p.sym) {
            return self.applied_call(func, c, &p.sym, f);
        }
        if let Ty::Union(u) = obj {
            let all = self.members(u);
            let has = |t: &Ty| matches!(t, Ty::Obj(k) if self.classes[*k].methods.contains_key(&*p.sym) || self.classes[*k].generic_methods.contains_key(&*p.sym) || self.field(*k, &p.sym).is_some());
            if all.iter().all(has) {
                return self.each_method(func, c, m, obj, all);
            }
            // `string[] | (string | undefined)[]`, if a test tells them apart.
            let lists: std::collections::HashSet<String> = all.iter().filter_map(|t| if let Ty::Arr(k) = t { Some(self.wt(self.elem(*k))) } else { None }).collect();
            let arrays = all.iter().filter(|t| matches!(t, Ty::Arr(_))).count();
            if !self.in_javascript && arrays > 0 && lists.len() == arrays && all.iter().all(|t| matches!(t, Ty::Arr(_)) || has(t)) {
                return self.each_method(func, c, m, obj, all);
            }
            // `((v: string) => R)[] | ((v: number) => R)[]`, which nothing tells
            // apart as the program runs.
            if !self.in_javascript && all.iter().all(|t| matches!(t, Ty::Arr(k) if matches!(self.elem(*k), Ty::Fn(_)))) {
                let unknown = self.unknown();
                self.coerce(func, m.span, unknown, obj)?;
                return self.any_method(func, c.span, &p.sym, &c.args);
            }
            if let Some(rest) = self.with_member(u, &p.sym) {
                self.from_union(func, rest);
                return self.with_value(func, c.span, rest, |this, func, x| {
                    let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })));
                    this.expr(func, &ast::Expr::Call(ast::CallExpr { callee, ..c.clone() }))
                });
            }
            if self.apart_by_typeof(u) {
                return self.by_typeof(func, c.span, u, |x| {
                    let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { obj: Box::new(x), ..m.clone() })));
                    ast::Expr::Call(ast::CallExpr { callee, ..c.clone() })
                });
            }
        }
        // `C.hasOwnProperty("x")`
        if self.in_javascript && super::base::on() && matches!(obj, Ty::Fn(_)) {
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            if let ("hasOwnProperty", [_]) = (&*p.sym, &c.args[..]) {
                return self.library_call(func, m.span, "__ownHas", unknown, c.args.clone(), None);
            }
            return self.any_method(func, c.span, &p.sym, &c.args);
        }
        let Ty::Obj(cid) = obj else {
            return self.err(m.span, format!("{} has no methods", self.tn(obj)));
        };
        if self.is_tuple(cid) {
            return self.tuple_method(func, c, m, cid);
        }
        // The library's name for the `next` that takes a value.
        let resume = ast::IdentName::new("__resume".into(), p.span);
        let p = if &*p.sym == "next" && matches!(&self.classes[cid].generic, Some((g, _)) if g == "Generator") { &resume } else { p };
        if let ("hasOwnProperty", [k], false) = (&*p.sym, c.args.as_slice(), self.classes[cid].methods.contains_key("hasOwnProperty")) {
            return self.has_own(func, c.span, obj, &k.expr);
        }
        if self.loose_arrays(func) && self.record_value(obj).is_some() && matches!(&*p.sym, "toString" | "valueOf") && c.args.is_empty() {
            // It can have one of its own, or not.
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_method(func, c.span, &p.sym, &c.args);
        }
        if let (Some(value), false) = (self.record_value(obj), p.sym.starts_with("__") && !(self.loose_arrays(func) && !self.classes[cid].methods.contains_key(&*p.sym))) {
            self.keep_this(func, obj);
            let this = func.this_given.take();
            let ty = self.record_read(func, m, obj, value, Missing::Trap)?;
            func.this_given = this;
            if self.is_unknown(ty) {
                return self.any_call(func, c.span, &c.args);
            }
            if self.either_fn(func, ty) {
                return self.either_call(func, c.span, ty, &c.args);
            }
            let Ty::Fn(f) = ty else { return self.err(p.span, format!("{} cannot be called", self.tn(ty))) };
            return self.call_closure(func, c.span, f, "", &c.args);
        }
        if self.is_match(obj) && !self.classes[cid].methods.contains_key(&*p.sym) {
            let ty = if self.loose_arrays(func) { self.match_items(func, obj) } else { self.accessor(func, c.span, obj, "__strings", Vec::new())? };
            let Ty::Arr(k) = ty else { unreachable!("as declared") };
            return self.array_method(func, c, k, p);
        }
        if self.loose_arrays(func) && self.takes_this() && !self.classes[cid].methods.contains_key(&*p.sym) && self.classes[cid].methods.contains_key(&format!("get.{}", p.sym)) {
            // What a getter gives has the object as its `this`, too.
            let unknown = self.unknown();
            self.coerce(func, m.span, unknown, obj)?;
            return self.any_method(func, c.span, &p.sym, &c.args);
        }
        if let (None, Some((idx, ty))) = (self.classes[cid].methods.get(&*p.sym), self.field(cid, &p.sym)) {
            // A field that holds a function, perhaps one of a union.
            let key = self.member_path(func, m).map(|(k, _)| k);
            if self.open(cid) {
                let ty = key.as_deref().and_then(|k| func.narrowed(k)).unwrap_or(ty);
                if self.is_unknown(ty) || self.either_fn(func, ty) {
                    let unknown = self.unknown();
                    self.coerce(func, p.span, unknown, obj)?;
                    return self.any_method(func, c.span, &p.sym, &c.args);
                }
                if self.call_type(ty).is_some() {
                    func.emit(&self.get_field(cid, idx));
                    let Ty::Fn(f) = self.as_function(func, ty) else { unreachable!() };
                    return self.call_closure(func, c.span, f, "", &c.args);
                }
                let Ty::Fn(f) = ty else {
                    return self.err(p.span, format!("{} cannot be called", self.tn(ty)));
                };
                return self.open_call(func, c, cid, idx, f);
            }
            self.keep_this(func, obj);
            let mut code = format!("struct.get ${} {idx}\n", self.cname(cid));
            let before = std::mem::replace(&mut func.code, code);
            let ty = self.narrowed_read(func, false, key.as_deref(), ty);
            code = std::mem::replace(&mut func.code, before);
            if self.is_unknown(ty) {
                func.code.push_str(&code);
                return self.any_call(func, c.span, &c.args);
            }
            if self.either_fn(func, ty) {
                func.code.push_str(&code);
                return self.either_call(func, c.span, ty, &c.args);
            }
            let before = std::mem::replace(&mut func.code, code);
            let ty = self.as_function(func, ty);
            let code = std::mem::replace(&mut func.code, before);
            let Ty::Fn(f) = ty else {
                return self.err(p.span, format!("{} cannot be called", self.tn(ty)));
            };
            if self.sig_of(f).this {
                // `o.f(x)` as `o.f.call(o, x)`
                return self.with_value(func, c.span, obj, |me, func, x| {
                    let of = ast::Expr::Member(ast::MemberExpr { obj: Box::new(x.clone()), ..m.clone() });
                    let of = ast::Expr::TsNonNull(ast::TsNonNullExpr { span: m.span, expr: Box::new(of) });
                    let call = ast::MemberExpr { span: m.span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new("call".into(), p.span)) };
                    let mut args = vec![super::records::arg(x)];
                    args.extend(c.args.iter().cloned());
                    me.expr(func, &ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(call))), args, ..c.clone() }))
                });
            }
            return self.call_closure(func, c.span, f, &code, &c.args);
        }
        let getter = format!("get.{}", p.sym);
        if !self.classes[cid].methods.contains_key(&*p.sym) && self.has_accessor(cid, &getter) {
            // The function that a getter gives.
            let ty = self.accessor(func, p.span, obj, &getter, Vec::new())?;
            if self.is_unknown(ty) {
                return self.any_call(func, c.span, &c.args);
            }
            if self.either_fn(func, ty) {
                return self.either_call(func, c.span, ty, &c.args);
            }
            let Ty::Fn(f) = self.as_function(func, ty) else { return self.err(p.span, format!("{} cannot be called", self.tn(ty))) };
            return self.call_closure(func, c.span, f, "", &c.args);
        }
        let name = self.method_called(func, c, cid, p)?;
        let Some((sig, _)) = self.classes[cid].methods.get(&name).cloned() else {
            // Some methods of the language's classes are functions.
            let above = std::iter::successors(Some(cid), |&k| self.classes[k].parent);
            let mut names = above.map(|k| self.classes[k].generic.as_ref().map_or(&*self.classes[k].name, |g| &*g.0));
            let whose = names.find(|n| matches!(*n, "Map" | "Uint8Array"));
            let of = if whose == Some("Map") {
                Some("map")
            } else if whose.is_some() {
                Some("u8")
            } else if self.classes[cid].name == "Set" || self.classes[cid].generic.as_ref().is_some_and(|g| g.0 == "Set") {
                Some("set")
            } else {
                let (mut at, mut found) = (Some(cid), None);
                while let Some(k) = at {
                    if self.classes[k].generic.as_ref().is_some_and(|g| g.0 == "__Iterator") {
                        found = Some("iter");
                    }
                    at = self.classes[k].parent;
                }
                found
            };
            // What the function gives can be of any type there.
            let flat = of == Some("iter") && name == "flatMap" && self.loose_arrays(func);
            if let Some(of) = of.filter(|of| !flat && (self.decls.contains_key(&format!("__{of}_{name}")) || self.generics.contains_key(&format!("__{of}_{name}")))) {
                let p = if of == "iter" && name == "reduce" && c.args.len() == 1 { &one } else { p };
                return self.library_method(func, c, p, of, obj);
            }
            // `promise.off()`, for what the program gave one.
            if flat || self.loose_arrays(func) && self.is_opaque(cid) {
                func.code.truncate(start);
                let type_ann = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: m.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                let obj = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span: m.span, expr: m.obj.clone(), type_ann }));
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { obj, ..m.clone() })));
                return self.call(func, &ast::CallExpr { callee, ..c.clone() });
            }
            return self.err(
                p.span,
                format!("`{}` has no method `{}`", self.classes[cid].shown, p.sym),
            );
        };
        self.impure(func);
        let defs = self.defs(cid, &name);
        let target = match defs.as_slice() {
            [d] if self.classes[*d].methods.get(&name).is_none_or(|(s, _)| s.params == sig.params && s.ret == sig.ret) => {
                if !self.subclass(cid, *d) {
                    func.emit(&format!("ref.cast (ref null ${})", self.cname(*d)));
                }
                format!("m_{}_{}", self.classes[*d].name, inside(&name))
            }
            _ => {
                self.dispatch.insert((cid, name.clone()));
                // What takes the arguments is compiled before the dispatcher.
                for d in &defs {
                    let own = self.classes[*d].methods.get(&name).map_or(Vec::new(), |m| m.0.params.clone());
                    for (want, _) in own.into_iter().zip(&sig.params).filter(|(w, g)| self.from_unknown(*w, **g) || self.narrower(*w, **g)) {
                        self.take_number(want);
                    }
                }
                format!("d_{}_{}", self.classes[cid].name, inside(&name))
            }
        };
        let key = format!("{}.{}", self.classes[self.method_root(cid, &name)].name, name);
        let mut all = self.method_overloads(self.classes[cid].methods[&name].1, &name);
        if c.span.is_dummy() && func.name.starts_with("dm_") {
            // The call of a method of an `any` (`dynamic.rs`) has converted the
            // arguments for the method itself.
            all.clear();
        }
        let (want, wants) = if all.is_empty() {
            (None, Vec::new())
        } else {
            let (want, wants) = self.overload(func, c, &name, &all, Some(cid))?;
            (Some(want), wants)
        };
        self.with_overload(c, wants, &sig.params, |me, c| me.args(func, c.span, &c.args, &sig.params, sig.rest, key))?;
        func.emit(&format!("call ${target}"));
        if let Some(want) = want {
            let of: Vec<&ast::Function> = defs.iter().filter_map(|d| self.method_decl(*d, &name)).collect();
            return self.overload_result(func, c.span, &of, (want, sig.ret));
        }
        if sig.ret != obj && !defs.is_empty() && defs.iter().all(|d| self.method_decl(*d, &name).is_some_and(gives_this)) {
            func.emit(&format!("ref.cast (ref null ${})", self.cname(cid)));
            return Ok(obj);
        }
        Ok(sig.ret)
    }

    /// The classes that define `name` for the instances of `c`: groups of
    /// class indexes by the defining class, in index order.
    fn impls(&self, c: usize, name: &str) -> Vec<(usize, Vec<usize>)> {
        let mut out: Vec<(usize, Vec<usize>)> = Vec::new();
        for k in 0..self.classes.len() {
            if self.classes[k].decl.is_abstract || !self.subclass(k, c) {
                continue;
            }
            // A class with an error has none of its own yet.
            let Some(&(_, d)) = self.classes[k].methods.get(name) else { continue };
            match out.iter_mut().find(|(e, _)| *e == d) {
                Some((_, ks)) => ks.push(k),
                None => out.push((d, vec![k])),
            }
        }
        out
    }

    fn defs(&self, c: usize, name: &str) -> Vec<usize> {
        self.impls(c, name).into_iter().map(|(d, _)| d).collect()
    }

    /// `$d_<C>_<method>`: calls the method of the instance's class.
    pub(super) fn dispatcher(&mut self, c: usize, name: &str) -> String {
        let sig = self.classes[c].methods[name].0.clone();
        let cn = self.classes[c].name.clone();
        let mut out = format!("(func $d_{cn}_{} (param $this {})", inside(&name), self.wt(Ty::Obj(c)));
        for (i, t) in sig.params.iter().enumerate() {
            let _ = write!(out, " (param $a{i} {})", self.wt(*t));
        }
        if sig.ret != Ty::Void {
            let _ = write!(out, " (result {})", self.wt(sig.ret));
        }
        out.push_str("\n(local $id i32)\nlocal.get $this\n");
        let _ = writeln!(out, "struct.get $C_{cn} 0{}\nlocal.set $id", self.class_number());
        let impls = self.impls(c, name);
        // `next(v: number)` for a `next(v: any)`: `v` is any number.
        for (d, _) in &impls {
            let Some((own, _)) = self.classes[*d].methods.get(name).cloned() else { continue };
            let loose: Vec<usize> = own.params.iter().zip(&sig.params).enumerate().filter(|(_, (t, got))| super::leaves_int(**t, **got) && self.is_unknown(**got)).map(|p| p.0).collect();
            for i in loose {
                let root = self.classes[self.method_root(*d, name)].name.clone();
                self.spec.num_params.insert((format!("{root}.{name}"), i));
            }
        }
        let call = |d: usize| {
            let own = self.classes[d].methods.get(name).map_or(sig.clone(), |m| m.0.clone());
            let mut s = String::from("local.get $this\n");
            if !self.subclass(c, d) {
                let _ = writeln!(s, "ref.cast (ref null ${})", self.cname(d));
            }
            for (i, want) in own.params.iter().enumerate() {
                match sig.params.get(i) {
                    None => _ = writeln!(s, "{}", self.undefined_of(*want)),
                    Some(got) => {
                        let _ = writeln!(s, "local.get $a{i}");
                        if got != want && self.from_unknown(*want, *got) {
                            s.push_str(&self.given(*got, *want));
                        } else if self.narrower(*want, *got) {
                            let any = self.unknown();
                            s.push_str(&self.convert(*got, any));
                            s.push_str(&self.given(any, *want));
                        } else if got != want {
                            self.flow(*want, *got);
                            s.push_str(&self.convert(*got, *want));
                        }
                    }
                }
            }
            let _ = writeln!(s, "call $m_{}_{}", self.classes[d].name, inside(&name));
            match (sig.ret, own.ret) {
                (want, got) if want == got => {}
                (Ty::Void, _) => s.push_str("drop\n"),
                (want, got) => {
                    self.flow(want, got);
                    s.push_str(&self.convert(got, want));
                }
            }
            s.push_str("return\n");
            s
        };
        for (i, (d, ks)) in impls.iter().enumerate() {
            if i + 1 == impls.len() {
                out.push_str(&call(*d));
                break;
            }
            for (j, k) in ks.iter().enumerate() {
                let _ = writeln!(out, "local.get $id\ni32.const {k}\ni32.eq");
                if j > 0 {
                    out.push_str("i32.or\n");
                }
            }
            let _ = write!(out, "if\n{}end\n", call(*d));
        }
        out.push_str("unreachable)\n");
        out
    }

    /// Evaluates the object (and index) of an assignment target into locals.
    pub(super) fn place(&mut self, func: &mut Func, e: &ast::Expr) -> R<(Place, Ty)> {
        match super::strip(e) {
            ast::Expr::Ident(i) => {
                let (v, t) = self.var(func, i.span, &i.sym)?;
                Ok((Place::Var(v), t))
            }
            // Read before it is stored.
            ast::Expr::Member(m) => self.place_member(func, m, false),
            e => self.err(
                e.span(),
                "only variables, fields and array elements can be assigned",
            ),
        }
    }

    pub(super) fn place_member(&mut self, func: &mut Func, m: &ast::MemberExpr, sets: bool) -> R<(Place, Ty)> {
        let ty = if matches!(&*m.obj, ast::Expr::This(_)) {
            self.this(func, m.span)?
        } else {
            func.receiver = super::opt::receiver(&m.obj);
            let ty = self.expr(func, &m.obj)?;
            let ty = self.holder(func, &m.obj, ty, &m.prop, sets)?;
            // Of an object that may be undefined, such as an element that was
            // compared with null: undefined traps.
            match self.non_nullish(ty) {
                to @ (Ty::Obj(_) | Ty::Arr(_)) if to != ty && matches!(ty, Ty::Union(_)) => {
                    self.take(func, to);
                    to
                }
                _ => ty,
            }
        };
        // `this[i] = x` in a class that extends `Array<T>`.
        let list = match (self.list_of(ty), ty, &*m.obj) {
            (Some((i, items)), Ty::Obj(c), ast::Expr::This(_)) if matches!(m.prop, ast::MemberProp::Computed(_)) && field_name(&m.prop).is_none_or(|n| self.without(c, &n)) => Some((self.get_field(c, i), items)),
            _ => None,
        };
        let ty = list.as_ref().map_or(ty, |l| l.1);
        let obj = if let Some((get, _)) = list {
            let t = func.temp(ty);
            func.emit(&format!("{get}\nlocal.set {t}"));
            format!("local.get {t}")
        } else if matches!(&*m.obj, ast::Expr::This(_)) {
            func.code
                .truncate(func.code.len() - "local.get $this\n".len());
            "local.get $this".to_string()
        } else {
            let t = func.temp(ty);
            func.emit(&format!("local.set {t}"));
            format!("local.get {t}")
        };
        if let (Ty::Obj(c), Some(name)) = (ty, field_name(&m.prop)) {
            if sets {
                self.stored_later(func, c, &name);
            }
            return match self.field(c, &name) {
                Some((idx, fty)) => Ok((
                    Place::Field {
                        obj,
                        get: self.get_field(c, idx),
                        set: self.set_field(c, idx),
                        class: c,
                        idx,
                    },
                    fty,
                )),
                None => self.err(m.prop.span(), format!("`{}` has no field `{name}`", self.classes[c].shown)),
            };
        }
        match (ty, &m.prop) {
            (Ty::Arr(k), ast::MemberProp::Computed(c)) => {
                self.index(func, &c.expr)?;
                let t = func.temp(Ty::Int);
                func.emit(&format!("local.set {t}"));
                let obj = if self.grows(k) {
                    Self::check_index(func, k, &obj, &t);
                    format!("{obj}\nstruct.get $V{k} 0")
                } else {
                    obj
                };
                Ok((
                    Place::Elem {
                        arr: obj,
                        ty: super::typed::array_name(k)[1..].to_string(),
                        index: format!("local.get {t}"),
                    },
                    self.elem(k),
                ))
            }
            (t, _) => self.err(
                m.span,
                format!("this property of {} cannot be assigned", self.tn(t)),
            ),
        }
    }

    pub(super) fn place_prefix(func: &mut Func, p: &Place) {
        match p {
            Place::Var(_) => {}
            Place::Field { obj, .. } => func.emit(obj),
            Place::Elem { arr, index, .. } => {
                func.emit(arr);
                func.emit(index);
            }
        }
    }

    pub(super) fn place_get(func: &mut Func, p: &Place) {
        match p {
            Place::Var(v) => Self::get(func, v),
            Place::Field { obj, get, .. } => func.emit(&format!("{obj}\n{get}")),
            Place::Elem { arr, ty, index } => {
                func.emit(&format!("{arr}\n{index}\narray.get{} ${ty}", if matches!(&**ty, "A0" | "U") { "_s" } else { "" }))
            }
        }
    }

    pub(super) fn place_set(&mut self, func: &mut Func, p: &Place, ty: Ty, keep: bool) {
        let (op, var) = match p {
            Place::Var(v) => return self.set(func, v, keep),
            Place::Field { set, class, idx, .. } => {
                self.give_field(func, *class, *idx);
                (set.clone(), None::<()>)
            }
            Place::Elem { ty, .. } => (format!("array.set ${ty}"), None),
        };
        let _ = var;
        self.impure(func);
        if keep {
            let t = func.temp(ty);
            func.emit(&format!("local.tee {t}\n{op}\nlocal.get {t}"));
        } else {
            func.emit(&op);
        }
    }
}

/// Whether a method's return type is `this`.
pub(super) fn gives_this(f: &ast::Function) -> bool {
    f.return_type.as_ref().is_some_and(|t| matches!(&*t.type_ann, ast::TsType::TsThisType(_)))
}
