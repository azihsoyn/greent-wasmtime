//! `unknown`, and what a value of it is when the program runs: functions
//! that tell a value's kind, name, and fields or elements. `console.log` of
//! objects is written with them in `library.ts`.
//!
//! `unknown` is a union of the primitive types and `Ty::Any`, which stands
//! for every object, array and function.

use std::fmt::Write as _;

use swc_ecma_ast as ast;

use super::{unions, Compiler, Func, R, Ty};

const ANY: &str = "(func $is_any (param $v anyref) (result i32) (i32.ge_u (call $v_kind (local.get $v)) (i32.const 6)))\n";

impl<'a> Compiler<'a> {
    pub(super) fn unknown(&self) -> Ty {
        self.union_of(vec![Ty::Null, Ty::Undef, Ty::Bool, Ty::Num, Ty::Str, Ty::Any])
    }

    /// Calls of the functions below, by the names `library.ts` has for them;
    /// `None` for anything else.
    pub(super) fn view_call(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str) -> R<Option<Ty>> {
        if name == "__isRecord" {
            // Whether it is a record as `JSON.parse` makes them.
            let unknown = self.unknown();
            let record = self.record(c.span, unknown)?;
            self.expr_hint(func, &c.args[0].expr, Some(unknown))?;
            self.test_any(func, &[record]);
            return Ok(Some(Ty::Bool));
        }
        let (f, ret) = match name {
            // 0 null, 1 undefined, 2 a boolean, 3 a number, 4 a string,
            // 5 a function, 6 an array or tuple, 7 any other object.
            "__kind" => ("$v_kind", Ty::Int),
            "__typeName" => ("$v_name", Ty::Str),
            "__size" => ("$v_size", Ty::Int),
            "__keyAt" => ("$v_key", Ty::Str),
            "__valueAt" => ("$v_value", self.unknown()),
            // Its own `toString()`, or null.
            "__ownText" => ("$v_text", self.union_of(vec![Ty::Str, Ty::Null])),
            // What its `toJSON()` gives, or itself.
            "__ownJson" => ("$v_json", self.unknown()),
            // The elements of a typed array or buffer, or itself.
            "__ownItems" => ("$v_items", self.unknown()),
            _ => return Ok(None),
        };
        self.impure(func);
        let unknown = self.unknown();
        let ty = self.expr_hint(func, &c.args[0].expr, Some(unknown))?;
        self.coerce(func, c.span, unknown, ty)?;
        if let Some(i) = c.args.get(1) {
            self.operand32(func, &i.expr)?;
        }
        self.views = true;
        func.emit(&format!("call {f}"));
        if ret == Ty::Int {
            func.emit("f64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        Ok(Some(ret))
    }

    /// `body(i)` for the class with number `i` that `$id` holds.
    fn by_number(out: &mut String, n: usize, id: &str, body: &mut dyn FnMut(usize) -> String) {
        out.push_str("(block $none\n");
        for i in (0..n).rev() {
            let _ = writeln!(out, "(block $n{i}");
        }
        let _ = write!(out, "(br_table");
        for i in 0..n {
            let _ = write!(out, " $n{i}");
        }
        let _ = writeln!(out, " $none {id})");
        for i in 0..n {
            let _ = writeln!(out, ")\n{}\n(br $none)", body(i));
        }
        out.push_str(")\n");
    }

    pub(super) fn view_funcs(&mut self) -> String {
        if !self.views {
            return String::new();
        }
        let mut out = String::from(ANY);
        let arrays: Vec<(usize, bool)> = (super::typed::STORES.len()..self.arrays.borrow().len()).map(|a| (a, self.grows(a))).collect();
        let of = |a: usize, grows: bool| if grows { format!("$V{a}") } else { format!("$A{a}") };
        // The class's number, of an object that is in `$v`.
        let mask = self.class_number().replace('\n', " ");
        let id = format!("local.get $v ref.cast (ref $O) struct.get $O 0{mask} local.set $id\n");
        let count = self.classes.len();

        out.push_str("(func $is_fn (param $v anyref) (result i32)\n");
        for f in 0..self.fn_types.borrow().len() {
            let _ = writeln!(out, "(if (ref.test (ref $FN{f}) (local.get $v)) (then (return (i32.const 1))))");
        }
        out.push_str("(i32.const 0))\n(func $v_kind (param $v anyref) (result i32)\n(local $id i32)\n");
        for (test, k) in [("ref.is_null", 0), ("ref.test (ref $Und)", 1), ("ref.test (ref i31)", 2), ("ref.test (ref $Num)", 3), ("ref.test (ref $S)", 4)] {
            let _ = writeln!(out, "(if ({test} (local.get $v)) (then (return (i32.const {k}))))");
        }
        out.push_str("(if (ref.test (ref $O) (local.get $v)) (then\n");
        out.push_str(&id);
        for c in (0..count).filter(|&c| self.is_tuple(c)) {
            let _ = writeln!(out, "(if (i32.eq (local.get $id) (i32.const {c})) (then (return (i32.const 6))))");
        }
        out.push_str("(return (i32.const 7))))\n(if (call $is_fn (local.get $v)) (then (return (i32.const 5))))\n(i32.const 6))\n");

        // The name of its class; "" for an object type.
        out.push_str("(func $v_name (param $v anyref) (result (ref null $S))\n(local $id i32)\n(if (ref.test (ref $O) (local.get $v)) (then\n");
        out.push_str(&id);
        let names: Vec<String> = self
            .classes
            .iter()
            .map(|c| if c.object.is_some() { String::new() } else { c.generic.as_ref().map_or(c.shown.clone(), |g| g.0.clone()) })
            .collect();
        let mut lits: Vec<usize> = names.iter().map(|n| self.lit_index(n.encode_utf16().collect())).collect();
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| format!("(return (call $lit{}))", lits[c]));
        let empty = self.lit_index(Vec::new());
        let _ = writeln!(out, "))\n(call $lit{empty}))");
        lits.clear();

        out.push_str("(func $v_size (param $v anyref) (result i32)\n(local $id i32)\n");
        for &(a, grows) in &arrays {
            let get = if grows { format!("struct.get $V{a} 1") } else { "array.len".into() };
            let t = of(a, grows);
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (return ({get} (ref.cast (ref {t}) (local.get $v))))))");
        }
        out.push_str("(if (ref.test (ref $O) (local.get $v)) (then\n");
        out.push_str(&id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| format!("(return (i32.const {}))", self.classes[c].fields.len()));
        out.push_str("))\n(i32.const 0))\n");

