//! Closures: arrow functions and function expressions as values.
//!
//! Every function value is a struct `$CL`: the number of a function in the
//! table `$fns`, the number `i` of its type `(a: A) => R`, and what it
//! captures. The function has the type `$FT{i}`, whose first parameter is the
//! closure itself. The number rather than a function reference: calls through
//! the table are faster, and a shared struct could hold a reference only to a
//! shared function. One type for all, which nothing extends: asking whether a
//! value is a function, and of which type, compares numbers. Asking for a type
//! that others extend is a call into the runtime.
//!
//! A captured variable lives in a cell, a `$B{b}` struct of one mutable field,
//! in the function that declares it and in every closure that captures it, so
//! all of them see its writes. What a closure captures is that cell if it is
//! the only one, and otherwise a struct `$C{n}`, one for each place that makes
//! closures, with a field per variable, and `this` last if it uses it.
//!
//! A variable that nothing assigns after its declaration needs no cell: the
//! closure has its value.

use std::collections::HashSet;
use std::fmt::Write as _;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::narrow::AssignedInside;
use super::{Compiler, Func, Kind, R, Sig, Slot, Ty};

/// The names used inside the functions nested in what it visits.
#[derive(Default)]
pub(super) struct Nested {
    depth: usize,
    names: HashSet<String>,
    this: bool,
}

impl Visit for Nested {
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.depth += 1;
        a.visit_children_with(self);
        self.depth -= 1;
    }

    fn visit_function(&mut self, f: &ast::Function) {
        self.depth += 1;
        f.visit_children_with(self);
        self.depth -= 1;
    }

    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.depth > 0 {
            self.names.insert(i.sym.to_string());
        }
    }

    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        if self.depth > 0 {
            self.this = true;
        }
    }

    // `super.m()` passes `this`.
    fn visit_super(&mut self, _: &ast::Super) {
        if self.depth > 0 {
            self.this = true;
        }
    }
}

/// Whether a method of the object literal uses `this`, or it has a getter or
/// setter.
pub(super) fn own_this(o: &ast::ObjectLit) -> bool {
    o.props.iter().any(|p| {
        let ast::PropOrSpread::Prop(p) = p else { return false };
        let mut nested = Nested::default();
        match &**p {
            ast::Prop::Getter(_) | ast::Prop::Setter(_) => return true,
            // What `desugar.rs` makes of them.
            ast::Prop::Method(m) if super::objects::prop_name(&m.key).is_some_and(|n| n.starts_with("get.") || n.starts_with("set.")) => return true,
            ast::Prop::Method(m) => m.function.visit_with(&mut nested),
            ast::Prop::KeyValue(kv) => match super::strip(&kv.value) {
                ast::Expr::Fn(f) => f.function.visit_with(&mut nested),
                _ => return false,
            },
            _ => return false,
        }
        nested.this
    })
}

/// The names of the variables that get a value after they are declared, or
/// are declared more than once.
#[derive(Default)]
pub(super) struct Changed(HashSet<String>);

impl Visit for Changed {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            let mut all = OwnVars::default();
            v.visit_with(&mut all);
            self.0.extend(all.0);
        }
        v.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
}

/// Everything a closure body uses, at any depth.
#[derive(Default)]
pub(super) struct Used {
    names: HashSet<String>,
    pub(super) this: bool,
}

impl Visit for Used {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.names.insert(i.sym.to_string());
    }

    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }

    fn visit_super(&mut self, _: &ast::Super) {
        self.this = true;
    }

    fn visit_function(&mut self, f: &ast::Function) {
        // A `function` has its own `this`.
        let this = self.this;
        f.visit_children_with(self);
        self.this = this;
    }
}

/// A closure's parameters and body.
enum Body<'a> {
    Expr(&'a ast::Expr),
    Block(&'a ast::FunctionBody),
}

/// The names that a function declares with `var`, also in blocks.
#[derive(Default)]
struct OwnVars(HashSet<String>);

impl Visit for OwnVars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            v.decls.iter().for_each(|d| d.name.visit_with(self));
        }
        v.decls.iter().for_each(|d| d.init.visit_with(self));
    }
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Ident(i) = p {
            self.0.insert(i.id.sym.to_string());
        }
        p.visit_children_with(self);
    }
    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        c.body.visit_with(self);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.insert(p.key.id.sym.to_string());
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The type of the rest parameter that `in_tuple` makes a tuple.
const GIVEN: &str = "%Given";

/// `function (...a: T) { }` without a `this` or `arguments` of its own as an
/// arrow function.
fn as_arrow(e: &ast::Expr) -> Option<ast::Expr> {
    struct Own(bool);
    impl Visit for Own {
        fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
            self.0 = true;
        }
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 |= &*i.sym == "arguments";
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let ast::Expr::Fn(ast::FnExpr { ident: None, function: f }) = e else { return None };
    let body = f.body.clone().filter(|_| !f.is_generator && f.this_param.is_none() && matches!(f.params.last(), Some(p) if p.pat.is_rest()))?;
    let mut own = Own(false);
    body.visit_with(&mut own);
    if own.0 {
        return None;
    }
    let params = f.params.iter().map(|p| p.pat.clone()).collect();
    let body = Box::new(ast::ArrowFunctionBody::FunctionBody(body));
    Some(ast::Expr::Arrow(ast::ArrowExpr { span: f.span, params, body, is_async: f.is_async, type_params: f.type_params.clone(), return_type: f.return_type.clone(), ..Default::default() }))
}

impl<'a> Compiler<'a> {
    /// The type of functions with this signature.
    pub(super) fn fn_type(&self, sig: Sig) -> Ty {
        let mut types = self.fn_types.borrow_mut();
        let i = match types.iter().position(|s| *s == sig) {
            Some(i) => i,
            None => {
                types.push(sig);
                types.len() - 1
            }
        };
        Ty::Fn(i)
    }

    pub(super) fn sig_of(&self, i: usize) -> Sig {
        self.fn_types.borrow()[i].clone()
    }

    /// `(a: A) => R` as a type.
    pub(super) fn ts_fn_type(&self, f: &ast::TsFnType) -> R<Ty> {
        self.ts_signature(&f.params, &f.type_ann.type_ann)
    }

    /// The type of functions with these parameters and return type.
    pub(super) fn ts_signature(&self, list: &[ast::TsFnParam], ret: &ast::TsType) -> R<Ty> {
        let (params, rest) = self.ts_params(list)?;
        let this = matches!(list.first(), Some(ast::TsFnParam::Ident(b)) if matches!(&*b.id.sym, "this" | "%this"));
        let first = list.first().and_then(|p| if let ast::TsFnParam::Ident(b) = p { Some(&*b.id.sym) } else { None });
        let tells = self.tells_of(ret, first)?;
        let ret = self.ty(ret)?;
        Ok(self.fn_type(Sig { params, ret, rest, infer: false, this, tells }))
    }

