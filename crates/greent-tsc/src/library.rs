//! Calls of the library written in TypeScript (`library.ts`), and what of
//! arrays needs the compiler: `new Array(n)`, spreads, `push` and `pop`.

use std::collections::HashMap;
use std::fmt::Write as _;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Kind, R, Ty};

/// Variables of the compiler's own, which no program can name.
const SELF: &str = "%self";
const ITEMS: &str = "%items";
const ITEM: &str = "%item";
/// The element type of the array a method is called on.
const ELEMENT: &str = "%T";

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

fn arg(e: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(e) }
}

pub(super) fn number(value: f64, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None }))
}

pub(super) fn array_lit(items: &[ast::ExprOrSpread], span: Span) -> ast::Expr {
    ast::Expr::Array(ast::ArrayLit { span, elems: items.iter().cloned().map(Some).collect() })
}

impl<'a> Compiler<'a> {
    /// Calls library function `name` with the value on the stack, of type
    /// `ty`, and `args`.
    pub(super) fn library_call(&mut self, func: &mut Func, span: Span, name: &str, ty: Ty, args: Vec<ast::ExprOrSpread>, given: Option<&ast::TsTypeParamInstantiation>) -> R<Ty> {
        func.scopes.push(HashMap::new());
        let this = format!("{SELF}{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &this, ty);
        let mut all = vec![arg(ident(&this, span))];
        all.extend(args);
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let type_args = given.map(|g| {
            match ty {
                Ty::Arr(k) => _ = env.insert(ELEMENT.into(), self.elem(k)),
                ty if self.is_unknown(ty) => _ = env.insert(ELEMENT.into(), ty),
                _ => {}
            }
            let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(ELEMENT.into(), span));
            let elem = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: name, type_params: None });
            let mut params = vec![Box::new(elem)];
            params.extend(g.params.iter().cloned());
            Box::new(ast::TsTypeParamInstantiation { span, params })
        });
        let call = ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(ident(name, span))),
            args: all,
            type_args,
            ..Default::default()
        };
        self.type_env.borrow_mut().push(env);
        let r = self.call(func, &call);
        self.type_env.borrow_mut().pop();
        func.scopes.pop();
        r
    }

    /// `x.method(args)` with `x`, a string or a number, on the stack: calls
    /// `__str_method` or `__num_method`.
    pub(super) fn library_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName, of: &str, ty: Ty) -> R<Ty> {
        let f = format!("__{of}_{}", name.sym);
        self.signed(c.span, &f)?;
        if !self.fns.contains_key(&f) && !self.generics.contains_key(&f) {
            if !super::by_name::of_primitive(&name.sym) {
                if let Some(ty) = self.missing_method(func, c, name)? {
                    return Ok(ty);
                }
            }
            return self.err(name.span, format!("{} has no method `{}` yet", self.tn(ty), name.sym));
        }
        self.library_call(func, c.span, &f, ty, c.args.clone(), None)
    }

    /// Where no text gets in the program, a call of what a text does not have
    /// either: an error when it runs.
    fn missing_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName) -> R<Option<Ty>> {
        if !self.in_javascript || func.name.starts_with("__") {
            return Ok(None);
        }
        func.emit("drop");
        for a in &c.args {
            self.effect(func, &a.expr)?;
        }
        let shown = match &c.callee {
            ast::Callee::Expr(f) => super::by_name::shown(f),
            _ => None,
        };
        let text = super::records::text(&shown.unwrap_or_else(|| name.sym.to_string()), name.span);
        self.expr(func, &super::this::call("__notThere", vec![text], name.span)).map(Some)
    }

    /// A method of the number or boolean on the stack.
    pub(super) fn primitive_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName, ty: Ty) -> R<Ty> {
        match (&*name.sym, c.args.len()) {
            ("toString", 0) => {
                self.to_string(func, c.span, ty)?;
                Ok(Ty::Str)
            }
            ("valueOf", 0) => Ok(ty),
            _ if ty == Ty::Bool && !matches!(&*name.sym, "hasOwnProperty" | "isPrototypeOf" | "propertyIsEnumerable" | "toLocaleString") => match self.missing_method(func, c, name)? {
                Some(ty) => Ok(ty),
                None => self.err(name.span, format!("boolean has no method `{}` yet", name.sym)),
            },
            _ if ty == Ty::Bool => self.err(name.span, format!("boolean has no method `{}` yet", name.sym)),
            _ => {
                if ty == Ty::Int {
                    func.emit("f64.convert_i32_s");
                }
                self.library_method(func, c, name, "num", Ty::Num)
            }
        }
    }

    /// `a.method(args)` with array `a`, of type `Ty::Arr(k)`, on the stack.
    /// Whether it is an instance of a class that extends `Array`.
    pub(super) fn is_list(&self, ty: Ty) -> bool {
        let Ty::Obj(mut c) = ty else { return false };
        let Some(&list) = self.class_ids.get(super::lists::LIST) else { return false };
        loop {
            if c == list {
                return true;
            }
            match self.classes[c].parent {
                Some(p) => c = p,
                None => return false,
            }
        }
    }

    /// The array of a class that extends `Array<T>` in TypeScript.
    pub(super) fn list_of(&self, ty: Ty) -> Option<(usize, Ty)> {
        let Ty::Obj(mut c) = ty else { return None };
        loop {
            if self.classes[c].generic.as_ref().is_some_and(|g| g.0 == super::lists::LIST_OF) {
                return self.field(c, "__l");
            }
            c = self.classes[c].parent?;
        }
    }

    /// Whether class `c` has no member `name` itself.
    pub(super) fn without(&self, c: usize, name: &str) -> bool {
        let k = &self.classes[c];
        self.field(c, name).is_none() && !["", "get.", "set."].iter().any(|p| k.methods.contains_key(&format!("{p}{name}")) || k.generic_methods.contains_key(&format!("{p}{name}")))
    }

    /// What `flat(depth)` of an array of `elem` has in it.
    fn flat_elem(&mut self, elem: Ty, depth: f64) -> Option<Ty> {
        let members = |me: &Self, t: Ty| if let Ty::Union(u) = t { me.members(u) } else { vec![t] };
        let mut now = members(self, elem);
        let (mut seen, mut left) = (Vec::new(), depth);
        let tuple = |me: &Self, t: &Ty| matches!(t, Ty::Obj(c) if me.is_tuple(*c));
        while left > 0.0 && now.iter().any(|t| matches!(t, Ty::Arr(_)) || tuple(self, t)) {
            let mut next = Vec::new();
            for t in now {
                match t {
                    // An array of itself has nothing new.
                    Ty::Arr(_) if depth.is_infinite() && seen.contains(&t) => {}
                    Ty::Arr(k) => {
                        seen.push(t);
                        next.extend(members(self, self.elem(k)));
                    }
                    Ty::Obj(c) if self.is_tuple(c) => next.extend(self.classes[c].fields.iter().flat_map(|f| members(self, f.1))),
                    t => next.push(t),
                }
            }
            next.dedup();
            now = next;
            left -= 1.0;
        }
        (!now.is_empty()).then(|| self.union_of(now))
    }

    /// The call of a library function that makes an array of `to`.
    pub(super) fn library_call_as(&mut self, func: &mut Func, span: Span, name: &str, first: Ty, args: Vec<ast::ExprOrSpread>, to: Ty) -> R<Ty> {
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        env.insert("%to".into(), to);
        self.type_env.borrow_mut().push(env);
        let to = ast::TsTypeParamInstantiation { span, params: vec![Box::new(type_named("%to", span))] };
        let r = self.library_call(func, span, name, first, args, Some(&to));
        self.type_env.borrow_mut().pop();
        r
    }

    /// Whether `e` is an `xs[i]`, which can be past the end; with `plain`, of
    /// strings or numbers.
    pub(super) fn may_be_past_end(&mut self, func: &mut Func, e: &ast::Expr, plain: bool) -> bool {
        let ast::Expr::Member(m @ ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) = super::opt::sure(e) else { return false };
        !self.in_javascript && !super::records::in_loop(func, m) && !func.name.starts_with("__") && matches!(self.type_aside(func, obj), Ok(Ty::Arr(k)) if !self.takes_undefined(self.elem(k)) && (!plain || self.elem(k) == Ty::Str || self.elem(k).numeric()))
    }

    /// `xs.includes(ys[i])`, with `xs`, a map or a set on the stack: nothing is found if there
    /// is nothing at `i`.
    pub(super) fn search_missing(&mut self, func: &mut Func, ty: Ty, name: &ast::IdentName, e: &ast::Expr) -> R<Ty> {
        let span = name.span;
        self.with_value(func, span, ty, |this, func, xs| {
            let got = this.expr_missing(func, super::opt::sure(e), super::records::Missing::Undefined)?;
            this.with_value(func, span, got, |this, func, x| {
                let callee = ast::MemberExpr { span, obj: Box::new(xs), prop: ast::MemberProp::Ident(name.clone()) };
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(callee)));
                let call = ast::Expr::Call(ast::CallExpr { span, callee, args: vec![arg(x.clone())], ..Default::default() });
                if !this.takes_undefined(got) {
                    return this.expr(func, &call);
                }
                let none = match &*name.sym {
                    "get" => ident("undefined", span),
                    "indexOf" | "lastIndexOf" => number(-1.0, span),
                    _ => ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false })),
                };
                let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(x), right: Box::new(ident("undefined", span)) };
                let all = ast::CondExpr { span, test: Box::new(ast::Expr::Bin(test)), cons: Box::new(none), alt: Box::new(call) };
                this.expr(func, &ast::Expr::Cond(all))
            })
        })
    }

    /// `(xs as Array<Sub>).sort(f)` of a `Base[]`: the array stays what it is,
    /// and `f` gets each element as a `Sub`.
    pub(super) fn method_of_cast(&mut self, func: &mut Func, c: &ast::CallExpr, m: &ast::MemberExpr) -> R<Option<Ty>> {
        let (ast::Expr::TsAs(a), ast::MemberProp::Ident(p), [f], false) = (strip(&m.obj), &m.prop, &c.args[..], self.in_javascript) else { return Ok(None) };
        let takes = match &*p.sym {
            "sort" => 2,
            "forEach" | "some" | "every" | "findIndex" => 1,
            _ => return Ok(None),
        };
        if f.spread.is_some() {
            return Ok(None);
        }
        let (Ok(Ty::Arr(want)), Ok(Ty::Arr(got))) = (self.ty(&a.type_ann), self.type_aside(func, &a.expr)) else { return Ok(None) };
        let (want, got) = (self.elem(want), self.elem(got));
        let (Ty::Obj(w), Ty::Obj(g)) = (want, got) else { return Ok(None) };
        if w == g || self.classes[w].object.is_some() || self.classes[g].object.is_some() || !self.subclass(w, g) {
            return Ok(None);
        }
        let span = c.span;
        let ident = |n: &str| ast::Ident::new_no_ctxt(n.into(), span);
        let of = |t: &str| Box::new(type_named(t, span));
        let names: Vec<String> = (0..takes).map(|i| format!("%of{i}")).collect();
        let params = names.iter().map(|n| ast::Pat::Ident(ast::BindingIdent { id: ident(n), type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: of("%base") })) })).collect();
        let args = names.iter().map(|n| super::records::arg(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Ident(ident(n))), type_ann: of("%sub") }))).collect();
        let body = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(f.expr.clone()), args, ..Default::default() });
        let each = ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() });
        let m = ast::MemberExpr { obj: a.expr.clone(), ..m.clone() };
        let c = ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(m.clone()))), args: vec![super::records::arg(each)], ..c.clone() };
        let mut env = self.env();
        env.extend([("%base".to_string(), got), ("%sub".to_string(), want)]);
        self.type_env.borrow_mut().push(env);
        let made = self.method_call(func, &c, &m);
        self.type_env.borrow_mut().pop();
        made.map(Some)
    }

    /// In JavaScript, the call with those of its arguments that are to be
    /// numbers turned into some, if they can be anything else. `absent` has
    /// their places, and what each is as `undefined`.
    pub(super) fn with_numbers(&mut self, func: &mut Func, c: &ast::CallExpr, absent: &[(usize, f64)]) -> R<Option<ast::CallExpr>> {
        if !self.loose_arrays(func) || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let mut args = c.args.clone();
        let mut any = false;
        for &(i, or) in absent {
            let Some(a) = args.get_mut(i) else { continue };
            if matches!(super::strip(&a.expr), ast::Expr::Lit(ast::Lit::Num(_))) || matches!(self.type_aside(func, &a.expr)?, Ty::Num | Ty::Int | Ty::Opt) {
                continue;
            }
            let span = a.expr.span();
            a.expr = Box::new(super::this::call("__numberOr", vec![(*a.expr).clone(), number(or, span)], span));
            any = true;
        }
        Ok(any.then(|| ast::CallExpr { args, ..c.clone() }))
    }

    pub(super) fn array_method(&mut self, func: &mut Func, c: &ast::CallExpr, k: usize, name: &ast::IdentName) -> R<Ty> {
        let non_null = std::mem::take(&mut func.non_null);
        let (ty, elem) = (Ty::Arr(k), self.elem(k));
        let args = &c.args;
        let spread = args.iter().any(|a| a.spread.is_some());
        let method = &*name.sym;
        // `x[Symbol.asyncIterator]()` after a test that a list does not pass.
        if method == "@asyncIterator" && self.in_javascript && !func.name.starts_with("__") {
            func.emit("drop");
            let text = super::records::text("object[Symbol.asyncIterator]", name.span);
            return self.expr(func, &super::this::call("__notThere", vec![text], name.span));
        }
        if let ("includes" | "indexOf" | "lastIndexOf", [a], false) = (method, &args[..], spread) {
            if self.may_be_past_end(func, &a.expr, false) && !self.takes_undefined(elem) && !(elem == Ty::Str && self.lost_strings()) {
                return self.search_missing(func, ty, name, &a.expr);
            }
        }
        // Places and counts of any type become numbers; what `undefined` means
        // is known here.
        let absent: &[(usize, f64)] = match method {
            "slice" => &[(0, 0.0), (1, f64::INFINITY)],
            "fill" => &[(1, 0.0), (2, f64::INFINITY)],
            "copyWithin" => &[(0, 0.0), (1, 0.0), (2, f64::INFINITY)],
            "at" | "with" => &[(0, 0.0)],
            "splice" | "toSpliced" => &[(0, 0.0), (1, 0.0)],
            "includes" | "indexOf" | "lastIndexOf" => &[(1, 0.0)],
            _ => &[],
        };
        if let Some(c) = self.with_numbers(func, c, absent)? {
            func.non_null = non_null;
            return self.array_method(func, &c, k, name);
        }
        // `xs.splice(...a)`: how many are given is only known as it runs.
        if let (true, "splice" | "fill", true) = (args.iter().take(2).any(|a| a.spread.is_some()), method, self.in_javascript) {
            let span = c.span;
            self.bind_local(func, SELF, ty);
            let all = self.array(self.unknown());
            let got = self.expr_hint(func, &array_lit(args, span), Some(all))?;
            self.coerce(func, span, all, got)?;
            self.bind_local(func, ITEMS, all);
            let of = |name: &str, more: &[f64]| {
                let args = std::iter::once(ident(ITEMS, span)).chain(more.iter().map(|n| number(*n, span))).collect();
                arg(super::this::call(name, args, span))
            };
            let args = match method {
                "splice" => vec![of("__numberAt", &[0.0, 0.0]), of("__countAt", &[]), ast::ExprOrSpread { spread: Some(span), ..of("__arguments", &[2.0]) }],
                _ => vec![of("__argument", &[0.0]), of("__numberAt", &[1.0, 0.0]), of("__numberAt", &[2.0, f64::INFINITY])],
            };
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(SELF, span)), prop: ast::MemberProp::Ident(name.clone()) })));
            return self.call(func, &ast::CallExpr { callee, args, ..c.clone() });
        }
        // `xs.map(f, x)`: `f` with `x` as its `this`.
        let calls = matches!(method, "map" | "forEach" | "filter" | "some" | "every" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap");
        if let (true, [f, this], false, false) = (calls, &args[..], spread, self.in_javascript) {
            let expr = match super::strip(&f.expr) {
                ast::Expr::Arrow(_) => {
                    // Its value is not used.
                    self.effect(func, &this.expr)?;
                    f.expr.clone()
                }
                _ => {
                    let bind = ast::MemberProp::Ident(ast::IdentName::new("bind".into(), c.span));
                    let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: c.span, obj: f.expr.clone(), prop: bind })));
                    Box::new(ast::Expr::Call(ast::CallExpr { span: f.expr.span(), callee, args: vec![this.clone()], ..Default::default() }))
                }
            };
            let c = ast::CallExpr { args: vec![ast::ExprOrSpread { spread: None, expr }], ..c.clone() };
            return self.array_method(func, &c, k, name);
        }
        match (method, args.len()) {
            ("push", 1) if !spread => return self.push(func, k, &args[0].expr),
            ("push", _) => {
                // One at a time, after computing them all.
                func.scopes.push(HashMap::new());
                self.bind_local(func, SELF, ty);
                let got = self.expr_hint(func, &array_lit(args, c.span), Some(ty))?;
                self.bind_local(func, ITEMS, got);
                self.push_all(func, c.span, SELF, &ident(ITEMS, c.span))?;
                let len = ast::MemberProp::Ident(ast::IdentName::new("length".into(), c.span));
                let len = ast::MemberExpr { span: c.span, obj: Box::new(ident(SELF, c.span)), prop: len };
                let r = self.expr(func, &ast::Expr::Member(len));
                func.scopes.pop();
                return r;
            }
            ("pop", 0) => {
                self.impure(func);
                let ret = if non_null { elem } else { self.optional(elem) };
                if !self.grow(func, k) {
                    return Ok(ret);
                }
                if non_null {
                    func.emit(&format!("call $pop_A{k}"));
                    return Ok(ret);
                }
                let v = func.temp(ty);
                func.emit(&format!(
                    "local.tee {v}\nstruct.get $V{k} 1\ni32.eqz\nif (result {})\n{}\nelse\nlocal.get {v}\ncall $pop_A{k}",
                    self.wt(ret),
                    self.undefined_of(ret)
                ));
                if elem != ret {
                    self.to_union(func, elem);
                }
                func.emit("end");
                return Ok(ret);
            }
            ("concat", 0) => return self.library_call(func, c.span, "__array_slice", ty, Vec::new(), None),
            ("concat", _) if !spread => {
                for a in args {
                    let got = self.aside_hint(func, &a.expr, Some(ty))?.0;
                    // An argument that is not an array is one element.
                    let b = if self.is_list(got) {
                        let items = ast::Callee::Expr(Box::new(ident("__itemsOf", a.span())));
                        arg(ast::Expr::Call(ast::CallExpr { span: a.span(), callee: items, args: vec![a.clone()], ..Default::default() }))
                    } else if self.list_of(got).is_some() {
                        let prop = ast::MemberProp::Ident(ast::IdentName::new("__l".into(), a.span()));
                        arg(ast::Expr::Member(ast::MemberExpr { span: a.span(), obj: a.expr.clone(), prop }))
                    } else if let (true, Ty::Arr(k)) = (got != ty && !self.in_javascript, got) {
                        // The new array holds the elements as its own type.
                        if self.assignable(elem, self.elem(k)) {
                            let all = ast::ExprOrSpread { spread: Some(a.span()), expr: a.expr.clone() };
                            arg(array_lit(&[all], a.span()))
                        } else {
                            a.clone()
                        }
                    } else if matches!(got, Ty::Arr(_)) { a.clone() } else { arg(array_lit(std::slice::from_ref(a), a.span())) };
                    self.library_call(func, c.span, "__array_concat", ty, vec![b], None)?;
                }
                return Ok(ty);
            }
            ("splice" | "toSpliced", 1..) if args.iter().take(2).all(|a| a.spread.is_none()) => {
                let count = args.get(1).cloned().unwrap_or_else(|| arg(number(f64::INFINITY, c.span)));
                let items = arg(array_lit(args.get(2..).unwrap_or(&[]), c.span));
                return self.library_call(func, c.span, &format!("__array_{method}"), ty, vec![args[0].clone(), count, items], None);
            }
            ("unshift", _) => {
                return self.library_call(func, c.span, "__array_unshift", ty, vec![arg(array_lit(args, c.span))], None);
            }
            _ => {}
        }
        if let ("flat", false, Some(depth)) = (method, spread || self.loose_arrays(func), flat_depth(args)) {
            if depth < 1.0 {
                return self.library_call(func, c.span, "__array_slice", ty, Vec::new(), None);
            }
            let to = self.flat_elem(elem, depth);
            if depth > 1.0 || !matches!(elem, Ty::Arr(_)) {
                let Some(to) = to else { return self.err(c.span, "the type of this `flat` is not known") };
                let args = vec![arg(number(depth, c.span))];
                return self.library_call_as(func, c.span, "__array_flatAs", ty, args, to);
            }
        }
        if let ("flatMap", [f], false, false) = (method, &args[..], spread, self.in_javascript) {
            let (code, scopes) = (func.code.len(), func.scopes.len());
            let e = match self.library_call(func, c.span, "__array_flatMap", ty, args.clone(), None) {
                Ok(ty) => return Ok(ty),
                Err(e) => e,
            };
            func.code.truncate(code);
            func.scopes.truncate(scopes);
            // `{ if (c) return []; return "b"; }`: `return ["b"]`, if it is
            // no array that is returned.
            if let Some(f) = listed(&f.expr) {
                if let Ok(got @ Ty::Arr(k)) = self.library_call(func, c.span, "__array_flatMap", ty, vec![arg(f)], None) {
                    let of = match self.elem(k) {
                        Ty::Union(u) => self.members(u),
                        t => vec![t],
                    };
                    if !of.iter().any(|t| self.is_unknown(*t) || matches!(t, Ty::Arr(_) | Ty::Any)) {
                        return Ok(got);
                    }
                }
                func.code.truncate(code);
                func.scopes.truncate(scopes);
            }
            // `xs.flatMap((x) => x.a ?? [])`: `xs.map(..).flat()`.
            let call = |obj: ast::Expr, name: &str, args: Vec<ast::ExprOrSpread>| {
                let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), c.span));
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: c.span, obj: Box::new(obj), prop })));
                ast::Expr::Call(ast::CallExpr { span: c.span, callee, args, ..Default::default() })
            };
            return self.with_value(func, c.span, ty, |this, func, x| this.expr(func, &call(call(x, "map", vec![f.clone()]), "flat", Vec::new()))).map_err(|_| e);
        }
        if let ("filter", [f]) = (method, &args[..]) {
            if let Some(to) = self.filtered(func, &f.expr, elem)? {
                self.library_call(func, c.span, "__array_filter", ty, args.clone(), None)?;
                return self.library_call_as(func, c.span, "__array_filterAs", ty, Vec::new(), to);
            }
        }
        if let ("find" | "findLast", [f], false) = (method, &args[..], spread) {
            let to = self.filtered(func, &f.expr, elem)?.map(|to| self.optional(to));
            if let Some(to @ (Ty::Union(_) | Ty::Opt)) = to {
                let got = self.library_call(func, c.span, &format!("__array_{method}"), ty, args.clone(), None)?;
                if let Ty::Union(_) = got {
                    if to == Ty::Opt {
                        self.coerce(func, c.span, to, got)?;
                    }
                    return Ok(to);
                }
                return Ok(got);
            }
        }
        // `sort(f)` for an `f` that may be `undefined`.
        if let ("sort" | "toSorted", [f]) = (method, &args[..]) {
            // A generic function takes its types from the array.
            let generic = matches!(strip(&f.expr), ast::Expr::Ident(i) if self.is_generic(func, &i.sym));
            let ty_f = if spread || generic || matches!(strip(&f.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
                Ty::Num
            } else {
                match self.type_aside(func, &f.expr) {
                    // `sort(by((x) => x.v))` takes its types from the array.
                    Err(_) if !self.in_javascript && matches!(strip(&f.expr), ast::Expr::Call(_)) => Ty::Num,
                    t => t?,
                }
            };
            if ty_f == Ty::Undef || self.is_unknown(ty_f) {
                return self.library_call(func, c.span, &format!("__array_{method}By"), ty, args.clone(), None);
            }
        }
        // In JavaScript the result can have another type than the elements.
        let other = match (method, &args[..]) {
            ("reduce" | "reduceRight", [f]) if self.loose_arrays(func) => match strip(&f.expr) {
                ast::Expr::Arrow(a) => match a.params.first() {
                    Some(p) => self.binding(p)?.1.is_some_and(|t| t != elem && !(t.numeric() && elem.numeric())),
                    None => false,
                },
                _ => false,
            },
            _ => false,
        };
        let name = match (method, args.len()) {
            ("reduce", 1) if other => "__array_reduceAs".to_string(),
            ("reduce", 1) => "__array_reduce1".to_string(),
            ("reduceRight", 1) if other => "__array_reduceRightAs".to_string(),
            ("reduceRight", 1) => "__array_reduceRight1".to_string(),
            ("sort", 0) => "__array_sort0".to_string(),
            ("toSorted", 0) => "__array_toSorted0".to_string(),
            _ => format!("__array_{method}"),
        };
        if !self.generics.contains_key(&name) || matches!(method, "make" | "setLength" | "reduce1" | "reduceAs" | "reduceRight1" | "reduceRightAs" | "sort0" | "toSorted0" | "filterAs" | "flatAs") {
            return self.err(c.span, format!("{} has no method `{method}` yet", self.tn(ty)));
        }
        // What a function that takes anything gives back need not be of the
        // type of the first value: `reduce((m, k) => ({ ...m, [k]: 1 }), {})`.
        let mut type_args = c.type_args.clone();
        if let ("reduce" | "reduceRight", [f, _], None, true) = (method, &args[..], &type_args, self.loose_arrays(func) && !spread) {
            let takes = match self.type_aside(func, &f.expr)? {
                Ty::Fn(f) => self.sig_of(f).params.first().copied(),
                _ => None,
            };
            if takes.is_some_and(|t| self.is_unknown(t)) {
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span: c.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: c.span, params: vec![Box::new(any)] }));
            }
        }
        // `reduce((a, b) => { ...; return a; }, {})` of records: one of them,
        // or the record that is expected.
        let empty = |e: &ast::Expr| match strip(e) {
            ast::Expr::Object(o) => o.props.is_empty(),
            ast::Expr::Array(a) => a.elems.is_empty(),
            _ => false,
        };
        let same = match (method, &args[..], &type_args) {
            ("reduce" | "reduceRight", [f, first], None) if !self.in_javascript && !spread && empty(&first.expr) => {
                let open = matches!(strip(&f.expr), ast::Expr::Arrow(a) if matches!(a.params.first(), Some(ast::Pat::Ident(p)) if p.type_ann.is_none()));
                let list = matches!(strip(&first.expr), ast::Expr::Array(_));
                let fits = |t: &Ty| if list { matches!(t, Ty::Arr(_)) } else { self.record_value(*t).is_some() };
                let hint = func.expected.filter(|(at, _)| *at == c.span).map(|(_, h)| self.non_nullish(h));
                hint.filter(fits).or(Some(elem).filter(fits)).filter(|_| open)
            }
            _ => None,
        };
        if let Some(same) = same {
            const ELEM: &str = "%elem";
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert(ELEM.to_string(), same);
            self.type_env.borrow_mut().push(env);
            type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: c.span, params: vec![Box::new(type_named(ELEM, c.span))] }));
        }
        let ret = self.library_call(func, c.span, &name, ty, args.clone(), type_args.as_deref());
        if same.is_some() {
            self.type_env.borrow_mut().pop();
        }
        let ret = ret?;
        if non_null {
            return Ok(self.non_null(func, ret));
        }
        Ok(ret)
    }

    /// Whether `Ty::Arr(k)` can grow; if not, the next compile makes it so,
    /// and this one's output is thrown away.
    pub(super) fn grow(&mut self, func: &mut Func, k: usize) -> bool {
        if self.grows(k) {
            return true;
        }
        self.spec.grow.insert(self.tn(Ty::Arr(k)));
        func.emit("unreachable");
        false
    }

    /// `a.push(e)` with `a` on the stack.
    fn push(&mut self, func: &mut Func, k: usize, e: &ast::Expr) -> R<Ty> {
        self.impure(func);
        let elem = self.elem(k);
        if self.grow(func, k) {
            let got = self.expr_hint(func, e, Some(elem))?;
            self.coerce(func, e.span(), elem, got)?;
            // `...a` has `undefined` for the holes of `a`.
            self.solid(func, elem);
            func.emit(&format!("call $push_A{k}"));
        }
        if func.kind == Kind::Int {
            return Ok(Ty::Int);
        }
        func.emit("f64.convert_i32_s");
        Ok(Ty::Num)
    }

    /// `for (const x of from) to.push(x)`.
    fn push_all(&mut self, func: &mut Func, span: Span, to: &str, from: &ast::Expr) -> R<()> {
        if let Some((list, one)) = self.or_none(func, from)? {
            let got = self.expr(func, list)?;
            let v = func.temp(got);
            func.emit(&format!("local.set {v}\nblock\nlocal.get {v}"));
            self.test_any(func, &[Ty::Null, Ty::Undef]);
            func.emit(&format!("br_if 0\nlocal.get {v}"));
            self.from_union(func, one);
            func.scopes.push(HashMap::new());
            let there = format!("%there{}", func.label_ids);
            func.label_ids += 1;
            self.bind_local(func, &there, one);
            self.push_all(func, span, to, &ident(&there, span))?;
            func.scopes.pop();
            func.emit("end");
            return Ok(());
        }
        // `...(c ? xs : [{ a: 1 }])`: the literal is one of what `to` holds.
        if let (ast::Expr::Cond(c), Some((_, want @ Ty::Arr(_), _)), false) = (super::strip(from), func.binding(to), self.in_javascript) {
            let literal = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Array(a) if !a.elems.is_empty());
            if (literal(&c.cons) || literal(&c.alt)) && matches!(self.aside_hint(func, from, Some(want)), Ok((t, _)) if t == want) {
                let got = self.expr_hint(func, from, Some(want))?;
                func.scopes.push(HashMap::new());
                let there = format!("%there{}", func.label_ids);
                func.label_ids += 1;
                self.bind_local(func, &there, got);
                let r = self.push_all(func, span, to, &ident(&there, span));
                func.scopes.pop();
                return r;
            }
        }
        if !self.in_javascript && !func.name.starts_with("__") {
            let ty = self.type_aside(func, from)?;
            if let Some(item) = self.any_item(ty) {
                let (got, unknown) = (self.expr(func, from)?, self.unknown());
                self.coerce(func, span, unknown, got)?;
                let list = self.library_call_as(func, span, "__itemsAs", unknown, Vec::new(), item)?;
                self.with_value(func, span, list, |this, func, x| this.push_all(func, span, to, &x).map(|()| Ty::Void))?;
                return Ok(());
            }
        }
        let unknown = self.unknown();
        let anything = matches!(func.binding(to), Some((_, Ty::Arr(k), _)) if self.elem(k) == unknown);
        if anything && !Self::suspending(func, from) {
            let ty = self.type_aside(func, from)?;
            let lists = |t: &Ty| matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.is_tuple(*c));
            if self.is_unknown(ty) || matches!(ty, Ty::Union(u) if !self.in_javascript && self.members(u).iter().all(lists)) {
                let list = self.expr(func, &ident(to, span))?;
                self.library_call(func, span, "__append", list, vec![arg(from.clone())], None)?;
                return Ok(());
            }
        }
        let push = ast::MemberExpr {
            span,
            obj: Box::new(ident(to, span)),
            prop: ast::MemberProp::Ident(ast::IdentName::new("push".into(), span)),
        };
        let call = ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(ast::Expr::Member(push))),
            args: vec![arg(ident(ITEM, span))],
            ..Default::default()
        };
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(ITEM.into(), span).into());
        let var = ast::VarDeclarator { span, name, init: None, definite: false };
        let left = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![var], ..Default::default() };
        let f = ast::ForOfStmt {
            span,
            is_await: false,
            left: ast::ForHead::VarDecl(Box::new(left)),
            right: Box::new(from.clone()),
            body: Box::new(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(call)) })),
        };
        let label = func.loop_label.take();
        let r = self.for_of(func, &f);
        func.loop_label = label;
        r
    }

    /// The `a` of `...(a ?? [])`, and its type when it is there, if that is
    /// something other than an array to go through.
    pub(super) fn or_none<'e>(&mut self, func: &mut Func, e: &'e ast::Expr) -> R<Option<(&'e ast::Expr, Ty)>> {
        let ast::Expr::Bin(b) = strip(e) else { return Ok(None) };
        let none = matches!(strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty());
        if b.op != ast::BinaryOp::NullishCoalescing || !none || self.in_javascript {
            return Ok(None);
        }
        let ty = self.type_aside(func, &b.left)?;
        let one = self.non_nullish(ty);
        Ok((matches!(ty, Ty::Union(_)) && one != ty && self.iterated(one).is_some()).then_some((&*b.left, one)))
    }

    /// `__hash(x)`: a number from 0 up that is the same for equal keys.
    pub(super) fn hash(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ty = self.expr(func, &c.args[0].expr)?;
        let object = match ty {
            Ty::Obj(_) | Ty::Any => true,
            Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Any)),
            _ => false,
        };
        self.spec.identity |= object;
        self.spec.array_ids |= match ty {
            // `object` is for any of them.
            Ty::Arr(_) | Ty::Any => true,
            // Of an `any` with JavaScript, where the library keeps what arrays
            // have besides their elements in a map.
            Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Arr(_)) || *m == Ty::Any && !self.javascript.is_empty()),
            _ => false,
        };
        self.spec.fn_ids |= match ty {
            Ty::Fn(_) | Ty::Any => true,
            Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Fn(_)) || *m == Ty::Any && !self.javascript.is_empty()),
            _ => false,
        };
        match ty {
            Ty::Int => func.emit("f64.convert_i32_s\ncall $hash_num"),
            Ty::Num => func.emit("call $hash_num"),
            Ty::Bool => {}
            Ty::Str => func.emit("call $hash_str"),
            Ty::Obj(_) if self.is_bigint(ty) => {
                self.library_call(func, c.span, "__bigHash", ty, Vec::new(), None)?;
                func.emit("call $hash_num");
            }
            Ty::Obj(_) => func.emit("call $hash_obj"),
            Ty::Union(_) | Ty::Any => func.emit("call $hash_any"),
            Ty::Arr(k) if self.spec.array_ids && self.grows(k) => func.emit(&format!("call $hash_V{k}")),
            Ty::Fn(_) if self.spec.fn_ids => func.emit("call $hash_fn"),
            _ => func.emit("drop\ni32.const 1"),
        }
        self.hashes = true;
        if self.bigint_class().is_some() {
            self.library.insert("__bigHash".into());
        }
        Ok(Ty::Int)
    }

    /// The functions that `hash` calls. Threads that ask for the number of one
    /// object at the same time must get the same.
    pub(super) fn hash_funcs(&self) -> String {
        if !self.hashes {
            return String::new();
        }
        let threads = self.starts_threads();
        let (hash_obj, hash_array) = (keeping(HASH_OBJ, threads), keeping(HASH_ARRAY, threads));
        let mut out = String::from(HASHES);
        let unions = !self.unions.borrow().is_empty();
        if self.spec.identity {
            let bits = self.class_bits();
            out.push_str(&hash_obj.replace("BITS", &bits.to_string()).replace("CLASS", &((1u32 << bits) - 1).to_string()));
        }
        let mut arrays = if self.spec.fn_ids { "(if (ref.test (ref $CL) (local.get $v)) (then (return (call $hash_fn (local.get $v)))))\n".to_string() } else { String::new() };
        if (self.spec.array_ids || self.spec.fn_ids) && !self.spec.identity {
            out.push_str("(global $identities (mut i32) (i32.const 0))\n");
        }
        if self.spec.fn_ids {
            let id = format!("$CL {}", 3 + self.own_properties() as usize);
            out.push_str(&hash_array.replace("$V 2", &id).replace("$V", "$CL").replace("func $hash ", "func $hash_closure "));
            // An adapter has the number of the function that it is around.
            out.push_str("(func $hash_fn (param $f eqref) (result i32)\n(local.set $f (call $fn_own (local.get $f)))\n(if (ref.test (ref $CL) (local.get $f)) (then (return (call $hash_closure (ref.cast (ref $CL) (local.get $f))))))\n(i32.const 1))\n");
        }
        if self.spec.array_ids {
            for k in super::typed::STORES.len()..self.arrays.borrow().len() {
                out.push_str(&hash_array.replace("$V", &format!("$V{k}")).replace("$hash", &format!("$hash_V{k}")));
                arrays += &format!("(if (ref.test (ref $V{k}) (local.get $v)) (then (return (call $hash_V{k} (ref.cast (ref $V{k}) (local.get $v))))))\n");
            }
        }
        if unions {
            let mut objects = self.hash_bigint();
            if self.spec.identity {
                // Whether a value is of a class that nothing extends compares
                // two numbers; whether it is a `$O` is a call into the runtime.
                const MOST: usize = 12;
                let last = (0..self.classes.len()).filter(|&c| self.leaf(c));
                for c in last.filter(|&c| !self.classes[c].name.starts_with("__") && Some(c) != self.bigint_class()).take(MOST) {
                    let c = self.cname(c);
                    let _ = writeln!(objects, "(if (ref.test (ref ${c}) (local.get $v)) (then (return (call $hash_obj (ref.cast (ref ${c}) (local.get $v))))))");
                }
                objects += "(block $no (result eqref) (return (call $hash_obj (br_on_cast_fail $no eqref (ref $O) (local.get $v)))))\ndrop\n";
            }
            out.push_str(&HASH_ANY.replace("OBJECT", &objects).replace("ARRAYS", &arrays));
            if self.spec.library.iter().any(|n| n == "__levelOf") {
                let mut has = "";
                if self.spec.identity {
                    let bits = self.class_bits();
                    let _ = write!(out, "(func $numbered_obj (param $o (ref null $O)) (result i32)\n(if (ref.is_null (local.get $o)) (then (return (i32.const 1))))\n(i32.ne (i32.shr_u (struct.get $O 0 (local.get $o)) (i32.const {bits})) (i32.const 0)))\n");
                    has = "(block $no (result eqref) (return (call $numbered_obj (br_on_cast_fail $no eqref (ref $O) (local.get $v)))))\ndrop\n";
                }
                let _ = write!(out, "(func $v_numbered (param $v eqref) (result i32)\n{has}(i32.const 1))\n");
            }
        }
        out
    }

    /// `[a, ...b]` of type `Ty::Arr(k)`.
    pub(super) fn spread_lit(&mut self, func: &mut Func, a: &ast::ArrayLit, k: usize) -> R<()> {
        self.impure(func);
        if !self.grow(func, k) {
            return Ok(());
        }
        func.scopes.push(HashMap::new());
        func.emit(&format!("array.new_fixed $A{k} 0\ni32.const 0\n{}", self.new_growing(k)));
        let to = format!("{ITEMS}{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &to, Ty::Arr(k));
        for el in &a.elems {
            let Some(el) = el else { return self.err(a.span, "holes in array literals are not supported yet") };
            if el.spread.is_some() {
                self.push_all(func, el.span(), &to, &el.expr)?;
            } else {
                self.expr(func, &ident(&to, el.span()))?;
                self.push(func, k, &el.expr)?;
                func.emit("drop");
            }
        }
        self.expr(func, &ident(&to, a.span))?;
        func.scopes.pop();
        Ok(())
    }

    /// `new Array<T>(n)`: `n` elements that are 0, false, null or undefined
    /// until they are stored, whichever `T` has.
    pub(super) fn new_array(&mut self, func: &mut Func, n: &ast::NewExpr, hint: Option<Ty>) -> R<Ty> {
        let args = n.args.as_deref().unwrap_or(&[]);
        let ty = match (&n.type_args, hint) {
            (Some(t), _) if t.params.len() == 1 => self.array(self.ty(&t.params[0])?),
            (_, Some(t @ Ty::Arr(_))) => t,
            _ => self.array(self.unknown()),
        };
        let Ty::Arr(k) = ty else { unreachable!() };
        if args.len() != 1 || args[0].spread.is_some() {
            return self.expr_hint(func, &array_lit(args, n.span), Some(ty));
        }
        self.impure(func);
        if matches!(self.elem(k), Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) && !self.in_javascript && !func.name.starts_with("__") {
            self.spec.blanks = true;
        }
        // `new Array(x)`, which is `[x]` unless `x` is a number
        if self.in_javascript && self.is_unknown(self.elem(k)) && !func.name.starts_with("__") {
            match self.type_aside(func, &args[0].expr)? {
                Ty::Int | Ty::Num => {}
                t if self.is_unknown(t) || matches!(t, Ty::Union(_) | Ty::Opt) => return self.expr_hint(func, &super::this::call("__arrayOfOne", vec![(*args[0].expr).clone()], n.span), Some(ty)),
                _ => return self.expr_hint(func, &array_lit(args, n.span), Some(ty)),
            }
        }
        let given = !func.name.starts_with("__") && !(self.at)(n.span).starts_with("library.ts:");
        let fine = matches!(super::strip(&args[0].expr), ast::Expr::Lit(ast::Lit::Num(n)) if n.value >= 0.0 && n.value == f64::from(n.value as u32))
            || matches!(super::strip(&args[0].expr), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "length" | "size")));
        if given && !fine && matches!(self.type_aside(func, &args[0].expr)?, Ty::Int | Ty::Num) {
            let checked = super::this::call("__arrayLength", vec![(*args[0].expr).clone()], n.span);
            self.index(func, &checked)?;
        } else {
            self.index(func, &args[0].expr)?;
        }
        let len = func.temp(Ty::Int);
        // Strings are never null.
        let zero = if self.elem(k) == Ty::Str {
            self.string_units(func, Vec::new());
            func.code.pop();
            let at = func.code.rfind('\n').map_or(0, |i| i + 1);
            func.code.split_off(at)
        } else {
            // The library stores in all of them.
            let own = !func.name.starts_with("__") && !(self.at)(n.span).starts_with("library.ts:");
            let hole = self.hole(self.elem(k)).filter(|_| own && !matches!(super::strip(&args[0].expr), ast::Expr::Lit(ast::Lit::Num(n)) if n.value == 0.0));
            self.spec.gaps |= hole.is_some();
            hole.unwrap_or_else(|| self.zero(self.elem(k))).to_string()
        };
        func.emit(&format!("local.set {len}\n{zero}\nlocal.get {len}\narray.new $A{k}"));
        if self.grows(k) {
            func.emit(&format!("local.get {len}\n{}", self.new_growing(k)));
        }
        Ok(ty)
    }

    /// Whether it is an array for `Array.isArray`: also a match is one.
    pub(super) fn like_array(&self, t: Ty) -> bool {
        matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.is_tuple(c)) || self.library_class(t, "RegExpMatchArray").is_some()
    }

    /// `Array.from(...)` and `Array.isArray(x)`; `None` for anything else.
    pub(super) fn array_static(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let is = |name: &str| super::is_member(&c.callee, "Array", name) && func.binding("Array").is_none();
        if is("isArray") && c.args.len() == 1 {
            let ty = self.expr(func, &c.args[0].expr)?;
            match ty {
                t if self.is_unknown(t) && self.has_proxies() => {
                    self.library_call(func, c.span, "__isList", t, Vec::new(), None)?;
                }
                // 6 is an array or a tuple.
                t if self.is_unknown(t) => {
                    let like: Vec<String> = ["RegExpMatchArray", super::lists::LIST].iter().filter_map(|n| self.class_ids.get(*n)).map(|&m| self.cname(m)).collect();
                    let mut like = like;
                    like.extend((0..self.classes.len()).filter(|&k| self.classes[k].generic.as_ref().is_some_and(|g| g.0 == super::lists::LIST_OF)).map(|k| self.cname(k)));
                    let matched = (!like.is_empty()).then(|| (like, func.temp(t)));
                    if let Some((_, x)) = &matched {
                        func.emit(&format!("local.tee {x}"));
                    }
                    let kind = self.library_call(func, c.span, "__kind", t, Vec::new(), None)?;
                    func.emit(if kind == Ty::Int { "i32.const 6\ni32.eq" } else { "f64.const 6\nf64.eq" });
                    if let Some((like, x)) = matched {
                        for class in like {
                            func.emit(&format!("local.get {x}\nref.test (ref ${class})\ni32.or"));
                        }
                    }
                }
                Ty::Union(u) => {
                    let arrays: Vec<Ty> = self.members(u).into_iter().filter(|m| self.like_array(*m)).collect();
                    self.test_any(func, &arrays);
                }
                t => func.emit(&format!("drop\ni32.const {}", (self.like_array(t) || self.is_list(t) || self.list_of(t).is_some()) as u8)),
            }
            return Ok(Some(Ty::Bool));
        }
        if !is("from") || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let (from, f) = match c.args.as_slice() {
            [from] => (&*from.expr, None),
            [from, f] => (&*from.expr, Some(f)),
            _ => return self.err(c.span, "`Array.from` takes 1 or 2 arguments"),
        };
        // `Array.from({ length: n }, f)`.
        let only_length = |o: &ast::ObjectLit| matches!(&o.props[..], [ast::PropOrSpread::Prop(p)] if matches!(&**p, ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some("length")) || matches!(&**p, ast::Prop::Shorthand(i) if &*i.sym == "length"));
        if let (ast::Expr::Object(o), Some(f)) = (strip(from), f.filter(|_| !self.in_javascript || matches!(strip(from), ast::Expr::Object(o) if only_length(o)))) {
            let [ast::PropOrSpread::Prop(p)] = o.props.as_slice() else {
                return self.err(o.span, "only `{ length: n }` is supported here yet");
            };
            let n = match &**p {
                ast::Prop::KeyValue(kv) if matches!(&kv.key, ast::PropName::Ident(i) if &*i.sym == "length") => (*kv.value).clone(),
                ast::Prop::Shorthand(i) if &*i.sym == "length" => ast::Expr::Ident(i.clone()),
                _ => return self.err(o.span, "only `{ length: n }` is supported here yet"),
            };
            let call = ast::CallExpr {
                span: c.span,
                callee: ast::Callee::Expr(Box::new(ident("__array_make", c.span))),
                args: vec![arg(n), f.clone()],
                ..Default::default()
            };
            return self.call(func, &call).map(Some);
        }
        let like = if self.in_javascript { self.type_aside(func, from)? } else { Ty::Void };
        let like = self.is_unknown(like) || like == Ty::Any || matches!(like, Ty::Null | Ty::Undef | Ty::Num | Ty::Int | Ty::Bool) || self.record_value(like).is_some() || matches!(like, Ty::Obj(_)) && self.iterated(like).is_none() && self.typed_item(like).is_none() && self.list_of(like).is_none();
        let from = if like { super::this::call("__fromLike", vec![from.clone()], c.span) } else { from.clone() };
        let all = ast::ExprOrSpread { spread: Some(c.span), expr: Box::new(from) };
        let ty = self.expr(func, &array_lit(&[all], c.span))?;
        match f {
            None => Ok(Some(ty)),
            Some(f) => self.library_call(func, c.span, "__array_map", ty, vec![f.clone()], None).map(Some),
        }
    }

    /// The value of type `ty` on the stack as one that is neither `null` nor
    /// `undefined`; traps if it is.
    pub(super) fn non_null(&self, func: &mut Func, ty: Ty) -> Ty {
        if ty == Ty::Opt {
            let x = func.temp(Ty::Num);
            func.emit(&format!("local.tee {x}\ni64.reinterpret_f64\ni64.const 0x7ff8000000000001\ni64.sub\ni64.const 2\ni64.lt_u\nif\nunreachable\nend\nlocal.get {x}"));
            return Ty::Num;
        }
        let rest = self.non_nullish(ty);
        if rest != ty {
            self.from_union(func, rest);
        }
        rest
    }

    /// Whether `m` is the length of an array.
    pub(super) fn is_length(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<bool> {
        if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length") {
            return Ok(false);
        }
        let of = self.aside(func, &m.obj)?.0;
        let of = if self.loose_arrays(func) { self.non_nullish(of) } else { of };
        let of = match (self.list_of(of), of) {
            (Some((_, items)), Ty::Obj(c)) if self.without(c, "length") => items,
            _ => of,
        };
        Ok(matches!(of, Ty::Arr(k) if k >= super::typed::STORES.len()))
    }

    /// `a.length = n`, whose value is `n`.
    pub(super) fn set_length(&mut self, func: &mut Func, m: &ast::MemberExpr, n: &ast::Expr, keep: bool) -> R<Ty> {
        let ty = self.expr(func, &m.obj)?;
        let ty = self.holder(func, &m.obj, ty, &m.prop, true)?;
        let value = matches!(ty, Ty::Arr(k) if self.takes_undefined(self.elem(k)));
        let holes = arg(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: m.span, value })));
        if !keep {
            self.library_call(func, m.span, "__array_setLength", ty, vec![arg(n.clone()), holes], None)?;
            return Ok(Ty::Void);
        }
        func.scopes.push(Default::default());
        let v = format!("%n{}", func.label_ids);
        func.label_ids += 1;
        let got = self.expr(func, n)?;
        self.bind_local(func, &v, got);
        let v = super::records::ident(&v, m.span);
        self.library_call(func, m.span, "__array_setLength", ty, vec![arg(v.clone()), holes], None)?;
        let ty = self.expr(func, &v)?;
        func.scopes.pop();
        Ok(ty)
    }
}

