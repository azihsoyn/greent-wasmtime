//! Typed arrays: `Uint8Array` and the like, one class for each, made from
//! `typed_array.ts`. The elements are in a WebAssembly array of i8, i16, i32
//! or f64, which an `ArrayBuffer` can hold too, and `a[i]` reads and writes
//! it in place. Only a view of a buffer with elements of another size calls
//! a method (`__get`, `__put`).

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::records::Missing;
use super::{bit_op, bitwise, strip, Compiler, Func, Slot, Ty, R};

/// The WebAssembly arrays that only the library uses, as the first of
/// `Compiler::arrays`: name, storage type, and `ArrayBuffer`'s field.
pub(super) const STORES: [(&str, &str, &str); 4] = [("__I8", "i8", "b1"), ("__I16", "", "b2"), ("__I32", "i32", "b4"), ("__F64", "f64", "b8")];

/// The WebAssembly type of array type `k`. `__I16` is that of the characters
/// of strings.
pub(super) fn array_name(k: usize) -> String {
    if k == 1 { "$U".into() } else { format!("$A{k}") }
}

/// A class: its store, and what follows a read and goes before a write of it.
struct Kind {
    name: &'static str,
    store: usize,
    read: &'static str,
    write: &'static str,
}

const fn kind(name: &'static str, store: usize, read: &'static str, write: &'static str) -> Kind {
    Kind { name, store, read, write }
}

const KINDS: [Kind; 9] = [
    kind("Int8Array", 0, "array.get_s $A0", ""),
    kind("Uint8Array", 0, "array.get_u $A0", ""),
    kind("Uint8ClampedArray", 0, "array.get_u $A0", ""),
    kind("Int16Array", 1, "array.get_s $U", ""),
    kind("Uint16Array", 1, "array.get_u $U", ""),
    kind("Int32Array", 2, "array.get $A2", ""),
    kind("Uint32Array", 2, "array.get $A2\nf64.convert_i32_u", ""),
    kind("Float32Array", 2, "array.get $A2\nf32.reinterpret_i32\nf64.promote_f32", "f32.demote_f64\ni32.reinterpret_f32"),
    kind("Float64Array", 3, "array.get $A3", ""),
];

pub(super) fn element_size(class: &str) -> Option<f64> {
    KINDS.iter().find(|k| k.name == class).map(|k| f64::from(1 << k.store)).or(super::big_typed::NAMES.contains(&class).then_some(8.0))
}

/// The names of the classes.
pub(super) fn names() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|k| k.name).chain(["Buffer"]).chain(super::big_typed::NAMES)
}

/// Whether they are names of `buffer.ts`.
pub(super) fn buffers(wanted: &std::collections::HashSet<String>) -> bool {
    ["Buffer", "atob", "btoa"].iter().any(|n| wanted.contains(*n))
}

/// The class for which the functions of `Atomics` have a faster way.
pub(super) const WORDS: &str = "Int32Array";

/// Whether they are names of a program that uses `Atomics`.
pub(super) fn atomics(wanted: &std::collections::HashSet<String>) -> bool {
    wanted.iter().any(|n| n == "Atomics" || n.starts_with("__Atomics_"))
}

/// Whether nothing in such a program makes a buffer with elements of another
/// size than 4 bytes, or a view of one.
pub(super) fn only_words(wanted: &std::collections::HashSet<String>, properties: &std::collections::HashSet<String>) -> bool {
    let mut others = names().filter(|n| *n != WORDS).chain(["DataView", "TextEncoder"]);
    !others.any(|n| wanted.contains(n)) && !["buffer", "slice"].iter().any(|p| properties.contains(*p)) && !buffers(wanted)
}

/// The names of properties in some code, and whether there are others.
#[derive(Default)]
struct Members(std::collections::HashSet<String>, bool);

impl Visit for Members {
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.0.insert(i.sym.to_string());
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.0.insert(s.value.to_string_lossy().into_owned());
    }
    // `{ from }` in a pattern.
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.insert(p.key.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // `x[name](...)`, which can be any method.
        if let ast::Callee::Expr(e) = &c.callee {
            self.1 |= matches!(strip(e), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(k), .. }) if !matches!(strip(&k.expr), ast::Expr::Lit(_)));
        }
        c.visit_children_with(self);
    }
}

