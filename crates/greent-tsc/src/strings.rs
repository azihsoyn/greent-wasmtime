//! Strings: UTF-16 ropes. A string is a `$S` of its length, its code units
//! once flat, and the two strings it concatenates until then. `+` makes a
//! node; the first use that needs the code units flattens it in place.

use std::fmt::Write as _;

use swc_common::Span;
use swc_ecma_ast as ast;

use super::{Compiler, Func, Kind, R, Ty};

/// A concatenation at most this long is copied into a flat string at once.
const FLAT_CONCAT_MAX: u32 = 16;
/// The longest string, as in V8; a longer concatenation traps.
const MAX_LENGTH: u32 = (1 << 30) - 25;
/// Marks a `charCodeAt` in a loop until the loop's end (`loop_char_code`).
const READ_MARK: char = '\u{1}';
/// Marks the test of a loop that may have a `Counter` until the loop's end.
pub(super) const TEST_MARK: &str = "\u{2}";
/// The local holding the index of such a `charCodeAt`.
const READ_INDEX: &str = "$read_index";

/// The `charCodeAt`s on string locals in a loop being compiled: where the
/// loop's code starts, and each mark with its local.
pub(super) struct LoopReads {
    pub(super) at: usize,
    /// Each mark, its string local, and its index's local if the index is one.
    pub(super) reads: Vec<(usize, String, Option<String>)>,
    /// The loop's counter, once its body is known not to assign it.
    pub(super) counter: Option<Counter>,
    /// The test's code, in place of `TEST_MARK`, when the loop may have a counter.
    pub(super) test: Option<String>,
    /// How many cells there were before the loop, and the variables that it
    /// assigns and that closures in it capture.
    cells: usize,
    pub(super) sets: Vec<String>,
    pub(super) captures: Vec<String>,
}

impl LoopReads {
    pub(super) fn new(at: usize, cells: usize) -> Self {
        LoopReads { at, reads: Vec::new(), counter: None, test: None, cells, sets: Vec::new(), captures: Vec::new() }
    }

    /// The variables from before the loop that a later pass assigns after a
    /// closure captured them.
    pub(super) fn assigned_later(&self) -> impl Iterator<Item = &String> {
        let before = |n: &str| n.strip_prefix("$x").and_then(|n| n.split('_').next()?.parse::<usize>().ok()).is_none_or(|i| i < self.cells);
        self.captures.iter().filter(move |n| before(n) && self.sets.contains(n))
    }
}

/// The counter of `for (let i = c; i < s.length; i++)`, with `c` a
/// non-negative literal and `s` a string local, in an integer version:
/// `0 <= i < s.length` in the body, as long as the body assigns neither.
pub(super) struct Counter {
    pub(super) var: String,
    pub(super) string: String,
}

/// Whether `code` sets the local `name`.
pub(super) fn assigns(code: &str, name: &str) -> bool {
    let mut words = code.split_whitespace();
    while let Some(w) = words.next() {
        if (w == "local.set" || w == "local.tee") && words.clone().next() == Some(name) {
            return true;
        }
    }
    false
}

/// The module, where strings may be `null` (`Spec::null_strings`): the
/// functions that compare them look for it.
pub(super) fn with_nulls(module: String) -> String {
    const SAME: &str = "  (if (ref.eq (local.get $a) (local.get $b)) (then (return (i32.const 1))))\n";
    const ONE: &str = "(func $str_is (param $s (ref null $S)) (param $c i32) (result i32)\n";
    let same = format!("{SAME}  (if (i32.or (ref.is_null (local.get $a)) (ref.is_null (local.get $b))) (then (return (i32.const 0))))\n");
    let one = format!("{ONE}  (if (ref.is_null (local.get $s)) (then (return (i32.const 0))))\n");
    // `null` can be the key of a map.
    const HASH: &str = "(func $hash_str (param $s (ref null $S)) (result i32)\n";
    let locals = module.split_once(HASH).map_or("", |(_, rest)| &rest[..rest.find("\n").map_or(0, |i| i + 1)]).to_string();
    let locals = if locals.trim_start().starts_with("(local") { locals } else { String::new() };
    let hash = format!("{HASH}{locals}");
    let safe = format!("{hash}  (if (ref.is_null (local.get $s)) (then (return (i32.const 0))))\n");
    module.replacen(SAME, &same, 1).replacen(ONE, &one, 1).replacen(&hash, &safe, 1)
}

/// Stands in the code where a string becomes a value of any type.
pub(super) const TEXT_AS_ANY: &str = "(;text;)\n";

/// Fills in what is done there: with `lost`, `null` becomes `undefined`.
pub(super) fn texts_as_any(module: String, lost: bool) -> String {
    let mark = TEXT_AS_ANY.trim_end();
    if !lost {
        return module.replace(TEXT_AS_ANY, "").replace(mark, "");
    }
    const FUNC: &str = "(func $text_any (param $s (ref null $S)) (result eqref) (if (result eqref) (ref.is_null (local.get $s)) (then (global.get $undef)) (else (local.get $s))))\n";
    const BACK: &str = "(func $any_text (param $v eqref) (result (ref null $S)) (if (result (ref null $S)) (ref.test (ref $Und) (local.get $v)) (then (ref.null none)) (else (ref.cast (ref $S) (local.get $v)))))\n";
    module.replace(mark, "call $text_any") + FUNC + BACK
}

impl Compiler<'_> {
    /// Whether a string that is `null` is `undefined` to the program.
    pub(super) fn lost_strings(&self) -> bool {
        self.spec.lost_strings && !self.spec.null_casts
    }

    /// Notes that a string can be missing; false if `null` has another meaning.
    pub(super) fn lose_strings(&mut self, func: &Func) -> bool {
        if self.in_javascript || func.name.starts_with("__") || self.spec.null_casts {
            return false;
        }
        self.spec.lost_strings = true;
        self.spec.null_strings = true;
        true
    }

    /// The string types, inside the module's recursive group. A string has
    /// its length, its units, and before these are joined its two parts. A
    /// joined one has its hash in the place of the first part, once it is
    /// known (`hash_str`).
    pub(super) fn string_types() -> &'static str {
        "(type $U (array (mut i16)))