const HASHES: &str = r#"
(func $hash_num (param $x f64) (result i32)
  (local $b i64) (local $i i32)
  ;; Times 2^32 divided by the golden ratio: the first bits of the products of
  ;; integers that follow each other are spread evenly (`__Table` in library.ts).
  (local.set $i (i32.trunc_sat_f64_s (local.get $x)))
  (if (f64.eq (f64.convert_i32_s (local.get $i)) (local.get $x)) (then (return (i32.shr_u (i32.mul (local.get $i) (i32.const 0x9E3779B1)) (i32.const 2)))))
  (if (f64.ne (local.get $x) (local.get $x)) (then (return (i32.const 2))))
  ;; -0 is the same key as 0.
  (local.set $b (i64.reinterpret_f64 (f64.add (local.get $x) (f64.const 0))))
  (local.set $b (i64.mul (i64.xor (local.get $b) (i64.shr_u (local.get $b) (i64.const 32))) (i64.const 0x9E3779B97F4A7C15)))
  (i32.wrap_i64 (i64.shr_u (local.get $b) (i64.const 34))))
(func $hash_str (param $s (ref null $S)) (result i32)
  (local $k eqref)
  (local.set $k (struct.get $S 2 (local.get $s)))
  (if (result i32) (ref.test (ref i31) (local.get $k))
    (then (i31.get_u (ref.cast (ref i31) (local.get $k))))
    (else (call_indirect $rare_hash (param (ref null $S)) (result i32) (local.get $s) (i32.const 0)))))