/// Leaves only the methods of `class` that `body` can call: `Buffer` has
/// many, and few programs use more than some.
pub(super) fn only_called(class: &mut ast::Class, body: &[ast::ModuleItem]) {
    let mut named = Members::default();
    body.iter().for_each(|i| i.visit_with(&mut named));
    if named.1 {
        return;
    }
    // What the language calls, and the functions next to the class.
    named.0.extend(["toString", "__part"].map(String::from));
    if named.0.contains("stringify") {
        named.0.insert("toJSON".into());
    }
    let name = |m: &ast::ClassMember| match m {
        ast::ClassMember::Method(ast::ClassMethod { key: ast::PropName::Ident(k), .. }) => Some(k.sym.to_string()),
        _ => None,
    };
    // What a method that is left calls is left too.
    let mut left = std::mem::take(&mut class.body);
    loop {
        let (used, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|m| name(m).is_none_or(|n| named.0.contains(&n)));
        left = rest;
        if used.is_empty() {
            break;
        }
        used.iter().for_each(|m| m.visit_with(&mut named));
        class.body.extend(used);
    }
}

/// The classes that a program with the names `wanted` uses.
pub(super) fn library(wanted: &std::collections::HashSet<String>) -> String {
    let text = ["TextEncoder", "TextDecoder"].iter().any(|n| wanted.contains(*n)) || buffers(wanted);
    let atomics = atomics(wanted);
    let mut out = String::new();
    for k in KINDS.iter().filter(|k| wanted.contains(k.name) || (atomics && k.name == WORDS) || (text && k.name == "Uint8Array")) {
        let bytes = 1 << k.store;
        let bits = format!("b.bits(p, {bytes})");
        let load = |bits: String| match k.name {
            "Int8Array" => format!("({bits} << 24) >> 24"),
            "Int16Array" => format!("({bits} << 16) >> 16"),
            "Uint32Array" => format!("{bits} >>> 0"),
            "Float32Array" => format!("__f32({bits})"),
            "Float64Array" => "__fromBits(b.word((p >> 2) + 1), b.word(p >> 2))".into(),
            _ => bits,
        };
        let atomic = if atomics && !matches!(k.name, "Uint8ClampedArray" | "Float32Array" | "Float64Array") {
            format!("  __whole(): number {{ return {bytes}; }}\n  __as(v: number): number {{ return {}; }}\n", load("v".into()))
        } else {
            String::new()
        };
        let save = match k.name {
            "Uint8ClampedArray" => format!("b.setBits(p, {bytes}, __clamp(v))"),
            "Float32Array" => format!("b.setBits(p, {bytes}, __f32bits(v))"),
            "Float64Array" => "b.setWord(p >> 2, __lo(v)); b.setWord((p >> 2) + 1, __hi(v))".into(),
            _ => format!("b.setBits(p, {bytes}, v | 0)"),
        };
        let (store, _, part) = STORES[k.store];
        out += &include_str!("typed_array.ts")
            .replace("$Name", k.name)
            .replace("$Bytes", &bytes.to_string())
            .replace("$Kind", &bytes.to_string())
            .replace("$Round", &(8 / bytes - 1).to_string())
            .replace("$Store", store)
            .replace("$Part", part)
            .replace("$Load", &load(bits))
            .replace("$Atomic", &atomic)
            .replace("$Save", &save);
    }
    out
}

/// An element: locals with the typed array and the index.
pub(super) struct Element {
    kind: usize,
    class: usize,
    of: String,
    index: String,
    /// The variable that holds the typed array and is never assigned: what
    /// `typed_mark` reads of it is in locals.
    var: Option<String>,
}

const MARK: &str = "(;typed ";

impl<'a> Compiler<'a> {
    /// Which of `KINDS` the class `ty` is.
    pub(super) fn typed_kind(&self, ty: Ty) -> Option<(usize, usize)> {
        let Ty::Obj(c) = ty else { return None };
        let mut parent = self.classes[c].parent?;
        // A class that extends one, such as `Buffer`, has the same elements.
        let mut of = c;
        while self.classes[parent].name != "__Typed" {
            of = parent;
            parent = self.classes[parent].parent?;
        }
        KINDS.iter().position(|k| k.name == self.classes[of].name).map(|k| (k, c))
    }

    pub(super) fn is_typed(&self, ty: Ty) -> bool {
        self.typed_kind(ty).is_some()
    }

