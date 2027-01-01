//! Methods as values: `x.m` is the same function for all instances of a
//! class, so `on(e, this.m)` and `off(e, this.m)` mean one listener. One that
//! uses `this` takes it from its caller (`this.rs`), as in JavaScript. The
//! function is made when it is first read, and a variable of the module keeps
//! it.
//!
//! `x.m.bind(x)` is a function that calls the method on `x`: `%bound(x.m)`.

use std::collections::{BTreeMap, HashMap};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::closures::Used;
use super::records::{arg, ident, text};
use super::{Compiler, Func, Kind, Ty, R};

/// The call that stands for `x.m.bind(x)`.
pub(super) const BOUND: &str = "%bound";
/// What the name starts with of what calls a method without looking for one
/// that overrides it: `%method:C:m(t, ...args)`.
const DIRECT: &str = "%method:";

/// The first property of `this` that a method reads.
struct First(Option<String>);

impl Visit for First {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        m.visit_children_with(self);
        if let (ast::Expr::This(_), ast::MemberProp::Ident(p), None) = (&*m.obj, &m.prop, &self.0) {
            self.0 = Some(p.sym.to_string());
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
}

impl<'a> Compiler<'a> {
    /// The classes whose method an instance of `c` can have for `name`, those
    /// that override it first, with the class that has the code.
    fn method_owners(&self, c: usize, name: &str) -> Vec<(usize, usize)> {
        let mut all: BTreeMap<usize, usize> = BTreeMap::new();
        for d in 0..self.classes.len() {
            if self.subclass(d, c) {
                if let Some((_, def)) = self.classes[d].methods.get(name) {
                    if d == c || *def == d {
                        all.insert(d, *def);
                    }
                }
            }
        }
        let depth = |mut d: usize| {
            let mut n = 0;
            while let Some(p) = self.classes[d].parent {
                (d, n) = (p, n + 1);
            }
            n
        };
        let mut all: Vec<(usize, usize)> = all.into_iter().collect();
        all.sort_by_key(|(d, _)| std::cmp::Reverse(depth(*d)));
        all
    }

    /// Method `name` of the `c` on the stack as a value.
    pub(super) fn method_object(&mut self, func: &mut Func, span: Span, c: usize, name: &str) -> R<Ty> {
        // An instance can have a function in its place (`own_methods.rs`).
        let own = format!("{name}{}", super::own_methods::OWN);
        if self.classes[c].methods.contains_key(&own) && self.field(c, super::grown::MORE).is_some() {
            let unknown = self.unknown();
            let of = func.temp(Ty::Obj(c));
            func.emit(&format!("local.tee {of}"));
            let got = self.table_read(func, span, c, name)?;
            self.coerce(func, span, unknown, got)?;
            let v = func.temp(unknown);
            func.emit(&format!("local.tee {v}\nglobal.get $undef\nref.eq\nif (result eqref)\nlocal.get {of}"));
            let got = self.method_object(func, span, c, &own)?;
            self.coerce(func, span, unknown, got)?;
            func.emit(&format!("else\nlocal.get {v}\nend"));
            return Ok(unknown);
        }
        // `this.m = this.m.bind(this)`
        let kept = format!("{name}{}", super::heirs::STORED);
        if let (Some((i, ty)), true) = (self.field(c, &kept), self.in_javascript) {
            let unknown = self.unknown();
            let of = func.temp(Ty::Obj(c));
            func.emit(&format!("local.tee {of}"));
            func.emit(&self.get_field(c, i));
            self.coerce(func, span, unknown, ty)?;
            let v = func.temp(unknown);
            func.emit(&format!("local.tee {v}\nglobal.get $undef\nref.eq\nif (result eqref)\nlocal.get {of}"));
            let got = self.shared_method(func, span, c, name)?;
            self.coerce(func, span, unknown, got)?;
            func.emit(&format!("else\nlocal.get {v}\nend"));
            return Ok(unknown);
        }
        self.shared_method(func, span, c, name)
    }