(type $S (struct (field i32) (field (mut (ref null $U))) (field (mut eqref)) (field (mut (ref null $S)))))
(type $SS (array (mut (ref null $S))))
"
    }

    /// A string literal: made on its first use, then kept in a global.
    pub(super) fn string_lit(&mut self, func: &mut Func, s: &ast::Str) -> Ty {
        let units: Vec<u16> = s.value.to_ill_formed_utf16().collect();
        self.string_units(func, units)
    }

    /// The literal of these code units.
    pub(super) fn string_units(&mut self, func: &mut Func, units: Vec<u16>) -> Ty {
        let i = self.lit_index(units);
        func.emit(&format!("call $lit{i}"));
        Ty::Str
    }

    pub(super) fn lit_index(&mut self, units: Vec<u16>) -> usize {
        match self.lit_ids.get(&units) {
            Some(i) => *i,
            None => {
                self.lit_ids.insert(units.clone(), self.lits.len());
                self.lits.push(units);
                self.lits.len() - 1
            }
        }
    }

    /// The code units of `e` if it adds only string literals, as
    /// `"a" + "b"`: one literal then, made once.
    pub(super) fn const_string(e: &ast::Expr) -> Option<Vec<u16>> {
        match e {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_ill_formed_utf16().collect()),
            ast::Expr::Paren(p) => Self::const_string(&p.expr),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add => {
                let mut units = Self::const_string(&b.left)?;
                units.extend(Self::const_string(&b.right)?);
                Some(units)
            }
            _ => None,
        }
    }

    /// `a + b` with string `a` or `b`; the other is turned into a string.
    pub(super) fn string_add(&mut self, func: &mut Func, span: Span, l: Ty, r: Ty, code: String) -> R<Ty> {
        self.added_text(func, span, l)?;
        func.code.push_str(&code);
        self.added_text(func, span, r)?;
        func.emit("call $str_cat");
        Ok(Ty::Str)
    }

    /// Whether this is JavaScript with a `valueOf` or the like.
    pub(super) fn has_primitives(&self, func: &Func) -> bool {
        self.loose_arrays(func) && self.decls.contains_key(super::primitives::PRIMITIVE)
    }

    /// The text of a side of `+`, which asks an object for its `valueOf()`
    /// before its `toString()`.
    fn added_text(&mut self, func: &mut Func, span: Span, ty: Ty) -> R<()> {
        if self.is_unknown(ty) && self.decls.contains_key(super::primitives::PRIMITIVE) {
            return self.library_call(func, span, "__textOf", ty, Vec::new(), None).map(|_| ());
        }
        let ty = self.primitive(func, span, ty, "default")?.unwrap_or(ty);
        self.to_string(func, span, ty)
    }

    /// What the object on the stack says that it is as a primitive value, with
    /// `[Symbol.toPrimitive](how)`, or with `valueOf()` where no string is
    /// asked for. `None`, with the object still there, if it has neither.
    pub(super) fn primitive(&mut self, func: &mut Func, span: Span, ty: Ty, how: &str) -> R<Option<Ty>> {
        let Ty::Obj(c) = ty else { return Ok(None) };
        // Dates and bigints have their own ways.
        if self.is_bigint(ty) || self.is_symbol(ty) || self.library_class(ty, "Date").is_some() {
            return Ok(None);
        }
        let method = |name: &str| match self.classes[c].methods.get(name) {
            Some((sig, _)) => Some(sig.params.len()),
            None => match self.field(c, name) {
                Some((_, Ty::Fn(f))) => Some(self.fn_types.borrow()[f].params.len()),
                _ => None,
            },
        };
        let (name, args) = if let Some(n) = method(super::primitives::TO_PRIMITIVE) {
            let how = super::records::arg(super::records::text(how, span));
            (super::primitives::TO_PRIMITIVE, if n == 0 { Vec::new() } else { vec![how] })
        } else if how != "string" && method("valueOf") == Some(0) {
            ("valueOf", Vec::new())
        } else {
            return Ok(None);
        };
        let got = self.accessor(func, span, ty, name, args)?;
        if matches!(got, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Void) {
            return self.err(span, format!("{} has to say what it is as a string, a number or the like", self.tn(ty)));
        }
        Ok(Some(got))
    }

    /// Turns the value of type `ty` on the stack into a string, as `String(v)`.
    pub(super) fn to_string(&mut self, func: &mut Func, span: Span, ty: Ty) -> R<()> {
        if !self.loose_arrays(func) {
            if let Some(got) = self.primitive(func, span, ty, "string")? {
                return self.to_string(func, span, got);
            }
        }
        match ty {
            // It can have more to say than its `toString`.
            Ty::Obj(_) | Ty::Union(_) if self.has_primitives(func) => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, ty)?;
                self.library_call(func, span, "__text", unknown, Vec::new(), None)?;
            }
            Ty::Str if self.spec.null_strings && !func.name.starts_with("__") => {
                let (x, lit) = (func.temp(Ty::Str), self.lit_index(if self.lost_strings() { "undefined" } else { "null" }.encode_utf16().collect()));
                func.emit(&format!("local.tee {x}\nref.is_null\nif (result (ref null $S))\ncall $lit{lit}\nelse\nlocal.get {x}\nend"));
            }
            Ty::Str => {}
            Ty::Int => {
                func.emit("f64.convert_i32_s");
                self.call_str_fn(func, "$num_str");
            }
            Ty::Num => self.call_str_fn(func, "$num_str"),
            Ty::Bool => {
                let (yes, no) = (self.lit_index("true".encode_utf16().collect()), self.lit_index("false".encode_utf16().collect()));
                func.emit(&format!("if (result (ref null $S))\ncall $lit{yes}\nelse\ncall $lit{no}\nend"));
            }
            Ty::Null | Ty::Undef => {
                let lit = self.lit_index(self.tn(ty).encode_utf16().collect());
                func.emit(&format!("drop\ncall $lit{lit}"));
            }
            Ty::Union(u) if self.members(u).contains(&Ty::Any) => {
                self.library_call(func, span, "__text", ty, Vec::new(), None)?;
            }
            // It throws.
            Ty::Obj(_) if self.is_symbol(ty) => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, ty)?;
                self.library_call(func, span, "__text", unknown, Vec::new(), None)?;
            }
            Ty::Union(u) => self.union_to_string(func, span, u)?,
            Ty::Obj(c) if self.classes[c].methods.contains_key("toString") => {
                let got = self.accessor(func, span, ty, "toString", Vec::new())?;
                self.coerce(func, span, Ty::Str, got)?;
            }
            Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Any => {
                self.library_call(func, span, "__text", ty, Vec::new(), None)?;
            }
            t => return self.err(span, format!("{} cannot be turned into a string yet", self.tn(t))),
        }
        Ok(())
    }

    /// `` `a${b}c` ``: each part turned into a string and joined.
    pub(super) fn template(&mut self, func: &mut Func, t: &ast::Tpl) -> R<Ty> {
        let mut first = true;
        for (i, q) in t.quasis.iter().enumerate() {
            let units: Vec<u16> = match &q.cooked {
                Some(c) => c.to_ill_formed_utf16().collect(),
                None => return self.err(q.span, "an invalid escape in a template"),
            };
            if !units.is_empty() || (first && t.exprs.is_empty()) {
                self.string_units(func, units);
                if !first {
                    func.emit("call $str_cat");
                }
                first = false;
            }
            if let Some(e) = t.exprs.get(i) {
                // `table[xs[i]]` past the end looks for "undefined".
                let there = q.raw == super::records::AS_KEY && !self.may_be_past_end(func, e, true);
                let ty = match self.in_javascript || func.name.starts_with("__") || there {
                    true => self.expr(func, e)?,
                    false => self.expr_missing(func, super::opt::sure(e), super::records::Missing::Undefined)?,
                };
                let span = swc_common::Spanned::span(&**e);
                let unknown = matches!(ty, Ty::Union(u) if self.members(u).contains(&Ty::Any));
                if &*q.raw == super::records::AS_KEY && (self.is_symbol(ty) || (unknown && self.has_symbols())) {
                    let any = self.unknown();
                    self.coerce(func, span, any, ty)?;
                    self.library_call(func, span, "__keyText", any, Vec::new(), None)?;
                } else {
                    self.to_string(func, span, ty)?;
                }
                if !first {
                    func.emit("call $str_cat");
                }
                first = false;
            }
        }
        Ok(Ty::Str)
    }

    /// `s.length`.
    pub(super) fn string_length(func: &mut Func) -> Ty {
        func.emit("struct.get $S 0");
        if func.kind == Kind::Int {
            return Ty::Int;
        }
        func.emit("f64.convert_i32_s");
        Ty::Num
    }

    /// A method of the string on the stack, with JavaScript's handling of
    /// the arguments (`charCodeAt` gives NaN past either end, and so on).
    pub(super) fn string_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName) -> R<Ty> {
        let method = &*name.sym;
        if &*name.sym == "charCodeAt" {
            self.char_code_index(func, c)?;
            func.emit("call $str_code");
            return Ok(Ty::Num);
        }
        if let Some(ty) = self.pattern_method(func, c, name)? {
            return Ok(ty);
        }
        let mut texts = None;
        if let ("replace" | "replaceAll", [_, by], true) = (&*name.sym, &c.args[..], self.loose_arrays(func)) {
            // What a function gives becomes a text.
            let body = match super::strip(&by.expr) {
                ast::Expr::Arrow(ast::ArrowExpr { body, .. }) => match &**body {
                    ast::ArrowFunctionBody::FunctionBody(b) => Some(b),
                    _ => None,
                },
                _ => None,
            };
            if let (Some(b), ast::Expr::Arrow(f)) = (body, super::strip(&by.expr)) {
                let body = Box::new(ast::ArrowFunctionBody::FunctionBody(super::patterns::as_texts(b.clone())));
                let mut c = c.clone();
                c.args[1].expr = Box::new(ast::Expr::Arrow(ast::ArrowExpr { body, ..f.clone() }));
                texts = Some(c);
            }
        }
        let c = texts.as_ref().unwrap_or(c);
        let absent: &[(usize, f64)] = match method {
            "at" | "codePointAt" | "padStart" | "padEnd" => &[(0, 0.0)],
            "substr" => &[(0, 0.0), (1, f64::INFINITY)],
            _ => &[],
        };
        let numbers = self.with_numbers(func, c, absent)?;
        let c = numbers.as_ref().unwrap_or(c);
        if method == "codePointAt" {
            if let Some(ty) = self.code_point_at(func, c)? {
                return Ok(ty);
            }
        }
        let (min, max) = match method {
            "charAt" | "repeat" => (1, 1),
            "slice" | "substring" => (0, 2),
            "indexOf" | "lastIndexOf" | "includes" | "startsWith" | "endsWith" => (1, 2),
            "trim" | "trimStart" | "trimEnd" => (0, 0),
            "split" => (0, 2),
            "concat" => (0, usize::MAX),
            "toString" | "valueOf" if c.args.is_empty() => return Ok(Ty::Str),
            _ => return self.library_method(func, c, name, "str", Ty::Str),
        };
        let args = c.args.as_slice();
        if let Some(a) = args.iter().find(|a| a.spread.is_some()) {
            return self.err(a.expr_span(), "spread arguments are not supported yet");
        }
        if args.len() < min || args.len() > max {
            return self.err(c.span, format!("`{method}` takes {min} to {max} arguments here"));
        }
        // An argument left out, as the number the method uses for it.
        let num = |this: &mut Self, func: &mut Func, i: usize, absent: &str| match args.get(i) {
            Some(a) => this.num_arg(func, a, absent),
            None => {
                func.emit(&format!("f64.const {absent}"));
                Ok(())
            }
        };
        match method {
            "charAt" => {
                num(self, func, 0, "0")?;
                self.call_str_fn(func, "$str_char_at");
                Ok(Ty::Str)
            }
            "slice" | "substring" => {
                num(self, func, 0, "0")?;
                num(self, func, 1, "inf")?;
                self.call_str_fn(func, if method == "slice" { "$str_slice" } else { "$str_substring" });
                Ok(Ty::Str)
            }
            "indexOf" | "lastIndexOf" | "includes" | "startsWith" | "endsWith" => {
                self.str_arg(func, &args[0])?;
                let absent = if matches!(method, "lastIndexOf" | "endsWith") { "inf" } else { "0" };
                num(self, func, 1, absent)?;
                let f = match method {
                    "indexOf" | "includes" => "$str_index",
                    "lastIndexOf" => "$str_last_index",
                    "startsWith" => "$str_starts",
                    _ => "$str_ends",
                };
                self.call_str_fn(func, f);
                if method == "includes" {
                    func.emit("i32.const 0\ni32.ge_s");
                }
                Ok(match method {
                    "indexOf" | "lastIndexOf" if func.kind == Kind::Int => Ty::Int,
                    "indexOf" | "lastIndexOf" => {
                        func.emit("f64.convert_i32_s");
                        Ty::Num
                    }
                    _ => Ty::Bool,
                })
            }
            "split" => {
                let ty = self.array(Ty::Str);
                let Ty::Arr(k) = ty else { unreachable!() };
                let Some(sep) = args.first() else {
                    // No separator: the whole string, alone.
                    func.emit(&format!("array.new_fixed $A{k} 1"));
                    if self.grows(k) {
                        func.emit(&format!("i32.const 1\n{}", self.new_growing(k)));
                    }
                    return Ok(ty);
                };
                self.str_arg(func, sep)?;
                num(self, func, 1, "4294967295")?;
                self.call_str_fn(func, "$str_split");
                Ok(ty)
            }
            "repeat" => {
                num(self, func, 0, "0")?;
                if !matches!(args.first().map(|a| super::strip(&a.expr)), None | Some(ast::Expr::Lit(ast::Lit::Num(_)))) {
                    self.library_call(func, c.span, "__timesOf", Ty::Num, Vec::new(), None)?;
                }
                self.call_str_fn(func, "$str_repeat");
                Ok(Ty::Str)
            }
            "trim" | "trimStart" | "trimEnd" => {
                let mode = match method {
                    "trim" => 3,
                    "trimStart" => 1,
                    _ => 2,
                };
                func.emit(&format!("i32.const {mode}"));
                self.call_str_fn(func, "$str_trim");
                Ok(Ty::Str)
            }
            _ => {
                for a in args {
                    self.str_arg(func, a)?;
                    func.emit("call $str_cat");
                }
                Ok(Ty::Str)
            }
        }
    }

    /// `String.fromCharCode(...)`: each argument's ToUint16 as a code unit.
    pub(super) fn from_char_code(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let n = c.args.len();
        func.emit(&format!("i32.const {n}"));
        for a in &c.args {
            if a.spread.is_some() {
                return self.err(a.expr_span(), "spread arguments are not supported yet");
            }
            match self.expr(func, &a.expr)? {
                Ty::Int => {}
                Ty::Num => func.emit("call $rt_toint32"),
                t if self.is_unknown(t) => {
                    self.library_call(func, a.expr_span(), "__valueToNumber", t, Vec::new(), None)?;
                    func.emit("call $rt_toint32");
                }
                t if self.loose_arrays(func) => {
                    if self.to_number(func, a.expr_span(), t)? == Ty::Num {
                        func.emit("call $rt_toint32");
                    }
                }
                t => return self.err(a.expr_span(), format!("a code unit must be a number, not {}", self.tn(t))),
            }
            func.emit("i32.const 65535\ni32.and");
        }
        func.emit(&format!("array.new_fixed $U {n}\nref.null none\nref.null none\nstruct.new $S"));
        Ok(Ty::Str)
    }

    /// A number; `absent` where the argument is `undefined`.
    fn num_arg(&mut self, func: &mut Func, a: &ast::ExprOrSpread, absent: &str) -> R<()> {
        match self.expr(func, &a.expr)? {
            t if self.is_unknown(t) || !self.in_javascript && (t == Ty::Opt || t == self.optional(Ty::Num)) => {
                let x = match absent {
                    "inf" => f64::INFINITY,
                    n => n.parse().expect("it is a number"),
                };
                let or = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: a.expr_span(), value: x, raw: None }));
                let or = ast::ExprOrSpread { spread: None, expr: Box::new(or) };
                self.library_call(func, a.expr_span(), "__numberOr", t, vec![or], None)?;
            }
            Ty::Int => func.emit("f64.convert_i32_s"),
            Ty::Num => {}
            t if self.loose_arrays(func) && t != Ty::Void => {
                self.to_number(func, a.expr_span(), t)?;
            }
            t => return self.err(a.expr_span(), format!("expected a number, not {}", self.tn(t))),
        }
        Ok(())
    }

    fn str_arg(&mut self, func: &mut Func, a: &ast::ExprOrSpread) -> R<()> {
        match self.expr(func, &a.expr)? {
            Ty::Str => Ok(()),
            t if self.is_unknown(t) || self.loose_arrays(func) => self.to_string(func, a.expr_span(), t),
            t => self.err(a.expr_span(), format!("expected a string, not {} (no conversion to string yet)", self.tn(t))),
        }
    }

    pub(super) fn call_str_fn(&mut self, func: &mut Func, name: &'static str) {
        self.use_str_fn(name);
        func.emit(&format!("call {name}"));
    }

    /// `s.split(sep, limit)` for a string `sep`, into an array of strings
    /// (a growable one if string arrays grow).
    fn split_fn(&self) -> String {
        let Ty::Arr(k) = self.array(Ty::Str) else { unreachable!() };
        let (result, wrap) = if self.grows(k) {
            (format!("(ref null $V{k})"), format!("(struct.new $V{k} (local.get $a) (local.get $count){})", if self.spec.array_ids { " (i32.const 0)" } else { "" }))
        } else {
            (format!("(ref null $A{k})"), "(local.get $a)".to_string())
        };
        // An array that does not grow has to have the right length.
        let end = if self.grows(k) {
            String::new()
        } else {
            format!("(local.set $b (local.get $a))\n  (local.set $a (array.new_default $A{k} (local.get $count)))\n  (array.copy $A{k} $A{k} (local.get $a) (i32.const 0) (local.get $b) (i32.const 0) (local.get $count))")
        };
        format!(
            r#"
(func $str_split (param $s (ref null $S)) (param $sep (ref null $S)) (param $lim f64) (result {result})
  (local $max i32) (local $len i32) (local $m i32) (local $count i32) (local $at i32) (local $i i32) (local $next i32)
  (local $a (ref $A{k})) (local $b (ref $A{k}))
  (local.set $max (call $rt_toint32 (local.get $lim)))
  (local.set $len (struct.get $S 0 (local.get $s)))
  (local.set $m (struct.get $S 0 (local.get $sep)))
  (if (i32.eqz (local.get $m))
    (then
      ;; Each code unit alone.
      (local.set $count (select (local.get $len) (local.get $max) (i32.lt_u (local.get $len) (local.get $max))))
      (local.set $a (array.new_default $A{k} (local.get $count)))
      (block $done (loop $l
        (br_if $done (i32.ge_u (local.get $i) (local.get $count)))
        (array.set $A{k} (local.get $a) (local.get $i)
          (call $str_sub (local.get $s) (local.get $i) (i32.add (local.get $i) (i32.const 1))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $l)))
      (return {wrap})))
  (local.set $a (array.new_default $A{k} (i32.const 8)))
  (block $done
    (br_if $done (i32.eqz (local.get $max)))
    (loop $l
      (local.set $next (call $str_index (local.get $s) (local.get $sep) (f64.convert_i32_u (local.get $at))))
      (if (i32.eq (local.get $count) (array.len (local.get $a))) (then
        (local.set $b (local.get $a))
        (local.set $a (array.new_default $A{k} (i32.shl (local.get $count) (i32.const 1))))
        (array.copy $A{k} $A{k} (local.get $a) (i32.const 0) (local.get $b) (i32.const 0) (local.get $count))))
      (array.set $A{k} (local.get $a) (local.get $count) (call $str_sub (local.get $s) (local.get $at)
        (select (local.get $len) (local.get $next) (i32.lt_s (local.get $next) (i32.const 0)))))
      (local.set $count (i32.add (local.get $count) (i32.const 1)))
      (br_if $done (i32.lt_s (local.get $next) (i32.const 0)))
      (local.set $at (i32.add (local.get $next) (local.get $m)))
      (br_if $l (i32.lt_u (local.get $count) (local.get $max)))))
  {end}
  {wrap})
"#
        )
    }

    /// Emits `name` of `EXTRA`, and what it calls, with the runtime.
    pub(super) fn use_str_fn(&mut self, name: &'static str) {
        if !self.str_fns.insert(name) {
            return;
        }
        let (_, deps, _) = EXTRA.iter().find(|(n, _, _)| *n == name).expect("in EXTRA");
        for d in *deps {
            self.use_str_fn(d);
        }
    }

    /// The index argument of `charCodeAt`, as an i32.
    fn char_code_index(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<()> {
        let [arg] = c.args.as_slice() else {
            return self.err(c.span, "`charCodeAt` takes 1 argument");
        };
        let mut ty = self.expr(func, &arg.expr)?;
        if self.is_unknown(ty) {
            ty = self.to_number(func, arg.expr_span(), ty)?;
        }
        match ty {
            Ty::Int => {}
            // ToIntegerOrInfinity truncates and makes NaN 0; out of range
            // saturates, which stays out of range.
            Ty::Num => func.emit("i32.trunc_sat_f64_s"),
            t => return self.err(arg.expr_span(), format!("an index must be a number, not {}", self.tn(t))),
        }
        Ok(())
    }

    /// The counter of a `for` loop of the form `Counter` describes. Its init
    /// has been compiled, so the counter is in scope.
    pub(super) fn string_counter(&self, func: &Func, f: &ast::ForStmt) -> Option<Counter> {
        use ast::{BinaryOp, Expr, UpdateOp};
        if func.kind != Kind::Int {
            return None;
        }
        let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init else { return None };
        let [d] = v.decls.as_slice() else { return None };
        let ast::Pat::Ident(name) = &d.name else { return None };
        if !super::int_literal(d.init.as_deref()?).is_some_and(|c| c >= 0) {
            return None;
        }
        let (var, Ty::Int, _) = func.local(&name.id.sym)? else { return None };
        let Expr::Bin(t) = super::strip(f.test.as_deref()?) else { return None };
        let Expr::Ident(i) = super::strip(&t.left) else { return None };
        let Expr::Member(m) = super::strip(&t.right) else { return None };
        let (Expr::Ident(s), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
        let (string, Ty::Str, _) = func.local(&s.sym)? else { return None };
        let Expr::Update(u) = super::strip(f.update.as_deref()?) else { return None };
        let Expr::Ident(ui) = &*u.arg else { return None };
        let same = i.sym == name.id.sym && ui.sym == name.id.sym;
        (same && t.op == BinaryOp::Lt && &*p.sym == "length" && u.op == UpdateOp::PlusPlus)
            .then_some(Counter { var, string })
    }

    /// `s.charCodeAt(i)` on a string local inside a loop: a mark, which the
    /// loop's end replaces (`hoist_string_reads`), as it is only then known
    /// whether the loop assigns `s`.
    pub(super) fn loop_char_code(
        &mut self,
        func: &mut Func,
        c: &ast::CallExpr,
        m: &ast::MemberExpr,
        name: &ast::IdentName,
    ) -> R<Option<Ty>> {
        if &*name.sym != "charCodeAt" || func.loops.is_empty() {
            return Ok(None);
        }
        let ast::Expr::Ident(id) = &*m.obj else { return Ok(None) };
        let Some((local, Ty::Str, _)) = func.local(&id.sym) else { return Ok(None) };
        let index = match c.args.as_slice() {
            [a] if a.spread.is_none() => match &*a.expr {
                ast::Expr::Ident(i) => func.local(&i.sym).filter(|l| l.1 == Ty::Int).map(|l| l.0),
                _ => None,
            },
            _ => None,
        };
        let before = std::mem::take(&mut func.code);
        let done = self.char_code_index(func, c);
        let index_code = std::mem::replace(&mut func.code, before);
        done?;
        if assigns(&index_code, &local) {
            // The receiver is read before the index assigns it.
            func.emit(&format!("local.get {local}"));
            func.code.push_str(&index_code);
            func.emit("call $str_code");
            return Ok(Some(Ty::Num));
        }
        // Otherwise reading the receiver after the index changes nothing.
        func.code.push_str(&index_code);
        if !func.raw_locals.iter().any(|(l, _)| l == READ_INDEX) {
            func.raw_locals.push((READ_INDEX.into(), "i32".into()));
        }
        func.emit(&format!("local.set {READ_INDEX}"));
        let n = func.string_reads;
        func.string_reads += 1;
        func.emit(&format!("{READ_MARK}{n}{READ_MARK}"));
        func.loops.last_mut().expect("checked above").reads.push((n, local, index));
        Ok(Some(Ty::Num))
    }

    /// At the end of a loop: a string local the loop does not assign is
    /// flattened once before it, and its `charCodeAt`s read the code units
    /// directly; the others call `$str_code`.
    pub(super) fn hoist_string_reads(&self, func: &mut Func, reads: LoopReads) {
        if reads.reads.is_empty() && reads.test.is_none() {
            return;
        }
        let mut code = func.code.split_off(reads.at);
        let mut flats: Vec<(String, String)> = Vec::new();
        let mut hoist = String::new();
        if let Some(test) = &reads.test {
            let test = match &reads.counter {
                // The string is not assigned in the loop: its length is read once.
                Some(c) => {
                    let len = format!("$len{}", func.raw_locals.len());
                    func.raw_locals.push((len.clone(), "i32".into()));
                    let _ = writeln!(hoist, "local.get {}\nstruct.get $S 0\nlocal.set {len}", c.string);
                    format!("local.get {}\nlocal.get {len}\ni32.lt_s", c.var)
                }
                None => test.trim_end().to_string(),
            };
            code = code.replacen(TEST_MARK, &test, 1);
        }
        for (n, local, index) in reads.reads {
            let counted = reads.counter.as_ref().is_some_and(|c| c.string == local && Some(&c.var) == index.as_ref());
            let units = if assigns(&code, &local) {
                None
            } else if let Some((_, u)) = flats.iter().find(|(s, _)| *s == local) {
                Some(u.clone())
            } else {
                let u = format!("$flat{}", func.raw_locals.len());
                func.raw_locals.push((u.clone(), "(ref null $U)".into()));
                let _ = writeln!(hoist, "local.get {local}\ncall $str_flat\nlocal.set {u}");
                flats.push((local.clone(), u.clone()));
                Some(u)
            };
            let read = match units {
                // In bounds: the counter is below the length of the same string.
                Some(u) if counted => format!(
                    "local.get {u}\nlocal.get {READ_INDEX}\narray.get_u $U\nf64.convert_i32_u"
                ),
                Some(u) => format!(
                    "local.get {READ_INDEX}\nlocal.get {u}\narray.len\ni32.lt_u\nif (result f64)\nlocal.get {u}\nlocal.get {READ_INDEX}\narray.get_u $U\nf64.convert_i32_u\nelse\nf64.const nan\nend"
                ),
                None => format!("local.get {local}\nlocal.get {READ_INDEX}\ncall $str_code"),
            };
            code = code.replacen(&format!("{READ_MARK}{n}{READ_MARK}"), &read, 1);
        }
        func.code.push_str(&hoist);
        func.code.push_str(&code);
    }

    /// The literals' data and getters, and the string runtime.
    pub(super) fn string_runtime(&self) -> String {
        let mut out = String::new();
        let mut data = Vec::new();
        for (i, units) in self.lits.iter().enumerate() {
            let at = data.len();
            for u in units {
                data.extend_from_slice(&u.to_le_bytes());
            }
            let n = units.len();
            let _ = write!(
                out,
                "(global $lit{i} (mut (ref null $S)) (ref.null none))
(func $lit{i} (result (ref null $S))
global.get $lit{i}
ref.is_null
if
i32.const {n}
i32.const {at}
i32.const {n}
array.new_data $U $lits
ref.null none
ref.null none
struct.new $S
global.set $lit{i}
end
global.get $lit{i})
"
            );
        }
        let _ = writeln!(out, "(data $lits \"{}\")", super::escape(&data));
        let mut runtime = RUNTIME.to_string();
        for (name, _, code) in EXTRA {
            if self.str_fns.contains(name) {
                if let (Some(c), "$u_eq" | "$u_truthy") = (self.bigint_class(), *name) {
                    runtime.push_str(&self.with_bigints(name, code, c));
                    continue;
                }
                runtime.push_str(&super::numstr::sized(code));
            }
        }
        if self.str_fns.contains("$str_split") {
            runtime.push_str(&self.split_fn());
        }
        if self.str_fns.contains("$num_str") {
            runtime.push_str(&super::numstr::code());
            out.push_str(&super::numstr::pow10_data());
        }
        out.push_str(&runtime.replace("{FLAT_CONCAT_MAX}", &FLAT_CONCAT_MAX.to_string()).replace("{MAX_LENGTH}", &MAX_LENGTH.to_string()));
        out
    }
}

trait ExprSpan {
    fn expr_span(&self) -> Span;
}

impl ExprSpan for ast::ExprOrSpread {
    fn expr_span(&self) -> Span {
        swc_common::Spanned::span(&*self.expr)
    }
}

const RUNTIME: &str = r#"
;; What is called through this table is not inlined: work that few calls do,
;; which would only make the callers larger.
(table $rare funcref (elem $str_flatten))
;; The code units of $s. Only the test is here, so that callers which inline
;; this stay small.
(func $str_flat (param $s (ref null $S)) (result (ref $U))
  block $done (result (ref $U))
    local.get $s
    struct.get $S 1
    br_on_non_null $done
    local.get $s
    i32.const 0
    call_indirect $rare (param (ref null $S)) (result (ref $U))
  end)

;; Flattens $s: a walk with a stack of its own, so ropes of any depth flatten,
;; filling from the end.
(func $str_flatten (param $s (ref null $S)) (result (ref $U))
  (local $out (ref null $U)) (local $f (ref null $U)) (local $stack (ref null $SS))
  (local $big (ref null $SS)) (local $sp i32) (local $pos i32) (local $t (ref null $S))
  (local $r (ref null $S)) (local $n i32)
    local.get $s
    struct.get $S 0
    local.tee $pos
    array.new_default $U
    local.set $out
    local.get $s
    local.set $t
    ;; Appending makes ropes deep on the left; filling from the end walks
    ;; them without the stack, which holds only left children whose right
    ;; sibling is a node too.
    block $finished
      loop $walk
        local.get $t
        struct.get $S 1
        local.tee $f
        ref.is_null
        if
          local.get $t
          struct.get $S 3
          local.tee $r
          struct.get $S 1
          local.tee $f
          ref.is_null
          if
            local.get $stack
            ref.is_null
            if
              i32.const 8
              array.new_default $SS
              local.set $stack
            end
            local.get $sp
            local.get $stack
            array.len
            i32.eq
            if
              local.get $sp
              i32.const 1
              i32.shl
              array.new_default $SS
              local.tee $big
              i32.const 0
              local.get $stack
              i32.const 0
              local.get $sp
              array.copy $SS $SS
              local.get $big
              local.set $stack
            end
            local.get $stack
            local.get $sp
            local.get $t
            struct.get $S 2
            ref.cast (ref null $S)
            array.set $SS
            local.get $sp
            i32.const 1
            i32.add
            local.set $sp
            local.get $r
            local.set $t
            br $walk
          end
          local.get $out
          local.get $pos
          local.get $r
          struct.get $S 0
          local.tee $n
          i32.sub
          local.tee $pos
          local.get $f
          i32.const 0
          local.get $n
          array.copy $U $U
          local.get $t
          struct.get $S 2
          ref.cast (ref null $S)
          local.set $t
          br $walk
        end
        local.get $out
        local.get $pos
        local.get $t
        struct.get $S 0
        local.tee $n
        i32.sub
        local.tee $pos
        local.get $f
        i32.const 0
        local.get $n
        array.copy $U $U
        local.get $sp
        i32.eqz
        br_if $finished
        local.get $stack
        local.get $sp
        i32.const 1
        i32.sub
        local.tee $sp
        array.get $SS
        local.set $t
        br $walk
      end
    end
    local.get $s
    local.get $out
    struct.set $S 1
    local.get $s
    ref.null none
    struct.set $S 2
    local.get $s
    ref.null none
    struct.set $S 3
    local.get $out
    ref.as_non_null)

(func $str_cat (param $a (ref null $S)) (param $b (ref null $S)) (result (ref null $S))
  (local $la i32) (local $lb i32) (local $n i32) (local $u (ref null $U))
  local.get $a
  struct.get $S 0
  local.tee $la
  i32.eqz
  if
    local.get $b
    return
  end
  local.get $b
  struct.get $S 0
  local.tee $lb
  i32.eqz
  if
    local.get $a
    return
  end
  local.get $la
  local.get $lb
  i32.add
  local.tee $n
  i32.const {MAX_LENGTH}
  i32.gt_u
  if
    unreachable
  end
  local.get $n
  i32.const {FLAT_CONCAT_MAX}
  i32.le_u
  if
    local.get $n
    array.new_default $U
    local.tee $u
    i32.const 0
    local.get $a
    call $str_flat
    i32.const 0
    local.get $la
    array.copy $U $U
    local.get $u
    local.get $la
    local.get $b
    call $str_flat
    i32.const 0
    local.get $lb
    array.copy $U $U
    local.get $n
    local.get $u
    ref.null none
    ref.null none
    struct.new $S
    return
  end
  local.get $n
  ref.null none
  local.get $a
  local.get $b
  struct.new $S)

(func $str_eq (param $a (ref null $S)) (param $b (ref null $S)) (result i32)
  (local $n i32) (local $x (ref $U)) (local $y (ref $U)) (local $i i32)
  (if (ref.eq (local.get $a) (local.get $b)) (then (return (i32.const 1))))
  (local.set $n (struct.get $S 0 (local.get $a)))
  (if (i32.ne (local.get $n) (struct.get $S 0 (local.get $b))) (then (return (i32.const 0))))
  ;; No reference is kept over a call here: it would be read from the stack
  ;; again for each unit.
  block $rope
    (local.set $x (br_on_null $rope (struct.get $S 1 (local.get $a))))
    (local.set $y (br_on_null $rope (struct.get $S 1 (local.get $b))))
    (if (ref.eq (local.get $x) (local.get $y)) (then (return (i32.const 1))))
    loop $l
      (if (i32.ge_u (local.get $i) (local.get $n))
        ;; From now on they share the units, which never change: a word that is
        ;; looked up again is compared at once.
        (then (struct.set $S 1 (local.get $b) (local.get $x)) (return (i32.const 1))))
      (if (i32.ne (array.get_u $U (local.get $x) (local.get $i)) (array.get_u $U (local.get $y) (local.get $i)))
        (then (return (i32.const 0))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      br $l
    end
  end
  (drop (call $str_flat (local.get $a)))
  (drop (call $str_flat (local.get $b)))
  (call $str_eq (local.get $a) (local.get $b)))

(func $str_code (param $s (ref null $S)) (param $i i32) (result f64)
  local.get $i
  local.get $s
  struct.get $S 0
  i32.ge_u
  if
    f64.const nan
    return
  end
  ;; A flat string is read here, so that callers inline this.
  block $rope
    local.get $s
    struct.get $S 1
    br_on_null $rope
    local.get $i
    array.get_u $U
    f64.convert_i32_u
    return
  end
  local.get $s
  call $str_flat
  local.get $i
  array.get_u $U
  f64.convert_i32_u)

;; Writes $s as UTF-8; a lone surrogate becomes U+FFFD, as Node writes it.
(func $str_print (param $s (ref null $S))
  (local $u (ref null $U)) (local $n i32) (local $i i32) (local $c i32) (local $d i32)
  local.get $s
  call $str_flat
  local.set $u
  local.get $s
  struct.get $S 0
  local.set $n
  block $end
    loop $l
      local.get $i
      local.get $n
      i32.ge_u
      br_if $end
      local.get $u
      local.get $i
      array.get_u $U
      local.set $c
      local.get $i
      i32.const 1
      i32.add
      local.set $i
      local.get $c
      i32.const 0xF800
      i32.and
      i32.const 0xD800
      i32.eq
      if
        i32.const 0xFFFD
        local.set $d
        local.get $c
        i32.const 0xDC00
        i32.lt_u
        local.get $i
        local.get $n
        i32.lt_u
        i32.and
        if
          local.get $u
          local.get $i
          array.get_u $U
          local.tee $d
          i32.const 0xFC00
          i32.and
          i32.const 0xDC00
          i32.eq
          if
            local.get $c
            i32.const 0xD800
            i32.sub
            i32.const 10
            i32.shl
            local.get $d
            i32.const 0xDC00
            i32.sub
            i32.or
            i32.const 0x10000
            i32.add
            local.set $d
            local.get $i
            i32.const 1
            i32.add
            local.set $i
          else
            i32.const 0xFFFD
            local.set $d
          end
        end
        local.get $d
        local.set $c
      end
      local.get $c
      call $str_utf8
      br $l
    end
  end)

(func $str_utf8 (param $c i32)
  local.get $c
  i32.const 0x80
  i32.lt_u
  if
    local.get $c
    call $rt_ch
    return
  end
  local.get $c
  i32.const 0x800
  i32.lt_u
  if
    local.get $c
    i32.const 6
    i32.shr_u
    i32.const 0xC0
    i32.or
    call $rt_ch
  else
    local.get $c
    i32.const 0x10000
    i32.lt_u
    if
      local.get $c
      i32.const 12
      i32.shr_u
      i32.const 0xE0
      i32.or
      call $rt_ch
    else
      local.get $c
      i32.const 18
      i32.shr_u
      i32.const 0xF0
      i32.or
      call $rt_ch
      local.get $c
      i32.const 12
      i32.shr_u
      i32.const 0x3F
      i32.and
      i32.const 0x80
      i32.or
      call $rt_ch
    end
    local.get $c
    i32.const 6
    i32.shr_u
    i32.const 0x3F
    i32.and
    i32.const 0x80
    i32.or
    call $rt_ch
  end
  local.get $c
  i32.const 0x3F
  i32.and
  i32.const 0x80
  i32.or
  call $rt_ch)
"#;

/// String functions emitted only when used: name, the `EXTRA` functions it
/// calls, and its code.
const EXTRA: &[(&str, &[&str], &str)] = &[
    // In numstr.rs.
    ("$num_str", &[], ""),
    ("$num_read", &["$num_str"], super::numstr::READ),
    ("$out_take", &["$num_str"], super::json::CODE),
    ("$j_scan", &[], super::json::SCAN),
    // Unions (unions.rs).
    ("$u_print", &["$num_print"], r#"
(func $u_print (param $v eqref)
  (if (ref.is_null (local.get $v)) (then (call $rt_str (i32.const 8201) (i32.const 4)) (return)))
  (if (ref.test (ref $Und) (local.get $v)) (then (call $rt_str (i32.const 8205) (i32.const 9)) (return)))
  (if (ref.test (ref i31) (local.get $v))
    (then (call $rt_bool (i31.get_s (ref.cast (ref i31) (local.get $v)))) (return)))
  (if (ref.test (ref $S) (local.get $v))
    (then (call $str_print (ref.cast (ref $S) (local.get $v))) (return)))
  (call $num_print (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v)))))
"#),
    ("$u_eq", &[], r#"
;; `===` of what two unions hold: numbers and strings by value.
(func $u_eq (param $a eqref) (param $b eqref) (result i32)
  (if (ref.test (ref $Und) (local.get $a)) (then (return (ref.test (ref $Und) (local.get $b)))))
  (if (ref.eq (local.get $a) (local.get $b))
    (then (return (if (result i32) (ref.test (ref $Num) (local.get $a))
      (then (f64.eq (struct.get $Num 0 (ref.cast (ref $Num) (local.get $a))) (struct.get $Num 0 (ref.cast (ref $Num) (local.get $a)))))
      (else (i32.const 1))))))
  (if (ref.test (ref $Num) (local.get $a))
    (then
      (if (i32.eqz (ref.test (ref $Num) (local.get $b))) (then (return (i32.const 0))))
      (return (f64.eq (struct.get $Num 0 (ref.cast (ref $Num) (local.get $a)))
                      (struct.get $Num 0 (ref.cast (ref $Num) (local.get $b)))))))
  (if (ref.test (ref $S) (local.get $a))
    (then
      (if (i32.eqz (ref.test (ref $S) (local.get $b))) (then (return (i32.const 0))))
      (return (call $str_eq (ref.cast (ref $S) (local.get $a)) (ref.cast (ref $S) (local.get $b))))))
  (i32.const 0))
"#),
    ("$u_truthy", &[], r#"
;; JavaScript's truthiness of what a union holds.
(func $u_truthy (param $v eqref) (result i32)
  (local $x f64)
  (if (ref.is_null (local.get $v)) (then (return (i32.const 0))))
  (if (ref.test (ref $Und) (local.get $v)) (then (return (i32.const 0))))
  (if (ref.test (ref i31) (local.get $v)) (then (return (i31.get_s (ref.cast (ref i31) (local.get $v))))))
  (if (ref.test (ref $S) (local.get $v))
    (then (return (i32.ne (struct.get $S 0 (ref.cast (ref $S) (local.get $v))) (i32.const 0)))))
  (if (ref.test (ref $Num) (local.get $v))
    (then
      (local.set $x (struct.get $Num 0 (ref.cast (ref $Num) (local.get $v))))
      (return (f64.gt (f64.abs (local.get $x)) (f64.const 0)))))
  (i32.const 1))
"#),
    // Made by split_fn, for the type of string arrays.
    ("$str_split", &["$str_index", "$str_sub"], ""),
    ("$num_print", &["$num_str"], r#"
;; console.log of a number: integers below 2^53 straight to the output, and
;; -0 as "-0" (String(-0) is "0").
(func $num_print (param $x f64)
  (if (i32.and (f64.lt (f64.abs (local.get $x)) (f64.const 0x1p53)) (f64.eq (f64.trunc (local.get $x)) (local.get $x)))
    (then
      (if (i64.lt_s (i64.reinterpret_f64 (local.get $x)) (i64.const 0)) (then (call $rt_ch (i32.const 45))))
      (call $rt_u64 (i64.trunc_f64_u (f64.abs (local.get $x))))
      (return)))
  (call $str_print (call $num_str (local.get $x))))
"#),
    ("$u_piece", &[], r#"
;; The $n code units of $u from $a on. A few of them take no call into the
;; runtime.
(func $u_piece (param $u (ref null $U)) (param $a i32) (param $n i32) (result (ref $U))
  (local $out (ref $U))
  (block $more
  (block $b8
  (block $b7
  (block $b6
  (block $b5
  (block $b4
  (block $b3
  (block $b2
  (block $b1
    (br_table $more $b1 $b2 $b3 $b4 $b5 $b6 $b7 $b8 $more (local.get $n)))
  (return (array.new_fixed $U 1 (array.get_u $U (local.get $u) (local.get $a)))))
  (return (array.new_fixed $U 2 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))))))
  (return (array.new_fixed $U 3 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))))))
  (return (array.new_fixed $U 4 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 3))))))
  (return (array.new_fixed $U 5 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 3))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 4))))))
  (return (array.new_fixed $U 6 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 3))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 4))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 5))))))
  (return (array.new_fixed $U 7 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 3))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 4))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 5))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 6))))))
  (return (array.new_fixed $U 8 (array.get_u $U (local.get $u) (local.get $a)) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 1))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 2))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 3))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 4))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 5))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 6))) (array.get_u $U (local.get $u) (i32.add (local.get $a) (i32.const 7))))))
  (local.set $out (array.new_default $U (local.get $n)))
  (array.copy $U $U (local.get $out) (i32.const 0) (local.get $u) (local.get $a) (local.get $n))
  (local.get $out))