    /// Whether it is a typed array of numbers or of BigInts.
    pub(super) fn has_elements(&self, ty: Ty) -> bool {
        self.is_typed(ty) || self.is_big_typed(ty)
    }

    pub(super) fn typed_item(&self, ty: Ty) -> Option<Ty> {
        self.typed_kind(ty).map(|(k, _)| Self::item(k))
    }

    fn item(kind: usize) -> Ty {
        if kind >= 6 { Ty::Num } else { Ty::Int }
    }

    /// A field that holds an int32.
    fn typed_field(&self, c: usize, name: &str) -> String {
        let (i, ty) = self.field(c, name).expect("a field of the library's");
        let get = self.get_field(c, i);
        if ty == Ty::Num { format!("{get}\ni32.trunc_sat_f64_u") } else { get }
    }

    /// The element `index` of the typed array on the stack, of type `ty`.
    pub(super) fn typed_element(&mut self, func: &mut Func, ty: Ty, of: &ast::Expr, index: &ast::Expr) -> R<Element> {
        let var = self.typed_var(func, of);
        let (kind, class) = self.typed_kind(ty).expect("checked by the caller");
        let of = func.temp(ty);
        func.emit(&format!("local.set {of}"));
        if self.loose_arrays(func) {
            // Any key: what is no index is past the end.
            if let Some((index, _)) = self.element_index(func, index)? {
                return Ok(Element { kind, class, of, index, var });
            }
            let unknown = self.unknown();
            let got = self.expr(func, index)?;
            self.coerce(func, index.span(), unknown, got)?;
            let key = self.library_call(func, index.span(), "__elementKey", unknown, Vec::new(), None)?;
            self.int32(func, index.span(), key)?;
        } else {
            self.index(func, index)?;
        }
        let index = func.temp(Ty::Int);
        func.emit(&format!("local.set {index}"));
        Ok(Element { kind, class, of, index, var })
    }

    /// The local that `e` names, if it is never assigned; from here on, its
    /// `data`, `start` and `direct`, which never change, are in locals.
    fn typed_var(&self, func: &mut Func, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Ident(i) = strip(e) else { return None };
        let (var, ty, Slot::Local | Slot::Param(_)) = func.local(&i.sym)? else { return None };
        let (kind, _) = self.typed_kind(ty)?;
        if func.resume.is_some() || self.spec.assigned.contains(&(func.name.clone(), var.clone())) {
            return None;
        }
        let data = format!("{var}.data");
        if !func.raw_locals.iter().any(|(l, _)| *l == data) {
            func.raw_locals.push((data, format!("(ref null {})", array_name(KINDS[kind].store))));
            for f in ["start", "direct"] {
                func.raw_locals.push((format!("{var}.{f}"), "i32".into()));
            }
        }
        Some(var)
    }

    /// Where the variable `var` has just got its value: a comment, which
    /// `typed_marks` turns into code if elements of it are used.
    pub(super) fn typed_mark(&self, func: &mut Func, var: &str, ty: Ty) {
        if self.is_typed(ty) {
            func.emit(&format!("{MARK}{} {var};)", self.typed_kind(ty).expect("just checked").1));
        }
    }

    pub(super) fn typed_marks(&self, func: &Func) -> String {
        let mut out = String::with_capacity(func.code.len());
        for line in func.code.split_inclusive('\n') {
            let Some(mark) = line.strip_prefix(MARK) else {
                out.push_str(line);
                continue;
            };
            let (class, var) = mark.trim_end().trim_end_matches(";)").split_once(' ').expect("as `typed_mark` writes it");
            let class = class.parse().expect("a number");
            if !func.raw_locals.iter().any(|(l, _)| l.strip_suffix(".data") == Some(var)) {
                continue;
            }
            out.push_str(&format!("local.get {var}\nref.is_null\ni32.eqz\nif\n"));
            for f in ["data", "start", "direct"] {
                out.push_str(&format!("local.get {var}\n{}\nlocal.set {var}.{f}\n", self.typed_field(class, f)));
            }
            out.push_str("end\n");
        }
        out
    }

    /// The same for `for...of`, which has the locals.
    pub(super) fn typed_at(&self, ty: Ty, of: &str, index: &str) -> Element {
        let (kind, class) = self.typed_kind(ty).expect("checked by the caller");
        Element { kind, class, of: of.into(), index: index.into(), var: None }
    }