(table $rare_hash funcref (elem $hash_new))
(func $hash_new (param $s (ref null $S)) (result i32)
  (local $u (ref null $U)) (local $i i32) (local $n i32) (local $h i32)
  (local.set $n (struct.get $S 0 (local.get $s)))
  (local.set $u (call $str_flat (local.get $s)))
  (block (loop
    (br_if 1 (i32.ge_u (local.get $i) (local.get $n)))
    (local.set $h (i32.mul (i32.xor (local.get $h) (array.get_u $U (local.get $u) (local.get $i))) (i32.const 0x01000193)))
    (local.set $i (i32.add (local.get $i) (i32.const 1)))
    (br 0)))
  (local.set $h (i32.mul (i32.xor (local.get $h) (i32.shr_u (local.get $h) (i32.const 15))) (i32.const 0x9E3779B1)))
  (local.set $h (i32.shr_u (local.get $h) (i32.const 2)))
  ;; With threads the parts stay, as another thread may be reading them.
  (if (ref.is_null (struct.get $S 2 (local.get $s))) (then (struct.set $S 2 (local.get $s) (ref.i31 (local.get $h)))))
  (local.get $h))
"#;

/// How a new number is kept: by one thread, and by the first of several. The
/// others take the number of that one.
const KEEP: [(&str, &str, &str); 2] = [
    (
        "KEEP_OBJ",
        "(struct.set $O 0 (local.get $o)
        (i32.or (i32.and (struct.get $O 0 (local.get $o)) (i32.const CLASS)) (i32.shl (local.get $h) (i32.const BITS))))",
        "(local.set $old (i32.and (struct.get $O 0 (local.get $o)) (i32.const CLASS)))
      (local.set $old (i32.shr_u (struct.atomic.rmw.cmpxchg seqcst $O 0 (local.get $o) (local.get $old)
        (i32.or (local.get $old) (i32.shl (local.get $h) (i32.const BITS)))) (i32.const BITS)))
      (if (local.get $old) (then (local.set $h (local.get $old))))",
    ),
    (
        "KEEP_ARRAY",
        "(struct.set $V 2 (local.get $a) (local.get $h))",
        "(local.set $old (struct.atomic.rmw.cmpxchg seqcst $V 2 (local.get $a) (i32.const 0) (local.get $h)))
      (if (local.get $old) (then (local.set $h (local.get $old))))",
    ),
];

