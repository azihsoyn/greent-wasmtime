//! What an object has besides the properties that its type names:
//!
//! ```ts
//! const s: State = JSON.parse(text);
//! const { token, ...rest } = s;
//! console.log(JSON.stringify({ ...rest, at: 1 }));
//! ```
//!
//! The text can have more than a `State`. An object keeps that in a table, the
//! hidden field `grown::MORE`, if its type can be seen as an `any`, as by
//! `JSON.stringify`, or is spread into one that can. `Spec::extras` has the
//! types whose objects can be given more: those that are made from an `any`
//! or read from JSON, and what these are spread into.

use std::collections::{HashMap, HashSet};

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;

use super::grown::MORE;
use super::records::{ident, text};
use super::takes::call;
use super::{Compiler, Func, R, Ty};

impl Compiler<'_> {
    /// Whether objects of type `c` can have such a table.
    fn has_extras(&self, c: usize) -> bool {
        let of = &self.classes[c];
        let called = || self.field(c, super::objects::CALL).is_some() || self.is_generic_fn(Ty::Obj(c));
        !self.in_javascript && of.object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none() && self.decls.contains_key("__extras") && !self.of_library(&of.name) && !called()
    }

    /// Notes that an object of type `c` may be given more than its type names.
    pub(super) fn given_extras(&mut self, c: usize) {
        if self.has_extras(c) && !self.spec.extras.contains(&self.classes[c].name) {
            self.spec.extras.insert(self.classes[c].name.clone());
        }
    }

    pub(super) fn may_have_extras(&self, c: usize) -> bool {
        self.field(c, MORE).is_some() || self.spec.extras.contains(&self.classes[c].name)
    }

    /// Gives the objects of type `c` a table, in the next compile.
    pub(super) fn want_extras(&mut self, c: usize) -> R<()> {
        if self.has_extras(c) && self.field(c, MORE).is_none() {
            let table = self.record(DUMMY_SP, self.unknown())?;
            let key = self.ty_key(self.optional(table));
            self.spec.more_fields.entry(self.classes[c].name.clone()).or_default().insert(MORE.into(), key);
        }
        Ok(())
    }

    /// For a `from` that is spread into a `to`: the table of `to`, if both
    /// have one now.
    pub(super) fn keep_extras(&mut self, from: usize, to: usize) -> R<Option<(usize, Ty)>> {
        if !self.may_have_extras(from) || !self.has_extras(to) {
            return Ok(None);
        }
        self.given_extras(to);
        if self.field(to, MORE).is_none() && !self.is_in_unknown(to) {
            return Ok(None);
        }
        self.want_extras(from)?;
        self.want_extras(to)?;
        Ok(self.field(to, MORE).filter(|_| self.field(from, MORE).is_some()))
    }

    /// The fields of a new object of type `to` that the type of the `from` in
    /// the local `obj` does not have, but the object may:
    /// `{ limit: 1, ...options }`.
    pub(super) fn spread_hidden(&mut self, func: &mut Func, to: usize, (from, obj): (usize, &str), values: &mut [Option<String>], over: &HashSet<String>, methods: &[(usize, ast::Expr)]) -> R<()> {
        for (name, _) in self.classes[to].fields.clone() {
            let other = name == MORE || name.contains(['.', '#', '%', '@']) || over.contains(&name) || self.field(from, &name).is_some();
            let Some((idx, ty)) = self.field(to, &name).filter(|_| !other) else { continue };
            let old = match &values[idx] {
                Some(old) => format!("local.get {old}"),
                None if self.takes_undefined(ty) && !methods.iter().any(|m| m.0 == idx) => self.undefined_of(ty).to_string(),
                None => continue,
            };
            let table = self.read_table(func, from, obj);
            func.scopes.push(HashMap::new());
            self.bind_local(func, "%table", table);
            let got = self.call(func, &call("__tableGet", vec![ident("%table", DUMMY_SP), text(&name, DUMMY_SP)]));
            func.scopes.pop();
            let unknown = self.unknown();
            self.coerce(func, DUMMY_SP, unknown, got?)?;
            let (value, x) = (func.temp(unknown), func.temp(ty));
            func.emit(&format!("local.set {value}\n{old}\nlocal.set {x}\nlocal.get {value}\nref.is_null\nif (result i32)\ni32.const 0\nelse\nlocal.get {value}\nref.test (ref $Und)\nend\ni32.eqz\nif\nlocal.get {value}"));
            self.take(func, ty);
            if ty == Ty::Int {
                // It may be no integer: the next compile has a number here.
                self.demote_field(to, idx);
                func.emit("i32.trunc_sat_f64_s");
            }
            func.emit(&format!("local.set {x}\nend"));
            values[idx] = Some(x);
        }
        Ok(())
    }

    /// The table of the `from` in the local `obj`.
    fn read_table(&mut self, func: &mut Func, from: usize, obj: &str) -> Ty {
        let (idx, ty) = self.field(from, MORE).expect("`keep_extras` said so");
        func.emit(&format!("local.get {obj}"));
        // The object can be of another type, with a table or without.
        if self.open(from) {
            self.views = true;
            func.emit("call $v_table");
            self.from_union(func, ty);
        } else {
            func.emit(&self.get_field(from, idx));
        }
        ty
    }

    /// The table of a new object of type `to`, which had `old`, with what the
    /// `from` in the local `obj` has in its own. Gives the local with it.
    pub(super) fn spread_extras(&mut self, func: &mut Func, to: usize, (from, obj): (usize, &str), old: Option<String>) -> R<String> {
        func.scopes.push(HashMap::new());
        let ty = self.read_table(func, from, obj);
        self.bind_local(func, "%table", ty);
        match old {
            Some(old) => func.emit(&format!("local.get {old}")),
            None => func.emit(self.undefined_of(ty)),
        }
        self.bind_local(func, "%old", ty);
        let names: String = self.named(to).map(|f| format!(",{}", f.0)).collect();
        let got = self.call(func, &call("__spreadExtras", vec![ident("%old", DUMMY_SP), ident("%table", DUMMY_SP), text(&(names + ","), DUMMY_SP)]));
        func.scopes.pop();
        self.coerce(func, DUMMY_SP, ty, got?)?;
        let out = func.temp(ty);
        func.emit(&format!("local.set {out}"));
        Ok(out)
    }
}