    /// The class of each kind, and the code for the array of its elements and
    /// the place in it of element `at` of `v`, a value of any type. It is only
    /// for an `at` that `direct` allows, which the other code asks.
    fn typed_of_any(&self, v: &str, at: &str) -> Vec<(usize, String, String, String)> {
        let of = |c: usize| {
            let (kind, _) = self.typed_kind(Ty::Obj(c))?;
            let k = &self.classes[c];
            (k.name == KINDS[kind].name && self.field(c, "direct").is_some()).then(|| {
                let n = self.cname(c);
                let v = format!("local.get {v}\nref.cast (ref ${n})\n");
                let place = format!("{v}{}\n{v}{}\nlocal.get {at}\ni32.add\n", self.typed_field(c, "data"), self.typed_field(c, "start"));
                (kind, n, format!("local.get {at}\n{v}{}\ni32.lt_u\n", self.typed_field(c, "direct")), place)
            })
        };
        (0..self.classes.len()).filter_map(of).collect()
    }

    /// Part of `$v_at`: an element of a typed array `v` as an unknown value.
    pub(super) fn typed_read_any(&self, v: &str, at: &str) -> String {
        let mut out = String::new();
        for (kind, n, direct, place) in self.typed_of_any(v, at) {
            let number = if Self::item(kind) == Ty::Int { "\nf64.convert_i32_s" } else { "" };
            out += &format!("local.get {v}\nref.test (ref ${n})\nif\n{direct}if\n{place}{}{number}\nstruct.new $Num\ni32.const 1\nreturn\nend\nend\n", KINDS[kind].read);
        }
        out
    }

    /// The start of a store in element `$p_a0` of any value `$p_x`: that of a
    /// number in a typed array.
    pub(super) fn typed_store_any(&mut self, func: &mut Func) {
        let (x, i) = (func.temp(Ty::Num), func.temp(Ty::Int));
        let all = self.typed_of_any("$p_x", &i);
        if all.is_empty() {
            return;
        }
        func.emit("block $slow\nlocal.get $p_a0\nref.test (ref $Num)\nlocal.get $p_a1\nref.test (ref $Num)\ni32.and\ni32.eqz\nbr_if $slow");
        func.emit(&format!("local.get $p_a0\nref.cast (ref $Num)\nstruct.get $Num 0\nlocal.tee {x}\ni32.trunc_sat_f64_s\nlocal.tee {i}\nf64.convert_i32_s\nlocal.get {x}\nf64.ne\nbr_if $slow"));
        func.emit(&format!("local.get $p_a1\nref.cast (ref $Num)\nstruct.get $Num 0\nlocal.set {x}"));
        for (kind, n, direct, place) in all {
            func.emit(&format!("local.get $p_x\nref.test (ref ${n})\nif\n{direct}i32.eqz\nbr_if $slow"));
            let k = &KINDS[kind];
            let value = if kind >= 7 {
                format!("local.get {x}\n{}", k.write)
            } else {
                // Numbers that an i64 holds keep their lowest bits.
                let most = if k.name == "Uint8ClampedArray" { format!("local.get {x}\ni32.trunc_sat_f64_u\nf64.convert_i32_u\nlocal.get {x}\nf64.eq\nlocal.get {x}\nf64.const 255\nf64.le\ni32.and") } else { format!("local.get {x}\nf64.abs\nf64.const 9007199254740992\nf64.lt") };
                func.emit(&format!("{most}\ni32.eqz\nbr_if $slow"));
                format!("local.get {x}\ni64.trunc_sat_f64_s\ni32.wrap_i64")
            };
            func.emit(&format!("{place}{value}\narray.set {}\nglobal.get $undef\nreturn\nend", array_name(k.store)));
        }
        func.emit("end");
    }

    /// Whether the index is below the length.
    pub(super) fn typed_inside(&self, e: &Element) -> String {
        format!("local.get {}\nlocal.get {}\n{}\ni32.lt_u\n", e.index, e.of, self.typed_field(e.class, "length"))
    }