/// `HASH_OBJ` or `HASH_ARRAY` for a program with or without threads.
fn keeping(text: &str, threads: bool) -> String {
    let text = KEEP.iter().fold(text.to_string(), |t, (name, one, many)| t.replace(name, if threads { many } else { one }));
    if threads { text.replace("(local $h i32)", "(local $h i32) (local $old i32)") } else { text }
}

const HASH_OBJ: &str = r#"
(global $identities (mut i32) (i32.const 0))
(func $hash_obj (param $o (ref null $O)) (result i32)
  (local $h i32)
  (if (ref.is_null (local.get $o)) (then (return (i32.const 3))))
  (local.set $h (i32.shr_u (struct.get $O 0 (local.get $o)) (i32.const BITS)))
  (if (i32.eqz (local.get $h))
    (then
      (block (loop
        (global.set $identities (i32.add (global.get $identities) (i32.const 0x9E3779B1)))
        (local.set $h (i32.shr_u (global.get $identities) (i32.const BITS)))
        (br_if 0 (i32.eqz (local.get $h)))))
      KEEP_OBJ))
  (i32.shr_u (i32.shl (local.get $h) (i32.const BITS)) (i32.const 2)))
"#;

const HASH_ARRAY: &str = r#"
(func $hash (param $a (ref null $V)) (result i32)
  (local $h i32)
  (if (ref.is_null (local.get $a)) (then (return (i32.const 3))))
  (local.set $h (struct.get $V 2 (local.get $a)))
  (if (i32.eqz (local.get $h))
    (then
      (global.set $identities (i32.add (global.get $identities) (i32.const 0x9E3779B1)))
      (local.set $h (i32.or (global.get $identities) (i32.const 1)))
      KEEP_ARRAY))
  (i32.shr_u (local.get $h) (i32.const 2)))