"#),
    ("$str_is", &[], r#"
;; Whether $s is the one code unit $c.
(func $str_is (param $s (ref null $S)) (param $c i32) (result i32)
  (if (i32.ne (struct.get $S 0 (local.get $s)) (i32.const 1)) (then (return (i32.const 0))))
  (i32.eq (array.get_u $U (call $str_flat (local.get $s)) (i32.const 0)) (local.get $c)))
"#),
    ("$char", &[], r#"
;; The string of code unit $c, which is below 128. Each thread makes it once.
(global $chars (mut (ref null $SS)) (ref.null none))
(func $char (param $c i32) (result (ref null $S))
  (local $s (ref null $S))
  (if (ref.is_null (global.get $chars)) (then (global.set $chars (array.new_default $SS (i32.const 128)))))
  (local.set $s (array.get $SS (global.get $chars) (local.get $c)))
  (if (ref.is_null (local.get $s))
    (then
      (local.set $s (struct.new $S (i32.const 1) (array.new $U (local.get $c) (i32.const 1)) (ref.null none) (ref.null none)))
      (array.set $SS (global.get $chars) (local.get $c) (local.get $s))))
  (local.get $s))
"#),
    ("$str_sub", &["$u_piece", "$char"], r#"
;; A string of the code units [$a, $b) of $s; 0 <= $a <= $b <= its length.
(func $str_sub (param $s (ref null $S)) (param $a i32) (param $b i32) (result (ref null $S))
  (local $n i32) (local $c i32)
  (local.set $n (i32.sub (local.get $b) (local.get $a)))
  (if (i32.eq (local.get $n) (struct.get $S 0 (local.get $s))) (then (return (local.get $s))))
  (if (i32.eq (local.get $n) (i32.const 1))
    (then
      (local.set $c (array.get_u $U (call $str_flat (local.get $s)) (local.get $a)))
      (if (i32.lt_u (local.get $c) (i32.const 128)) (then (return (call $char (local.get $c)))))))
  (struct.new $S (local.get $n) (call $u_piece (call $str_flat (local.get $s)) (local.get $a) (local.get $n)) (ref.null none) (ref.null none)))
"#),
    ("$str_next", &[], r#"
;; Where the code point at $i of $s ends: after a surrogate pair, or one unit.
(func $str_next (param $s (ref null $S)) (param $i i32) (result i32)
  (local $u (ref null $U))
  (local.set $u (call $str_flat (local.get $s)))
  (if (i32.and
        (i32.eq (i32.and (array.get_u $U (local.get $u) (local.get $i)) (i32.const 0xfc00)) (i32.const 0xd800))
        (i32.lt_u (i32.add (local.get $i) (i32.const 1)) (struct.get $S 0 (local.get $s))))
    (then
      (if (i32.eq (i32.and (array.get_u $U (local.get $u) (i32.add (local.get $i) (i32.const 1))) (i32.const 0xfc00)) (i32.const 0xdc00))
        (then (return (i32.add (local.get $i) (i32.const 2)))))))
  (i32.add (local.get $i) (i32.const 1)))
"#),
    ("$str_rel", &[], r#"
;; An index as `slice` takes it: from the end when negative, within [0, $len].
(func $str_rel (param $x f64) (param $len i32) (result i32)
  (local $l f64)
  (local.set $l (f64.convert_i32_u (local.get $len)))
  (if (f64.ne (local.get $x) (local.get $x)) (then (return (i32.const 0))))
  (local.set $x (f64.trunc (local.get $x)))
  (if (f64.lt (local.get $x) (f64.const 0))
    (then (local.set $x (f64.max (f64.add (local.get $l) (local.get $x)) (f64.const 0)))))
  (i32.trunc_f64_u (f64.min (local.get $x) (local.get $l))))
"#),
    ("$str_clamp", &[], r#"
;; An index as `substring` takes it: within [0, $len], NaN as 0.
(func $str_clamp (param $x f64) (param $len i32) (result i32)
  (if (f64.ne (local.get $x) (local.get $x)) (then (return (i32.const 0))))
  (i32.trunc_f64_u (f64.min (f64.max (f64.trunc (local.get $x)) (f64.const 0)) (f64.convert_i32_u (local.get $len)))))
"#),
    ("$str_slice", &["$str_rel", "$str_sub"], r#"
(func $str_slice (param $s (ref null $S)) (param $a f64) (param $b f64) (result (ref null $S))
  (local $from i32) (local $to i32)
  (local.set $from (call $str_rel (local.get $a) (struct.get $S 0 (local.get $s))))
  (local.set $to (call $str_rel (local.get $b) (struct.get $S 0 (local.get $s))))
  (if (i32.lt_u (local.get $to) (local.get $from)) (then (local.set $to (local.get $from))))
  (call $str_sub (local.get $s) (local.get $from) (local.get $to)))
"#),
    ("$str_substring", &["$str_clamp", "$str_sub"], r#"
(func $str_substring (param $s (ref null $S)) (param $a f64) (param $b f64) (result (ref null $S))
  (local $x i32) (local $y i32)
  (local.set $x (call $str_clamp (local.get $a) (struct.get $S 0 (local.get $s))))
  (local.set $y (call $str_clamp (local.get $b) (struct.get $S 0 (local.get $s))))
  (if (result (ref null $S)) (i32.le_u (local.get $x) (local.get $y))
    (then (call $str_sub (local.get $s) (local.get $x) (local.get $y)))
    (else (call $str_sub (local.get $s) (local.get $y) (local.get $x)))))
"#),
    ("$str_char_at", &["$str_sub"], r#"
;; charAt: "" past either end.
(func $str_char_at (param $s (ref null $S)) (param $x f64) (result (ref null $S))
  (local $i i32)
  (if (f64.ne (local.get $x) (local.get $x)) (then (local.set $x (f64.const 0))))
  (local.set $x (f64.trunc (local.get $x)))
  (if (i32.or (f64.lt (local.get $x) (f64.const 0))
              (f64.ge (local.get $x) (f64.convert_i32_u (struct.get $S 0 (local.get $s)))))
    (then (return (call $str_sub (local.get $s) (i32.const 0) (i32.const 0)))))
  (local.set $i (i32.trunc_f64_u (local.get $x)))
  (call $str_sub (local.get $s) (local.get $i) (i32.add (local.get $i) (i32.const 1))))
"#),
    ("$str_at_eq", &[], r#"
;; Whether $t's code units are at $at in $s; $at + $t's length <= $s's.
(func $str_at_eq (param $s (ref null $S)) (param $t (ref null $S)) (param $at i32) (result i32)
  (local $u (ref null $U)) (local $v (ref null $U)) (local $j i32) (local $m i32)
  (local.set $m (struct.get $S 0 (local.get $t)))
  (if (i32.eqz (local.get $m)) (then (return (i32.const 1))))
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $v (call $str_flat (local.get $t)))
  (loop $l
    (if (i32.ne (array.get_u $U (local.get $u) (i32.add (local.get $at) (local.get $j)))
                (array.get_u $U (local.get $v) (local.get $j)))
      (then (return (i32.const 0))))
    (local.set $j (i32.add (local.get $j) (i32.const 1)))
    (br_if $l (i32.lt_u (local.get $j) (local.get $m))))
  (i32.const 1))
"#),
    ("$str_index", &["$str_clamp"], r#"
;; indexOf: where $t first is in $s at or after $from, or -1.
(func $str_index (param $s (ref null $S)) (param $t (ref null $S)) (param $from f64) (result i32)
  (local $u (ref null $U)) (local $v (ref null $U)) (local $i i32) (local $last i32) (local $m i32)
  (local $c i32) (local $j i32)
  (local.set $i (call $str_clamp (local.get $from) (struct.get $S 0 (local.get $s))))
  (local.set $m (struct.get $S 0 (local.get $t)))
  (if (i32.eqz (local.get $m)) (then (return (local.get $i))))
  (local.set $last (i32.sub (struct.get $S 0 (local.get $s)) (local.get $m)))
  (if (i32.lt_s (local.get $last) (i32.const 0)) (then (return (i32.const -1))))
  (local.set $u (call $str_flat (local.get $s)))
  (local.set $v (call $str_flat (local.get $t)))
  (local.set $c (array.get_u $U (local.get $v) (i32.const 0)))
  (block $none
    (loop $scan
      (br_if $none (i32.gt_s (local.get $i) (local.get $last)))
      (if (i32.eq (array.get_u $U (local.get $u) (local.get $i)) (local.get $c))
        (then
          (local.set $j (i32.const 1))
          (block $miss
            (loop $cmp
              (if (i32.eq (local.get $j) (local.get $m)) (then (return (local.get $i))))
              (br_if $miss (i32.ne (array.get_u $U (local.get $u) (i32.add (local.get $i) (local.get $j)))
                                   (array.get_u $U (local.get $v) (local.get $j))))
              (local.set $j (i32.add (local.get $j) (i32.const 1)))
              (br $cmp)))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br $scan)))
  (i32.const -1))
"#),
    ("$str_last_index", &["$str_clamp", "$str_at_eq"], r#"
;; lastIndexOf: where $t last is in $s at or before $from (NaN: anywhere), or -1.
(func $str_last_index (param $s (ref null $S)) (param $t (ref null $S)) (param $from f64) (result i32)
  (local $i i32) (local $last i32)
  (if (f64.ne (local.get $from) (local.get $from)) (then (local.set $from (f64.const inf))))
  (local.set $last (i32.sub (struct.get $S 0 (local.get $s)) (struct.get $S 0 (local.get $t))))
  (if (i32.lt_s (local.get $last) (i32.const 0)) (then (return (i32.const -1))))
  (local.set $i (call $str_clamp (local.get $from) (struct.get $S 0 (local.get $s))))
  (if (i32.gt_s (local.get $i) (local.get $last)) (then (local.set $i (local.get $last))))
  (loop $scan
    (if (call $str_at_eq (local.get $s) (local.get $t) (local.get $i)) (then (return (local.get $i))))
    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
    (br_if $scan (i32.ge_s (local.get $i) (i32.const 0))))
  (i32.const -1))
"#),
    ("$str_starts", &["$str_clamp", "$str_at_eq"], r#"
(func $str_starts (param $s (ref null $S)) (param $t (ref null $S)) (param $pos f64) (result i32)
  (local $at i32)
  (local.set $at (call $str_clamp (local.get $pos) (struct.get $S 0 (local.get $s))))
  (if (i32.gt_u (i32.add (local.get $at) (struct.get $S 0 (local.get $t))) (struct.get $S 0 (local.get $s)))
    (then (return (i32.const 0))))
  (call $str_at_eq (local.get $s) (local.get $t) (local.get $at)))
"#),
    ("$str_ends", &["$str_clamp", "$str_at_eq"], r#"
(func $str_ends (param $s (ref null $S)) (param $t (ref null $S)) (param $end f64) (result i32)
  (local $at i32)
  (local.set $at (i32.sub (call $str_clamp (local.get $end) (struct.get $S 0 (local.get $s)))
                          (struct.get $S 0 (local.get $t))))
  (if (i32.lt_s (local.get $at) (i32.const 0)) (then (return (i32.const 0))))
  (call $str_at_eq (local.get $s) (local.get $t) (local.get $at)))
"#),
    ("$str_repeat", &["$str_sub"], r#"
;; repeat: a negative or infinite count, or a result longer than MAX_LENGTH,
;; is a RangeError in JavaScript, and traps here.
(func $str_repeat (param $s (ref null $S)) (param $x f64) (result (ref null $S))
  (local $n i32) (local $out (ref null $S))
  (if (f64.ne (local.get $x) (local.get $x)) (then (local.set $x (f64.const 0))))
  (local.set $x (f64.trunc (local.get $x)))
  (if (i32.or (f64.lt (local.get $x) (f64.const 0)) (f64.eq (local.get $x) (f64.const inf))) (then unreachable))
  (local.set $out (call $str_sub (local.get $s) (i32.const 0) (i32.const 0)))
  (if (i32.or (f64.eq (local.get $x) (f64.const 0)) (i32.eqz (struct.get $S 0 (local.get $s))))
    (then (return (local.get $out))))
  (if (f64.gt (f64.mul (local.get $x) (f64.convert_i32_u (struct.get $S 0 (local.get $s)))) (f64.const {MAX_LENGTH}))
    (then unreachable))
  (local.set $n (i32.trunc_f64_u (local.get $x)))
  (loop $l
    (if (i32.and (local.get $n) (i32.const 1)) (then (local.set $out (call $str_cat (local.get $out) (local.get $s)))))
    (local.set $n (i32.shr_u (local.get $n) (i32.const 1)))
    (if (local.get $n) (then (local.set $s (call $str_cat (local.get $s) (local.get $s))) (br $l))))
  (local.get $out))
"#),
    ("$str_ws", &[], r#"
;; Whether $c is WhiteSpace or a LineTerminator, which trim removes.
(func $str_ws (param $c i32) (result i32)
  (if (i32.le_u (local.get $c) (i32.const 32))
    (then (return (i32.or (i32.eq (local.get $c) (i32.const 32))
                          (i32.le_u (i32.sub (local.get $c) (i32.const 9)) (i32.const 4))))))
  (if (i32.lt_u (local.get $c) (i32.const 0xa0)) (then (return (i32.const 0))))
  (i32.or
    (i32.or
      (i32.or (i32.eq (local.get $c) (i32.const 0xa0)) (i32.eq (local.get $c) (i32.const 0x1680)))
      (i32.or (i32.le_u (i32.sub (local.get $c) (i32.const 0x2000)) (i32.const 10))
              (i32.le_u (i32.sub (local.get $c) (i32.const 0x2028)) (i32.const 1))))
    (i32.or
      (i32.or (i32.eq (local.get $c) (i32.const 0x202f)) (i32.eq (local.get $c) (i32.const 0x205f)))
      (i32.or (i32.eq (local.get $c) (i32.const 0x3000)) (i32.eq (local.get $c) (i32.const 0xfeff))))))
"#),
    ("$str_trim", &["$str_ws", "$str_sub"], r#"
;; trim ($mode 3), trimStart (1) and trimEnd (2).
(func $str_trim (param $s (ref null $S)) (param $mode i32) (result (ref null $S))
  (local $u (ref null $U)) (local $a i32) (local $b i32)
  (local.set $b (struct.get $S 0 (local.get $s)))
  (if (i32.eqz (local.get $b)) (then (return (local.get $s))))
  (local.set $u (call $str_flat (local.get $s)))
  (if (i32.and (local.get $mode) (i32.const 1))
    (then (block $done (loop $l
      (br_if $done (i32.ge_u (local.get $a) (local.get $b)))
      (br_if $done (i32.eqz (call $str_ws (array.get_u $U (local.get $u) (local.get $a)))))
      (local.set $a (i32.add (local.get $a) (i32.const 1)))
      (br $l)))))
  (if (i32.and (local.get $mode) (i32.const 2))
    (then (block $done (loop $l
      (br_if $done (i32.le_u (local.get $b) (local.get $a)))
      (br_if $done (i32.eqz (call $str_ws (array.get_u $U (local.get $u) (i32.sub (local.get $b) (i32.const 1))))))
      (local.set $b (i32.sub (local.get $b) (i32.const 1)))
      (br $l)))))
  (call $str_sub (local.get $s) (local.get $a) (local.get $b)))
"#),
    ("$str_cmp", &[], r#"
;; -1, 0 or 1 as $a sorts before, with or after $b, by code units.
(func $str_cmp (param $a (ref null $S)) (param $b (ref null $S)) (result i32)
  (local $u (ref null $U)) (local $v (ref null $U)) (local $n i32) (local $i i32) (local $x i32) (local $y i32)
  (local $la i32) (local $lb i32)
  (local.set $la (struct.get $S 0 (local.get $a)))
  (local.set $lb (struct.get $S 0 (local.get $b)))
  (local.set $n (select (local.get $la) (local.get $lb) (i32.lt_u (local.get $la) (local.get $lb))))
  (if (local.get $n) (then
    (local.set $u (call $str_flat (local.get $a)))
    (local.set $v (call $str_flat (local.get $b)))
    (loop $l
      (local.set $x (array.get_u $U (local.get $u) (local.get $i)))
      (local.set $y (array.get_u $U (local.get $v) (local.get $i)))
      (if (i32.ne (local.get $x) (local.get $y))
        (then (return (select (i32.const -1) (i32.const 1) (i32.lt_u (local.get $x) (local.get $y))))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $l (i32.lt_u (local.get $i) (local.get $n))))))
  (i32.sub (i32.gt_u (local.get $la) (local.get $lb)) (i32.lt_u (local.get $la) (local.get $lb))))
"#),
];