    /// `Writable.prototype.pipe` in JavaScript, for a class of Node: those of
    /// the program are done by then (`class_values::methods`).
    pub(super) fn node_method(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<Ty>> {
        let (true, ast::Expr::Member(of), ast::MemberProp::Ident(name)) = (self.in_javascript, super::strip(&m.obj), &m.prop) else { return Ok(None) };
        let (ast::Expr::Ident(c), true) = (super::strip(&of.obj), matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) else { return Ok(None) };
        if func.binding(&c.sym).is_some() || self.globals.contains_key(&*c.sym) {
            return Ok(None);
        }
        let Some(&class) = self.class_ids.get(&*c.sym) else { return Ok(None) };
        // The one of the class where an instance can have another.
        let own = format!("{}{}", name.sym, super::own_methods::OWN);
        let method = if self.classes[class].methods.contains_key(&own) { &*own } else { &*name.sym };
        let Some((sig, def)) = self.classes[class].methods.get(method).cloned() else {
            // It is there, but no method.
            if self.field(class, &name.sym).is_some() || self.has_accessor(class, &format!("get.{}", name.sym)) || super::by_name::has_method(&name.sym) {
                return Ok(None);
            }
            func.emit("global.get $undef");
            return Ok(Some(Ty::Undef));
        };
        if sig.this || self.method_decl(def, method).is_none_or(|f| f.body.is_none()) {
            return Ok(None);
        }
        let (ty, maker) = self.method_maker(def, method)?;
        func.emit(&format!("ref.null ${}\ncall {maker}", self.cname(def)));
        Ok(Some(ty))
    }

    /// The function that all instances of `c` have for method `name`.
    fn shared_method(&mut self, func: &mut Func, span: Span, c: usize, name: &str) -> R<Ty> {
        let owners = self.method_owners(c, name);
        let uses = |d: &(usize, usize)| self.method_decl(d.1, name).is_some_and(|f| uses_this(f));
        let not_given = self.functions.contains_key(&super::this::NOT_GIVEN) && owners.iter().any(uses);
        let simple = |d: &(usize, usize)| self.classes[d.1].methods.get(name).is_some_and(|(s, _)| !s.this) && self.method_decl(d.1, name).is_some_and(|f| f.body.is_some());
        let same = owners.windows(2).all(|w| self.classes[w[0].0].methods[name].0.params == self.classes[w[1].0].methods[name].0.params && self.classes[w[0].0].methods[name].0.ret == self.classes[w[1].0].methods[name].0.ret);
        if not_given || owners.is_empty() || !same || !owners.iter().all(simple) {
            return self.method_value(func, span, c, name);
        }
        let of = func.temp(Ty::Obj(c));
        func.emit(&format!("local.set {of}"));
        let makers = owners.iter().map(|(_, def)| self.method_maker(*def, name)).collect::<R<Vec<_>>>()?;
        let ty = if makers.iter().all(|m| m.0 == makers[0].0) { makers[0].0 } else { self.unknown() };
        let mut ends = 0;
        for (i, ((d, def), (made, code))) in owners.iter().zip(&makers).enumerate() {
            let class = self.cname(*d);
            if i + 1 < owners.len() {
                func.emit(&format!("local.get {of}\nref.test (ref ${class})\nif (result {})", self.wt(ty)));
                ends += 1;
            }
            func.emit(&format!("local.get {of}\nref.cast (ref null ${})\ncall {code}", self.cname(*def)));
            if *made != ty {
                self.coerce(func, span, ty, *made)?;
            }
            if i + 1 < owners.len() {
                func.emit("else");
            }
        }
        for _ in 0..ends {
            func.emit("end");
        }
        self.impure(func);
        Ok(ty)
    }

    /// The function that gives the one for method `name` of class `c`, given
    /// an instance.
    fn method_maker(&mut self, c: usize, name: &str) -> R<(Ty, String)> {
        let own = format!("$method_{}_{}", self.classes[c].name, super::names::inside(&name));
        let key = (c, name.to_string());
        if let Some(&(ty, _)) = self.method_objects.get(&key) {
            return Ok((ty, own));
        }
        // `C.prototype.m` is a value in the program, too (`class_values::methods`).
        let lifted = format!("{}%{}", super::names::inside(name), self.classes[c].name);
        if self.fns.contains_key(&*lifted) {
            let mut func = Func::new(&own, Kind::Plain, Ty::Void);
            func.scopes.push(HashMap::new());
            let unknown = self.unknown();
            let ty = self.expr(&mut func, &ident(&lifted, swc_common::DUMMY_SP))?;
            self.coerce(&mut func, swc_common::DUMMY_SP, unknown, ty)?;
            func.ret = unknown;
            let code = self.render("", &own[1..], &[("$o".to_string(), Ty::Obj(c))], &func);
            self.lifted.push(code);
            self.method_objects.insert(key, (unknown, self.lifted.len()));
            return Ok((unknown, own));
        }
        self.infer_method(c, name)?;
        let decl = self.method_decl(c, name).expect("it has a body");
        let mut func = Func::new(&own, Kind::Plain, Ty::Void);
        func.scopes.push(HashMap::new());
        func.emit("local.get $o");
        let before = std::mem::replace(&mut self.making_method, true);
        let ty = if uses_this(decl) {
            func.emit("drop");
            self.method_taking_this(&mut func, c, name, decl)
        } else {
            self.method_value(&mut func, decl.span, c, name)
        };
        self.making_method = before;
        let ty = ty?;
        func.ret = ty;
        func.code = format!("global.get $keep{own}\nref.is_null\nif\n{}\nglobal.set $keep{own}\nend\nglobal.get $keep{own}\n", func.code);
        let code = self.render("", &own[1..], &[("$o".to_string(), Ty::Obj(c))], &func);
        self.lifted.push(code);
        self.lifted.push(format!("(global $keep{own} (mut (ref null $CL)) (ref.null $CL))\n"));
        self.method_objects.insert(key, (ty, self.lifted.len()));
        Ok((ty, own))
    }

    /// `(...args) => m(__takeThis(), ...args)`, with `m` the method itself.
    fn method_taking_this(&mut self, func: &mut Func, c: usize, name: &str, decl: &'a ast::Function) -> R<Ty> {
        let sig = self.classes[c].methods[name].0.clone();
        let span = decl.span;
        let last = sig.params.len().saturating_sub(1);
        let mut params = Vec::new();
        let mut args = vec![arg(super::this::call("__takeThis", Vec::new(), span))];
        for i in 0..sig.params.len() {
            let p = ast::Ident::new_no_ctxt(format!("%p{i}").into(), span);
            let rest = (sig.rest && i == last).then_some(span);
            args.push(ast::ExprOrSpread { spread: rest, expr: Box::new(ast::Expr::Ident(p.clone())) });
            params.push(match rest {
                Some(_) => ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(p.into())), type_ann: None }),
                None => ast::Pat::Ident(p.into()),
            });
        }
        let callee = ident(&format!("{DIRECT}{c}:{name}"), span);
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() });
        let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(call)));
        let length = self.functions.get(&span.lo.0).map_or(sig.params.len(), |f| f.1);
        let shown = name.strip_suffix(super::own_methods::OWN).unwrap_or(name);
        self.functions.insert(span.lo.0, (shown.to_string(), length | super::this::TAKES));
        let hint = self.fn_type(sig);
        self.closure(func, &ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() }), Some(hint))
    }

    /// `%method:C:m(t, ...args)` and `%bound(x.m)`.
    pub(super) fn method_form(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let ast::Callee::Expr(f) = &c.callee else { return Ok(None) };
        let ast::Expr::Ident(f) = &**f else { return Ok(None) };
        if &*f.sym == BOUND {
            return self.bound_value(func, c).map(Some);
        }
        let Some((id, name)) = f.sym.strip_prefix(DIRECT).and_then(|r| r.split_once(':')) else { return Ok(None) };
        let d: usize = id.parse().expect("the number of a class");
        let sig = self.classes[d].methods[name].0.clone();
        let unknown = self.unknown();
        let got = self.expr(func, &c.args[0].expr)?;
        self.coerce(func, c.span, unknown, got)?;
        let t = func.temp(unknown);
        let class = self.cname(d);
        func.emit(&format!("local.tee {t}\nref.test (ref ${class})\ni32.eqz\nif\nlocal.get {t}"));
        let mut first = First(None);
        if let Some(decl) = self.method_decl(d, name) {
            decl.body.visit_with(&mut first);
        }
        let more = vec![arg(text(name, c.span)), arg(text(first.0.as_deref().unwrap_or(""), c.span))];
        let ty = self.library_call(func, c.span, "__otherThis", unknown, more, None)?;
        self.coerce(func, c.span, unknown, ty)?;
        func.emit(&format!("local.set {t}\nend\nlocal.get {t}\nref.cast (ref ${class})"));
        self.impure(func);
        let key = format!("{}.{}", self.classes[self.method_root(d, name)].name, name);
        self.args(func, c.span, &c.args[1..], &sig.params, sig.rest, key)?;
        func.emit(&format!("call $m_{}_{}", self.classes[d].name, super::names::inside(&name)));
        Ok(Some(sig.ret))
    }

    fn bound_value(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let f = super::strip(&c.args[0].expr);
        let ast::Expr::Member(m) = f else { return self.expr(func, f) };
        let of = self.type_aside(func, &m.obj)?;
        if let (Ty::Obj(k), ast::MemberProp::Ident(p)) = (of, &m.prop) {
            if self.classes[k].methods.contains_key(&*p.sym) && !self.classes[k].methods.contains_key(&format!("{}{}", p.sym, super::own_methods::OWN)) {
                self.expr(func, &m.obj)?;
                let ty = self.method_value(func, m.span, k, &p.sym)?;
                let unknown = self.unknown();
                self.coerce(func, c.span, unknown, ty)?;
                return Ok(unknown);
            }
        }
        let none = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: Vec::new() });
        self.expr(func, &super::this::call("__bindThis", vec![f.clone(), (*m.obj).clone(), none], c.span))
    }
}

fn uses_this(f: &ast::Function) -> bool {
    let mut used = Used::default();
    f.body.visit_with(&mut used);
    f.params.visit_with(&mut used);
    used.this
}