"#;

const HASH_ANY: &str = r#"
(func $hash_any (param $v eqref) (result i32)
  (if (ref.test (ref $Num) (local.get $v)) (then (return (call $hash_num (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v)))))))
  (if (ref.test (ref $S) (local.get $v)) (then (return (call $hash_str (ref.cast (ref $S) (local.get $v))))))
  (if (ref.test (ref i31) (local.get $v)) (then (return (i32.shr_u (i32.mul (i31.get_s (ref.cast (ref i31) (local.get $v))) (i32.const 0x9E3779B1)) (i32.const 2)))))
  OBJECT
  ARRAYS
  (i32.const 1))
"#;

/// The depth of `xs.flat()`, `xs.flat(2)` and `xs.flat(Infinity)`.
fn flat_depth(args: &[ast::ExprOrSpread]) -> Option<f64> {
    match args {
        [] => Some(1.0),
        [a] => match strip(&a.expr) {
            ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value.trunc()),
            ast::Expr::Ident(i) if &*i.sym == "Infinity" => Some(f64::INFINITY),
            _ => None,
        },
        _ => None,
    }
}

/// The type `name`, a name that no program can write.
pub(super) fn type_named(name: &str, span: Span) -> ast::TsType {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: None })
}

/// The function `f` with `return x` as `return [x]`, if it also has a
/// `return []`; those that return an array as such stay.
fn listed(f: &ast::Expr) -> Option<ast::Expr> {
    #[derive(Default)]
    struct Returns(bool, bool);
    impl swc_ecma_visit::VisitMut for Returns {
        fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
            let Some(e) = &mut r.arg else { return };
            match strip(e) {
                ast::Expr::Array(a) => self.0 |= a.elems.is_empty(),
                _ => {
                    self.1 = true;
                    **e = array_lit(&[arg((**e).clone())], r.span);
                }
            }
        }
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    let ast::Expr::Arrow(a) = strip(f) else { return None };
    let mut a = a.clone();
    let ast::ArrowFunctionBody::FunctionBody(b) = &mut *a.body else { return None };
    let mut found = Returns::default();
    swc_ecma_visit::VisitMutWith::visit_mut_with(b, &mut found);
    (found.0 && found.1 && a.return_type.is_none()).then_some(ast::Expr::Arrow(a))
}
