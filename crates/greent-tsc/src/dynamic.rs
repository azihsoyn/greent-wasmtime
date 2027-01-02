//! Operators, properties, methods and calls of an `any`: what they do
//! depends on the values. Functions of the library do the operators. For a
//! method, `$dm_<name>_<n>` calls that of the object's class with its `n`
//! arguments as what the method takes; and `$v_call_<n>` calls any function.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use swc_common::{Span, Spanned, DUMMY_SP};
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Kind, Sig, Slot, Ty, R};

/// What a program does with values of any type, and the functions for it
/// that are there already.
#[derive(Default)]
pub(super) struct Dynamic {
    members: BTreeSet<(String, usize)>,
    /// Those of them that change a list (`CHANGE`).
    changing: BTreeSet<(String, usize)>,
    /// Those of them that are not made yet.
    members_left: BTreeSet<(String, usize)>,
    /// For the methods of arrays, the first array type that has none yet.
    arrays_made: std::collections::BTreeMap<(String, usize), usize>,
    /// How many members and types of arrays there were when all were made.
    arrays_done: (usize, usize),
    /// The numbers of arguments that functions are called with, and for each
    /// how many of them are there: one for no function, and then the first
    /// function types.
    calls: BTreeSet<usize>,
    calls_made: std::collections::BTreeMap<usize, usize>,
    /// The number of arguments of the function that is being made.
    given: usize,
    puts: bool,
    /// What is called with a number in `$site`, for errors.
    sites: Vec<String>,
    site_ids: std::collections::HashMap<String, usize>,
    classes_put: usize,
    arrays_put: usize,
}

impl Dynamic {
    fn member(&mut self, name: &str, n: usize) {
        if self.members.insert((name.to_string(), n)) {
            self.members_left.insert((name.to_string(), n));
            if CHANGE.contains(&name) {
                self.changing.insert((name.to_string(), n));
            }
        }
    }
}

/// For a number of arguments: they are in an array, as one was spread.
const LIST: usize = usize::MAX;

/// What every function has.
fn of_functions(name: &str) -> bool {
    super::function_props::OF_ALL.contains(&name)
}

/// The methods that arrays have and other iterable objects do not.
const OF_LISTS: [&str; 32] = [
    "at", "concat", "every", "fill", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap", "forEach", "includes", "indexOf", "join", "lastIndexOf",
    "map", "pop", "push", "reduce", "reduceRight", "reverse", "shift", "slice", "some", "sort", "splice", "toReversed", "toSorted", "toSpliced", "unshift", "with",
];

/// Classes of the library (without the `__`) whose objects a program never has
/// as values.
const INNER: [&str; 13] = ["Awaited", "Cell", "Shape", "Inbox", "Inspector", "JsonParser", "JsonWriter", "Loop", "Pattern", "Shared", "Sleeper", "Table", "Template"];

/// The methods that change an array, so they are called on the array itself.
const CHANGE: [&str; 8] = ["fill", "pop", "push", "reverse", "shift", "sort", "splice", "unshift"];

fn ident(name: &str) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), DUMMY_SP))
}


fn arg(e: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(e) }
}

/// Argument `i` of a list of arguments, or `or` if it is not there.
fn number_at(i: usize, or: f64) -> ast::CallExpr {
    let n = |x: f64| arg(super::library::number(x, DUMMY_SP));
    call(ident("__numberAt"), vec![arg(ident("%a")), n(i as f64), n(or)])
}

fn call(f: ast::Expr, args: Vec<ast::ExprOrSpread>) -> ast::CallExpr {
    ast::CallExpr { span: DUMMY_SP, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() }
}