    /// The parameters of a function type, and whether the last is a rest
    /// parameter.
    pub(super) fn ts_params(&self, list: &[ast::TsFnParam]) -> R<(Vec<Ty>, bool)> {
        let mut params = Vec::new();
        let mut tuple = false;
        for p in list {
            let b = match p {
                ast::TsFnParam::Ident(b) => b,
                ast::TsFnParam::Rest(r) => {
                    let Some(t) = &r.type_ann else { return self.err(r.span, "a parameter needs a type") };
                    let mut ty = self.ty(&t.type_ann)?;
                    // `(...args: never[]) => void` is any function.
                    let elem = match super::strip_ts(&t.type_ann) {
                        ast::TsType::TsArrayType(a) => Some(super::strip_ts(&a.elem_type)),
                        _ => None,
                    };
                    if matches!(elem, Some(ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword) {
                        ty = self.array(self.unknown());
                    }
                    // `...args: [...A]` of a program that takes `A` as any type
                    // or of one that was given no parameters.
                    if self.erases() && (self.is_unknown(ty) || ty == Ty::Void) {
                        ty = self.array(self.unknown());
                    }
                    // `...args: [A, B]` are two parameters.
                    if let Ty::Obj(c) = ty {
                        if self.is_tuple(c) {
                            params.extend(self.members_of(c, r.span)?.into_iter().map(|m| m.ty));
                            tuple = true;
                            continue;
                        }
                    }
                    if !matches!(ty, Ty::Arr(_)) {
                        return self.err(r.span, format!("a rest parameter must be an array, not {}", self.tn(ty)));
                    }
                    params.push(ty);
                    continue;
                }
                p => return self.err(p.span(), "only plain parameters are supported yet"),
            };
            match &b.type_ann {
                Some(t) if b.id.optional => params.push(self.optional(self.ty(&t.type_ann)?)),
                Some(t) => params.push(match self.ty(&t.type_ann)? {
                    // `(x: T) => R`, where `T` is `void`.
                    Ty::Void if !self.in_javascript => Ty::Undef,
                    t => t,
                }),
                None => return self.err(b.span(), "a parameter needs a type"),
            }
        }
        Ok((params, !tuple && matches!(list.last(), Some(ast::TsFnParam::Rest(_)))))
    }

    pub(super) fn fn_type_name(&self, i: usize) -> String {
        let sig = self.sig_of(i);
        let params: Vec<String> = sig.params.iter().enumerate().map(|(k, t)| format!("{}{}: {}", if sig.rest && k + 1 == sig.params.len() { "..." } else { "" }, if sig.this && k == 0 { "this".into() } else { format!("p{k}") }, self.tn(*t))).collect();
        format!("({}) => {}", params.join(", "), if let Some(t) = sig.tells { format!("p0 is {}", self.tn(t)) } else { self.tn(sig.ret) })
    }

    /// Whether a function of type `got` can be called as one of type `want`.
    pub(super) fn fn_fits(&self, want: usize, got: usize) -> bool {
        let (mut want, mut got) = (self.sig_of(want), self.sig_of(got));
        if want.this != got.this {
            // One that does not take it is not given it, and a `this: any` is
            // `undefined` then.
            if !got.this {
                want.params.remove(0);
            } else if self.in_javascript || !self.takes_undefined(got.params[0]) {
                return false;
            } else {
                got.params.remove(0);
            }
        }
        // A rest parameter can give the others one by one.
        let one_by_one = want.rest && !got.rest;
        let last = want.params.len().saturating_sub(1);
        let element = match want.params.last() {
            Some(Ty::Arr(k)) if one_by_one => Some(self.elem(*k)),
            _ => None,
        };
        let given = |i: usize| element.filter(|_| i >= last).or(want.params.get(i).copied());
        // It takes the others in its rest parameter.
        let gathers = got.rest && !want.rest;
        let gathered = |i: usize, t: &Ty| gathers && i + 1 == got.params.len() && matches!(t, Ty::Arr(k) if want.params.iter().skip(i).all(|w| self.assignable(self.elem(*k), *w)));
        let both = |i: usize, t: &Ty| want.rest && got.rest && i + 1 == got.params.len() && want.params.get(i).is_some_and(|w| self.other_rest(*w, *t));
        let params = got.params.iter().enumerate().all(|(i, t)| gathered(i, t) || both(i, t) || match &given(i) {
            Some(w) => self.assignable(*t, *w) || self.assignable(*w, *t) || matches!(t, Ty::Obj(_)) && self.other_rest(*w, *t),
            None => self.takes_undefined(*t),
        });
        params && (want.ret == Ty::Void || self.assignable(want.ret, got.ret) || self.fits_by_strings(want.ret, got.ret) || (got.ret == Ty::Void && self.takes_undefined(want.ret))
            // `(x: any) => any` as an `(x: A) => B`: what it gives traps if it
            // is no `B`.
            || !self.in_javascript && self.is_unknown(got.ret))
    }

    /// Whether a `got` is a `want` as it is, when it can be assigned to one.
    pub(super) fn same_code(&self, want: Ty, got: Ty) -> bool {
        match (want, got) {
            (Ty::Fn(w), Ty::Fn(g)) => w == g,
            (Ty::Union(u), Ty::Fn(_)) => self.members(u).contains(&got),
            (Ty::Obj(_), Ty::Union(_)) => false,
            // An object that can be called holds its function.
            (Ty::Fn(_), Ty::Obj(_)) | (Ty::Obj(_), Ty::Fn(_)) => false,
            _ if self.promise_goes(want, got).is_some() => false,
            _ => true,
        }
    }

    /// A function of type `g` is used as one of type `w`. What the adapter
    /// makes of `unknown` values (`given`) is compiled before it.
    pub(super) fn adapt(&self, w: usize, g: usize) {
        if !self.adapters.borrow_mut().insert((w, g)) || self.adapting.get() {
            return;
        }
        let (mut want, mut got) = (self.sig_of(w), self.sig_of(g));
        if want.this && !got.this {
            want.params.remove(0);
        } else if got.this && !want.this {
            got.params.remove(0);
        }
        let item = |sig: &super::Sig, i: usize| match sig.params.get(i) {
            Some(Ty::Arr(k)) if sig.rest && i + 1 == sig.params.len() => Some(self.elem(*k)),
            None if sig.rest => sig.params.last().and_then(|t| if let Ty::Arr(k) = t { Some(self.elem(*k)) } else { None }),
            t => t.copied(),
        };
        let mut pairs = vec![(got.ret, want.ret)];
        if want.rest && got.rest && want.params.len() == got.params.len() {
            pairs.extend(want.params.iter().copied().zip(got.params.iter().copied()));
        } else {
            pairs.extend((0..want.params.len().max(got.params.len())).filter_map(|i| Some((item(&want, i)?, item(&got, i)?))));
        }
        for (from, to) in pairs {
            match (from, to) {
                (Ty::Fn(g), Ty::Fn(w)) if g != w => self.adapt(w, g),
                _ if self.is_unknown(from) && !self.is_unknown(to) && to != Ty::Void || self.copied_instance(from, to) || self.other_rest(from, to) => _ = self.take_number(to),
                _ => {}
            }
        }
    }

    /// `(...ns: number[]) => ...` where a `(...args: any[]) => ...` is wanted:
    /// each call makes a new array, so it can become another one.
    fn other_rest(&self, want: Ty, got: Ty) -> bool {
        // `(args: [number, string]) => ...` for an `(args: any[]) => ...`
        if let (Ty::Arr(w), Ty::Obj(c)) = (want, got) {
            return !self.in_javascript && self.is_tuple(c) && self.is_unknown(self.elem(w));
        }
        let (Ty::Arr(w), Ty::Arr(g)) = (want, got) else { return false };
        !self.in_javascript && w != g && self.is_unknown(self.elem(w)) != self.is_unknown(self.elem(g))
    }

    /// `convert` in an adapter, where an `unknown` can hold something of
    /// another form, such as a `number[]` that is taken as an `unknown[]`.
    pub(super) fn given(&self, from: Ty, to: Ty) -> String {
        if (self.is_unknown(from) || self.copied_instance(from, to)) && self.takes.borrow().contains(&to) {
            let mut f = Func::new("", Kind::Plain, Ty::Void);
            self.take(&mut f, to);
            return f.code;
        }
        if self.other_rest(from, to) && self.takes.borrow().contains(&to) {
            return format!("{}{}", self.convert(from, self.unknown()), self.given(self.unknown(), to));
        }
        self.convert(from, to)
    }

    /// `$adapt_<want>_<got>`: makes a closure of one type that calls one of
    /// another, converting the arguments and the result.
    pub(super) fn adapter_funcs(&mut self) -> String {

        let mut done = std::collections::BTreeSet::new();
        let mut out = String::new();
        loop {
            // One may need another.
            let next = self.adapters.borrow().iter().find(|a| !done.contains(*a)).copied();
            let Some((w, g)) = next else {
                for (w, g) in self.adapters_in.borrow().iter() {
                    let _ = writeln!(out, "(func $adapt_in_{w}_{g} (param $v eqref) (result eqref)\n(if (ref.test (ref $CL) (local.get $v)) (then (if (i32.eq (struct.get $CL 1 (ref.cast (ref $CL) (local.get $v))) (i32.const {g})) (then (return (call $adapt_{w}_{g} (ref.cast (ref $CL) (local.get $v))))))))\n(local.get $v))");
                }
                return out;
            };
            done.insert((w, g));
            self.note_adapted(w, g);
            let (mut want, mut got) = (self.sig_of(w), self.sig_of(g));
            let number = self.fn_number(format!("$ad_{w}_{g}"));
            let table = self.closure_rest();
            let _ = writeln!(out, "(func $adapt_{w}_{g} (param $f (ref null $CL)) (result (ref null $CL))\nlocal.get $f\nref.is_null\nif\nref.null none\nreturn\nend\ni32.const {number}\ni32.const {w}\nlocal.get $f\n{table}struct.new $CL)");
            let _ = write!(out, "(func $ad_{w}_{g} (type $FT{w}) (param $env (ref null $CL))");
            for (i, t) in want.params.iter().enumerate() {
                let _ = write!(out, " (param $a{i} {})", self.wt(*t));
            }
            if want.ret != Ty::Void {
                let _ = write!(out, " (result {})", self.wt(want.ret));
            }
            let _ = writeln!(out, "\n(local $f (ref null $CL))\nlocal.get $env\nstruct.get $CL 2\nref.cast (ref $CL)\nlocal.tee $f");
            let own = (want.this && !got.this) as usize;
            want.params.drain(..own);
            if got.this && !want.this {
                let _ = writeln!(out, "{}", self.undefined_of(got.params.remove(0)));
            }
            let one_by_one = want.rest && !got.rest;
            for (i, t) in got.params.iter().enumerate() {
                if let (true, false, Ty::Arr(k)) = (got.rest && i + 1 == got.params.len(), want.rest, *t) {
                    let (e, n) = (self.elem(k), want.params.len().saturating_sub(i));
                    for (j, p) in want.params.iter().enumerate().skip(i) {
                        if self.assignable(e, *p) {
                            self.flow(e, *p);
                        }
                        let _ = write!(out, "local.get $a{}\n{}", j + own, self.given(*p, e));
                    }
                    let _ = writeln!(out, "array.new_fixed $A{k} {n}");
                    if self.grows(k) {
                        let _ = writeln!(out, "i32.const {n}\n{}", self.new_growing(k));
                    }
                    continue;
                }
                match want.params.get(i) {
                    _ if one_by_one && i + 1 >= want.params.len() => {
                        // From the array of the rest parameter.
                        let r = want.params.len() - 1;
                        let at = r + own;
                        let (j, Ty::Arr(k)) = (i - r, want.params[r]) else { unreachable!("a rest parameter is an array") };
                        let e = self.elem(k);
                        if self.assignable(*t, e) {
                            self.flow(*t, e);
                        }
                        let (length, items) = if self.grows(k) { (format!("struct.get $V{k} 1"), format!("struct.get $V{k} 0\n")) } else { ("array.len".into(), String::new()) };
                        let none = if self.takes_undefined(*t) { self.undefined_of(*t) } else { "unreachable" };
                        let _ = write!(out, "local.get $a{at}\n{length}\ni32.const {j}\ni32.gt_s\nif (result {})\nlocal.get $a{at}\n{items}i32.const {j}\narray.get $A{k}\n{}else\n{none}\nend\n", self.wt(*t), self.given(e, *t));
                    }
                    Some(p) => {
                        if self.assignable(*t, *p) {
                            self.flow(*t, *p);
                        } else {
                            self.flow_by_strings(*t, *p);
                        }
                        let _ = write!(out, "local.get $a{}\n{}", i + own, self.given(*p, *t));
                    }
                    None if self.takes_undefined(*t) || self.wt(*t) == "eqref" => _ = writeln!(out, "{}", self.undefined_of(*t)),
                    // `(v as () => T)()` of a function that needs a number.
                    None => out.push_str("unreachable\n"),
                }
            }
            let _ = writeln!(out, "local.get $f\nstruct.get $CL 0\ncall_indirect $fns (type $FT{g})");
            match (want.ret, got.ret) {
                (Ty::Void, Ty::Void) => {}
                (Ty::Void, _) => out.push_str("drop\n"),
                (_, Ty::Void) => out.push_str("global.get $undef\n"),
                (w, g) => {
                    if self.assignable(w, g) || !self.flow_by_strings(w, g) {
                        self.flow(w, g);
                    }
                    out.push_str(&self.given(g, w));
                }
            }
            out.push_str(")\n");
        }
    }

    /// Whether the program stores properties in functions that it also uses as
    /// values; `library.ts` has `__ownOf` then.
    pub(super) fn own_properties(&self) -> bool {
        self.decls.contains_key("__ownOf")
    }

    /// What a new closure has after its captured values.
    pub(super) fn closure_rest(&self) -> String {
        let (own, id) = (self.own_properties(), self.spec.fn_ids);
        format!("{}{}", if own { "ref.null none\n" } else { "" }, if id { "i32.const 0\n" } else { "" })
    }

    /// `$fn_own`: the function that adapters are around, or itself.
    pub(super) fn own_function(&self) -> String {
        let mut out = String::from("(func $fn_own (param $f eqref) (result eqref)\n(loop $next\n");
        if let Some(first) = self.first_adapter() {
            let f = "(ref.cast (ref $CL) (local.get $f))";
            let _ = writeln!(out, "(if (ref.test (ref $CL) (local.get $f)) (then (if (i32.ge_u (struct.get $CL 0 {f}) (i32.const {first})) (then (local.set $f (ref.cast (ref $CL) (struct.get $CL 2 {f}))) (br $next)))))");
        }
        if !self.given.is_empty() {
            // The function that these capture is alone in its cell. It can be
            // one with properties, which is an object.
            let f = "(ref.cast (ref $CL) (local.get $f))";
            let b = self.box_type(self.unknown());
            let mut ranges: Vec<(usize, usize)> = Vec::new();
            for &n in &self.given {
                match ranges.last_mut() {
                    Some(r) if r.1 + 1 == n => r.1 = n,
                    _ => ranges.push((n, n)),
                }
            }
            let number = format!("(struct.get $CL 0 {f})");
            let test = ranges.iter().map(|(a, z)| format!("(i32.le_u (i32.sub {number} (i32.const {a})) (i32.const {}))", z - a)).reduce(|a, b| format!("(i32.or {a} {b})")).expect("has one");
            let _ = writeln!(out, "(if (ref.test (ref $CL) (local.get $f)) (then (if {test} (then (local.set $f (struct.get $B{b} 0 (ref.cast (ref $B{b}) (struct.get $CL 2 {f})))) (br $next)))))");
        }
        out.push_str(")\nlocal.get $f)\n");
        out
    }

    /// Whether functions made of an `any` are around others (`give`).
    /// Whether function `n` makes an `any` one of a type.
    pub(super) fn is_given(&self, n: usize) -> bool {
        self.given.contains(&n)
    }

    pub(super) fn wraps_given(&self) -> bool {
        !self.given.is_empty()
    }

    /// Lets `$u_eq` see that two functions are the same behind adapters.
    pub(super) fn equal_functions(&self, out: &mut String) {
        if self.given.is_empty() && self.first_adapter().is_none() {
            return;
        }
        let Some(at) = out.find("(func $u_eq ") else { return };
        let end = "  (i32.const 0))\n";
        let Some(n) = out[at..].find(end) else { return };
        let is = |x: &str| format!("(ref.test (ref $CL) (local.get {x}))");
        let own = |x: &str| format!("(call $fn_own (ref.cast (ref $CL) (local.get {x})))");
        let test = format!("  (if {} (then (if {} (then (return (ref.eq {} {}))))))\n", is("$a"), is("$b"), own("$a"), own("$b"));
        out.insert_str(at + n, &test);
    }

    /// The number of the first adapter in the table; all others follow it.
    pub(super) fn first_adapter(&self) -> Option<usize> {
        let first = self.fn_table.iter().position(|f| f.starts_with("$ad_"))?;
        assert!(self.fn_table[first..].iter().all(|f| f.starts_with("$ad_")), "adapters are made last");
        Some(first)
    }

    /// Whether any function is a value.
    pub(super) fn has_closures(&self) -> bool {
        !self.fn_types.borrow().is_empty()
    }

    /// `$fn_is`: whether a value is a function of the type with number `$f`.
    pub(super) const FN_IS: &'static str = "(func $fn_is (param $v eqref) (param $f i32) (result i32)
(if (result i32) (ref.test (ref $CL) (local.get $v)) (then (i32.eq (struct.get $CL 1 (ref.cast (ref $CL) (local.get $v))) (local.get $f))) (else (i32.const 0))))
";