    /// The array and the index in it.
    fn typed_place(&self, e: &Element) -> String {
        let (of, i) = (&e.of, &e.index);
        if let Some(v) = &e.var {
            return format!("local.get {v}.data\nlocal.get {v}.start\nlocal.get {i}\ni32.add");
        }
        let (data, start) = (self.typed_field(e.class, "data"), self.typed_field(e.class, "start"));
        format!("local.get {of}\n{data}\nlocal.get {of}\n{start}\nlocal.get {i}\ni32.add")
    }

    fn typed_direct(&self, e: &Element) -> String {
        if let Some(v) = &e.var {
            return format!("local.get {}\nlocal.get {v}.direct\ni32.lt_u", e.index);
        }
        format!("local.get {}\nlocal.get {}\n{}\ni32.lt_u", e.index, e.of, self.typed_field(e.class, "direct"))
    }

    pub(super) fn typed_get(&mut self, func: &mut Func, span: Span, e: &Element, missing: Missing) -> R<Ty> {
        let ty = Self::item(e.kind);
        let inside = self.typed_inside(e);
        let or = match missing {
            Missing::Trap | Missing::Key | Missing::True | Missing::NaN | Missing::Mark | Missing::Lost => {
                self.typed_read(func, span, e, true)?;
                return Ok(ty);
            }
            Missing::Undefined => self.optional(ty),
            Missing::Flag => {
                func.present = Some(inside.clone());
                ty
            }
            Missing::False => ty,
        };
        func.emit(&format!("{inside}if (result {})", self.wt(or)));
        self.typed_read(func, span, e, false)?;
        if or == ty {
            func.emit(&format!("else\n{}\nend", self.zero(ty)));
        } else {
            self.to_union(func, ty);
            func.emit("else\nglobal.get $undef\nend");
        }
        Ok(or)
    }

    /// `a[i]` in JavaScript, with the typed array on the stack: a number, or
    /// `undefined` past the end. `None` if `i` is not a number, with the
    /// typed array still there.
    pub(super) fn typed_opt(&mut self, func: &mut Func, span: Span, ty: Ty, of: &ast::Expr, index: &ast::Expr) -> R<Option<Ty>> {
        let var = self.typed_var(func, of);
        let (kind, class) = self.typed_kind(ty).expect("checked by the caller");
        let of = func.temp(ty);
        func.emit(&format!("local.set {of}"));
        let Some((index, _)) = self.element_index(func, index)? else {
            func.emit(&format!("local.get {of}"));
            return Ok(None);
        };
        let e = Element { kind, class, of, index, var };
        let to_opt = |func: &mut Func| if Self::item(kind) == Ty::Int { func.emit("f64.convert_i32_s") } else { Self::to_opt(func) };
        func.emit(&format!("{}\nif (result f64)\n{}\n{}", self.typed_direct(&e), self.typed_place(&e), KINDS[kind].read));
        to_opt(func);
        func.emit(&format!("else\n{}if (result f64)\nlocal.get {}", self.typed_inside(&e), e.of));
        let got = self.typed_call(func, span, &e, "__get", None)?;
        self.coerce(func, span, Self::item(kind), got)?;
        to_opt(func);
        func.emit(&format!("else\n{}\nend\nend", super::opt::UNDEFINED));
        Ok(Some(Ty::Opt))
    }

    fn typed_read(&mut self, func: &mut Func, span: Span, e: &Element, check: bool) -> R<()> {
        let ty = Self::item(e.kind);
        func.emit(&format!("{}\nif (result {})\n{}\n{}\nelse", self.typed_direct(e), self.wt(ty), self.typed_place(e), KINDS[e.kind].read));
        if check {
            func.emit(&format!("{}i32.eqz\nif\nunreachable\nend", self.typed_inside(e)));
        }
        func.emit(&format!("local.get {}", e.of));
        let got = self.typed_call(func, span, e, "__get", None)?;
        self.coerce(func, span, ty, got)?;
        func.emit("end");
        Ok(())
    }

