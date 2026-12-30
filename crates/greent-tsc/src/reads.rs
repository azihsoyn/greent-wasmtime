//! `JSON.parse(s) as T`, and `const x: T = JSON.parse(s)`: functions that
//! read the text of a `T` and make it at once, where `takes.rs` makes it from
//! the records and arrays that the text gives.
//!
//! They only read what is as the type says. For anything else they throw, and
//! `__jsonAs` starts again the other way, so all errors come from there.

use std::collections::HashMap;

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;

use super::records::{arg, ident, text};
use super::{strip, Compiler, Func, Kind, Slot, R, Ty};

/// The parser that the functions here are given.
const PARSER: &str = "%parser";
const PART: &str = "%part";
/// More fields than bits for those that were there.
const MOST: usize = 32;

/// `%parser.name(...)`.
fn on_parser(name: &str, args: Vec<ast::Expr>) -> ast::Expr {
    let member = ast::MemberExpr {
        span: DUMMY_SP,
        obj: Box::new(ident(PARSER, DUMMY_SP)),
        prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), DUMMY_SP)),
    };
    ast::Expr::Call(ast::CallExpr {
        callee: ast::Callee::Expr(Box::new(ast::Expr::Member(member))),
        args: args.into_iter().map(arg).collect(),
        ..Default::default()
    })
}

impl<'a> Compiler<'a> {
    /// Whether a text of `ty` is read by a function of its own.
    pub(super) fn reads(&self, ty: Ty) -> bool {
        match ty {
            Ty::Arr(k) => k >= super::typed::STORES.len() && !self.is_unknown(self.elem(k)),
            Ty::Obj(c) => {
                let class = &self.classes[c];
                class.object.is_some() && !self.is_tuple(c) && self.record_value(ty).is_none() && class.fields.len() <= MOST
            }
            _ => false,
        }
    }