    /// The cell type for variables of type `ty`.
    pub(super) fn box_type(&self, ty: Ty) -> usize {
        let mut boxes = self.boxes.borrow_mut();
        match boxes.iter().position(|t| *t == ty) {
            Some(b) => b,
            None => {
                boxes.push(ty);
                boxes.len() - 1
            }
        }
    }

    /// Before compiling a body: records which of its variables closures in it
    /// capture, and moves those of the parameters into cells.
    pub(super) fn begin_body<N: VisitWith<Nested> + VisitWith<AssignedInside> + VisitWith<super::records::Tested> + VisitWith<Changed> + VisitWith<super::captures::Assigned> + ?Sized>(&self, func: &mut Func, body: &N) {
        for name in &self.top_groups {
            func.narrow_to(vec![(format!("$g_{name}"), Ty::Str)]);
            func.perhaps.insert(name.clone());
        }
        let mut nested = Nested::default();
        body.visit_with(&mut nested);
        func.captured = nested.names;
        if !func.captured.is_empty() {
            let mut changed = Changed(super::captures::assigned(body));
            body.visit_with(&mut changed);
            func.fixed = func.captured.difference(&changed.0).cloned().collect();
        }
        let mut inside = AssignedInside::default();
        body.visit_with(&mut inside);
        func.assigned_inside = inside.vars;
        let mut typed: Vec<(String, Ty)> = func.scopes[0].iter().filter(|(n, l)| matches!(l.2, Slot::Param(_)) && !func.in_cell(n)).map(|(_, l)| (l.0.clone(), l.1)).collect();
        typed.sort_by(|a, b| a.0.cmp(&b.0));
        typed.iter().for_each(|(var, ty)| self.typed_mark(func, var, *ty));
        body.visit_with(&mut func.tested);
        let mut params: Vec<(String, String, Ty)> = func.scopes[0]
            .iter()
            .filter(|(n, (_, _, slot))| matches!(slot, Slot::Param(_)) && func.in_cell(n))
            .map(|(n, (w, t, _))| (n.clone(), w.clone(), *t))
            .collect();
        // The same program must give the same module every time.
        params.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, wasm, ty) in params {
            func.emit(&format!("local.get {wasm}"));
            // What closures give it is not known here.
            let ty = if ty == Ty::Int {
                func.emit("f64.convert_i32_s");
                Ty::Num
            } else {
                ty
            };
            self.bind_local(func, &name, ty);
            // Back in the parameters' scope, which the body's scope sits on.
            let entry = func.scopes.last_mut().unwrap().remove(&name).unwrap();
            func.scopes[0].insert(name, entry);
        }
    }

    /// Declares a local and stores the value on the stack in it: in a cell
    /// if a closure captures it.
    pub(super) fn bind_local(&self, func: &mut Func, name: &str, ty: Ty) {
        if !func.in_cell(name) {
            let wasm = func.declare(name, ty);
            func.emit(&format!("local.set {wasm}"));
            self.typed_mark(func, &wasm, ty);
            return;
        }
        let b = self.box_type(ty);
        let wasm = format!("$x{}_{name}", func.count_name(name));
        func.raw_locals.push((wasm.clone(), format!("(ref null $B{b})")));
        func.emit(&format!("struct.new $B{b}\nlocal.set {wasm}"));
        func.scopes.last_mut().unwrap().insert(name.to_string(), (wasm, ty, Slot::Boxed(b)));
    }

    /// Method `name` of the `c` on the stack as a value: `(a) => it.name(a)`.
    pub(super) fn method_value(&mut self, func: &mut Func, span: Span, c: usize, name: &str) -> R<Ty> {
        let sig = self.classes[c].methods[name].0.clone();
        let id = |n: String| ast::Ident::new_no_ctxt(n.into(), span);
        let this = format!("%self{}", func.label_ids);
        func.label_ids += 1;
        func.captured.insert(this.clone());
        func.scopes.push(Default::default());
        self.bind_local(func, &this, Ty::Obj(c));
        let last = sig.params.len().saturating_sub(1);
        let (mut params, mut args) = (Vec::new(), Vec::new());
        for i in 0..sig.params.len() {
            let p = id(format!("%p{i}"));
            let rest = (sig.rest && i == last).then_some(span);
            args.push(ast::ExprOrSpread { spread: rest, expr: Box::new(ast::Expr::Ident(p.clone())) });
            params.push(match rest {
                Some(_) => ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(p.into())), type_ann: None }),
                None => ast::Pat::Ident(p.into()),
            });
        }
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
        let callee = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(id(this))), prop }));
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(callee), args, ..Default::default() });
        let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(call)));
        let length = self.classes[c].decl.body.iter().find_map(|m| match m {
            ast::ClassMember::Method(m) if super::objects::prop_name(&m.key).as_deref() == Some(name) => self.functions.get(&m.function.span.lo.0),
            _ => None,
        });
        let length = length.map_or(sig.params.len(), |f| f.1);
        self.functions.insert(span.lo.0, (name.to_string(), length));
        let hint = self.fn_type(sig);
        let ty = self.closure(func, &ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() }), Some(hint));
        func.scopes.pop();
        ty
    }

    /// Method `name` of the `c` on the stack as a value in TypeScript. One
    /// that uses `this` is a function that takes it, `(this, a) =>
    /// this.name(a)`, as the call says what it is: `f.call(x, a)`.
    pub(super) fn method_as_value(&mut self, func: &mut Func, span: Span, c: usize, name: &str) -> R<Ty> {
        let mut used = Used::default();
        let mut whole = true;
        for d in 0..self.classes.len() {
            if !self.subclass(d, c) && !self.subclass(c, d) {
                continue;
            }
            for m in &self.classes[d].decl.body {
                if let ast::ClassMember::Method(m) = m {
                    if super::objects::prop_name(&m.key).as_deref() == Some(name) && !m.is_static {
                        whole &= m.function.body.is_some();
                        m.function.body.visit_with(&mut used);
                    }
                }
            }
        }
        if whole && !used.this && self.classes[c].object.is_none() {
            return self.method_object(func, span, c, name);
        }
        func.emit("drop");
        let mut sig = self.classes[c].methods[name].0.clone();
        let id = |n: String| ast::Ident::new_no_ctxt(n.into(), span);
        let last = sig.params.len().saturating_sub(1);
        let this = id(super::applied::THIS.into());
        let (mut params, mut args) = (vec![ast::Pat::Ident(this.clone().into())], Vec::new());
        for i in 0..sig.params.len() {
            let p = id(format!("%p{i}"));
            let rest = (sig.rest && i == last).then_some(span);
            args.push(ast::ExprOrSpread { spread: rest, expr: Box::new(ast::Expr::Ident(p.clone())) });
            params.push(match rest {
                Some(_) => ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(p.into())), type_ann: None }),
                None => ast::Pat::Ident(p.into()),
            });
        }
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
        let callee = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(this)), prop }));
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(callee), args, ..Default::default() });
        let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(call)));
        self.functions.insert(span.lo.0, (name.to_string(), sig.params.len()));
        sig.params.insert(0, Ty::Obj(c));
        sig.this = true;
        let hint = self.fn_type(sig);
        self.closure(func, &ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() }), Some(hint))
    }

    /// Stores the value on the stack in the cell in local `cell`.
    pub(super) fn set_boxed(&self, func: &mut Func, cell: &str, b: usize, keep: bool) {
        let ty = self.boxes.borrow()[b];
        let t = format!("$bx{b}");
        if !func.raw_locals.iter().any(|(n, _)| *n == t) {
            func.raw_locals.push((t.clone(), self.wt(ty)));
        }
        func.emit(&format!("local.set {t}\nlocal.get {cell}\nlocal.get {t}\nstruct.set $B{b} 0"));
        if keep {
            func.emit(&format!("local.get {t}"));
        }
    }

    /// `(...a) => f(...a)`, where a function with two parameters is expected,
    /// as `(a0, a1) => f(a0, a1)`; `None` if `a` is used in another way.
    fn passed_on(&self, e: &ast::Expr, f: usize) -> Option<ast::Expr> {
        struct Spread<'n> {
            name: &'n str,
            by: Vec<ast::ExprOrSpread>,
            others: bool,
        }
        impl VisitMut for Spread<'_> {
            fn visit_mut_expr_or_spreads(&mut self, args: &mut Vec<ast::ExprOrSpread>) {
                let spreads = |a: &ast::ExprOrSpread| a.spread.is_some() && matches!(&*a.expr, ast::Expr::Ident(i) if *i.sym == *self.name);
                *args = std::mem::take(args).into_iter().flat_map(|a| if spreads(&a) { self.by.clone() } else { vec![a] }).collect();
                args.visit_mut_children_with(self);
            }
            fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
                self.others |= *i.sym == *self.name;
            }
        }
        let ast::Expr::Arrow(a) = e else { return None };
        let Some(ast::Pat::Rest(r)) = a.params.last().filter(|_| a.type_params.is_none()) else { return None };
        let (ast::Pat::Ident(name), None) = (&*r.arg, &r.type_ann) else { return None };
        let sig = self.sig_of(f);
        let given = sig.params.get(a.params.len() - 1..).filter(|_| !sig.rest)?;
        let names: Vec<ast::Ident> = (0..given.len()).map(|i| ast::Ident::new_no_ctxt(format!("%p{i}_{}", r.span.lo.0).into(), r.span)).collect();
        let by = names.iter().map(|n| super::records::arg(ast::Expr::Ident(n.clone()))).collect();
        let mut spread = Spread { name: &name.id.sym, by, others: false };
        let mut a = a.clone();
        a.params.pop();
        a.body.visit_mut_with(&mut spread);
        a.params.extend(names.into_iter().map(|n| ast::Pat::Ident(n.into())));
        (!spread.others).then_some(ast::Expr::Arrow(a))
    }

    /// `(...a) => x`, where a `(f: () => void, ...more: any[]) => T` is
    /// expected, as `(f, ...more) => { const a: any[] = [f, ...more]; return x; }`.
    fn with_first(&self, e: &ast::Expr, f: usize) -> Option<ast::Expr> {
        let arrow = as_arrow(e);
        let ast::Expr::Arrow(a) = arrow.as_ref().unwrap_or(e) else { return None };
        let sig = self.sig_of(f);
        let ast::Pat::Rest(r) = a.params.last().filter(|_| a.type_params.is_none() && sig.rest && !self.in_javascript)? else { return None };
        let first = a.params.len() - 1;
        let name = r.arg.as_ident().filter(|_| a.params.len() < sig.params.len())?.id.clone();
        let span = r.span;
        let any = || Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
        let list = Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: any() })) });
        let type_ann = Some(r.type_ann.clone().unwrap_or(list));
        let own = |i: usize| ast::Ident::new_no_ctxt(format!("%r{i}_{}", span.lo.0).into(), span);
        let last = sig.params.len() - 1;
        let mut a = a.clone();
        a.params.pop();
        a.params.extend((first..last).map(|i| ast::Pat::Ident(own(i).into())));
        a.params.push(ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(own(last).into())), type_ann: None }));
        let elems = (first..=last).map(|i| Some(ast::ExprOrSpread { spread: (i == last).then_some(span), expr: Box::new(ast::Expr::Ident(own(i))) })).collect();
        let init = Some(Box::new(ast::Expr::Array(ast::ArrayLit { span, elems })));
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::BindingIdent { id: name, type_ann }), init, definite: false };
        // The body can store in it.
        let all = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() })));
        *a.body = match *a.body {
            ast::ArrowFunctionBody::FunctionBody(mut b) => {
                b.stmts.insert(0, all);
                ast::ArrowFunctionBody::FunctionBody(b)
            }
            ast::ArrowFunctionBody::Expr(e) => {
                let stmts = vec![all, ast::Stmt::Return(ast::ReturnStmt { span: e.span(), arg: Some(e) })];
                ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() })
            }
        };
        Some(ast::Expr::Arrow(a))
    }

    /// `(...a) => { log(a); f(...a); }`, where a function with two parameters
    /// is expected: `a` is a tuple of what they take.
    fn in_tuple(&self, e: &ast::Expr, f: usize) -> R<Option<(ast::Expr, Ty)>> {
        let ast::Expr::Arrow(a) = e else { return Ok(None) };
        let sig = self.sig_of(f);
        let Some(ast::Pat::Rest(r)) = a.params.last().filter(|_| a.type_params.is_none() && !sig.rest) else { return Ok(None) };
        let (Some(given), true, None) = (sig.params.get(a.params.len() - 1..), r.arg.is_ident(), &r.type_ann) else { return Ok(None) };
        let tuple = self.tuple_of(r.span, given)?;
        let mut a = a.clone();
        let Some(ast::Pat::Rest(r)) = a.params.last_mut() else { unreachable!() };
        let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(GIVEN.into(), r.span));
        let of = ast::TsType::TsTypeRef(ast::TsTypeRef { span: r.span, type_name: name, type_params: None });
        r.type_ann = Some(Box::new(ast::TsTypeAnn { span: r.span, type_ann: Box::new(of) }));
        Ok(Some((ast::Expr::Arrow(a), tuple)))
    }

    /// `(...a: [A, B]) => x` as `(a0: A, a1: B) => { const a: [A, B] = [a0, a1]; return x; }`.
    fn without_tuple(&self, e: &ast::Expr) -> R<Option<ast::Expr>> {
        let arrow = as_arrow(e);
        let ast::Expr::Arrow(f) = arrow.as_ref().unwrap_or(e) else { return Ok(None) };
        let Some(ast::Pat::Rest(ast::RestPat { span, arg, type_ann: Some(t), .. })) = f.params.last() else { return Ok(None) };
        let Ty::Obj(c) = self.ty(&t.type_ann)? else { return Ok(None) };
        if !self.is_tuple(c) {
            return Ok(None);
        }
        let (span, n) = (*span, self.classes[c].fields.len());
        let mut f = f.clone();
        f.params.pop();
        let name = |i: usize| ast::Ident::new_no_ctxt(format!("%t{i}").into(), span);
        for i in 0..n {
            let index = ast::TsLit::Number(ast::Number { span, value: i as f64, raw: None });
            let of = ast::TsIndexedAccessType { span, readonly: false, obj_type: t.type_ann.clone(), index_type: Box::new(ast::TsType::TsLitType(ast::TsLitType { span, lit: index })) };
            let type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsIndexedAccessType(of)) }));
            f.params.push(ast::Pat::Ident(ast::BindingIdent { id: name(i), type_ann }));
        }
        let mut pat = (**arg).clone();
        if let ast::Pat::Ident(b) = &mut pat {
            b.type_ann = Some(t.clone());
        }
        let all = ast::ArrayLit { span, elems: (0..n).map(|i| Some(super::records::arg(ast::Expr::Ident(name(i))))).collect() };
        let d = ast::VarDeclarator { span, name: pat, init: Some(Box::new(ast::Expr::Array(all))), definite: false };
        let first = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })));
        *f.body = match *f.body {
            ast::ArrowFunctionBody::FunctionBody(mut b) => {
                b.stmts.insert(0, first);
                ast::ArrowFunctionBody::FunctionBody(b)
            }
            ast::ArrowFunctionBody::Expr(e) => {
                let stmts = vec![first, ast::Stmt::Return(ast::ReturnStmt { span: e.span(), arg: Some(e) })];
                ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() })
            }
        };
        Ok(Some(ast::Expr::Arrow(f)))
    }

    /// An arrow function or function expression, typed by its annotations
    /// or, where they are left out, by `hint`.
    pub(super) fn closure(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Ty> {
        if let (Some(Ty::Fn(f)), false) = (hint, self.in_javascript) {
            if self.sig_of(f).this {
                if let Some(taking) = super::applied::taking_this(e) {
                    return self.closure(func, &taking, hint);
                }
            }
            if let Some(env) = self.own_params(e, f) {
                let mut e = e.clone();
                match &mut e {
                    ast::Expr::Arrow(a) => a.type_params = None,
                    ast::Expr::Fn(f) => f.function.type_params = None,
                    _ => unreachable!("as `own_params` says"),
                }
                let now = self.deepest || self.value_is_deepest(&e, &env);
                let deepest = std::mem::replace(&mut self.deepest, now);
                self.type_env.borrow_mut().push(env);
                self.key_closure(&mut e);
                let done = self.found_result(func, &e, f).and_then(|()| self.closure(func, &e, hint));
                self.deepest = deepest;
                self.type_env.borrow_mut().pop();
                return done;
            }
            if !self.hint_params_only && self.gives_named(e) {
                self.found_result(func, e, f)?;
            }
            if let Some(fixed) = self.passed_on(e, f).or_else(|| self.with_first(e, f)) {
                return self.closure(func, &fixed, hint);
            }
            if let Some((fixed, tuple)) = self.in_tuple(e, f)? {
                let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                env.insert(GIVEN.into(), tuple);
                self.type_env.borrow_mut().push(env);
                let done = self.closure(func, &fixed, hint);
                self.type_env.borrow_mut().pop();
                return done;
            }
        }
        if let Some(Ty::Fn(f)) = hint {
            if let Some(fixed) = self.without_rest(e, f).or_else(|| self.with_rest(e, f)) {
                return self.closure(func, &fixed, hint);
            }
        }
        if let Some(fixed) = self.without_tuple(e)? {
            return self.closure(func, &fixed, hint);
        }
        let (span, pats, body, ret_ann): (Span, Vec<&ast::Pat>, Body, _) = match e {
            ast::Expr::Arrow(a) => {
                if a.is_async {
                    return self.err(a.span, "async functions and generators are not supported yet");
                }
                let body = match &*a.body {
                    ast::ArrowFunctionBody::FunctionBody(b) => Body::Block(b),
                    ast::ArrowFunctionBody::Expr(e) => Body::Expr(e),
                };
                (a.span, a.params.iter().collect(), body, a.return_type.as_deref())
            }
            ast::Expr::Fn(f) => {
                let f = &f.function;
                if f.is_async || f.is_generator {
                    return self.err(f.span, "async functions and generators are not supported yet");
                }
                let Some(b) = &f.body else { return self.err(f.span, "a function needs a body") };
                (f.span, f.params.iter().map(|p| &p.pat).collect(), Body::Block(b), f.return_type.as_deref())
            }
            _ => unreachable!(),
        };
        if let ast::Expr::Fn(f) = e {
            if f.ident.is_some() {
                return self.err(span, "named function expressions are not supported yet");
            }
        }
        let any = hint.filter(|t| self.is_unknown(*t));
        let wanted = hint;
        let mut hint = match hint {
            Some(Ty::Fn(i)) => Some(self.sig_of(i)),
            _ => None,
        };
        // One of JavaScript gets it as those do.
        if let (Some(true), true, Some(want)) = (hint.as_ref().map(|h| h.this), super::this::taken(e), wanted) {
            let unknown = self.unknown();
            let got = self.closure(func, e, Some(unknown))?;
            self.coerce(func, span, unknown, got)?;
            self.take(func, want);
            return Ok(want);
        }
        // One that does not take the `this` is not given it.
        if let Some(h) = hint.as_mut().filter(|h| h.this && !pats.first().is_some_and(|p| super::applied::is_this(p))) {
            h.params.remove(0);
            h.this = false;
        }
        let loose = std::mem::replace(&mut self.loose, false);
        let r = self.closure_with(func, e, hint, any, (span, pats, body, ret_ann));
        self.loose = loose;
        r
    }

    /// `any`: `unknown`, if the parameters without a type are of any type.
    fn closure_with(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Sig>, any: Option<Ty>, (span, pats, body, ret_ann): (Span, Vec<&ast::Pat>, Body, Option<&ast::TsTypeAnn>)) -> R<Ty> {
        let told = hint.as_ref().and_then(|h| h.tells);
        let mut params = Vec::new();
        for (k, p) in pats.iter().enumerate() {
            let (name, ann) = self.binding(p)?;
            // `(a, b = 0) => ...` for a `(a: V, b?: V) => ...`
            let guessed = matches!(p, ast::Pat::Ident(b) if b.type_ann.as_ref().is_some_and(|t| t.span.is_dummy()));
            let ann = match (ann, &hint) {
                (Some(own), Some(h)) if guessed && !self.in_javascript && !func.name.starts_with("__") && k < h.params.len() => {
                    let given = h.params[k];
                    let wider = !self.is_unknown(given) && given != own && self.assignable(given, self.non_nullish_undefined(own));
                    Some(if wider { self.optional(given) } else { own })
                }
                (ann, _) => ann,
            };
            let ty = match (ann, &hint) {
                (Some(t), _) => t,
                (None, Some(h)) if k < h.params.len() => h.params[k],
                _ => match any {
                    Some(t) => t,
                    None if self.in_javascript => self.unknown(),
                    // `(max = this.height()) => ...`
                    None => match default_of(&name, &body) {
                        Some(d) => {
                            let ty = self.type_aside(func, d)?;
                            if ty.nullish() || ty == Ty::Void {
                                return self.err(p.span(), format!("`{name}` needs a type"));
                            }
                            self.optional(if ty == Ty::Int { Ty::Num } else { ty })
                        }
                        None => return self.err(p.span(), format!("`{name}` needs a type")),
                    },
                },
            };
            params.push((name, ty));
        }
        if !self.in_javascript && !func.name.starts_with("__") {
            let types: Vec<Ty> = params.iter().map(|p| p.1).collect();
            match e {
                ast::Expr::Arrow(a) => self.note_changes(&super::read_only::function(a), &types),
                ast::Expr::Fn(f) => self.note_changes(&f.function, &types),
                _ => {}
            }
        }
        let mut rest = matches!(pats.last(), Some(ast::Pat::Rest(_)));
        // What it is called with and does not take.
        if let Some(h) = &hint {
            rest |= h.rest && params.len() < h.params.len();
            for (k, t) in h.params.iter().enumerate().skip(params.len()) {
                params.push((format!("%rest{k}"), *t));
            }
        }
        // `{ set() { throw new TypeError("read only"); } }`: `desugar.rs` says
        // that it gives nothing.
        let throws = |t: &ast::TsTypeAnn, b: &ast::FunctionBody| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.span == span && k.kind == ast::TsKeywordTypeKind::TsVoidKeyword) && matches!(b.stmts.last(), Some(ast::Stmt::Throw(_)));
        let ret = match (ret_ann, &hint, &body) {
            (Some(t), Some(h), Body::Block(b)) if !self.in_javascript && throws(t, b) => Some(h.ret),
            (Some(t), _, _) => Some(self.ty(&t.type_ann)?),
            (None, Some(_), _) if self.hint_params_only => None,
            (None, Some(h), _) => Some(h.ret),
            (None, None, Body::Expr(_)) => None,
            (None, None, Body::Block(_)) => None,
        };

        // An async function's promise is of what is expected of it.
        if let (None, false, Some(h), Body::Block(b)) = (ret_ann, self.hint_params_only, &hint, &body) {
            if let (Some(name), Some(t)) = (super::resume::async_guess(&b.stmts), self.promised(h.ret)) {
                self.expect(name, t);
            }
        }

        // What it captures: the variables of `func` its body names.
        let mut used = Used::default();
        match &body {
            Body::Expr(e) => e.visit_with(&mut used),
            Body::Block(b) => b.visit_with(&mut used),
        }
        // A `var` of its own hides one outside with the same name.
        let mut vars = OwnVars::default();
        if let Body::Block(b) = &body {
            b.visit_with(&mut vars);
        }
        let mut caps = Vec::new();
        for name in &used.names {
            if vars.0.contains(name) {
                continue;
            }
            if params.iter().any(|(p, _)| p == name) {
                continue;
            }
            if let Some((wasm, ty, slot)) = func.binding(name) {
                let b = match slot {
                    Slot::Boxed(b) => Some(b),
                    _ if func.fixed.contains(name) => None,
                    _ => return self.err(span, format!("`{name}` cannot be captured here")),
                };
                caps.push((name.clone(), wasm, ty, b));
            }
        }
        caps.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, cell, _, _) in &caps {
            func.captures.insert(cell.clone());
            func.loops.iter_mut().for_each(|l| l.captures.push(cell.clone()));
        }
        let mut this_local = "$this".to_string();
        let this = match (used.this, matches!(e, ast::Expr::Arrow(_)), func.this) {
            (true, true, Some(c)) => Some(c),
            (true, false, _) if func.literal_this.is_some() => {
                // A method of an object literal.
                let (c, local) = func.literal_this.clone().expect("checked above");
                this_local = local;
                Some(c)
            }
            (true, true, None) => return self.err(span, "`this` outside a class"),
            _ => None,
        };

        // The body of a generator (`resume.rs`).
        let resumable = matches!(e, ast::Expr::Arrow(a) if a.is_generator);
        let n = self.closure_types.len();
        self.closure_types.push(String::new());
        let name = format!("cl{n}");
        // One captured cell or object and nothing else, or nothing at all.
        let object = |c: &(String, String, Ty, Option<usize>)| c.3.is_some() || matches!(c.2, Ty::Obj(_) | Ty::Str | Ty::Union(_));
        let alone = caps.len() == 1 && object(&caps[0]) && this.is_none() && !resumable;
        // The type of what it has of each.
        let held: Vec<String> = caps.iter().map(|(_, _, ty, b)| b.map_or_else(|| self.wt(*ty), |b| format!("(ref null $B{b})"))).collect();
        let bare = caps.is_empty() && this.is_none() && !resumable;
        let phantoms = func.phantoms.clone();
        let build = |this_: &Self, ret: Ty| {
            let mut inner = Func::new(&name, Kind::Plain, ret);
            inner.phantoms = phantoms.clone();
            inner.this = this;
            let mut wasm_params = vec![("$env".to_string(), Ty::Void)];
            for (k, (pname, ty)) in params.iter().enumerate() {
                let wasm = format!("$p_{pname}");
                inner.scopes[0].insert(pname.clone(), (wasm.clone(), *ty, Slot::Param(k)));
                wasm_params.push((wasm, *ty));
            }
            for p in &pats {
                this_.note_param(&mut inner, p);
            }
            if !alone && !bare {
                inner.raw_locals.push(("$envc".to_string(), format!("(ref $C{n})")));
            }
            for (k, (cname, outer, ty, b)) in caps.iter().enumerate() {
                let cell = format!("$x{}_{cname}", inner.count_name(cname));
                inner.raw_locals.push((cell.clone(), held[k].clone()));
                if alone {
                    let cast = if held[k] == "eqref" { String::new() } else { format!("ref.cast {}\n", held[k]) };
                    inner.code.push_str(&format!("local.get $env\nstruct.get $CL 2\n{cast}local.set {cell}\n"));
                } else {
                    inner.code.push_str(&format!("local.get $envc\nstruct.get $C{n} {k}\nlocal.set {cell}\n"));
                }
                inner.narrow.extend(this_.captured_narrowing(func, cname, outer, &cell));
                if let Some(strings) = this_.strings_of(func, cname) {
                    inner.param_strings.insert(cname.clone(), strings.clone());
                }
                // Nothing assigns one that is not in a cell.
                inner.scopes[0].insert(cname.clone(), (cell, *ty, b.map_or(Slot::Param(usize::MAX), Slot::Boxed)));
            }
            if let Some(c) = this {
                inner.raw_locals.push(("$this".into(), this_.wt(Ty::Obj(c))));
                inner.code.push_str(&format!("local.get $envc\nstruct.get $C{n} {}\nlocal.set $this\n", caps.len()));
            }
            inner.inits_done = true;
            if resumable {
                inner.resume = Some(super::resume::Resume::new(inner.raw_locals.len()));
            }
            (inner, wasm_params)
        };
        // A block without a return type: the type of its first `return`,
        // from compiling it once to see.
        let ret = match (ret, &body) {
            (None, Body::Block(b)) => {
                let (mut probe, _) = build(self, Ty::Void);
                // Closures in this one would be compiled twice as often for
                // each that they are in. In the same place, with the same types
                // around it, one gives the same.
                let same = (self.in_javascript && !span.is_dummy()).then(|| {
                    let inside = (b.stmts.len(), b.stmts.first().map(|s| s.span()), b.stmts.last().map(|s| s.span()));
                    let has: Vec<_> = caps.iter().map(|(name, _, ty, b)| (name, ty, b, probe.param_strings.get(name))).collect();
                    format!("{span:?} {inside:?} {params:?} {has:?} {this:?} {:?} {:?}", probe.narrow, func.name)
                });
                let known = same.as_ref().and_then(|k| self.closure_gives.get(k)).copied();
                let gives = match known {
                    Some(t) => t,
                    None => self.body_type(&mut probe, &b.stmts)?,
                };
                if let Some(k) = same {
                    self.closure_gives.insert(k, gives);
                }
                match gives {
                    Ty::Undef if self.loose_arrays(func) => Some(self.unknown()),
                    Ty::Null => Some(self.unknown()),
                    t => Some(t),
                }
            }
            (ret, _) => ret,
        };
        let (mut inner, mut wasm_params) = build(self, ret.unwrap_or(Ty::Void));
        let ret = match &body {
            Body::Block(b) => {
                self.begin_body(&mut inner, &b.stmts[..]);
                inner.scopes.push(Default::default());
                self.stmts(&mut inner, &b.stmts)?;
                self.fall_off(&mut inner);
                inner.ret
            }
            Body::Expr(x) => {
                self.begin_body(&mut inner, *x);
                inner.scopes.push(Default::default());
                let got = self.expr_hint(&mut inner, x, ret)?;
                let ret = match ret {
                    Some(r) => {
                        if r == Ty::Void {
                            if got != Ty::Void {
                                inner.emit("drop");
                            }
                        } else if got == Ty::Void && self.takes_undefined(r) {
                            inner.emit(self.undefined_of(r));
                        } else {
                            self.coerce(&mut inner, x.span(), r, got)?;
                        }
                        r
                    }
                    None if got == Ty::Int => {
                        inner.emit("f64.convert_i32_s");
                        Ty::Num
                    }
                    None if got == Ty::Null || (got == Ty::Undef && self.loose_arrays(func)) => {
                        let any = self.unknown();
                        self.coerce(&mut inner, x.span(), any, got)?;
                        any
                    }
                    None => got,
                };
                inner.ret = ret;
                ret
            }
        };
        // What an arrow without a predicate tells, its place says.
        let tells = match (ret_ann, pats.first()) {
            (Some(t), Some(p)) => self.tells_of(&t.type_ann, p.as_ident().map(|b| &*b.id.sym))?,
            (None, _) => told,
            _ => None,
        };
        let sig = Sig { params: params.iter().map(|(_, t)| *t).collect(), ret, rest, infer: false, this: pats.first().is_some_and(|p| super::applied::is_this(p)), tells };
        let Ty::Fn(f) = self.fn_type(sig) else { unreachable!() };
        let first = caps.len() + this.is_some() as usize;
        let (kept, zeros) = if resumable { self.finish_resumable(&mut inner, n, first) } else { Default::default() };
        // The environment, once the closure's type is known.
        if !alone && !bare {
            inner.code.insert_str(0, &format!("local.get $env\nstruct.get $CL 2\nref.cast (ref $C{n})\nlocal.set $envc\n"));
        }
        wasm_params[0].1 = Ty::Fn(f);
        self.lifted.push(self.render(&format!("(type $FT{f})"), &name, &wasm_params, &inner));

        let mut fields = format!("(type $C{n} (struct");
        for t in &held {
            let _ = write!(fields, " (field {t})");
        }
        if let Some(c) = this {
            let _ = write!(fields, " (field {})", self.wt(Ty::Obj(c)));
        }
        fields.push_str(&kept);
        fields.push_str("))\n");
        if !alone && !bare {
            self.closure_types[n] = fields;
        }

        self.impure(func);
        if let Some(own) = self.functions.get(&span.lo.0) {
            self.fn_names.insert(format!("${name}"), own.clone());
            if let Some(text) = self.sources.get(&super::modules::original(span).lo.0) {
                self.fn_sources.insert(format!("${name}"), text.clone());
            }
        }
        let number = self.fn_number(format!("${name}"));
        if let (Some(class), false, true) = (this, matches!(e, ast::Expr::Arrow(_)), func.literal_this.is_some()) {
            self.own_this.push(super::spread_this::Method { closure: n, number, class, captured: caps.len(), name: String::new() });
        }
        func.emit(&format!("i32.const {number}\ni32.const {f}"));
        for (_, cell, _, _) in &caps {
            func.emit(&format!("local.get {cell}"));
        }
        if this.is_some() {
            func.emit(&format!("local.get {this_local}"));
        }
        func.code.push_str(&zeros);
        if bare {
            func.emit("ref.null none");
        } else if !alone {
            func.emit(&format!("struct.new $C{n}"));
        }
        let rest = self.closure_rest();
        func.emit(&format!("{rest}struct.new $CL"));
        if !self.in_javascript && !func.name.starts_with("__") {
            match e {
                ast::Expr::Arrow(a) => self.note_value(&super::read_only::function(a), f),
                ast::Expr::Fn(e) => self.note_value(&e.function, f),
                _ => {}
            }
        }
        Ok(Ty::Fn(f))
    }

    /// A top-level function used as a value.
    pub(super) fn fn_value(&mut self, func: &mut Func, name: &str) -> R<Ty> {
        let mut sig = self.fns[name].clone();
        let own = sig.params.clone();
        if let (Some(f), false) = (self.decls.get(name).copied(), name.starts_with("__")) {
            self.note_changes(f, &own);
        }
        // A parameter with a default can be left out.
        let base = name.rsplit_once("__g").and_then(|(base, _)| self.generics.get(base));
        let defaults: Vec<Option<&'a ast::Expr>> = self.decls.get(name).or(base).map_or(Vec::new(), |f| {
            let default = |p: &'a ast::Param| if let ast::Pat::Assign(a) = &p.pat { Some(&*a.right) } else { None };
            f.params.iter().map(default).collect()
        });
        for (ty, d) in sig.params.iter_mut().zip(&defaults) {
            if d.is_some() {
                *ty = self.optional(*ty);
            }
        }
        let Ty::Fn(f) = self.fn_type(sig.clone()) else { unreachable!() };
        if let (Some(d), false) = (self.decls.get(name).copied(), name.starts_with("__")) {
            self.note_value(d, f);
        }
        // It may be called with any number.
        for (i, ty) in own.iter().enumerate() {
            if *ty == Ty::Num && self.plain_param(name, i, *ty) == Ty::Int {
                self.spec.num_params.insert((name.to_string(), i));
            }
        }
        if name.starts_with("__") && self.decls.contains_key(name) {
            self.library.insert(name.to_string());
        }
        let wrapper = format!("$fv_{name}");
        if !self.fn_table.contains(&wrapper) {
            let mut out = format!("(func $fv_{name} (type $FT{f}) (param $env (ref null $CL))");
            for (k, t) in sig.params.iter().enumerate() {
                let _ = write!(out, " (param $a{k} {})", self.wt(*t));
            }
            if sig.ret != Ty::Void {
                let _ = write!(out, " (result {})", self.wt(sig.ret));
            }
            out.push('\n');
            for k in 0..sig.params.len() {
                let Some(Some(default)) = defaults.get(k) else {
                    let _ = writeln!(out, "local.get $a{k}");
                    continue;
                };
                // It is a constant.
                let mut inner = Func::new(&wrapper, Kind::Plain, own[k]);
                inner.emit(&format!("local.get $a{k}"));
                self.test_nullish(&mut inner, sig.params[k], false, true);
                inner.emit(&format!("if (result {})", self.wt(own[k])));
                let got = self.init(&mut inner, default, Some(own[k]), super::records::Missing::Trap)?;
                self.coerce(&mut inner, default.span(), own[k], got)?;
                inner.emit(&format!("else\nlocal.get $a{k}"));
                if !matches!(sig.params[k], Ty::Opt) && sig.params[k] != own[k] {
                    self.take(&mut inner, own[k]);
                }
                inner.emit("end");
                out.push_str(&inner.code);
            }
            let target = if self.int_version(name) { "w" } else { "f" };
            let _ = writeln!(out, "call ${target}_{name})");
            // An instance of a generic function has the name of that.
            let base = name.rsplit_once("__g").map(|(base, _)| base).filter(|base| self.generics.contains_key(*base)).unwrap_or(name);
            let own = self.own.get(base).cloned().unwrap_or(base.to_string());
            // Both are kept with the name it has here, if that is another one.
            let length = self.fn_lengths.get(name).or_else(|| self.fn_lengths.get(base)).or_else(|| self.fn_lengths.get(&own)).copied().unwrap_or(sig.params.len());
            self.fn_names.insert(wrapper.clone(), (if name.starts_with("__") { String::new() } else { own }, length));
            if let Some(text) = self.decls.get(name).or_else(|| self.decls.get(base)).and_then(|f| self.sources.get(&super::modules::original(f.span).lo.0)) {
                self.fn_sources.insert(wrapper.clone(), text.clone());
            }
            // One object, so that `f === f`.
            let number = self.fn_number(wrapper);
            let table = self.closure_rest().lines().map(|l| format!(" ({l})")).collect::<String>();
            let _ = writeln!(out, "(global $fo_{name} (ref $CL) (struct.new $CL (i32.const {number}) (i32.const {f}) (ref.null none){table}))");
            self.lifted.push(out);
        }
        self.impure(func);
        func.emit(&format!("global.get $fo_{name}"));
        Ok(Ty::Fn(f))
    }

    /// The number of the function `wasm_name` in the table `$fns`.
    fn fn_number(&mut self, wasm_name: String) -> usize {
        self.fn_table.iter().position(|f| *f == wasm_name).unwrap_or_else(|| {
            self.fn_table.push(wasm_name);
            self.spec.many_functions |= self.fn_table.len() > 10_000;
            self.fn_table.len() - 1
        })
    }

    /// Calls the closure of type `Ty::Fn(f)` whose code (pushing it) is `callee`.
    pub(super) fn call_closure(&mut self, func: &mut Func, span: Span, f: usize, callee: &str, args: &[ast::ExprOrSpread]) -> R<Ty> {
        let sig = self.sig_of(f);
        // `(...a: any[]) => f(...a)` for an `f` with parameters of its own.
        if let (false, Some((last, before))) = (self.in_javascript, args.split_last()) {
            // Those before a rest parameter, which takes what is left.
            let plain = sig.params.len() - usize::from(sig.rest);
            let ident = matches!(super::desugar::uncast(&last.expr), ast::Expr::Ident(_));
            if last.spread.is_some() && ident && (if sig.rest { before.len() < plain } else { before.len() <= plain }) && before.iter().all(|a| a.spread.is_none()) && matches!(self.type_aside(func, super::desugar::uncast(&last.expr))?, Ty::Arr(_)) {
                let last = &ast::ExprOrSpread { spread: last.spread, expr: Box::new(super::desugar::uncast(&last.expr).clone()) };
                let mut env = self.env();
                let mut all = before.to_vec();
                for (i, ty) in sig.params.iter().enumerate().take(plain).skip(before.len()) {
                    let name = format!("%any{i}");
                    env.insert(name.clone(), *ty);
                    let at = ast::MemberExpr { span, obj: last.expr.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new("at".into(), span)) };
                    let at = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(at))), args: vec![super::records::arg(super::library::number(i as f64 - before.len() as f64, span))], ..Default::default() };
                    all.push(super::records::arg(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Call(at)), type_ann: Box::new(super::library::type_named(&name, span)) })));
                }
                if sig.rest {
                    let slice = ast::MemberExpr { span, obj: last.expr.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span)) };
                    let from = super::records::arg(super::library::number((plain - before.len()) as f64, span));
                    let slice = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(slice))), args: vec![from], ..Default::default() };
                    all.push(ast::ExprOrSpread { spread: last.spread, expr: Box::new(ast::Expr::Call(slice)) });
                }
                self.type_env.borrow_mut().push(env);
                let got = self.call_closure(func, span, f, callee, &all);
                self.type_env.borrow_mut().pop();
                return got;
            }
        }
        let this = func.this_given.take();
        let name = func.callee.take();
        // `make(opts as O)` of an `opts?: O`, where `make` takes an `O` or nothing.
        let mut without = Vec::new();
        if !self.in_javascript && !self.env().is_empty() && args.iter().all(|a| a.spread.is_none()) {
            for (a, want) in args.iter().zip(&sig.params) {
                let plain = match super::strip(&a.expr) {
                    ast::Expr::TsAs(c) if c.expr.is_ident() && self.takes_undefined(*want) && self.type_aside(func, &c.expr)? == *want => c.expr.clone(),
                    _ => a.expr.clone(),
                };
                without.push(ast::ExprOrSpread { spread: None, expr: plain });
            }
            without.extend(args.iter().skip(sig.params.len()).cloned());
        }
        let given = if without.is_empty() { args } else { &without[..] };
        let args = &self.arguments(func, given, &sig.params, sig.rest)?[..];
        let least = sig.params.iter().rposition(|t| !self.takes_undefined(*t)).map_or(0, |i| i + 1);
        let args = &self.fitting(func, args, sig.params.len())?[..];
        // `f(...xs)` of a list of any length.
        if self.loose_arrays(func) && args.iter().any(|a| a.spread.is_some()) {
            func.code.push_str(callee);
            let unknown = self.unknown();
            self.coerce(func, span, unknown, Ty::Fn(f))?;
            func.this_given = this;
            return self.any_call(func, span, given);
        }
        // `make(opts as O)`, where `O` is `undefined` and `make` takes nothing.
        let quiet = |a: &ast::ExprOrSpread| {
            let mut e = super::strip(&a.expr);
            while let ast::Expr::TsAs(a) = e {
                e = super::strip(&a.expr);
            }
            a.spread.is_none() && matches!(e, ast::Expr::Ident(_) | ast::Expr::Lit(_))
        };
        let more = !self.in_javascript && args.len() > sig.params.len() && !self.env().is_empty() && args[sig.params.len()..].iter().all(quiet);
        let args = if more { &args[..sig.params.len()] } else { args };
        if args.len() < least || args.len() > sig.params.len() {
            return self.err(span, format!("the function takes {} arguments", sig.params.len()));
        }
        let t = format!("$fn{}", func.raw_locals.len());
        func.raw_locals.push((t.clone(), "(ref null $CL)".into()));
        func.code.push_str(callee);
        func.emit(&format!("local.tee {t}"));
        for (i, want) in sig.params.iter().enumerate() {
            let Some(a) = args.get(i) else {
                func.emit(self.undefined_of(*want));
                continue;
            };
            if a.spread.is_some() {
                return self.err(a.span(), "only an array literal or a tuple can be spread into these parameters");
            }
            let got = self.expr_hint(func, &a.expr, Some(*want))?;
            let copied = match &name {
                Some(name) if !(sig.rest && i + 1 == sig.params.len()) => self.wide_copy_in(func, a.span(), (name, i), (*want, got))?,
                _ => false,
            };
            let copied = copied || !(sig.rest && i + 1 == sig.params.len()) && self.wide_copy_value(func, a.span(), (*want, got))?;
            if !copied {
                self.pass(func, a.span(), *want, got)?;
            }
        }
        if let Some(this) = this {
            self.give_this(func, span, this, &t, Ty::Fn(f))?;
        }
        func.emit(&format!("local.get {t}\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})"));
        self.impure(func);
        Ok(sig.ret)
    }

    /// The function, cell and closure types, for the recursive group.
    pub(super) fn closure_type_defs(&self) -> String {
        let mut out = String::new();
        for (i, sig) in self.fn_types.borrow().iter().enumerate() {
            if i == 0 {
                out.push_str("(type $CL (sub final (struct (field i32) (field i32) (field eqref)");
                // The table with its properties.
                out.push_str(if self.own_properties() { " (field (mut eqref))" } else { "" });
                // A number that tells it from others, once it has one.
                out.push_str(if self.spec.fn_ids { " (field (mut i32)))))\n" } else { ")))\n" });
            }
            let _ = write!(out, "(type $FT{i} (func (param (ref null $CL))");
            for p in &sig.params {
                let _ = write!(out, " (param {})", self.wt(*p));
            }
            if sig.ret != Ty::Void {
                let _ = write!(out, " (result {})", self.wt(sig.ret));
            }
            out.push_str("))\n");
        }
        for (b, ty) in self.boxes.borrow().iter().enumerate() {
            let _ = writeln!(out, "(type $B{b} (struct (field (mut {}))))", self.wt(*ty));
        }
        for t in &self.closure_types {
            out.push_str(t);
        }
        out
    }

    /// The closures' functions, and the table that calls go through.
    pub(super) fn closure_funcs(&self) -> String {
        let mut out = self.lifted.concat();
        if !self.fn_types.borrow().is_empty() {
            let _ = writeln!(out, "(table $fns funcref (elem {}))", self.fn_table.join(" "));
        }
        out
    }
}

/// `d` of the `let x = %d0 === undefined ? d : %d0;` that `desugar.rs` made of
/// a parameter `x = d`, now called `name`.
fn default_of<'b>(name: &str, body: &Body<'b>) -> Option<&'b ast::Expr> {
    let Body::Block(b) = body else { return None };
    let is = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Ident(i) if *i.sym == *name);
    b.stmts.iter().take_while(|_| name.starts_with("%d")).find_map(|s| {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
        let ast::Expr::Cond(c) = super::strip(v.decls.first()?.init.as_deref()?) else { return None };
        let test = matches!(super::strip(&c.test), ast::Expr::Bin(b) if b.op == ast::BinaryOp::EqEqEq && is(&b.left));
        (test && is(&c.alt)).then_some(&*c.cons)
    })
}