        // The name of field `i`; "" if it is not there (an optional one).
        out.push_str("(func $v_key (param $v anyref) (param $i i32) (result (ref null $S))\n(local $id i32)\n");
        out.push_str(&id);
        for c in 0..count {
            for i in 0..self.classes[c].fields.len() {
                let name = &self.classes[c].fields[i].0;
                let name = name.strip_prefix("get.").unwrap_or(name).encode_utf16().collect();
                lits.push(self.lit_index(name));
            }
        }
        let mut from = 0;
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let fields = &self.classes[c].fields;
            let mut inner = String::new();
            for (i, (name, ty)) in fields.iter().enumerate() {
                let _ = write!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then ");
                if name.starts_with('#') || name.starts_with("set.") {
                    let _ = writeln!(inner, "(return (call $lit{empty}))))");
                    continue;
                }
                if self.classes[c].object.is_some() && self.takes_undefined(*ty) && !self.required(c, name) {
                    let n = self.cname(c);
                    let _ = write!(inner, "(if (ref.test (ref $Und) (struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v)))) (then (return (call $lit{empty})))) ", i + 1);
                }
                let _ = writeln!(inner, "(return (call $lit{}))))", lits[from + i]);
            }
            from += fields.len();
            inner
        });
        let _ = writeln!(out, "(call $lit{empty}))");

        out.push_str("(func $v_value (param $v anyref) (param $i i32) (result anyref)\n(local $id i32)\n");
        for &(a, grows) in &arrays {
            let t = of(a, grows);
            let mut items = format!("(ref.cast (ref {t}) (local.get $v))");
            if grows {
                items = format!("(struct.get $V{a} 0 {items})");
            }
            let to = unions::to_union_code(self.elem(a)).replace('\n', " ");
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then {items} local.get $i array.get $A{a} {to} return))");
        }
        out.push_str(&id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let n = self.cname(c);
            let mut inner = String::new();
            for (i, (name, ty)) in self.classes[c].fields.iter().enumerate() {
                if let (true, Ty::Fn(f)) = (name.starts_with("get."), *ty) {
                    // What the getter of an object literal gives.
                    let get = format!("(struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v)))", i + 1);
                    let to = unions::to_union_code(self.sig_of(f).ret).replace('\n', " ");
                    let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then {get} (struct.get $FN{f} 0 {get}) (call_indirect $fns (type $FT{f})) {to} return))");
                    continue;
                }
                let to = unions::to_union_code(*ty).replace('\n', " ");
                let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v))) {to} return))", i + 1);
            }
            inner
        });
        out.push_str("(ref.null none))\n");

        out.push_str("(func $v_text (param $v anyref) (result anyref)\n(local $id i32)\n(if (ref.test (ref $O) (local.get $v)) (then\n");
        out.push_str(&id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| match self.classes[c].methods.get("toString") {
            Some((sig, d)) if sig.params.is_empty() && sig.ret == Ty::Str => {
                format!("(return (call $m_{}_toString (ref.cast (ref ${}) (local.get $v))))", self.classes[*d].name, self.cname(*d))
            }
            _ => String::new(),
        });
        out.push_str("))\n(ref.null none))\n");

        for (f, method) in [("$v_json", "toJSON"), ("$v_items", "__items")] {
            let of = |c: usize| self.classes[c].methods.get(method).filter(|(sig, _)| sig.params.is_empty() && sig.ret != Ty::Void);
            let _ = writeln!(out, "(func {f} (param $v anyref) (result anyref)\n(local $id i32)");
            if (0..count).any(|c| of(c).is_some()) {
                out.push_str("(if (ref.test (ref $O) (local.get $v)) (then\n");
                out.push_str(&id);
                Self::by_number(&mut out, count, "(local.get $id)", &mut |c| match of(c) {
                    Some((sig, d)) => {
                        let to = unions::to_union_code(sig.ret).replace('\n', " ");
                        format!("(return (call $m_{}_{method} (ref.cast (ref ${}) (local.get $v))) {to})", self.classes[*d].name, self.cname(*d))
                    }
                    None => String::new(),
                });
                out.push_str("))\n");
            }
            out.push_str("(local.get $v))\n");
        }
        out
    }
}
