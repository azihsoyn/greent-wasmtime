//! An `unknown` or `any` where another type is expected. A value of that type
//! is taken as it is. A record or an array of `unknown`s, such as
//! `JSON.parse` gives, becomes a new object or array of that type (and so do
//! a `Set` and a `Map` of `unknown`s), so
//! `const p: Point = JSON.parse(s)` works. Anything else traps.

use std::collections::HashMap;

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;

use super::records::{arg, ident, text};
use super::{Compiler, Func, Kind, Slot, R, Ty};

/// The parameter of the functions here, and the type argument they give.
const VALUE: &str = "%value";
const PART: &str = "%part";
/// The function that another one wraps.
const OTHER: &str = "%other";

fn bin(op: ast::BinaryOp, left: ast::Expr, right: ast::Expr) -> ast::Expr {
    ast::Expr::Bin(ast::BinExpr { span: DUMMY_SP, op, left: Box::new(left), right: Box::new(right) })
}

pub(super) fn call(name: &str, args: Vec<ast::Expr>) -> ast::CallExpr {
    ast::CallExpr {
        callee: ast::Callee::Expr(Box::new(ident(name, DUMMY_SP))),
        args: args.into_iter().map(arg).collect(),
        ..Default::default()
    }
}

impl<'a> Compiler<'a> {
    /// Whether a value of type `ty` can be any object.
    pub(super) fn is_unknown(&self, ty: Ty) -> bool {
        match ty {
            Ty::Any => true,
            Ty::Union(u) => self.members(u).contains(&Ty::Any),
            _ => false,
        }
    }

    /// Turns the `unknown` on the stack into a `want`.
    pub(super) fn take(&self, func: &mut Func, want: Ty) {
        match self.take_number(want) {
            Some(n) => func.emit(&format!("call $take_{n}")),
            None => self.from_union(func, if want == Ty::Int { Ty::Num } else { want }),
        }
    }