    /// `e` as a `want`, if it is a call of `JSON.parse` for a type that is read.
    pub(super) fn typed_json(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> R<Option<Ty>> {
        let ast::Expr::Call(c) = strip(e) else { return Ok(None) };
        let [a] = &c.args[..] else { return Ok(None) };
        if self.in_javascript || a.spread.is_some() || !super::is_member(&c.callee, "JSON", "parse") || func.binding("JSON").is_some() || !self.reads(want) {
            return Ok(None);
        }
        if self.type_aside(func, &a.expr)? != Ty::Str {
            return Ok(None);
        }
        self.read_as(func, want, (*a.expr).clone()).map(Some)
    }

    /// `JSON.parse(json) as T`
    pub(super) fn read_as(&mut self, func: &mut Func, ty: Ty, json: ast::Expr) -> R<Ty> {
        self.with_part(func, "__jsonAs", ty, vec![json])
    }

    /// `f<T>(args)`.
    fn with_part(&mut self, func: &mut Func, f: &str, part: Ty, args: Vec<ast::Expr>) -> R<Ty> {
        let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(PART.into(), DUMMY_SP));
        let part_type = Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span: DUMMY_SP, type_name: name, type_params: None }));
        let call = ast::CallExpr {
            callee: ast::Callee::Expr(Box::new(ident(f, DUMMY_SP))),
            args: args.into_iter().map(arg).collect(),
            type_args: Some(Box::new(ast::TsTypeParamInstantiation { span: DUMMY_SP, params: vec![part_type] })),
            ..Default::default()
        };
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        env.insert(PART.into(), part);
        self.type_env.borrow_mut().push(env);
        let r = self.call(func, &call);
        self.type_env.borrow_mut().pop();
        r
    }

    /// `__jsonRead(p) as T` of the library: the next value of `p`, a parser.
    pub(super) fn json_read(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> R<bool> {
        let ast::Expr::Call(c) = strip(e) else { return Ok(false) };
        let (ast::Callee::Expr(f), [p]) = (&c.callee, &c.args[..]) else { return Ok(false) };
        if !matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__jsonRead") {
            return Ok(false);
        }
        self.impure(func);
        func.scopes.push(HashMap::new());
        let ty = self.expr(func, &p.expr)?;
        self.bind_local(func, PARSER, ty);
        self.read(func, want)?;
        func.scopes.pop();
        Ok(true)
    }

    /// The next value of `%parser` as a `ty`.
    fn read(&mut self, func: &mut Func, ty: Ty) -> R<()> {
        let method = match ty {
            Ty::Num | Ty::Int | Ty::Opt => "aNumber",
            Ty::Str => "aString",
            Ty::Bool => "aBoolean",
            _ => {
                let mut reads = self.reads.borrow_mut();
                let n = reads.iter().position(|t| *t == ty).unwrap_or_else(|| {
                    reads.push(ty);
                    reads.len() - 1
                });
                drop(reads);
                self.expr(func, &ident(PARSER, DUMMY_SP))?;
                func.emit(&format!("call $read_{n}"));
                return Ok(());
            }
        };
        let got = self.expr(func, &on_parser(method, Vec::new()))?;
        self.coerce(func, DUMMY_SP, if ty == Ty::Int { Ty::Num } else { ty }, got)
    }

    /// The function `$read_<n>`.
    pub(super) fn read_func(&mut self, n: usize) -> R<String> {
        let ty = self.reads.borrow()[n];
        let parser = Ty::Obj(self.class_ids["__JsonParser"]);
        let mut func = Func::new(&format!("read_{n}"), Kind::Plain, ty);
        func.scopes[0].insert(PARSER.into(), ("$p_v".into(), parser, Slot::Param(0)));
        func.scopes.push(HashMap::new());
        let part = match ty {
            Ty::Union(u) => {
                let members = self.members(u);
                let large = |t: &&Ty| matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Any);
                match members.iter().filter(large).collect::<Vec<_>>()[..] {
                    [&t] if self.reads(t) => Some(t),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(t) = part {
            let first = if matches!(t, Ty::Arr(_)) { 91 } else { 123 };
            let got = self.expr(&mut func, &on_parser("next", Vec::new()))?;
            self.coerce(&mut func, DUMMY_SP, Ty::Num, got)?;
            func.emit(&format!("f64.const {first}\nf64.eq\nif"));
            self.read(&mut func, t)?;
            self.coerce(&mut func, DUMMY_SP, ty, t)?;
            func.emit("return\nend");
        }
        if self.reads(ty) {
            self.expr(&mut func, &on_parser("aNull", Vec::new()))?;
            func.emit("if\nref.null none\nreturn\nend");
        }
        match ty {
            Ty::Arr(k) if self.reads(ty) => {
                let elem = self.elem(k);
                self.with_part(&mut func, "__jsonArray", elem, vec![ident(PARSER, DUMMY_SP)])?;
            }
            Ty::Obj(c) if self.reads(ty) => self.read_object(&mut func, c)?,
            _ => {
                let got = self.expr(&mut func, &on_parser("value", Vec::new()))?;
                self.coerce(&mut func, DUMMY_SP, ty, got)?;
            }
        }
        Ok(self.render("", &format!("read_{n}"), &[("$p_v".into(), parser)], &func))
    }

    /// The names are tried in the order of the type, which is mostly that of
    /// the text. A name that the type does not have is left out.
    fn read_object(&mut self, func: &mut Func, c: usize) -> R<()> {
        self.spec.made.insert(self.classes[c].name.clone());
        self.given_extras(c);
        if self.is_in_unknown(c) {
            self.want_extras(c)?;
        }
        let table = self.field(c, super::grown::MORE).map(|(i, ty)| {
            func.emit(self.undefined_of(ty));
            self.bind_local(func, "%more", ty);
            (i, func.binding("%more").expect("just bound").0, ty)
        });
        let fields: Vec<(String, Ty)> = self.named(c).cloned().collect();
        let (seen, hit) = (func.temp(Ty::Bool), func.temp(Ty::Bool));
        let mut parts = Vec::new();
        self.expr(func, &on_parser("open", Vec::new()))?;
        func.emit("if\nblock $read_end\nloop $read_next");
        func.emit(&format!("i32.const 0\nlocal.set {hit}"));
        for (i, (name, ty)) in fields.iter().enumerate() {
            let held = if *ty == Ty::Int { Ty::Num } else { *ty };
            let part = func.temp(held);
            self.expr(func, &on_parser("isKey", vec![text(name, DUMMY_SP)]))?;
            func.emit("if");
            self.read(func, *ty)?;
            func.emit(&format!("local.set {part}\ni32.const 1\nlocal.set {hit}\nlocal.get {seen}\ni32.const {}\ni32.or\nlocal.set {seen}", (1u32 << i) as i32));
            self.expr(func, &on_parser("another", Vec::new()))?;
            func.emit("i32.eqz\nbr_if $read_end\nend");
            parts.push(part);
        }
        func.emit(&format!("local.get {hit}\ni32.eqz\nif"));
        if let Some((_, x, ty)) = &table {
            let got = self.expr(func, &on_parser("skipInto", vec![ident("%more", DUMMY_SP)]))?;
            self.coerce(func, DUMMY_SP, *ty, got)?;
            func.emit(&format!("local.set {x}"));
        } else {
            self.effect(func, &on_parser("skip", Vec::new()))?;
        }
        self.expr(func, &on_parser("another", Vec::new()))?;
        func.emit("i32.eqz\nbr_if $read_end\nend\nbr $read_next\nend\nend\nend");
        let all = ((1u64 << fields.len()) - 1) as u32 as i32;
        func.emit(&format!("local.get {seen}\ni32.const {all}\ni32.ne\nif"));
        for (i, ((_, ty), part)) in fields.iter().zip(&parts).enumerate() {
            func.emit(&format!("local.get {seen}\ni32.const {}\ni32.and\ni32.eqz\nif", (1u32 << i) as i32));
            if self.takes_undefined(*ty) {
                func.emit(&format!("{}\nlocal.set {part}", self.undefined_of(*ty)));
            } else {
                self.effect(func, &on_parser("wrong", Vec::new()))?;
            }
            func.emit("end");
        }
        func.emit(&format!("end\ni32.const {c}"));
        let mut parts = fields.iter().zip(&parts);
        for i in 1..=self.classes[c].fields.len() {
            if let Some((_, x, _)) = table.as_ref().filter(|t| t.0 == i) {
                func.emit(&format!("local.get {x}"));
                continue;
            }
            let ((_, ty), part) = parts.next().expect("one for each other field");
            func.emit(&format!("local.get {part}"));
            if *ty == Ty::Int {
                self.demote_field(c, i);
                func.emit("i32.trunc_sat_f64_s");
            }
        }
        func.emit(&format!("struct.new ${}", self.cname(c)));
        Ok(())
    }
}