    /// Calls `__get(i)` or `__put(i, v)` of the typed array on the stack.
    fn typed_call(&mut self, func: &mut Func, span: Span, e: &Element, method: &str, value: Option<(&str, Ty)>) -> R<Ty> {
        func.scopes.push(Default::default());
        let mut args = Vec::new();
        for (name, local, ty) in [("%index", &*e.index, Ty::Int)].into_iter().chain(value.map(|(v, t)| ("%value", v, t))) {
            func.emit(&format!("local.get {local}"));
            self.bind_local(func, name, ty);
            args.push(super::records::arg(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))));
        }
        let ty = Ty::Obj(e.class);
        let r = self.accessor(func, span, ty, method, args);
        func.scopes.pop();
        r
    }

    /// Stores the value of type `got` on the stack; past the end, nothing.
    fn typed_set(&mut self, func: &mut Func, span: Span, e: &Element, got: Ty) -> R<()> {
        self.impure(func);
        let k = &KINDS[e.kind];
        let mut got = got;
        if k.name == "Uint8ClampedArray" {
            self.coerce(func, span, Ty::Num, got)?;
            let v = func.temp(Ty::Num);
            func.emit(&format!("local.set {v}"));
            func.scopes.push(Default::default());
            func.emit(&format!("local.get {v}"));
            self.bind_local(func, "%value", Ty::Num);
            let value = super::records::arg(ast::Expr::Ident(ast::Ident::new_no_ctxt("%value".into(), span)));
            let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt("__clamp".into(), span));
            let r = self.call(func, &ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: vec![value], ..Default::default() });
            func.scopes.pop();
            got = r?;
        }
        let ty = if k.store == 3 || k.name == "Float32Array" { Ty::Num } else { Ty::Int };
        if ty == Ty::Int {
            self.check(span, Ty::Num, got)?;
            self.int32(func, span, got)?;
        } else {
            self.coerce(func, span, Ty::Num, got)?;
        }
        let v = func.temp(ty);
        func.emit(&format!("local.set {v}\n{}\nif\n{}\nlocal.get {v}", self.typed_direct(e), self.typed_place(e)));
        if !k.write.is_empty() {
            func.emit(k.write);
        }
        func.emit(&format!("array.set {}\nelse\nlocal.get {}", array_name(k.store), e.of));
        if self.typed_call(func, span, e, "__put", Some((&v, ty)))? != Ty::Void {
            func.emit("drop");
        }
        func.emit("end");
        Ok(())
    }

    /// The element before `a[i] op= v`. JavaScript has `undefined` past the
    /// end, where the result is only seen if it is kept.
    fn typed_old(&mut self, func: &mut Func, span: Span, e: &Element, keep: bool) -> R<Ty> {
        if !self.loose_arrays(func) {
            return self.typed_get(func, span, e, Missing::Trap);
        }
        if !keep {
            return self.typed_get(func, span, e, Missing::False);
        }
        func.emit(&format!("{}if (result f64)", self.typed_inside(e)));
        self.typed_read(func, span, e, false)?;
        if Self::item(e.kind) == Ty::Int {
            func.emit("f64.convert_i32_s");
        }
        func.emit("else\nf64.const nan\nend");
        Ok(Ty::Num)
    }

    /// `a[i] = v` and `a[i] op= v`; `None` if `a` is not a typed array.
    pub(super) fn typed_assign(&mut self, func: &mut Func, span: Span, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &'_ ast::Expr, keep: bool) -> R<Option<Ty>> {
        let Some(e) = self.typed_target(func, m)? else { return Ok(None) };
        // JavaScript stores the number of anything.
        let number;
        let mut right = right;
        if op.is_none() && self.loose_arrays(func) && !self.aside(func, right)?.0.numeric() {
            let callee = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("Number".into(), span)));
            number = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(callee), args: vec![super::records::arg(right.clone())], ..Default::default() });
            right = &number;
        }
        // An `any`, as for a variable that is a number.
        let cast;
        if op.is_none() && !self.loose_arrays(func) {
            let ty = self.aside(func, right)?.0;
            if self.is_unknown(ty) {
                let number = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsNumberKeyword });
                cast = ast::Expr::TsAs(ast::TsAsExpr { span: right.span(), expr: Box::new(right.clone()), type_ann: Box::new(number) });
                right = &cast;
            }
        }
        let int = !matches!(KINDS[e.kind].name, "Uint8ClampedArray" | "Float32Array" | "Float64Array");
        let got = match op {
            None if int && !keep => {
                let (ty, _) = self.aside(func, right)?;
                self.check(right.span(), Ty::Num, ty)?;
                self.operand32(func, right)?;
                Ty::Int
            }
            None => self.expr_hint(func, right, Some(Ty::Num))?,
            Some(op) => {
                let ty = self.typed_old(func, span, &e, keep)?;
                if bitwise(op) {
                    self.int32(func, span, ty)?;
                    self.operand32(func, right)?;
                    func.emit(bit_op(op));
                    if op == ast::BinaryOp::ZeroFillRShift { self.from_int32(func, true) } else { Ty::Int }
                } else {
                    self.arith(func, span, op, ty, None, right)?
                }
            }
        };
        self.typed_store(func, span, &e, got, keep)?;
        Ok(Some(if keep { got } else { Ty::Void }))
    }

    /// Stores the value on the stack, and leaves it there with `keep`.
    fn typed_store(&mut self, func: &mut Func, span: Span, e: &Element, got: Ty, keep: bool) -> R<()> {
        if !keep {
            return self.typed_set(func, span, e, got);
        }
        let t = func.temp(got);
        func.emit(&format!("local.tee {t}"));
        self.typed_set(func, span, e, got)?;
        func.emit(&format!("local.get {t}"));
        Ok(())
    }

    /// `a[i]++` and the like.
    pub(super) fn typed_update(&mut self, func: &mut Func, u: &ast::UpdateExpr, m: &ast::MemberExpr, keep: bool) -> R<Option<Ty>> {
        let Some(e) = self.typed_target(func, m)? else { return Ok(None) };
        let ty = self.typed_old(func, u.span, &e, keep)?;
        self.coerce(func, u.span, Ty::Num, ty)?;
        let old = func.temp(Ty::Num);
        func.emit(&format!("local.tee {old}\nf64.const 1"));
        func.emit(if u.op == ast::UpdateOp::PlusPlus { "f64.add" } else { "f64.sub" });
        self.typed_store(func, u.span, &e, Ty::Num, keep && u.prefix)?;
        if keep && !u.prefix {
            func.emit(&format!("local.get {old}"));
        }
        Ok(Some(if keep { Ty::Num } else { Ty::Void }))
    }

    fn typed_target(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<Element>> {
        let ast::MemberProp::Computed(i) = &m.prop else { return Ok(None) };
        let (ty, code) = self.aside(func, &m.obj)?;
        if !self.is_typed(ty) {
            return Ok(None);
        }
        func.code.push_str(&code);
        self.typed_element(func, ty, &m.obj, &i.expr).map(Some)
    }

    /// `__I8(n)`, `__copy(to, at, from, start, n)` and `__fill(a, at, x, n)`.
    pub(super) fn store_call(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str) -> R<Option<Ty>> {
        if let Some(k) = STORES.iter().position(|s| s.0 == name) {
            self.operand32(func, &c.args[0].expr)?;
            func.emit(&format!("array.new_default {}", array_name(k)));
            self.impure(func);
            return Ok(Some(Ty::Arr(k)));
        }
        if name == "__units" {
            // The characters of a string, not to be written to.
            let ty = self.expr(func, &c.args[0].expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            func.emit("call $str_flat");
            return Ok(Some(Ty::Arr(1)));
        }
        if name == "__ofUnits" {
            // The string of all of these characters.
            let u = func.temp(Ty::Arr(1));
            let ty = self.expr(func, &c.args[0].expr)?;
            self.check(c.span, Ty::Arr(1), ty)?;
            func.emit(&format!("local.tee {u}\narray.len\nlocal.get {u}\nref.null none\nref.null none\nstruct.new $S"));
            return Ok(Some(Ty::Str));
        }
        if !matches!(name, "__copy" | "__fill") {
            return Ok(None);
        }
        self.impure(func);
        let mut store = 0;
        for a in &c.args {
            let (ty, code) = self.aside(func, &a.expr)?;
            match ty {
                Ty::Arr(k) => {
                    store = k;
                    func.code.push_str(&code);
                }
                _ if name == "__fill" && store == 3 && a.span() == c.args[2].span() => {
                    func.code.push_str(&code);
                    self.coerce(func, a.span(), Ty::Num, ty)?;
                }
                _ => self.operand32(func, &a.expr)?,
            }
        }
        func.emit(&if name == "__copy" { format!("array.copy {0} {0}", array_name(store)) } else { format!("array.fill {}", array_name(store)) });
        Ok(Some(Ty::Void))
    }
}

/// Whether TypeScript's `name` takes the type of its buffer.
pub(super) fn over_buffer(name: &str) -> bool {
    KINDS.iter().any(|k| k.name == name) || matches!(name, "Buffer" | "DataView")
}