impl<'a> Compiler<'a> {
    /// Calls the library's `name` with what is on the stack, of type `l`,
    /// with what the code in `right` gives, and with the number `op`.
    pub(super) fn dynamic_call(&mut self, func: &mut Func, span: Span, name: &str, l: Ty, right: (Ty, String), op: Option<f64>) -> R<Ty> {
        let unknown = self.unknown();
        func.scopes.push(Default::default());
        self.coerce(func, span, unknown, l)?;
        self.bind_local(func, "%l", unknown);
        func.code.push_str(&right.1);
        self.coerce(func, span, unknown, right.0)?;
        self.bind_local(func, "%r", unknown);
        let quick = name == "__plus" && !func.name.starts_with("__");
        if quick {
            let (l, r) = (func.local("%l").expect("just bound").0, func.local("%r").expect("just bound").0);
            func.emit(&format!("local.get {l}\nref.test (ref $Num)\nlocal.get {r}\nref.test (ref $Num)\ni32.and\nif (result eqref)"));
            func.emit(&format!("local.get {l}\nref.cast (ref $Num)\nstruct.get $Num 0\nlocal.get {r}\nref.cast (ref $Num)\nstruct.get $Num 0\nf64.add\nstruct.new $Num\nelse"));
        }
        let mut args = vec![arg(ident("%l")), arg(ident("%r"))];
        args.extend(op.map(|value| arg(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None })))));
        let r = self.call(func, &ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(name))), args, ..Default::default() });
        func.scopes.pop();
        if quick {
            self.coerce(func, span, unknown, r?)?;
            func.emit("end");
            return Ok(unknown);
        }
        r
    }

    /// An array literal of anything.
    pub(super) fn any_array(&mut self, func: &mut Func, span: Span, args: &[ast::ExprOrSpread]) -> R<()> {
        let unknown = self.unknown();
        let list = self.array(unknown);
        let elems = args.iter().cloned().map(Some).collect();
        let loose = std::mem::replace(&mut self.loose, true);
        let got = self.expr_hint(func, &ast::Expr::Array(ast::ArrayLit { span, elems }), Some(list));
        self.loose = loose;
        self.coerce(func, span, list, got?)
    }

    /// The arguments `args` of a call, each of any type, or in one array if
    /// one is spread. Gives their number.
    fn any_args(&mut self, func: &mut Func, span: Span, args: &[ast::ExprOrSpread]) -> R<usize> {
        if args.iter().any(|a| a.spread.is_some()) {
            self.any_array(func, span, args)?;
            return Ok(LIST);
        }
        let unknown = self.unknown();
        for a in args {
            let loose = std::mem::replace(&mut self.loose, true);
            let got = self.expr_hint(func, &a.expr, Some(unknown));
            self.loose = loose;
            self.coerce(func, right_span(&a.expr), unknown, got?)?;
        }
        Ok(args.len())
    }

    /// Notes what the call at `span` calls, in case it is no function.
    pub(super) fn site(&mut self, func: &mut Func, span: Span) {
        if self.javascript.is_empty() {
            return;
        }
        let n = match self.called.get(&(span.lo.0, span.hi.0)) {
            None => 0,
            Some(text) => {
                let next = self.dynamic.sites.len() + 1;
                let n = *self.dynamic.site_ids.entry(text.clone()).or_insert(next);
                if n == next {
                    self.dynamic.sites.push(text.clone());
                }
                n
            }
        };
        func.emit(&format!("i32.const {n}\nglobal.set $site"));
    }

    /// The global `$site`, and the text for its number.
    pub(super) fn site_text(&mut self) -> String {
        let sites = std::mem::take(&mut self.dynamic.sites);
        let shown: Vec<usize> = sites.iter().map(|t| self.lit_index(t.encode_utf16().collect())).collect();
        let empty = self.lit_index(Vec::new());
        let mut out = String::from("(global $site (mut i32) (i32.const 0))\n(func $v_site (result (ref null $S))\n");
        Self::by_number(&mut out, shown.len(), "(i32.sub (global.get $site) (i32.const 1))", &mut |f| format!("(return (call $lit{}))", shown[f]));
        let _ = writeln!(out, "(call $lit{empty}))");
        out
    }

    /// `x.name(args)` with `x`, of any type, on the stack.
    pub(super) fn any_method(&mut self, func: &mut Func, span: Span, name: &str, args: &[ast::ExprOrSpread]) -> R<Ty> {
        self.impure(func);
        if name == "@iterator" && args.is_empty() && self.loose_arrays(func) {
            let unknown = self.unknown();
            return self.library_call(func, span, "__iterate", unknown, Vec::new(), None);
        }
        let n = self.any_args(func, span, args)?;
        self.dynamic.member(name, n);
        self.views = true;
        self.site(func, span);
        func.emit(&format!("call $dm_{}_{n}", super::names::inside(&name)));
        Ok(self.unknown())
    }

    /// Whether functions of the program take their `this` from the caller.
    pub(super) fn takes_this(&self) -> bool {
        self.spec.library.contains("__takeThis")
    }

    /// Keeps the object on the stack as the `this` of the next function that
    /// is called, which is read from one of its fields.
    pub(super) fn keep_this(&self, func: &mut Func, ty: Ty) {
        if self.takes_this() {
            let t = func.temp(ty);
            func.emit(&format!("local.tee {t}"));
            func.this_given = Some((t, ty));
        }
    }

    /// Gives the function in the variable `f`, of type `ty`, its `this`.
    pub(super) fn give_this(&mut self, func: &mut Func, span: Span, (this, of): (String, Ty), f: &str, ty: Ty) -> R<()> {
        let unknown = self.unknown();
        func.scopes.push(Default::default());
        func.emit(&format!("local.get {this}"));
        self.coerce(func, span, unknown, of)?;
        let name = format!("%t{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &name, unknown);
        // Most functions that are no methods take none.
        let asks = self.asks_this(&f.replace("local.get ", ""));
        func.emit(&format!("{asks}if"));
        func.emit(&format!("local.get {f}"));
        self.library_call(func, span, "__giveThis", ty, vec![arg(ident(&name))], None)?;
        func.emit("end");
        func.scopes.pop();
        Ok(())
    }

    /// `f(args)` with `f`, of any type, on the stack.
    pub(super) fn any_call(&mut self, func: &mut Func, span: Span, args: &[ast::ExprOrSpread]) -> R<Ty> {
        self.impure(func);
        let this = func.this_given.take().map(|t| (t, func.temp(self.unknown())));
        if let Some((_, f)) = &this {
            func.emit(&format!("local.tee {f}"));
        }
        let n = self.any_args(func, span, args)?;
        if let Some((this, f)) = this {
            let unknown = self.unknown();
            self.give_this(func, span, this, &f, unknown)?;
        }
        self.dynamic.calls.insert(n);
        self.views = true;
        self.site(func, span);
        func.emit(&format!("call $v_call_{n}"));
        Ok(self.unknown())
    }

    /// `x.name` or `x[key]` with `x`, of any type, on the stack.
    pub(super) fn any_member(&mut self, func: &mut Func, span: Span, prop: &ast::MemberProp, obj: Ty) -> R<Ty> {
        match prop {
            ast::MemberProp::Ident(p) => {
                let (get, unknown) = (format!("get.{}", p.sym), self.unknown());
                self.coerce(func, span, unknown, obj)?;
                self.impure(func);
                self.views = true;
                func.emit(&format!("call $dm_{}_0", super::names::inside(&get)));
                self.dynamic.member(&get, 0);
                return Ok(unknown);
            }
            ast::MemberProp::Computed(c) if !matches!(strip(&c.expr), ast::Expr::Lit(ast::Lit::Str(_))) => {
                return self.any_element(func, span, &c.expr, obj);
            }
            // `x["go"]` is `x.go`.
            ast::MemberProp::Computed(c) if !func.name.starts_with("__") => {
                if let ast::Expr::Lit(ast::Lit::Str(s)) = strip(&c.expr) {
                    let name = s.value.to_string_lossy();
                    if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with("__") {
                        let prop = ast::MemberProp::Ident(ast::IdentName::new((*name).into(), c.span));
                        return self.any_member(func, span, &prop, obj);
                    }
                    // As with a key that is only known when the program runs.
                    if self.in_javascript && name != "__proto__" {
                        return self.any_element(func, span, &c.expr, obj);
                    }
                }
            }
            _ => {}
        }
        let Some(key) = super::records::key_of(prop, span) else { return self.err(span, "this property is not supported yet") };
        self.library_call(func, span, "__property", obj, vec![arg(key)], None)
    }

    /// `x[key]` for the `x` of any type on the stack. That of an array is
    /// read by one function (`views.rs`), others in the library.
    pub(super) fn any_element(&mut self, func: &mut Func, span: Span, key: &ast::Expr, obj: Ty) -> R<Ty> {
        let unknown = self.unknown();
        self.impure(func);
        self.coerce(func, span, unknown, obj)?;
        let n = func.label_ids;
        func.label_ids += 1;
        func.scopes.push(Default::default());
        let (x, i) = (format!("%x{n}"), format!("%i{n}"));
        self.bind_local(func, &x, unknown);
        let got = self.expr(func, key)?;
        let number = matches!(got, Ty::Num | Ty::Int);
        if got == Ty::Int {
            func.emit("f64.convert_i32_s");
        } else if !number {
            self.coerce(func, span, unknown, got)?;
        }
        self.bind_local(func, &i, if number { Ty::Num } else { unknown });
        let (x_at, i_at) = (func.local(&x).expect("just bound").0, func.local(&i).expect("just bound").0);
        self.views = true;
        let found = func.temp(Ty::Bool);
        if number {
            func.emit(&format!("local.get {x_at}\nlocal.get {i_at}\ncall $v_at"));
        } else {
            func.emit(&format!("local.get {i_at}\nref.test (ref $Num)\nif (result eqref i32)\nlocal.get {x_at}\nlocal.get {i_at}\nref.cast (ref $Num)\nstruct.get $Num 0\ncall $v_at\nelse\nref.null none\ni32.const 0\nend"));
        }
        let v = func.temp(unknown);
        func.emit(&format!("local.set {found}\nlocal.set {v}\nlocal.get {found}\nif (result eqref)\nlocal.get {v}\nelse"));
        self.expr(func, &ident(&x))?;
        let r = self.library_call(func, span, "__indexed", unknown, vec![arg(ident(&i))], None);
        func.emit("end");
        func.scopes.pop();
        r
    }

    /// Whether `c` is a class of the program that says nothing of `name`
    /// (`None` if it is computed): JavaScript looks as it runs.
    fn not_in_class(&self, c: usize, name: Option<&str>) -> bool {
        let k = &self.classes[c];
        let shape = k.name.starts_with(super::infer::SHAPE);
        if k.generic.is_some() || (k.object.is_some() && !shape) || self.is_tuple(c) || self.is_match(Ty::Obj(c)) || self.record_value(Ty::Obj(c)).is_some() {
            return false;
        }
        let Some(name) = name else { return !self.has_elements(Ty::Obj(c)) };
        self.without(c, name)
    }

    /// The object on the stack, of type `ty`, before its member `prop` is
    /// used in JavaScript: null and undefined throw, and what has no such
    /// member becomes an `any`.
    pub(super) fn holder(&mut self, func: &mut Func, of: &ast::Expr, ty: Ty, prop: &ast::MemberProp, sets: bool) -> R<Ty> {
        let span = right_span(of);
        if let (Some((i, items)), Ty::Obj(c)) = (self.list_of(ty), ty) {
            // What the class does not have itself is that of its array.
            let own = match prop {
                ast::MemberProp::Ident(p) => !self.without(c, &p.sym),
                ast::MemberProp::PrivateName(_) => true,
                ast::MemberProp::Computed(_) => field(prop).is_some_and(|n| n.starts_with('@') || !self.without(c, &n)),
            };
            if !own {
                func.emit(&self.get_field(c, i));
                return Ok(items);
            }
        }
        if !self.loose_arrays(func) {
            return Ok(ty);
        }
        let name = field(prop);
        let rest = self.non_nullish(ty);
        if let Ty::Arr(_) = rest {
            return self.there(func, span, ty, "__noObject", &name.unwrap_or("0".into()), sets);
        }
        if let Ty::Union(_) = rest {
            // Objects of several types, which may not have it.
            let unknown = self.unknown();
            self.coerce(func, span, unknown, ty)?;
            return Ok(unknown);
        }
        if let (Ty::Fn(_), false) = (rest, name.as_deref().is_some_and(of_functions)) {
            let unknown = self.unknown();
            self.coerce(func, span, unknown, ty)?;
            return Ok(unknown);
        }
        let Ty::Obj(c) = rest else { return Ok(ty) };
        if self.not_in_class(c, name.as_deref()) {
            let unknown = self.unknown();
            self.coerce(func, span, unknown, ty)?;
            return Ok(unknown);
        }
        let Some(name) = name else {
            if rest != ty {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, ty)?;
                return Ok(unknown);
            }
            return Ok(ty);
        };
        self.there(func, span, ty, "__noObject", &name, sets)
    }

    /// `x.name` in JavaScript, with `x` on the stack, which is one of
    /// several object literals: the field of the one it is, or undefined.
    /// `None`, with `x` still there, if it can be anything else.
    pub(super) fn shapes_read(&mut self, func: &mut Func, m: &ast::MemberExpr, ty: Ty) -> R<Option<Ty>> {
        let (Ty::Union(u), Some(name)) = (self.non_nullish(ty), field(&m.prop)) else { return Ok(None) };
        let mut shapes = Vec::new();
        for t in self.members(u) {
            match t {
                Ty::Obj(c) if self.classes[c].name.starts_with(super::infer::SHAPE) && !self.open(c) => shapes.push((c, self.field(c, &name))),
                _ => return Ok(None),
            }
        }
        if !self.loose_arrays(func) || super::infer::OF_ALL.contains(&&*name) || shapes.iter().all(|s| s.1.is_none()) {
            return Ok(None);
        }
        self.there(func, right_span(&m.obj), ty, "__noObject", &name, false)?;
        let mut types: Vec<Ty> = shapes.iter().map(|s| s.1.map_or(Ty::Undef, |f| f.1)).collect();
        types.sort_by_key(|t| format!("{t:?}"));
        types.dedup();
        let gives = match &types[..] {
            [t] => *t,
            t if t.iter().all(|t| matches!(t, Ty::Num | Ty::Int)) => Ty::Num,
            t if t.iter().all(|t| matches!(t, Ty::Num | Ty::Int | Ty::Opt | Ty::Undef)) => Ty::Opt,
            _ => self.union_of(types),
        };
        func.emit(&format!("block $read (param eqref) (result {})", self.wt(gives)));
        for (c, f) in &shapes {
            let Some((i, t)) = *f else { continue };
            let cn = self.cname(*c);
            func.emit(&format!("block $other (param eqref) (result eqref)\nbr_on_cast_fail $other eqref (ref ${cn})\nstruct.get ${cn} {i}"));
            match (t, gives) {
                (Ty::Int, Ty::Num | Ty::Opt) => func.emit("f64.convert_i32_s"),
                (_, Ty::Union(_)) => func.code.push_str(super::unions::to_union_code(t)),
                _ => {}
            }
            func.emit("br $read\nend");
        }
        if shapes.iter().all(|s| s.1.is_some()) {
            func.emit("unreachable\nend");
        } else {
            func.emit(&format!("drop\n{}\nend", self.undefined_of(gives)));
        }
        Ok(Some(gives))
    }

    /// The value of `of` on the stack, of type `ty`, before it is iterated in
    /// JavaScript: null and undefined throw.
    pub(super) fn iterable(&mut self, func: &mut Func, of: &ast::Expr, ty: Ty) -> R<Ty> {
        if !self.loose_arrays(func) || self.is_unknown(ty) {
            return Ok(ty);
        }
        if let Ty::Arr(_) = self.non_nullish(ty) {
            let name = match strip(of) {
                ast::Expr::Ident(i) => i.sym.to_string(),
                ast::Expr::Array(_) | ast::Expr::New(_) => return Ok(ty),
                _ => String::new(),
            };
            return self.there(func, of.span(), ty, "__notIterable", &name, false);
        }
        if let Some(c) = self.library_class(ty, "RegExpMatchArray") {
            // With `undefined` for the groups that did not match.
            let (i, items) = self.field(c, "items").expect("it has one");
            func.emit(&self.get_field(c, i));
            return Ok(items);
        }
        let shape = matches!(ty, Ty::Obj(c) if self.classes[c].name.starts_with(super::infer::SHAPE));
        if matches!(ty, Ty::Union(_)) || shape || self.found_later(func, ty) {
            let unknown = self.unknown();
            self.coerce(func, of.span(), unknown, ty)?;
            return Ok(unknown);
        }
        Ok(ty)
    }

    /// Throws, with the library's `throws`, if the object or array on the
    /// stack is null or undefined.
    fn there(&mut self, func: &mut Func, span: Span, ty: Ty, throws: &str, name: &str, sets: bool) -> R<Ty> {
        let rest = self.non_nullish(ty);
        let union = rest != ty;
        let one = self.wt(rest);
        // One cast tells the object from null and undefined.
        let cast = union && one.starts_with("(ref null $");
        let x = if union && !cast { func.temp(ty) } else { String::new() };
        if cast {
            let there = one.replace("ref null", "ref");
            func.emit(&format!("block $there (param eqref) (result {there})\nbr_on_cast $there eqref {there}"));
        } else if !union {
            // It can be null. The branch is the only test: a read needs none
            // of its own after it.
            let of = self.wt(ty);
            func.emit(&format!("block $there (param {of}) (result {})\nbr_on_non_null $there\nref.null none", of.replace("ref null", "ref")));
        } else {
            func.emit(&format!("local.tee {x}\nref.is_null\nlocal.get {x}\nref.test (ref $Und)\ni32.or\nif\nlocal.get {x}"));
        }
        let text = |s: &str| arg(ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: s.into(), raw: None })));
        let sets = arg(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: sets })));
        let unknown = self.unknown();
        self.library_call(func, span, throws, if union { ty } else { unknown }, vec![text(name), sets], None)?;
        if cast || !union {
            func.emit("unreachable\nend");
            return Ok(rest);
        }
        func.emit(&format!("end\nlocal.get {x}"));
        Ok(self.non_null(func, ty))
    }

    /// `x.name = value` where `x` is of any type; `None` if it is not.
    pub(super) fn any_assign(&mut self, func: &mut Func, span: Span, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Option<Ty>> {
        let obj = self.aside(func, &m.obj)?.0;
        if self.has_elements(obj) && matches!(m.prop, ast::MemberProp::Computed(_)) {
            return Ok(None);
        }
        let array = if self.loose_arrays(func) { self.non_nullish(obj) } else { obj };
        let element = matches!((array, &m.prop), (Ty::Arr(_), ast::MemberProp::Computed(_)));
        let absent = matches!(self.non_nullish(obj), Ty::Obj(c) if self.not_in_class(c, field(&m.prop).as_deref()));
        let rest = self.non_nullish(obj);
        let absent = absent || matches!((rest, &m.prop), (Ty::Arr(_), ast::MemberProp::Ident(p)) if &*p.sym != "length");
        let absent = absent || matches!(rest, Ty::Fn(_)) || rest != obj && (self.record_value(rest).is_some() || self.is_typed(rest)) || matches!(rest, Ty::Union(_));
        // `s._write = f`: the function goes to the table of `s`.
        let absent = absent || matches!((rest, field(&m.prop)), (Ty::Obj(c), Some(n)) if self.field(c, super::grown::MORE).is_some() && self.field(c, &n).is_none() && self.classes[c].methods.contains_key(&n));
        if !(self.is_unknown(obj) || ((element || absent) && self.loose_arrays(func))) {
            return Ok(None);
        }
        if let (true, Ty::Arr(k)) = (element, array) {
            if k >= super::typed::STORES.len() {
                if let Some(ty) = self.element_store(func, k, m, op, right, keep)? {
                    return Ok(Some(ty));
                }
            }
        }
        let unknown = self.unknown();
        func.scopes.push(Default::default());
        let n = func.label_ids;
        func.label_ids += 1;
        let (o, v) = (format!("%o{n}"), format!("%v{n}"));
        let got = self.expr(func, &m.obj)?;
        self.coerce(func, span, unknown, got)?;
        self.bind_local(func, &o, unknown);
        let key = match &m.prop {
            ast::MemberProp::Computed(c) if !matches!(strip(&c.expr), ast::Expr::Lit(ast::Lit::Str(_))) => {
                let k = format!("%k{n}");
                let got = self.expr(func, &c.expr)?;
                self.coerce(func, span, unknown, got)?;
                self.bind_local(func, &k, unknown);
                ident(&k)
            }
            p => match super::records::key_of(p, span) {
                Some(key) => key,
                None => return self.err(span, "this property is not supported yet"),
            },
        };
        if let Some(op) = op {
            // The object and the key are computed once.
            let prop = match &m.prop {
                ast::MemberProp::Computed(_) => ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(key) }),
                p => p.clone(),
            };
            let target = ast::MemberExpr { span, obj: Box::new(ident(&o)), prop };
            let ty = if super::values::is_logical(op) {
                self.logical_store(func, span, &target, op, right, keep)
            } else {
                self.assign_op(func, span, &ast::Expr::Member(target), op, right, keep)
            };
            func.scopes.pop();
            return ty.map(Some);
        }
        let loose = std::mem::replace(&mut self.loose, true);
        let got = self.expr_hint(func, right, Some(unknown));
        self.loose = loose;
        self.coerce(func, right_span(right), unknown, got?)?;
        self.bind_local(func, &v, unknown);
        self.expr(func, &ident(&o))?;
        match field(&m.prop).map(|p| format!("set.{p}")) {
            Some(set) => self.any_method(func, span, &set, &[arg(ident(&v))])?,
            None => self.any_method(func, span, "__put", &[arg(key), arg(ident(&v))])?,
        };
        func.emit("drop");
        if keep {
            self.expr(func, &ident(&v))?;
        }
        func.scopes.pop();
        Ok(Some(if keep { unknown } else { Ty::Void }))
    }

    /// Turns the value of any type on the stack into a `ty` for a parameter
    /// or field: numbers stay numbers, and functions get an adapter.
    fn give(&mut self, func: &mut Func, ty: Ty) -> R<()> {
        let unknown = self.unknown();
        let f = match ty {
            Ty::Num | Ty::Int => "__asNumber",
            Ty::Str => "__asString",
            Ty::Bool => "__asBoolean",
            t if self.is_unknown(t) => return Ok(()),
            Ty::Fn(f) => return self.give_function(func, f),
            Ty::Union(u) => {
                let fns: Vec<Ty> = self.members(u).into_iter().filter(|m| matches!(m, Ty::Fn(_))).collect();
                if let [Ty::Fn(f)] = fns[..] {
                    let v = func.temp(unknown);
                    func.emit(&format!("local.tee {v}\ncall $is_fn\nif (result eqref)\nlocal.get {v}"));
                    self.views = true;
                    self.give_function(func, f)?;
                    func.emit(&format!("else\nlocal.get {v}"));
                    self.take(func, ty);
                    func.emit("end");
                    return Ok(());
                }
                self.take(func, ty);
                return Ok(());
            }
            // The memory of a typed array is in no variable of the program.
            Ty::Arr(k) if k < super::typed::STORES.len() => {
                func.emit("unreachable");
                return Ok(());
            }
            t => {
                self.take(func, t);
                return Ok(());
            }
        };
        self.library_call(func, DUMMY_SP, f, unknown, Vec::new(), None)?;
        Ok(())
    }

    /// Turns the `got` on the stack into a `want` for a parameter. In
    /// JavaScript a function of any type can be given.
    pub(super) fn pass(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<()> {
        match want {
            Ty::Fn(f) if self.loose_arrays(func) && got != Ty::Void && (self.is_unknown(got) || !matches!(got, Ty::Fn(_)) && !self.assignable(want, got)) => {
                self.views = true;
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.give_function(func, f)
            }
            _ => self.coerce(func, span, want, got),
        }
    }

    /// The `got` on the stack as a `want` for `callee`, a function of the
    /// language, which JavaScript can give anything.
    pub(super) fn for_language(&mut self, func: &mut Func, span: Span, callee: &str, want: Ty, got: Ty) -> R<()> {
        let unknown = self.unknown();
        let either = |me: &Self| matches!(want, Ty::Union(u) if matches!(me.members(u)[..], [Ty::Str, Ty::Fn(_)] | [Ty::Fn(_), Ty::Str]));
        // `null` can be in a variable of most types, but these are not among them.
        let has_null = got == Ty::Null || matches!(got, Ty::Union(u) if self.members(u).contains(&Ty::Null));
        let null = !matches!(want, Ty::Fn(_) | Ty::Str | Ty::Num | Ty::Int | Ty::Opt) && !either(self) || !has_null;
        let some = matches!(want, Ty::Union(u) if matches!(self.members(u)[..], [Ty::Undef, Ty::Fn(_)] | [Ty::Fn(_), Ty::Undef]));
        let how = match want {
            _ if got == Ty::Void || self.assignable(want, got) && !self.is_unknown(got) && null => None,
            Ty::Fn(_) if callee.contains("ort") => Some("__asOrder"),
            Ty::Fn(_) if callee.starts_with("EventEmitter.") => Some("__asListener"),
            Ty::Fn(_) if matches!(callee, "__setTimeoutOf" | "__setIntervalOf" | "__setImmediateOf" | "__setTimeout" | "__setInterval" | "__setImmediate" | "__queueMicrotask") => Some("__asJob"),
            Ty::Fn(_) => Some("__asCallback"),
            Ty::Str => Some("__asText"),
            Ty::Num | Ty::Int => Some("__valueToNumber"),
            Ty::Opt => Some("__asSomeNumber"),
            _ if either(self) => Some("__asReplacement"),
            _ if some && callee.contains("ort") => Some("__asOrder"),
            _ if some && callee.contains("JSON") => Some("__asReviver"),
            _ if callee.starts_with("Promise__") => Some("__asReviver"),
            _ => None,
        };
        let Some(how) = how else { return self.pass(func, span, want, got) };
        self.views = true;
        self.coerce(func, span, unknown, got)?;
        let got = self.library_call(func, span, how, unknown, Vec::new(), None)?;
        if let (true, Ty::Union(_)) = (self.is_unknown(got), want) {
            return self.give(func, want);
        }
        self.pass(func, span, want, got)
    }

    /// The function on the stack as one of type `f`.
    fn give_function(&mut self, func: &mut Func, f: usize) -> R<()> {
        let unknown = self.unknown();
        let sig = self.sig_of(f);
        func.scopes.push(Default::default());
        let n = func.label_ids;
        func.label_ids += 1;
        let v = format!("%f{n}");
        // The adapter captures it.
        func.captured.insert(v.clone());
        self.bind_local(func, &v, unknown);
        self.expr(func, &ident(&v))?;
        func.emit(&format!("i32.const {f}\ncall $fn_is\nif (result (ref null $CL))"));
        self.expr(func, &ident(&v))?;
        func.emit("ref.cast (ref $CL)\nelse");
        let names: Vec<String> = (0..sig.params.len()).map(|i| format!("%p{n}_{i}")).collect();
        let mut params: Vec<ast::Pat> = names.iter().map(|p| ast::Pat::Ident(ast::Ident::new_no_ctxt(p.as_str().into(), DUMMY_SP).into())).collect();
        let mut elems: Vec<_> = names.iter().map(|p| Some(arg(ident(p)))).collect();
        if let (true, Some(p), Some(Some(e))) = (sig.rest, params.pop(), elems.last_mut()) {
            params.push(ast::Pat::Rest(ast::RestPat { span: DUMMY_SP, dot3_token: DUMMY_SP, arg: Box::new(p), type_ann: None }));
            e.spread = Some(DUMMY_SP);
        } else {
            params = names.iter().map(|p| ast::Pat::Ident(ast::Ident::new_no_ctxt(p.as_str().into(), DUMMY_SP).into())).collect();
        }
        let own_this = sig.this && !elems.is_empty();
        if own_this {
            // Its first parameter is its `this`.
            elems.remove(0);
            params[0] = ast::Pat::Ident(ast::Ident::new_no_ctxt(super::applied::THIS.into(), DUMMY_SP).into());
        }
        let list = ast::Expr::Array(ast::ArrayLit { span: DUMMY_SP, elems });
        let (mut callee, mut args, mut span) = ("__call", vec![arg(ident(&v)), arg(list)], DUMMY_SP);
        if own_this {
            callee = "__callThis";
            args.insert(1, arg(ident(super::applied::THIS)));
        } else if self.takes_this() {
            // It passes on its `this`.
            (callee, span) = ("__callThis", super::this::AROUND);
            args.insert(1, arg(ast::Expr::Call(call(ident("__takeThis"), Vec::new()))));
        }
        let mut body = ast::Expr::Call(call(ident(callee), args));
        if sig.ret != Ty::Void && !self.is_unknown(sig.ret) {
            body = ast::Expr::Call(call(ident("__give"), vec![arg(body)]));
        }
        let body = if sig.ret == Ty::Void {
            let s = ast::Stmt::Expr(ast::ExprStmt { span: DUMMY_SP, expr: Box::new(body) });
            ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: DUMMY_SP, stmts: vec![s], ..Default::default() })
        } else {
            ast::ArrowFunctionBody::Expr(Box::new(body))
        };
        let arrow = ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(body), ..Default::default() });
        let before = self.fn_table.len();
        let got = self.expr_hint(func, &arrow, Some(Ty::Fn(f)))?;
        if self.fn_table.len() > before {
            self.given.insert(self.fn_table.len() - 1);
        }
        self.coerce(func, DUMMY_SP, Ty::Fn(f), got)?;
        func.emit("end");
        func.scopes.pop();
        Ok(())
    }

    /// `__give(x)`: `x` as what is expected; `__call(f, args)`; and
    /// `__putAt(x, i, v)`: stores in field or element `i`.
    pub(super) fn dynamic_intrinsic(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str, hint: Option<Ty>) -> R<Option<Ty>> {
        let unknown = self.unknown();
        if !matches!(name, "__give" | "__call" | "__putAt") {
            return Ok(None);
        }
        self.impure(func);
        self.views = true;
        let got = self.expr_hint(func, &c.args[0].expr, Some(unknown))?;
        self.coerce(func, c.span, unknown, got)?;
        if name == "__give" {
            let Some(want) = hint else { return Ok(Some(unknown)) };
            self.give(func, want)?;
            return Ok(Some(if want == Ty::Int { Ty::Num } else { want }));
        }
        if name == "__call" {
            let n = match strip(&c.args[1].expr) {
                ast::Expr::Array(a) if a.elems.iter().all(|e| e.is_some()) => {
                    let args: Vec<_> = a.elems.iter().flatten().cloned().collect();
                    self.any_args(func, c.span, &args)?
                }
                e => {
                    let list = self.array(unknown);
                    let got = self.expr_hint(func, e, Some(list))?;
                    self.coerce(func, c.span, list, got)?;
                    LIST
                }
            };
            self.dynamic.calls.insert(n);
            self.site(func, DUMMY_SP);
            func.emit(&format!("call $v_call_{n}"));
            return Ok(Some(unknown));
        }
        self.operand32(func, &c.args[1].expr)?;
        let got = self.expr_hint(func, &c.args[2].expr, Some(unknown))?;
        self.coerce(func, c.span, unknown, got)?;
        self.dynamic.puts = true;
        func.emit("call $v_put");
        Ok(Some(Ty::Void))
    }

    /// A function of the value `$p_x` and `n` arguments.
    fn piece(&mut self, name: &str, n: usize) -> (Func, Vec<(String, Ty)>) {
        let unknown = self.unknown();
        let mut func = Func::new(name, Kind::Plain, unknown);
        let mut params = vec![("%x".to_string(), "$p_x".to_string(), unknown)];
        if n == LIST {
            params.push(("%a".into(), "$p_a".into(), self.array(unknown)));
        } else {
            params.extend((0..n).map(|i| (format!("%g{i}"), format!("$p_a{i}"), unknown)));
        }
        self.dynamic.given = n;
        for (i, (name, wasm, ty)) in params.iter().enumerate() {
            func.scopes[0].insert(name.clone(), (wasm.clone(), *ty, Slot::Param(i)));
        }
        func.scopes.push(Default::default());
        (func, params.into_iter().map(|p| (p.1, p.2)).collect())
    }

    /// Pushes argument `i`, or `undefined`.
    fn piece_value(&mut self, func: &mut Func, i: usize) -> R<()> {
        match self.dynamic.given {
            LIST => {
                let number = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: DUMMY_SP, value: i as f64, raw: None }));
                self.call(func, &call(ident("__argument"), vec![arg(ident("%a")), arg(number)]))?;
            }
            n if i < n => func.emit(&format!("local.get $p_a{i}")),
            _ => func.emit("global.get $undef"),
        }
        Ok(())
    }

    /// Makes `%a` the array of the arguments from number `from` on.
    fn piece_list(&mut self, func: &mut Func, from: usize) -> R<()> {
        let unknown = self.unknown();
        let list = self.array(unknown);
        if self.dynamic.given == LIST {
            if from == 0 {
                return Ok(());
            }
            let number = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: DUMMY_SP, value: from as f64, raw: None }));
            self.call(func, &call(ident("__arguments"), vec![arg(ident("%a")), arg(number)]))?;
        } else {
            let args: Vec<_> = (from..self.dynamic.given).map(|i| arg(ident(&format!("%g{i}")))).collect();
            self.any_array(func, DUMMY_SP, &args)?;
        }
        self.bind_local(func, "%a", list);
        Ok(())
    }

    /// The number of `name` in `__near` and `__found` of the library, or 0 if
    /// there are too many.
    fn near(&self, name: &str) -> ast::ExprOrSpread {
        arg(ast::Expr::Lit(ast::Lit::Num((self.near_number(name) as f64).into())))
    }

    /// The number of a name in the program; 0 if there are too many.
    fn near_number(&self, name: &str) -> usize {
        let mut names = self.near_names.borrow_mut();
        let next = names.len() + 1;
        *names.entry(name.to_string()).or_insert(if next < 4096 { next } else { 0 })
    }

    /// Pushes argument `i` as a `ty`, and binds it: gives its name.
    fn piece_arg(&mut self, func: &mut Func, i: usize, ty: Ty) -> R<String> {
        self.piece_value(func, i)?;
        self.give(func, ty)?;
        let name = format!("%a{i}");
        self.bind_local(func, &name, if ty == Ty::Int { Ty::Num } else { ty });
        Ok(name)
    }

    /// The arguments from number `i` on as a `ty`, an array.
    fn piece_rest(&mut self, func: &mut Func, i: usize, ty: Ty) -> R<ast::ExprOrSpread> {
        let unknown = self.unknown();
        func.scopes.push(Default::default());
        self.piece_list(func, i)?;
        let got = self.expr(func, &ident("%a"))?;
        func.scopes.pop();
        self.coerce(func, DUMMY_SP, unknown, got)?;
        self.take(func, ty);
        let name = format!("%a{i}");
        self.bind_local(func, &name, ty);
        Ok(ast::ExprOrSpread { spread: Some(DUMMY_SP), expr: Box::new(ident(&name)) })
    }

    /// Returns what is on the stack.
    pub(super) fn piece_return(&mut self, func: &mut Func, ty: Ty) -> R<()> {
        if ty == Ty::Void {
            func.emit("global.get $undef");
        } else {
            let unknown = self.unknown();
            self.coerce(func, DUMMY_SP, unknown, ty)?;
        }
        func.emit("return");
        Ok(())
    }

    /// Makes one function that is wanted and not there; `false` if all are.
    pub(super) fn dynamic_step(&mut self, out: &mut String) -> R<bool> {
        if let Some((name, n)) = self.dynamic.members_left.pop_first() {
            out.push_str(&self.any_member_func(&name, n)?);
            return Ok(true);
        }
        let first = super::typed::STORES.len();
        let arrays = self.arrays.borrow().len();
        let sizes = (self.dynamic.changing.len(), arrays);
        let next = if self.dynamic.arrays_done == sizes {
            None
        } else {
            self.dynamic.changing.iter().find_map(|of| {
                let k = self.dynamic.arrays_made.get(of).copied().unwrap_or(first);
                (k < arrays).then(|| (of.clone(), k))
            })
        };
        if let Some(((name, n), k)) = next {
            self.dynamic.arrays_made.insert((name.clone(), n), k + 1);
            out.push_str(&self.array_member_func(&name, n, k)?);
            return Ok(true);
        }
        self.dynamic.arrays_done = sizes;
        let types = self.fn_types.borrow().len();
        // First the one for no function, then one for each type.
        let next = self.dynamic.calls.iter().map(|n| (*n, self.dynamic.calls_made.get(n).copied().unwrap_or(0))).find(|(_, made)| *made <= types);
        if let Some((n, made)) = next {
            self.dynamic.calls_made.insert(n, made + 1);
            let f = made.checked_sub(1);
            let name = f.map_or(format!("v_none_{n}"), |f| format!("v_call_{n}_{f}"));
            let (mut func, params) = self.piece(&name, n);
            match f.map(|f| (f, self.sig_of(f))) {
                None => {
                    let ty = self.call(&mut func, &call(ident("__notCalled"), vec![arg(ident("%x"))]))?;
                    self.piece_return(&mut func, ty)?;
                }
                Some((_, sig)) if sig.infer => func.emit("unreachable"),
                Some((f, mut sig)) => {
                    func.emit("local.get $p_x\nref.cast (ref null $CL)");
                    self.bind_local(&mut func, "%f", Ty::Fn(f));
                    // Such a call says nothing of `this`.
                    let this = sig.this.then(|| sig.params.remove(0));
                    let mut args = self.piece_args(&mut func, &sig, sig.params.len(), "")?;
                    if this.is_some() {
                        args.insert(0, arg(ast::Expr::Lit(ast::Lit::Null(ast::Null { span: DUMMY_SP }))));
                    }
                    let ty = self.call(&mut func, &call(ident("%f"), args))?;
                    self.piece_return(&mut func, ty)?;
                }
            }
            out.push_str(&self.render("", &name, &params, &func));
            return Ok(true);
        }
        if self.dynamic.puts {
            let (c, a) = (self.dynamic.classes_put, first + self.dynamic.arrays_put);
            if c < self.classes.len() {
                self.dynamic.classes_put += 1;
                out.push_str(&self.put_func(Ty::Obj(c), &format!("v_put_{c}"))?);
                return Ok(true);
            }
            if a < self.arrays.borrow().len() {
                self.dynamic.arrays_put += 1;
                out.push_str(&self.put_func(Ty::Arr(a), &format!("v_put_A{a}"))?);
                return Ok(true);
            }
        }
        if !self.dynamic.calls.is_empty() && !self.in_javascript {
            self.want_any_versions();
        }
        Ok(false)
    }

    fn piece_args(&mut self, func: &mut Func, sig: &Sig, n: usize, key: &str) -> R<Vec<ast::ExprOrSpread>> {
        let mut args = Vec::new();
        let func_of = |me: &Self, t: Ty| matches!(t, Ty::Fn(_)) || matches!(t, Ty::Union(u) if me.members(u).iter().any(|m| matches!(m, Ty::Fn(_))));
        for (i, ty) in sig.params.iter().enumerate().take(n) {
            if sig.rest && i + 1 == sig.params.len() {
                args.push(self.piece_rest(func, i, *ty)?);
            } else if !func_of(self, *ty) || !checks(key) {
                args.push(arg(ident(&self.piece_arg(func, i, *ty)?)));
            } else {
                // What no function is stays what it is until here.
                let (unknown, name) = (self.unknown(), format!("%a{i}"));
                self.piece_value(func, i)?;
                self.for_language(func, DUMMY_SP, key, *ty, unknown)?;
                self.bind_local(func, &name, *ty);
                args.push(arg(ident(&name)));
            }
        }
        Ok(args)
    }

    /// Whether `$dm_<name>_<n>` asks a record first (`record_first`).
    fn in_records(&self, name: &str, n: usize) -> bool {
        let p = name.strip_prefix("get.").or_else(|| name.strip_prefix("set.")).unwrap_or(name);
        self.decls.contains_key("__overHere") && n != LIST && !name.starts_with("__") && !p.starts_with('@') && !p.contains('.') && !super::infer::OF_ALL.contains(&p)
    }

    /// `$dm_<name>_<n>`, which tries a quick way (`quick.rs`) before it calls
    /// `$dm_<name>_<n>_slow`: a small function keeps few registers.
    fn quick_member_func(&mut self, name: &str, n: usize) -> R<Option<String>> {
        let place = name.strip_prefix("get.").or_else(|| name.strip_prefix("set."));
        let number = if self.in_records(name, n) { self.near_number(place.unwrap_or(name)) } else { 0 };
        if number == 0 {
            return Ok(None);
        }
        let shown = format!("dm_{}_{n}", super::names::inside(&name));
        let (mut func, params) = self.piece(&shown, n);
        let has = match place {
            Some(_) if name.starts_with("get.") => self.quick_get(&mut func, number)?,
            Some(_) => self.quick_set(&mut func, number)?,
            None => self.quick_method(&mut func, number, n)?,
        };
        if !has {
            return Ok(None);
        }
        if !name.starts_with("set.") && self.own_properties() {
            self.quick_own(&mut func, place.unwrap_or(name), number)?;
        }
        func.emit(&format!("local.get $p_x{}\ncall ${shown}_slow", passed(n)));
        Ok(Some(self.render("", &shown, &params, &func)))
    }

    /// `$dm_<name>_<n>`.
    fn any_member_func(&mut self, name: &str, n: usize) -> R<String> {
        let mut shown = format!("dm_{}_{n}", super::names::inside(&name));
        let quick = self.quick_member_func(name, n)?;
        if quick.is_some() {
            shown += "_slow";
        }
        let (mut func, params) = self.piece(&shown, n);
        self.views = true;
        func.raw_locals.push(("$id".into(), "i32".into()));
        // A getter that gives what is called has calls of its own.
        let names_site = super::base::on() && !name.contains('.') && !name.starts_with("__");
        if names_site {
            func.raw_locals.push(("$at".into(), "i32".into()));
            func.emit("global.get $site\nlocal.set $at");
        }
        self.record_first(&mut func, name, n)?;
        if self.has_proxies() && !name.contains('.') && !name.starts_with("__") {
            self.piece_list(&mut func, 0)?;
            self.proxy_method(&mut func, name)?;
        }
        if let (Some(p), true) = (name.strip_prefix("get."), self.has_proxies() && n == 0) {
            self.proxy_read(&mut func, p)?;
        }
        if self.decls.contains_key("__overHere") && !name.starts_with("__") && !name.starts_with("set.") {
            if !self.has_proxies() || name.contains('.') {
                self.piece_list(&mut func, 0)?;
            }
            self.given_proto(&mut func, name)?;
        }
        if let (Some(p), true, 1) = (name.strip_prefix("set."), self.decls.contains_key("__overSet"), n) {
            // A setter of a class that extends one of the language.
            let (unknown, scopes) = (self.unknown(), func.scopes.len());
            func.scopes.push(Default::default());
            let v = self.piece_arg(&mut func, 0, unknown)?;
            func.emit("local.get $p_x");
            self.library_call(&mut func, DUMMY_SP, "__overSet", unknown, vec![super::records::arg(super::records::text(p, DUMMY_SP)), arg(ident(&v))], None)?;
            func.emit("if\nglobal.get $undef\nreturn\nend");
            func.scopes.truncate(scopes);
        }
        if name == "__put" && n == 2 {
            self.list_store(&mut func);
            self.typed_store_any(&mut func);
        }
        if let (true, Some(&c)) = (OF_LISTS.contains(&name), self.class_ids.get("RegExpMatchArray")) {
            // A match is an array.
            let (class, unknown) = (self.cname(c), self.unknown());
            func.emit(&format!("local.get $p_x\nref.test (ref ${class})\nif\nlocal.get $p_x\nref.cast (ref ${class})"));
            let (i, items) = self.field(c, "items").expect("it has one");
            func.emit(&self.get_field(c, i));
            self.coerce(&mut func, DUMMY_SP, unknown, items)?;
            func.emit(&format!("{}\ncall ${shown}\nreturn\nend", passed(n).trim_start()));
        }
        let in_table = (self.takes_this() || matches!(name, "toString" | "valueOf")) && n != LIST && !name.contains('.') && !name.starts_with("__") && (!name.starts_with('@') || name.starts_with("@@"));
        let mut has = Vec::new();
        // The field that is read or stored, of the classes that have it.
        let place = name.strip_prefix("get.").or_else(|| name.strip_prefix("set."));
        let mut fields = Vec::new();
        // The getter or setter of an object literal.
        let mut accessors = Vec::new();
        let (mut without, mut values) = (Vec::new(), Vec::new());
        // The classes with a table for the names that they do not have.
        let mut tables = Vec::new();
        // Those with a getter for what is called.
        let mut getters = Vec::new();
        // Those of the library whose method an instance cannot replace.
        let mut refused = Vec::new();
        let (mut held, builtin) = (Vec::new(), !name.starts_with("__") && self.decls.contains_key(&format!("__any_{name}")));
        for c in 0..self.classes.len() {
            // It has no instances of its own.
            if matches!(&*self.classes[c].name, "__Typed" | "__BigTyped") {
                continue;
            }
            if let Some(p) = name.strip_prefix("get.").filter(|p| !super::infer::OF_ALL.contains(p)) {
                if self.classes[c].name.starts_with(super::infer::SHAPE) && self.field(c, p).is_none() {
                    without.push(c);
                }
            }
            match (self.method_of_any(c, name)?, place) {
                (Some(m), _) => has.push((c, m)),
                (None, Some(p)) if self.record_value(Ty::Obj(c)).is_some() => fields.push((c, p, None)),
                (None, Some(p)) => match self.field(c, p) {
                    Some(f) => fields.push((c, p, Some(f))),
                    // Also a generic one, for values of any type.
                    None if name.starts_with("get.") && (self.classes[c].methods.contains_key(p) || self.classes[c].generic_methods.contains_key(p)) => {
                        values.extend(self.method_of_any(c, p)?.map(|m| (c, m)));
                    }
                    None if matches!(self.field(c, name), Some((_, Ty::Fn(_)))) => accessors.push((c, p)),
                    // The calls of known objects would not find it.
                    None if name.starts_with("set.") && super::own_methods::LIBRARY.contains(&self.classes[c].generic.as_ref().map_or(&*self.classes[c].name, |g| &*g.0)) && (self.classes[c].methods.contains_key(p) || self.classes[c].generic_methods.contains_key(p) || matches!((&*self.classes[c].name, p), ("Date", "valueOf" | "toString" | "toJSON"))) && !self.classes[c].methods.contains_key(&format!("{p}$own")) => {
                        refused.push(c)
                    }
                    None if self.field(c, super::grown::MORE).is_some() => tables.push((c, p)),
                    None => {}
                },
                (None, None) if self.classes[c].methods.contains_key(&format!("get.{name}")) => getters.push(c),
                // A function in a property of an object literal.
                (None, None) if matches!(self.field(c, name), Some((_, t)) if matches!(t, Ty::Fn(_)) || !self.in_javascript && self.is_generic_fn(t)) => has.push((c, name.into())),
                // One of any type can hold a function. The library has a
                // method with this name, which is for other values.
                (None, None) if builtin && !in_table && !super::infer::OF_ALL.contains(&name) && self.record_value(Ty::Obj(c)).is_some_and(|v| self.is_unknown(v)) => held.push(c),
                (None, None) if builtin && matches!(self.field(c, name), Some((_, t)) if self.is_unknown(t)) => held.push(c),
                // `P.prototype[k] = f` or `Object.assign(x, …)` can have given
                // it one.
                (None, None)
                    if builtin
                        && self.field(c, super::grown::MORE).is_some()
                        && (self.decls.contains_key("__protoPut") || !self.is_list(Ty::Obj(c)) && !super::infer::OF_ALL.contains(&name)) =>
                {
                    held.push(c)
                }
                _ => {}
            }
        }
        let of_lists = name.strip_prefix("set.").filter(|p| super::by_name::methods("Array", true).contains(p));
        if of_lists.is_some() || !refused.is_empty() {
            for c in refused {
                func.emit(&format!("local.get $p_x\nref.test (ref ${})\nif", self.cname(c)));
                self.refuses(&mut func, name)?;
                func.emit("end");
            }
            if of_lists.is_some() {
                func.emit("local.get $p_x\ncall $v_length\ni32.const 0\ni32.ge_s\nlocal.get $p_x\nref.test (ref $S)\ni32.eqz\ni32.and\nif");
                self.refuses(&mut func, name)?;
                func.emit("end");
            }
        }
        if name == "get.length" {
            func.emit("local.get $p_x\nref.test (ref $S)\nif\nlocal.get $p_x\nref.cast (ref $S)\nstruct.get $S 0\nf64.convert_i32_s\nstruct.new $Num\nreturn\nend");
            func.emit("local.get $p_x\ncall $v_length\nlocal.tee $id\ni32.const 0\ni32.ge_s\nif\nlocal.get $id\nf64.convert_i32_s\nstruct.new $Num\nreturn\nend");
        }
        if name == "get.length" || name == "get.name" {
            let get = if name == "get.name" { "call $v_fname" } else { "call $v_flength\nf64.convert_i32_s\nstruct.new $Num" };
            if self.decls.contains_key("__ownOf") || self.decls.contains_key("__nativeClass") || self.decls.contains_key("__askBound") {
                // The program can have given it another one.
                let (unknown, scopes) = (self.unknown(), func.scopes.len());
                func.emit("local.get $p_x\ncall $is_fn\nif");
                func.scopes.push(Default::default());
                func.emit("local.get $p_x");
                let of = if name == "get.name" { "__functionName" } else { "__functionLength" };
                let got = self.library_call(&mut func, DUMMY_SP, of, unknown, Vec::new(), None)?;
                self.coerce(&mut func, DUMMY_SP, unknown, got)?;
                func.emit("return\nend");
                func.scopes.truncate(scopes);
            } else {
                func.emit(&format!("local.get $p_x\ncall $is_fn\nif\nlocal.get $p_x\n{get}\nreturn\nend"));
            }
        }
        if let (Some(p), true) = (place.filter(|p| !matches!(*p, "length" | "name")), self.decls.contains_key("__ownOf")) {
            // A property that the program gave a function.
            let (unknown, scopes) = (self.unknown(), func.scopes.len());
            func.emit("local.get $p_x\nref.test (ref $CL)\nif");
            func.scopes.push(Default::default());
            func.emit("local.get $p_x");
            let key = arg(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: p.into(), raw: None })));
            if n == 0 {
                self.library_call(&mut func, DUMMY_SP, "__ownNear", unknown, vec![key, self.near(p)], None)?;
                func.emit("local.tee $own\nref.test (ref $Und)\ni32.eqz\nif\nlocal.get $own\nreturn\nend");
                func.raw_locals.push(("$own".into(), "eqref".into()));
            } else {
                let v = self.piece_arg(&mut func, 0, unknown)?;
                self.library_call(&mut func, DUMMY_SP, "__ownPutNear", unknown, vec![key, self.near(p), arg(ident(&v))], None)?;
                func.emit("if\nglobal.get $undef\nreturn\nend");
            }
            func.scopes.truncate(scopes);
            func.emit("end");
        }
        if !has.is_empty() || !fields.is_empty() || !without.is_empty() || !values.is_empty() || !accessors.is_empty() || !tables.is_empty() || !held.is_empty() || !getters.is_empty() {
            // The classes that have it come first: `$o_id` has to go through
            // all, or ask the runtime.
            const MOST: usize = 8;
            let with = has.iter().map(|h| h.0).chain(fields.iter().map(|f| f.0)).chain(accessors.iter().map(|a| a.0));
            let with = with.chain(values.iter().map(|v| v.0)).chain(tables.iter().map(|t| t.0)).chain(without.iter().copied()).chain(held.iter().copied()).chain(getters.iter().copied());
            let mut with: Vec<usize> = with.filter(|&c| self.leaf(c)).collect();
            self.likely_first(&mut with);
            func.emit("block $known (result i32)");
            for c in with.into_iter().take(MOST) {
                func.emit(&format!("i32.const {c}\nlocal.get $p_x\nref.test (ref ${})\nbr_if $known\ndrop", self.cname(c)));
            }
            if in_table && name == "toString" && self.decls.contains_key("__errorsText") {
                func.emit("local.get $p_x");
                let unknown = self.unknown();
                let got = self.library_call(&mut func, DUMMY_SP, "__errorsText", unknown, Vec::new(), None)?;
                self.coerce(&mut func, DUMMY_SP, unknown, got)?;
                self.bind_local(&mut func, "%e", unknown);
                let e = func.local("%e").expect("just bound").0;
                func.emit(&format!("local.get {e}\nref.test (ref $Und)\ni32.eqz\nif\nlocal.get {e}\nreturn\nend"));
            }
            if in_table {
                self.table_method(&mut func, name, n)?;
            }
            func.emit("local.get $p_x\ncall $o_id\nend\nlocal.tee $id\ni32.const 0\ni32.ge_s\nif");
            for (c, method) in has {
                // `g.next(x)`: the `next` that takes a value, and gives what the
                // generator returns, has another name.
                let resumes = name == "next" && matches!(&self.classes[c].generic, Some((g, _)) if g == "Generator");
                let method = if resumes { "__resume".into() } else { method };
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif"));
                if name == "__put" && self.has_elements(Ty::Obj(c)) {
                    let (scopes, unknown) = (func.scopes.len(), self.unknown());
                    func.scopes.push(Default::default());
                    func.emit(&format!("local.get $p_x\nref.cast {}", self.wt(Ty::Obj(c))));
                    self.bind_local(&mut func, "%o", Ty::Obj(c));
                    let k = self.piece_arg(&mut func, 0, unknown)?;
                    let v = self.piece_arg(&mut func, 1, unknown)?;
                    let prop = ast::ComputedPropName { span: DUMMY_SP, expr: Box::new(call_expr("__elementKey", &k)) };
                    let to = ast::MemberExpr { span: DUMMY_SP, obj: Box::new(ident("%o")), prop: ast::MemberProp::Computed(prop) };
                    self.expr(&mut func, &ast::Expr::Assign(ast::AssignExpr {
                        span: DUMMY_SP,
                        op: ast::AssignOp::Assign,
                        left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)),
                        right: Box::new(if self.is_typed(Ty::Obj(c)) { call_expr("__valueToNumber", &v) } else { ident(&v) }),
                    }))?;
                    func.emit("drop\nglobal.get $undef\nreturn\nend");
                    func.scopes.truncate(scopes);
                    continue;
                }
                if n > 0 && matches!(name, "__put" | "__remove") {
                    // A record's keys are strings.
                    let unknown = self.unknown();
                    func.emit("local.get $p_a0");
                    let key = self.library_call(&mut func, DUMMY_SP, "__keyText", unknown, Vec::new(), None)?;
                    self.coerce(&mut func, DUMMY_SP, unknown, key)?;
                    func.emit("local.set $p_a0");
                }
                let sig = match (self.classes[c].methods.get(&method), self.field(c, &method)) {
                    (Some(m), _) => m.0.clone(),
                    (None, Some((_, Ty::Fn(f)))) => self.sig_of(f),
                    // A generic function: the version for values of any type.
                    _ if n == LIST => Sig { params: vec![self.array(self.unknown())], ret: self.unknown(), rest: true, infer: false, this: false, tells: None },
                    _ => Sig { params: vec![self.unknown(); n], ret: self.unknown(), rest: false, infer: false, this: false, tells: None },
                };
                let (scopes, labels, code) = (func.scopes.len(), func.labels.len(), func.code.len());
                func.scopes.push(Default::default());
                func.emit(&format!("local.get $p_x\nref.cast {}", self.wt(Ty::Obj(c))));
                self.bind_local(&mut func, "%o", Ty::Obj(c));
                let args = if n > 0 && matches!(name, "test" | "exec") && self.library_class(Ty::Obj(c), "RegExp").is_some() {
                    // What a pattern is tried on becomes a string.
                    let unknown = self.unknown();
                    let on = self.piece_arg(&mut func, 0, unknown)?;
                    vec![arg(ast::Expr::Call(call(ident("__text"), vec![arg(ident(&on))])))]
                } else if n > 0 && name.starts_with("set") && !name.contains('.') && self.library_class(Ty::Obj(c), "Date").is_some() {
                    // What a date is set to becomes a number.
                    let (unknown, mut args) = (self.unknown(), Vec::new());
                    for i in 0..n.min(sig.params.len()) {
                        let v = self.piece_arg(&mut func, i, unknown)?;
                        let number = call_expr("__valueToNumber", &v);
                        // One that is not given: the list of arguments ends before it.
                        let given = ast::BinExpr { span: DUMMY_SP, op: ast::BinaryOp::EqEqEq, left: Box::new(ident(&v)), right: Box::new(ident("undefined")) };
                        args.push(arg(if i == 0 {
                            number
                        } else {
                            ast::Expr::Cond(ast::CondExpr { span: DUMMY_SP, test: Box::new(ast::Expr::Bin(given)), cons: Box::new(ident("undefined")), alt: Box::new(number) })
                        }));
                    }
                    args
                } else {
                    {
                        let key = format!("{}.{name}", self.classes[c].name);
                        self.piece_args(&mut func, &sig, n, &key)?
                    }
                };
                let m = ast::MemberExpr { span: DUMMY_SP, obj: Box::new(ident("%o")), prop: ast::MemberProp::Ident(ast::IdentName::new(method.into(), DUMMY_SP)) };
                match self.call(&mut func, &call(ast::Expr::Member(m), args)) {
                    Ok(ty) => self.piece_return(&mut func, ty)?,
                    // It takes more arguments.
                    Err(_) => {
                        func.code.truncate(code);
                        func.labels.truncate(labels);
                    }
                }
                func.scopes.truncate(scopes);
                func.emit("end");
            }
            for (c, p, at) in fields {
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif\nlocal.get $p_x\nref.cast (ref ${})", self.cname(c)));
                self.any_field(&mut func, c, p, at, name.starts_with("get."))?;
                func.emit("end");
            }
            for (c, p) in accessors {
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif\nlocal.get $p_x\nref.cast (ref ${})", self.cname(c)));
                func.scopes.push(Default::default());
                self.bind_local(&mut func, "%o", Ty::Obj(c));
                let prop = ast::MemberProp::Ident(ast::IdentName::new(p.into(), DUMMY_SP));
                let member = ast::MemberExpr { span: DUMMY_SP, obj: Box::new(ident("%o")), prop };
                if n == 0 {
                    let ty = self.expr(&mut func, &ast::Expr::Member(member))?;
                    self.piece_return(&mut func, ty)?;
                } else {
                    let unknown = self.unknown();
                    let v = self.piece_arg(&mut func, 0, unknown)?;
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member));
                    let set = ast::AssignExpr { span: DUMMY_SP, op: ast::AssignOp::Assign, left, right: Box::new(ident(&v)) };
                    if self.expr(&mut func, &ast::Expr::Assign(set))? != Ty::Void {
                        func.emit("drop");
                    }
                    func.emit("global.get $undef\nreturn");
                }
                func.scopes.pop();
                func.emit("end");
            }
            for c in held {
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq"));
                if self.decls.contains_key("__isLate") && super::infer::OF_ALL.contains(&name) {
                    // What all objects have, unless the prototype got another.
                    func.emit("local.get $p_x");
                    let (unknown, key) = (self.unknown(), ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: name.into(), raw: None })));
                    self.library_call(&mut func, DUMMY_SP, "__isLate", unknown, vec![arg(key)], None)?;
                    func.emit("i32.and");
                }
                func.emit("if");
                func.scopes.push(Default::default());
                self.piece_list(&mut func, 0)?;
                let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: name.into(), raw: None }));
                let ty = self.call(&mut func, &call(ident("__otherMethod"), vec![arg(ident("%x")), arg(key), arg(ident("%a"))]))?;
                self.piece_return(&mut func, ty)?;
                func.scopes.pop();
                func.emit("end");
            }
            for c in getters {
                let get = format!("get.{name}");
                self.dynamic.member(&get, 0);
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif"));
                func.scopes.push(Default::default());
                self.piece_list(&mut func, 0)?;
                func.emit(&format!("local.get $p_x\ncall $dm_{}_0", super::names::inside(&get)));
                let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: name.into(), raw: None }));
                let unknown = self.unknown();
                let ty = self.library_call(&mut func, DUMMY_SP, "__gotMethod", unknown, vec![arg(ident("%x")), arg(key), arg(ident("%a"))], None)?;
                self.piece_return(&mut func, ty)?;
                func.scopes.pop();
                func.emit("end");
            }
            for (c, p) in values {
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif\nlocal.get $p_x\nref.cast (ref ${})", self.cname(c)));
                let ty = self.method_object(&mut func, DUMMY_SP, c, &p)?;
                self.piece_return(&mut func, ty)?;
                func.emit("end");
            }
            for (c, p) in tables {
                func.emit(&format!("local.get $id\ni32.const {c}\ni32.eq\nif\nlocal.get $p_x\nref.cast (ref ${})", self.cname(c)));
                if n == 0 {
                    let ty = self.table_read(&mut func, DUMMY_SP, c, p)?;
                    self.piece_return(&mut func, ty)?;
                } else {
                    let (i, table) = self.field(c, super::grown::MORE).expect("it was there before");
                    let unknown = self.unknown();
                    func.emit(&self.get_field(c, i));
                    func.scopes.push(Default::default());
                    let v = self.piece_arg(&mut func, 0, unknown)?;
                    let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: p.into(), raw: None }));
                    self.library_call(&mut func, DUMMY_SP, "__tablePut", table, vec![arg(key), arg(ident(&v))], None)?;
                    func.scopes.pop();
                    // Without a table yet, the library makes one.
                    func.emit("if\nglobal.get $undef\nreturn\nend");
                }
                func.emit("end");
            }
            if !without.is_empty() {
                let tests: Vec<String> = without.iter().map(|c| format!("local.get $id\ni32.const {c}\ni32.eq")).collect();
                func.emit(&format!("{}{}\nif\nglobal.get $undef\nreturn\nend", tests.join("\n"), "\ni32.or".repeat(tests.len() - 1)));
            }
            func.emit("end");
        } else if in_table {
            self.table_method(&mut func, name, n)?;
        }
        if CHANGE.contains(&name) {
            func.emit(&format!("local.get $p_x\ncall $v_kind\ni32.const 6\ni32.eq\nif\nlocal.get $p_x{}\ncall $da_{name}_{n}\nreturn\nend", passed(n)));
        }
        let text = |s: &str| arg(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: s.into(), raw: None })));
        let library = format!("__any_{name}");
        self.piece_list(&mut func, 0)?;
        if self.decls.contains_key(&library) && !name.starts_with("__") && !matches!(name, "call" | "apply" | "bind" | "toString" | "valueOf" | "hasOwnProperty" | "propertyIsEnumerable" | "isPrototypeOf") && self.top_vars.contains_key("__class0") {
            // A static method of a class that is a value.
            func.emit("local.get $p_x\ncall $is_fn\nif");
            let ty = self.call(&mut func, &call(ident("__otherMethod"), vec![arg(ident("%x")), text(name), arg(ident("%a"))]))?;
            self.piece_return(&mut func, ty)?;
            func.emit("end");
        }
        let last = if let Some(p) = name.strip_prefix("get.") {
            let method = format!("{}{p}", super::modules::METHOD);
            match self.decls.contains_key(&method) {
                true => {
                    let mut value = ident(&method);
                    for (class, own) in super::builtin_protos::CLASSES.iter().map(|c| (c, super::builtin_protos::function(c, p))).filter(|f| self.decls.contains_key(&f.1)) {
                        let is = match *class {
                            "Array" => super::by_name::kind_is(ident("%x"), 6.0),
                            "String" | "Number" | "Boolean" | "Symbol" => super::by_name::type_is(ident("%x"), &class.to_lowercase()),
                            "Object" | "Function" => continue,
                            _ => ast::Expr::Bin(ast::BinExpr { span: DUMMY_SP, op: ast::BinaryOp::InstanceOf, left: Box::new(ident("%x")), right: Box::new(ident(class)) }),
                        };
                        value = ast::Expr::Cond(ast::CondExpr { span: DUMMY_SP, test: Box::new(is), cons: Box::new(ident(&own)), alt: Box::new(value) });
                    }
                    call(ident("__propertyOrMethod"), vec![arg(ident("%x")), text(p), arg(value)])
                }
                false => call(ident("__property"), vec![arg(ident("%x")), text(p)]),
            }
        } else if let Some(p) = name.strip_prefix("set.") {
            call(ident("__setMember"), vec![arg(ident("%x")), text(p), arg(ident("%a"))])
        } else if name == "__put" || name == "__remove" || self.decls.contains_key(&library) {
            call(ident(&library), vec![arg(ident("%x")), arg(ident("%a"))])
        } else {
            call(ident("__otherMethod"), vec![arg(ident("%x")), text(name), arg(ident("%a"))])
        };
        if names_site {
            func.emit("local.get $at\nglobal.set $site");
        }
        let ty = self.call(&mut func, &last)?;
        self.piece_return(&mut func, ty)?;
        func.emit("unreachable");
        Ok(quick.unwrap_or_default() + &self.render("", &shown, &params, &func))
    }

    /// Stores in an element that `x` has, if it is of a class that extends
    /// `Array` and that no other class extends.
    fn list_store(&mut self, func: &mut Func) {
        for c in 0..self.classes.len() {
            if !self.is_list(Ty::Obj(c)) || !self.leaf(c) {
                continue;
            }
            let class = self.cname(c);
            let Some((i, Ty::Arr(a))) = self.field(c, "__l") else { unreachable!("every list has it") };
            let (key, at, list) = (func.temp(Ty::Num), func.temp(Ty::Int), func.temp(Ty::Arr(a)));
            func.emit(&format!("local.get $p_a0\nref.test (ref $Num)\nif\nlocal.get $p_x\nref.test (ref ${class})\nif"));
            func.emit(&format!("local.get $p_a0\nref.cast (ref $Num)\nstruct.get $Num 0\nlocal.tee {key}\ni32.trunc_sat_f64_s\nlocal.tee {at}\nf64.convert_i32_s\nlocal.get {key}\nf64.eq\nif"));
            func.emit(&format!("local.get {at}\nlocal.get $p_x\nref.cast (ref ${class})\n{}\nlocal.tee {list}\nstruct.get $V{a} 1\ni32.lt_u\nif", self.get_field(c, i)));
            func.emit(&format!("local.get {list}\nstruct.get $V{a} 0\nlocal.get {at}\nlocal.get $p_a1\narray.set $A{a}\nglobal.get $undef\nreturn\nend\nend\nend\nend"));
        }
    }

    /// Whether the program is on the common base.
    pub(super) fn in_javascript_program(&self) -> bool {
        self.decls.contains_key("__overHere")
    }

    /// On the common base most objects are records, which are asked before all
    /// else.
    fn record_first(&mut self, func: &mut Func, name: &str, n: usize) -> R<()> {
        let place = name.strip_prefix("get.").or_else(|| name.strip_prefix("set."));
        let p = place.unwrap_or(name);
        if !self.in_records(name, n) {
            return Ok(());
        }
        let unknown = self.unknown();
        let Some(c) = (0..self.classes.len()).find(|&c| self.record_value(Ty::Obj(c)).is_some_and(|v| self.is_unknown(v))) else { return Ok(()) };
        let class = self.cname(c);
        func.emit(&format!("local.get $p_x\nref.test (ref ${class})\nif\nlocal.get $p_x\nref.cast (ref ${class})"));
        func.scopes.push(Default::default());
        if place.is_some() {
            self.any_field(func, c, p, None, name.starts_with("get."))?;
        } else {
            let key = arg(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: name.into(), raw: None })));
            let number = self.near(name);
            let got = self.accessor(func, DUMMY_SP, Ty::Obj(c), "__getNear", vec![key, number])?;
            self.coerce(func, DUMMY_SP, unknown, got)?;
            self.bind_local(func, "%m", unknown);
            let f = func.local("%m").expect("just bound").0;
            self.views = true;
            func.emit(&format!("local.get {f}\ncall $is_fn\nif\nlocal.get {f}"));
            func.this_given = self.takes_this().then(|| ("$p_x".into(), unknown));
            let args: Vec<_> = (0..n).map(|i| arg(ident(&format!("%g{i}")))).collect();
            let ty = self.any_call(func, DUMMY_SP, &args)?;
            self.piece_return(func, ty)?;
            func.emit("end");
        }
        func.scopes.pop();
        func.emit("end");
        Ok(())
    }

    /// Calls the function that `x`, if it is a table, has as `name`.
    fn table_method(&mut self, func: &mut Func, name: &str, n: usize) -> R<()> {
        let unknown = self.unknown();
        for c in 0..self.classes.len() {
            if !self.record_value(Ty::Obj(c)).is_some_and(|v| self.is_unknown(v)) {
                continue;
            }
            let class = self.cname(c);
            func.emit(&format!("local.get $p_x\nref.test (ref ${class})\nif\nlocal.get $p_x\nref.cast (ref ${class})"));
            func.scopes.push(Default::default());
            let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: name.into(), raw: None }));
            let got = self.accessor(func, DUMMY_SP, Ty::Obj(c), "__get", vec![arg(key)])?;
            self.coerce(func, DUMMY_SP, unknown, got)?;
            self.bind_local(func, "%m", unknown);
            let f = func.local("%m").expect("just bound").0;
            self.views = true;
            func.emit(&format!("local.get {f}\ncall $is_fn\nif\nlocal.get {f}"));
            func.this_given = self.takes_this().then(|| ("$p_x".into(), unknown));
            let args: Vec<_> = (0..n).map(|i| arg(ident(&format!("%g{i}")))).collect();
            let ty = self.any_call(func, DUMMY_SP, &args)?;
            self.piece_return(func, ty)?;
            func.emit("end\nend");
            func.scopes.pop();
        }
        Ok(())
    }

    /// Throws for `x.push = f`, which this does not support yet.
    fn refuses(&mut self, func: &mut Func, name: &str) -> R<()> {
        let unknown = self.unknown();
        func.emit("local.get $p_x");
        let key = super::records::text(name.trim_start_matches("set."), DUMMY_SP);
        self.library_call(func, DUMMY_SP, "__noOwnMethod", unknown, vec![arg(key)], None)?;
        Ok(())
    }

    /// Reads `name`, which class `c` does not have, from the table of the
    /// object on the stack.
    pub(super) fn table_read(&mut self, func: &mut Func, span: Span, c: usize, name: &str) -> R<Ty> {
        let (i, table) = self.field(c, super::grown::MORE).expect("the class has a table");
        func.emit(&self.get_field(c, i));
        let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.into(), raw: None }));
        self.impure(func);
        self.library_call(func, span, "__tableNear", table, vec![arg(key), self.near(name)], None)
    }

    /// Whether an object of class `c` has a table, and `name` can only be
    /// there: neither the class nor one that extends it has the name.
    pub(super) fn only_in_table(&self, c: usize, name: &str) -> bool {
        let below = |mut k: usize| loop {
            if k == c {
                return true;
            }
            match self.classes[k].parent {
                Some(p) => k = p,
                None => return false,
            }
        };
        let has = |k: usize| self.field(k, name).is_some() || self.classes[k].methods.contains_key(name) || self.has_accessor(k, &format!("get.{name}"));
        self.field(c, super::grown::MORE).is_some() && !super::infer::OF_ALL.contains(&name) && !(0..self.classes.len()).any(|k| below(k) && has(k))
    }

    /// Reads or stores property `p` of the object on the stack, of class `c`:
    /// field `at`, or a key of a record.
    fn any_field(&mut self, func: &mut Func, c: usize, p: &str, at: Option<(usize, Ty)>, get: bool) -> R<()> {
        let key = arg(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: DUMMY_SP, value: p.into(), raw: None })));
        let Some((i, ty)) = at else {
            let value = self.record_value(Ty::Obj(c)).expect("no field");
            func.scopes.push(Default::default());
            self.bind_local(func, "%o", Ty::Obj(c));
            if get {
                self.expr(func, &ident("%o"))?;
                let ty = self.accessor(func, DUMMY_SP, Ty::Obj(c), "__getNear", vec![key, self.near(p)])?;
                self.piece_return(func, ty)?;
            } else {
                let v = self.piece_arg(func, 0, value)?;
                self.expr(func, &ident("%o"))?;
                self.accessor(func, DUMMY_SP, Ty::Obj(c), "__putNear", vec![key.clone(), self.near(p), arg(ident(&v))])?;
                func.emit("if\nglobal.get $undef\nreturn\nend");
                self.expr(func, &ident("%o"))?;
                let ty = self.accessor(func, DUMMY_SP, Ty::Obj(c), "__put", vec![key, arg(ident(&v))])?;
                self.piece_return(func, ty)?;
            }
            func.scopes.pop();
            return Ok(());
        };
        if get {
            func.emit(&self.get_field(c, i));
            return self.piece_return(func, ty);
        }
        self.piece_value(func, 0)?;
        self.give(func, ty)?;
        if ty == Ty::Int {
            self.demote_field(c, i);
            func.emit("i32.trunc_sat_f64_s");
        }
        func.emit(&format!("struct.set ${} {i}\nglobal.get $undef\nreturn", self.cname(c)));
        Ok(())
    }

    /// A method that changes an array, for arrays of type `k`.
    fn array_member_func(&mut self, name: &str, n: usize, k: usize) -> R<String> {
        let shown = format!("da_{name}_{n}_{k}");
        let (mut func, params) = self.piece(&shown, n);
        let (ty, e) = (Ty::Arr(k), self.elem(k));
        func.emit(&format!("local.get $p_x\nref.cast {}", self.wt(ty)));
        self.bind_local(&mut func, "%o", ty);
        let (known, rest) = match name {
            "push" if n != LIST => (vec![e; n], false),
            "push" | "unshift" => (Vec::new(), true),
            "splice" => (vec![Ty::Num, Ty::Num], n > 2),
            // `array_method` knows what no number means.
            "fill" => (vec![e, self.unknown(), self.unknown()], false),
            "sort" => (vec![self.unknown()], false),
            _ => (Vec::new(), false),
        };
        let mut args = Vec::new();
        for (i, t) in known.iter().enumerate().take(n) {
            // How many are given is only known here, as `xs.splice(1)` takes
            // all that follow out.
            let given = match (name, i) {
                _ if n != LIST => None,
                ("splice", 1) => Some(call(ident("__countAt"), vec![arg(ident("%a"))])),
                ("splice", 0) | ("fill", 1) => Some(number_at(i, 0.0)),
                ("fill", 2) => Some(number_at(i, f64::INFINITY)),
                _ => None,
            };
            if let Some(c) = given {
                let (got, name) = (self.call(&mut func, &c)?, format!("%a{i}"));
                self.bind_local(&mut func, &name, got);
                args.push(arg(ident(&name)));
                continue;
            }
            args.push(arg(ident(&self.piece_arg(&mut func, i, *t)?)));
        }
        // `x.fill()` stores `undefined`.
        if name == "fill" && n == 0 {
            func.emit("global.get $undef");
            self.give(&mut func, e)?;
            self.bind_local(&mut func, "%a0", if e == Ty::Int { Ty::Num } else { e });
            args.push(arg(ident("%a0")));
        }
        if rest {
            args.push(self.piece_rest(&mut func, known.len(), ty)?);
        }
        let m = ast::MemberExpr { span: DUMMY_SP, obj: Box::new(ident("%o")), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), DUMMY_SP)) };
        let ty = self.call(&mut func, &call(ast::Expr::Member(m), args))?;
        self.piece_return(&mut func, ty)?;
        Ok(self.render("", &shown, &params, &func))
    }

    /// Stores `$p_a` in field or element `$p_i` of `$p_x`, a `ty`.
    fn put_func(&mut self, ty: Ty, name: &str) -> R<String> {
        let unknown = self.unknown();
        let mut func = Func::new(name, Kind::Plain, Ty::Void);
        func.scopes.push(Default::default());
        match ty {
            Ty::Arr(k) => {
                let grows = if self.grows(k) { format!("\nstruct.get $V{k} 0") } else { String::new() };
                func.emit(&format!("local.get $p_x\nref.cast {}{grows}\nlocal.get $p_i\nlocal.get $p_a", self.wt(ty)));
                let e = self.elem(k);
                self.give(&mut func, e)?;
                func.emit(&format!("array.set $A{k}"));
            }
            // No program has one of these, so nothing is stored in it here, and
            // its fields can stay int32s.
            Ty::Obj(c) if self.classes[c].name.strip_prefix("__").and_then(|n| n.split("__c").next()).is_some_and(|n| INNER.contains(&n)) => {}
            Ty::Obj(c) => {
                let n = self.cname(c);
                for (i, (_, t)) in self.classes[c].fields.clone().into_iter().enumerate() {
                    func.emit(&format!("local.get $p_i\ni32.const {i}\ni32.eq\nif\nlocal.get $p_x\nref.cast (ref ${n})\nlocal.get $p_a"));
                    self.give(&mut func, t)?;
                    if t == Ty::Int {
                        self.demote_field(c, i + 1);
                        func.emit("i32.trunc_sat_f64_s");
                    }
                    func.emit(&format!("struct.set ${n} {}\nreturn\nend", i + 1));
                }
            }
            _ => unreachable!(),
        }
        Ok(self.render("", name, &[("$p_x".into(), unknown), ("$p_i".into(), Ty::Int), ("$p_a".into(), unknown)], &func))
    }

    /// The functions that pick one of those that `dynamic_step` made.
    pub(super) fn dynamic_funcs(&self) -> String {
        let mut out = String::new();
        let list = self.wt(self.array(self.unknown()));
        let d = &self.dynamic;
        let test = |k: usize| if self.grows(k) { format!("(ref.test (ref $V{k}) (local.get $x))") } else { format!("(ref.test (ref $A{k}) (local.get $x))") };
        let params = |n: usize| match n {
            LIST => format!(" (param $p_a {list})"),
            n => (0..n).map(|i| format!(" (param $p_a{i} eqref)")).collect(),
        };
        for (name, n) in d.members.iter().filter(|m| CHANGE.contains(&&*m.0)) {
            let _ = writeln!(out, "(func $da_{name}_{n} (param $x eqref){} (result eqref)", params(*n));
            for k in super::typed::STORES.len()..d.arrays_made.get(&(name.clone(), *n)).copied().unwrap_or(0) {
                let _ = writeln!(out, "(if {} (then local.get $x{} call $da_{name}_{n}_{k} return))", test(k), passed(*n).replace('\n', " "));
            }
            out.push_str("unreachable)\n");
        }
        for n in &d.calls {
            let _ = writeln!(out, "(func $v_call_{n} (param $x eqref){} (result eqref)", params(*n));
            let pass = passed(*n).replace('\n', " ");
            if self.has_closures() {
                out.push_str("(if (ref.test (ref $CL) (local.get $x)) (then\n");
                let of = "(struct.get $CL 1 (ref.cast (ref $CL) (local.get $x)))";
                // Of a type that is met after them, there is no value.
                let types = d.calls_made.get(n).map_or(0, |made| made.saturating_sub(1));
                Self::by_number(&mut out, types, of, &mut |f| format!("local.get $x{pass} call $v_call_{n}_{f} return"));
                out.push_str("))\n");
            }
            // An object type that can be called; those that extend others are
            // first.
            let depth = |c: usize| std::iter::successors(self.classes[c].parent, |p| self.classes[*p].parent).take(1000).count();
            let mut all: Vec<usize> = (0..self.classes.len()).collect();
            all.sort_by_key(|c| std::cmp::Reverse(depth(*c)));
            for c in all {
                // Of the versions of a generic function, the one that takes most.
                let own = self.classes[c].fields.iter().rev().find(|f| f.0.starts_with(super::static_values::OWN_CALL));
                let call = own.and_then(|f| self.field(c, &f.0)).or_else(|| self.field(c, super::objects::CALL)).or_else(|| {
                    let all: Vec<&(String, Ty)> = self.classes[c].fields.iter().filter(|f| self.method_base(&f.0) == super::objects::CALL).collect();
                    // It has the most parameters of any type. `max_by_key` gives
                    // the last of several, so the order is turned around.
                    let anything = |t: Ty| match t {
                        Ty::Fn(f) => {
                            let sig = self.sig_of(f);
                            let list = |t: Ty| matches!(t, Ty::Arr(k) if self.is_unknown(self.elem(k)));
                            sig.params.iter().enumerate().filter(|(i, t)| self.is_unknown(**t) || sig.rest && i + 1 == sig.params.len() && list(**t)).count()
                        }
                        _ => 0,
                    };
                    let one = all.iter().rev().max_by_key(|f| anything(f.1))?;
                    self.field(c, &one.0)
                });
                if let Some((i, Ty::Fn(_))) = call {
                    // Objects of two generic functions can look the same.
                    let same = match self.field(c, super::objects::CALL) {
                        Some(_) => String::new(),
                        None => format!("(i32.eq (call $o_id (local.get $x)) (i32.const {c})) i32.and "),
                    };
                    let c = self.cname(c);
                    let _ = writeln!(out, "(ref.test (ref ${c}) (local.get $x)) {same}(if (then (struct.get ${c} {i} (ref.cast (ref ${c}) (local.get $x))){pass} call $v_call_{n} return))");
                }
            }
            let _ = writeln!(out, "local.get $x{pass} call $v_none_{n})");
        }
        if d.puts {
            let _ = writeln!(out, "(func $v_put (param $x eqref) (param $i i32) (param $v eqref)\n(local $id i32)");
            let mut arrays: Vec<usize> = (super::typed::STORES.len()..super::typed::STORES.len() + d.arrays_put).collect();
            arrays.sort_by_key(|k| Ty::Arr(*k) != self.array(self.unknown()));
            for k in arrays {
                let _ = writeln!(out, "(if {} (then (call $v_put_A{k} (local.get $x) (local.get $i) (local.get $v)) (return)))", test(k));
            }
            let _ = writeln!(out, "(local.set $id (call $o_id (local.get $x)))");
            Self::by_number(&mut out, d.classes_put, "(local.get $id)", &mut |c| format!("(call $v_put_{c} (local.get $x) (local.get $i) (local.get $v)) (return)"));
            out.push_str("unreachable)\n");
        }
        out
    }
}

fn right_span(e: &ast::Expr) -> Span {
    swc_common::Spanned::span(e)
}

fn field(p: &ast::MemberProp) -> Option<String> {
    match p {
        ast::MemberProp::Ident(i) => Some(i.sym.to_string()),
        _ => None,
    }
}

/// `f(x)`, with the name of a variable.
fn call_expr(f: &str, x: &str) -> ast::Expr {
    ast::Expr::Call(call(ident(f), vec![arg(ident(x))]))
}

/// Code that pushes the `n` arguments of a function that `piece` begins.
fn passed(n: usize) -> String {
    match n {
        LIST => "\nlocal.get $p_a".into(),
        n => (0..n).map(|i| format!("\nlocal.get $p_a{i}")).collect(),
    }
}

/// Whether a method looks at the functions that it is given before it keeps
/// them: `promise.then(f)` and `emitter.on("x", f)`.
pub(super) fn checks(key: &str) -> bool {
    match key.split_once('.') {
        Some((class, name)) if class.starts_with("Promise__") => matches!(name.split("__g").next(), Some("then" | "catch" | "finally")),
        Some(("EventEmitter", "on" | "once" | "addListener" | "prependListener" | "prependOnceListener")) => true,
        _ => false,
    }
}