    /// The number of the function that takes a `want`, if it needs one.
    pub(super) fn take_number(&self, want: Ty) -> Option<usize> {
        let convert = match want {
            Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) => true,
            Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))),
            _ => false,
        };
        if !convert {
            return None;
        }
        let mut takes = self.takes.borrow_mut();
        Some(takes.iter().position(|t| *t == want).unwrap_or_else(|| {
            takes.push(want);
            takes.len() - 1
        }))
    }

    /// Whether this is a `Box<unknown>`, or an array of them, and the program
    /// also has a `Box<number>`: TypeScript takes it as one.
    fn other_instances(&self, ty: Ty) -> bool {
        match ty {
            Ty::Arr(k) if k >= super::typed::STORES.len() => self.other_instances(self.elem(k)),
            Ty::Obj(c) => {
                let any = self.classes[c].generic.as_ref().is_some_and(|(_, args)| args.iter().any(|t| self.is_unknown(*t)));
                any && self.has_siblings(c)
            }
            _ => false,
        }
    }

    /// Whether this is a `Box<number>` where a `Box<any>` is an `any` (`or_any`):
    /// one of those that the program makes may come here.
    fn may_be_any(&self, ty: Ty) -> bool {
        let Ty::Obj(c) = ty else { return false };
        let of = |o: usize| self.classes[o].generic.as_ref();
        (1..super::generics::ERASED).contains(&self.any_classes.0) && self.has_siblings(c)
            && (0..self.classes.len()).any(|o| of(o).is_some_and(|(n, args)| Some(n) == of(c).map(|g| &g.0) && args.iter().any(|t| self.is_unknown(*t))))
    }

    /// Whether the program has other instances of the generic class that `c`
    /// is one of.
    pub(super) fn has_siblings(&self, c: usize) -> bool {
        let class = &self.classes[c];
        let Some((g, _)) = &class.generic else { return false };
        let own = !self.in_javascript && class.object.is_none() && !g.starts_with("__") && !self.of_library(g);
        own && (0..self.classes.len()).any(|o| o != c && self.classes[o].generic.as_ref().is_some_and(|(n, _)| n == g))
    }

    /// The function `$take_<n>`.
    pub(super) fn take_func(&mut self, n: usize) -> R<String> {
        let ty = self.takes.borrow()[n];
        let unknown = self.unknown();
        let mut func = Func::new(&format!("take_{n}"), Kind::Plain, ty);
        func.scopes[0].insert(VALUE.into(), ("$p_v".into(), unknown, Slot::Param(0)));
        func.scopes.push(HashMap::new());
        let wants = if let Ty::Union(u) = ty { self.members(u) } else { vec![ty] };
        if wants.iter().any(|t| self.other_instances(*t) || self.may_be_any(*t)) {
            self.any_classes.2.set(true);
        }
        for t in wants {
            match t {
                Ty::Obj(c) => self.flow_unknown(c),
                Ty::Fn(f) => self.note_taken(f),
                _ => {}
            }
        }
        match ty {
            Ty::Union(u) => self.take_union(&mut func, u)?,
            _ => {
                // `null`, or one already.
                func.emit("local.get $p_v\nref.is_null\nif\nref.null none\nreturn\nend\nlocal.get $p_v");
                self.test_any(&mut func, &[ty]);
                func.emit("if\nlocal.get $p_v");
                self.from_union(&mut func, ty);
                func.emit("return\nend");
                self.build(&mut func, ty)?;
            }
        }
        Ok(self.render("", &format!("take_{n}"), &[("$p_v".into(), unknown)], &func))
    }

    /// A function of type `ty` that calls the function of another type.
    fn build_function(&mut self, func: &mut Func, ty: Ty, f: usize) -> R<()> {
        let sig = self.sig_of(f);
        self.views = true;
        func.emit("local.get $p_v\ncall $is_fn\ni32.eqz\nif\nunreachable\nend");
        // The function that is held gets the `this` as JavaScript passes it.
        let own = sig.this as usize;
        let names: Vec<String> = (0..sig.params.len()).map(|i| if i < own { "%this".into() } else { format!("%f{i}") }).collect();
        let mut params: Vec<ast::Pat> = names.iter().map(|n| ast::Pat::Ident(ast::Ident::new_no_ctxt(n.as_str().into(), DUMMY_SP).into())).collect();
        let mut passed = call(OTHER, names.iter().skip(own).map(|n| ident(n, DUMMY_SP)).collect());
        if let (true, Some(p), Some(a)) = (sig.rest, params.pop(), passed.args.last_mut()) {
            params.push(ast::Pat::Rest(ast::RestPat { span: DUMMY_SP, dot3_token: DUMMY_SP, arg: Box::new(p), type_ann: None }));
            a.spread = Some(DUMMY_SP);
        } else {
            params = names.iter().map(|n| ast::Pat::Ident(ast::Ident::new_no_ctxt(n.as_str().into(), DUMMY_SP).into())).collect();
        }
        let mut body = ast::Expr::Call(passed);
        if own == 1 && self.takes_this() {
            let give = ast::Expr::Call(call("__giveThis", vec![ident(OTHER, DUMMY_SP), ident("%this", DUMMY_SP)]));
            body = ast::Expr::Seq(ast::SeqExpr { span: DUMMY_SP, exprs: vec![Box::new(give), Box::new(body)] });
        }
        let arrow = ast::ArrowExpr { params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() };
        // The closure captures it.
        func.captured.insert(OTHER.into());
        func.emit("local.get $p_v");
        let unknown = self.unknown();
        self.bind_local(func, OTHER, unknown);
        let before = self.fn_table.len();
        let got = self.expr_hint(func, &ast::Expr::Arrow(arrow), Some(ty))?;
        if self.fn_table.len() > before {
            self.given.insert(self.fn_table.len() - 1);
        }
        self.coerce(func, DUMMY_SP, ty, got)
    }

    /// A new value of type `ty`, from the record or array.
    fn build(&mut self, func: &mut Func, ty: Ty) -> R<()> {
        for (class, f) in [("Set", "__takeSet"), ("Map", "__takeMap")] {
            let parts = |t: Ty| match t {
                Ty::Obj(c) => self.classes[c].generic.as_ref().filter(|g| g.0 == class).map(|g| g.1.clone()),
                _ => None,
            };
            let Some(own) = parts(ty) else { continue };
            // One of `unknown`s, such as `new Set(x)` gives for an `any`.
            let unknown = self.unknown();
            let names: Vec<String> = (0..own.len()).map(|i| format!("{PART}{i}")).collect();
            let has = |c: usize| parts(Ty::Obj(c)).is_some_and(|p| p.iter().all(|t| *t == unknown));
            let Some(any) = (0..self.classes.len()).find(|c| has(*c)) else { break };
            if own.iter().all(|t| *t == unknown) {
                break;
            }
            func.emit(&format!("local.get $p_v\nref.test (ref ${})\ni32.eqz\nif\nunreachable\nend", self.cname(any)));
            let params = names.iter().map(|n| Box::new(super::library::type_named(n, DUMMY_SP))).collect();
            let type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: DUMMY_SP, params }));
            self.type_env.borrow_mut().push(names.into_iter().zip(own).collect());
            let r = self.call(func, &ast::CallExpr { type_args, ..call(f, vec![ident(VALUE, DUMMY_SP)]) });
            self.type_env.borrow_mut().pop();
            return r.map(drop);
        }
        if let Ty::Fn(f) = ty {
            return self.build_function(func, ty, f);
        }
        let promised = match ty {
            Ty::Obj(c) => self.classes[c].generic.as_ref().filter(|g| g.0 == "Promise" && !self.in_javascript).map(|g| g.1[0]),
            _ => None,
        };
        let iterable = self.iteration(ty).filter(|i| !i.0 && !self.in_javascript).map(|i| i.1);
        let (f, part) = match (ty, self.record_value(ty)) {
            // A promise of the same value as a `T`.
            _ if promised.is_some() => ("__takePromise", promised.expect("just looked at")),
            _ if self.async_item(ty).is_some() => ("__takeAsync", self.async_item(ty).expect("just looked at")),
            _ if iterable.is_some() => ("__takeIterable", iterable.expect("just looked at")),
            // The memory of a typed array is not made of anything else.
            (Ty::Arr(k), _) if k >= super::typed::STORES.len() => ("__takeArray", self.elem(k)),
            (_, Some(v)) => ("__takeRecord", v),
            (Ty::Obj(c), None) if self.classes[c].object.is_some() => return self.build_object(func, c),
            _ => {
                func.emit("unreachable");
                return Ok(());
            }
        };
        let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(PART.into(), DUMMY_SP));
        let part_type = Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span: DUMMY_SP, type_name: name, type_params: None }));
        let type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: DUMMY_SP, params: vec![part_type] }));
        self.type_env.borrow_mut().push(HashMap::from([(PART.to_string(), part)]));
        let r = self.call(func, &ast::CallExpr { type_args, ..call(f, vec![ident(VALUE, DUMMY_SP)]) });
        self.type_env.borrow_mut().pop();
        r.map(drop)
    }

    fn build_object(&mut self, func: &mut Func, c: usize) -> R<()> {
        self.spec.made.insert(self.classes[c].name.clone());
        // A tuple is made of an array, any other object type of an object.
        let kind = if self.is_tuple(c) { 6.0 } else { 7.0 };
        self.expr(func, &ast::Expr::Call(call("__kind", vec![ident(VALUE, DUMMY_SP)])))?;
        // A function with fields can also be one that was given them as an
        // `any`.
        let called = self.field(c, super::objects::CALL).is_some() || self.is_generic_fn(Ty::Obj(c));
        // A text or a number has none of the fields, which is fine if all of
        // them can be left out: `new Error(message, "x")`.
        let all_optional = !called && kind == 7.0 && !self.classes[c].fields.is_empty() && self.classes[c].fields.iter().all(|f| f.0 != super::grown::MORE && self.takes_undefined(f.1));
        if called {
            func.emit("drop");
        } else if all_optional {
            func.emit("f64.const 2\nf64.lt\nif\nunreachable\nend");
        } else {
            func.emit(&format!("f64.const {kind}\nf64.ne\nif\nunreachable\nend"));
        }
        // Those that the type does not name, for whoever reads the object as an
        // `any` again. The next compile has a place for them.
        let more = super::grown::MORE;
        self.given_extras(c);
        if self.is_in_unknown(c) {
            self.want_extras(c)?;
        }
        func.emit(&format!("i32.const {c}"));
        for (i, (name, ty)) in self.classes[c].fields.clone().into_iter().enumerate() {
            // For each way in which a generic function is called, too.
            if name == more {
                let names: String = self.classes[c].fields.iter().filter(|f| f.0 != more).map(|f| format!(",{}", f.0)).collect();
                let own = self.classes[c].fields.iter().filter(|f| f.0 != more);
                let always = if own.clone().any(|f| self.takes_undefined(f.1)) { 0 } else { own.count() };
                self.call(func, &call("__extras", vec![ident(VALUE, DUMMY_SP), text(&(names + ","), DUMMY_SP), super::library::number(always as f64, DUMMY_SP)]))?;
                continue;
            }
            if self.method_base(&name) == super::objects::CALL {
                func.emit("local.get $p_v\ncall $is_fn\nif (result eqref)\nlocal.get $p_v\nelse");
                self.views = true;
                self.call(func, &call("__property", vec![ident(VALUE, DUMMY_SP), text(&name, DUMMY_SP)]))?;
                func.emit("end");
            } else {
                self.call(func, &call("__property", vec![ident(VALUE, DUMMY_SP), text(&name, DUMMY_SP)]))?;
            }
            self.take(func, ty);
            if ty == Ty::Int {
                self.demote_field(c, i + 1);
                func.emit("i32.trunc_sat_f64_s");
            }
        }
        func.emit(&format!("struct.new ${}", self.cname(c)));
        Ok(())
    }

    fn take_union(&mut self, func: &mut Func, u: usize) -> R<()> {
        let members = self.members(u);
        if self.in_union(u, Ty::Null) {
            // The tests for objects do not take it.
            func.emit("local.get $p_v\nref.is_null\nif\nref.null none\nreturn\nend");
        }
        func.emit("local.get $p_v");
        self.test_any(func, &members);
        func.emit("if\nlocal.get $p_v\nreturn\nend");
        if let Some(t) = members.iter().copied().find(|t| matches!(t, Ty::Fn(_))) {
            self.views = true;
            func.emit("local.get $p_v\ncall $is_fn\nif");
            self.build(func, t)?;
            func.emit("return\nend");
        }
        let arrays = |t: &Ty| matches!(t, Ty::Arr(_)) || matches!(t, Ty::Obj(c) if self.is_tuple(*c));
        let objects = |t: &Ty| matches!(t, Ty::Obj(c) if self.classes[*c].object.is_some() && !self.is_tuple(*c)) || self.record_value(*t).is_some();
        let array = members.iter().copied().filter(|t| arrays(t)).collect::<Vec<Ty>>();
        let mut objects: Vec<Ty> = members.iter().copied().filter(|t| objects(t)).collect();
        // Records take any object, so they come last. An `{ a: number }` takes
        // an `{ a: number; b: string }` too, without its `b`, so types that ask
        // for more fields come first.
        objects.sort_by_key(|t| (self.record_value(*t).is_some(), std::cmp::Reverse(self.asks(*t))));
        if let Some(&first) = array.first() {
            // What a list of a class that extends `Array` holds, or the array itself.
            let lists = self.class_ids.contains_key(super::lists::LIST);
            let of = if lists { ast::Expr::Call(call("__ownItems", vec![ident(VALUE, DUMMY_SP)])) } else { ident(VALUE, DUMMY_SP) };
            self.expr(func, &ast::Expr::Call(call("__kind", vec![of])))?;
            func.emit("f64.const 6\nf64.eq\nif");
            // One of several types of arrays: that of the elements. One whose
            // elements cannot be told is taken if no other fits.
            let mut told: Vec<(Ty, ast::Expr)> = Vec::new();
            let mut last = None;
            if !self.in_javascript && array.len() > 1 {
                let mut sorted = array.clone();
                sorted.sort_by_key(|t| {
                    let of = if let Ty::Arr(k) = t { self.elem(*k) } else { *t };
                    (self.record_value(of).is_some(), std::cmp::Reverse(self.asks(of)))
                });
                for t in sorted {
                    match self.item_test(t) {
                        Some(test) => told.push((t, test)),
                        None => last = last.or(Some(t)),
                    }
                }
            }
            let last = last.or_else(|| told.pop().map(|t| t.0)).unwrap_or(first);
            for (t, test) in told {
                let params = vec![ast::Pat::Ident(ast::Ident::new_no_ctxt(VALUE.into(), DUMMY_SP).into())];
                let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(test)));
                let test = ast::Expr::Arrow(ast::ArrowExpr { params, body, ..Default::default() });
                self.expr(func, &ast::Expr::Call(call("__everyItem", vec![ident(VALUE, DUMMY_SP), test])))?;
                func.emit("if");
                self.build(func, t)?;
                func.emit("return\nend");
            }
            self.build(func, last)?;
            func.emit("return\nend");
        }
        // An array, a string or a `Set` for the `Iterable` of a union.
        let iterable = members.iter().copied().find(|t| !self.in_javascript && self.iteration(*t).is_some_and(|i| !i.0));
        if let Some(t) = iterable {
            self.expr(func, &ast::Expr::Call(call("__iterates", vec![ident(VALUE, DUMMY_SP)])))?;
            func.emit("if");
            self.build(func, t)?;
            func.emit("return\nend");
        }
        let Some(last) = objects.pop() else {
            func.emit("unreachable");
            return Ok(());
        };
        for t in objects {
            let Ty::Obj(c) = t else { unreachable!() };
            self.expr(func, &self.fits(c))?;
            func.emit("if");
            self.build(func, t)?;
            func.emit("return\nend");
        }
        self.build(func, last)
    }

    /// Whether the value can be an element of an array of type `t`; `None` if
    /// that cannot be told here.
    fn item_test(&self, t: Ty) -> Option<ast::Expr> {
        let Ty::Arr(k) = t else { return None };
        let is_kind = |n: f64| {
            let kind = ast::Expr::Call(call("__kind", vec![ident(VALUE, DUMMY_SP)]));
            bin(ast::BinaryOp::EqEqEq, kind, ast::Expr::Lit(ast::Lit::Num(ast::Number { span: DUMMY_SP, value: n, raw: None })))
        };
        let is_type = |name: &str| {
            let kind = ast::Expr::Unary(ast::UnaryExpr { span: DUMMY_SP, op: ast::UnaryOp::TypeOf, arg: Box::new(ident(VALUE, DUMMY_SP)) });
            bin(ast::BinaryOp::EqEqEq, kind, text(name, DUMMY_SP))
        };
        match self.elem(k) {
            Ty::Num | Ty::Int => Some(is_type("number")),
            Ty::Str => Some(is_type("string")),
            Ty::Bool => Some(is_type("boolean")),
            Ty::Arr(_) => Some(is_kind(6.0)),
            t if self.record_value(t).is_some() => Some(is_kind(7.0)),
            Ty::Obj(c) if self.classes[c].object.is_some() && !self.is_tuple(c) => Some(bin(ast::BinaryOp::LogicalAnd, is_kind(7.0), self.fits(c))),
            _ => None,
        }
    }

    /// How many fields an object must have to be a `t`, and how many it can.
    fn asks(&self, t: Ty) -> (usize, usize) {
        let Ty::Obj(c) = t else { return (0, 0) };
        let fields = &self.classes[c].fields;
        (fields.iter().filter(|f| !self.takes_undefined(f.1)).count(), fields.len())
    }

    /// Whether the object can be a value of object type `c`: it has the
    /// fields, and those with literal types hold one of the literals.
    fn fits(&self, c: usize) -> ast::Expr {
        let value = || ident(VALUE, DUMMY_SP);
        let mut out = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: DUMMY_SP, value: true }));
        for (name, ty) in &self.classes[c].fields {
            let test = match self.classes[c].literals.get(name) {
                Some(literals) => {
                    let equal = |l: &String| {
                        let lit = match (&l[..1], &l[1..]) {
                            ("n", n) => ast::Expr::Lit(ast::Lit::Num(ast::Number { span: DUMMY_SP, value: n.parse().unwrap_or(f64::NAN), raw: None })),
                            ("b", b) => ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: DUMMY_SP, value: b == "true" })),
                            (_, s) => text(s, DUMMY_SP),
                        };
                        let field = ast::Expr::Call(call("__property", vec![value(), text(name, DUMMY_SP)]));
                        bin(ast::BinaryOp::EqEqEq, field, lit)
                    };
                    literals.iter().map(equal).reduce(|a, b| bin(ast::BinaryOp::LogicalOr, a, b)).expect("not empty")
                }
                None if self.takes_undefined(*ty) => continue,
                None => ast::Expr::Call(call("__hasKey", vec![value(), text(name, DUMMY_SP)])),
            };
            out = bin(ast::BinaryOp::LogicalAnd, out, test);
        }
        out
    }
}
