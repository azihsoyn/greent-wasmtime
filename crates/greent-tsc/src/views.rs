//! `unknown`, and what a value of it is when the program runs: functions
//! that tell a value's kind, name, and fields or elements. `console.log` of
//! objects is written with them in `library.ts`.
//!
//! `unknown` is a union of the primitive types and `Ty::Any`, which stands
//! for every object, array and function.

use std::fmt::Write as _;

use swc_ecma_ast as ast;

use super::{unions, Compiler, Func, R, Ty};

/// Set in the index that `$v_key` is given, to get every name.
const ALL: i32 = 1 << 30;
const ANY: &str = "(func $is_any (param $v eqref) (result i32) (i32.ge_u (call $v_kind (local.get $v)) (i32.const 6)))\n";

/// Follows `$id`: what is done for an object.
const OBJECT: &str = "(if (i32.ge_s (local.get $id) (i32.const 0)) (then\n";

/// The function that an `any` on the stack is, without its adapters.
const OWN_FUNCTION: &str = "call $v_closure\ncall $fn_own\nref.cast (ref $CL)";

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
        if name == "__arrayLike" {
            // What a method borrowed from `Array.prototype` works on.
            let of = &c.args[0].expr;
            let ty = self.type_aside(func, of)?;
            if matches!(ty, Ty::Arr(_)) {
                return self.expr(func, of).map(Some);
            }
            let ty = self.expr(func, of)?;
            return self.library_call(func, c.span, "__arrayLikeOf", ty, Vec::new(), None).map(Some);
        }
        if name == "__onLike" {
            // `__onLike("push", x, ...items)`: `x.push(...items)` of an array.
            let ast::Expr::Lit(ast::Lit::Str(method)) = super::strip(&c.args[0].expr) else { return self.err(c.span, "this needs the name of a method") };
            let method = method.value.to_string_lossy().into_owned();
            let ty = self.type_aside(func, &c.args[1].expr)?;
            if matches!(self.non_nullish(ty), Ty::Arr(_)) {
                return self.call(func, &super::infer::on_like(&method, c)).map(Some);
            }
            let unknown = self.unknown();
            let ty = self.expr_hint(func, &c.args[1].expr, Some(unknown))?;
            let elems = c.args[2..].iter().cloned().map(Some).collect();
            let rest = ast::Expr::Array(ast::ArrayLit { span: c.span, elems });
            return self.library_call(func, c.span, "__changeLike", ty, vec![super::records::arg(super::records::text(&method, c.span)), super::records::arg(rest)], None).map(Some);
        }
        if name == "__setFnTable" {
            self.views = true;
            let unknown = self.unknown();
            for (i, a) in c.args.iter().enumerate() {
                let ty = self.expr_hint(func, &a.expr, Some(unknown))?;
                self.coerce(func, c.span, unknown, ty)?;
                if i == 0 {
                    func.emit(OWN_FUNCTION);
                }
            }
            func.emit("struct.set $CL 3");
            return Ok(Some(Ty::Void));
        }
        if name == "__siteText" {
            self.views = true;
            func.emit("call $v_site");
            return Ok(Some(Ty::Str));
        }
        // The number of the call that runs, and that number again.
        if name == "__siteNow" {
            self.views = true;
            func.emit("global.get $site\nf64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        if name == "__siteAgain" {
            self.views = true;
            let ty = self.expr_hint(func, &c.args[0].expr, Some(Ty::Num))?;
            self.coerce(func, c.span, Ty::Num, ty)?;
            func.emit("i32.trunc_sat_f64_s\nglobal.set $site");
            return Ok(Some(Ty::Void));
        }
        if name == "__fnTable" {
            self.views = true;
            let unknown = self.unknown();
            let ty = self.expr_hint(func, &c.args[0].expr, Some(unknown))?;
            self.coerce(func, c.span, unknown, ty)?;
            func.emit(&format!("{OWN_FUNCTION}\nstruct.get $CL 3"));
            return Ok(Some(unknown));
        }
        let (f, ret) = match name {
            // 0 null, 1 undefined, 2 a boolean, 3 a number, 4 a string,
            // 5 a function, 6 an array or tuple, 7 any other object.
            // Nothing is stored in between.
            "__takeThis" if self.top_vars.contains_key("__this") && !func.name.starts_with("__") && !self.starts_threads() => {
                // `takes_this` asks whether any function does.
                self.spec.library.insert("__takeThis".into());
                self.impure(func);
                func.emit("global.get $g___this\nglobal.get $undef\nglobal.set $g___this");
                return Ok(Some(self.unknown()));
            }
            "__kind" => ("$v_kind", Ty::Int),
            // Whether it can be a key of some `Map`: false for an object that
            // no hash was asked of.
            "__numbered" => ("$v_numbered", Ty::Bool),
            // Of a function.
            "__fnName" => ("$v_fname", Ty::Str),
            // Its text, or "" if that is not known (`sources.rs`).
            "__fnSource" => ("$v_fsource", Ty::Str),
            "__fnLength" => ("$v_flength", Ty::Int),
            // 65,536 times its kind is added to its length; see `names.rs`.
            "__fnKind" => ("$v_fkind", Ty::Int),
            "__typeName" => ("$v_name", Ty::Str),
            "__size" => ("$v_size", Ty::Int),
            "__keyAt" => ("$v_key", Ty::Str),
            // The same, but also the name of an optional one that is not there.
            "__slotAt" => ("$v_key", Ty::Str),
            // Whether field `i` can be left out.
            "__optionalAt" => ("$v_optional", Ty::Bool),
            // Of field `i`: 1 if it is a getter, 2 if it is also a setter, 0 else.
            "__accessorAt" => ("$v_accessor", Ty::Int),
            "__valueAt" => ("$v_value", self.unknown()),
            // The table of its class for other properties (`grown.rs`), or
            // `undefined`.
            "__tableOf" => ("$v_table", self.unknown()),
            // Itself if it is an array of values of any type, or null.
            "__plainList" => ("$v_plain", { let any = self.unknown(); self.array(any) }),
            // What its own `toString()` gives, or null.
            "__ownText" => ("$v_text", self.unknown()),
            // What it says that it is as a primitive value, or itself.
            "__ownPrimitive" => ("$v_primitive", self.unknown()),
            // Its `[Symbol.toStringTag]`, or null.
            "__ownTag" => ("$v_tag", self.unknown()),
            // What its `[util.inspect.custom](depth)` gives, or itself.
            "__ownCustom" => ("$v_custom", self.unknown()),
            // What its `toJSON()` gives, or itself.
            "__ownJson" => ("$v_json", self.unknown()),
            // Writes the text of it, if that takes no code of the program.
            "__jsonQuick" => ("$j_start", Ty::Int),
            // The elements of a typed array or buffer, or itself.
            "__ownItems" => ("$v_items", self.unknown()),
            // 1 if it holds nothing that could need a copy of its own, 2 if it
            // has a getter or setter, 0 else.
            "__flat" => ("$v_flat", Ty::Int),
            // A new object or array with the same values.
            "__copyOf" => ("$v_copy", self.unknown()),
            // `__setAt(x, i, v)`: `v` is of the type that is there.
            "__setAt" => ("$v_set", Ty::Void),
            _ => return Ok(None),
        };
        self.impure(func);
        let unknown = self.unknown();
        let ty = self.expr_hint(func, &c.args[0].expr, Some(unknown))?;
        self.coerce(func, c.span, unknown, ty)?;
        if let Some(i) = c.args.get(1) {
            self.operand32(func, &i.expr)?;
        }
        if name == "__slotAt" {
            func.emit(&format!("i32.const {ALL}\ni32.or"));
        }
        if let Some(v) = c.args.get(2) {
            let ty = self.expr_hint(func, &v.expr, Some(unknown))?;
            self.coerce(func, c.span, unknown, ty)?;
        }
        if matches!(name, "__flat" | "__copyOf" | "__setAt") {
            self.copies = true;
            // It looks up the arrays it has copied.
            self.spec.array_ids = true;
        }
        self.quick_json |= name == "__jsonQuick";
        self.primitives |= matches!(name, "__ownPrimitive" | "__ownTag" | "__ownCustom");
        self.views = true;
        func.emit(&format!("call {f}"));
        if ret == Ty::Int {
            func.emit("f64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        Ok(Some(ret))
    }

    /// `body(i)` for the class with number `i` that `$id` holds.
    /// Whether what `$v_fkind` gives is in an array, which has a limit.
    pub(super) fn fkinds(&self) -> bool {
        !self.spec.many_functions
    }

    /// Code for whether the value in local `f` may be a function that takes
    /// its `this`, in programs with `takes_this`.
    pub(super) fn asks_this(&mut self, f: &str) -> String {
        self.views = true;
        if !self.fkinds() {
            return "i32.const 1\n".into();
        }
        let proxies = self.decls.contains_key("__isFnProxy") && self.spec.library.contains("__isFnProxy");
        let proxies = if proxies { "global.get $g___ofFunctions\nref.is_null\ni32.eqz\ni32.or\n" } else { "" };
        // The sign says that it is around another function.
        format!("local.get {f}\nref.test (ref $CL)\nif (result i32)\nglobal.get $fkinds\nlocal.get {f}\nref.cast (ref $CL)\nstruct.get $CL 0\narray.get $A2\ni32.const {}\ni32.and\nelse\ni32.const 0\nend\n{proxies}", i32::MIN | 262144)
    }

    pub(super) fn by_number(out: &mut String, n: usize, id: &str, body: &mut dyn FnMut(usize) -> String) {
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

    /// Puts the classes first that a value without a type is most likely of:
    /// records, and the program's own; the errors come last.
    pub(super) fn likely_first(&self, classes: &mut [usize]) {
        let error = self.class_ids.get("Error").copied();
        classes.sort_by_key(|&c| {
            let k = &self.classes[c];
            let rare = error.is_some_and(|e| self.subclass(c, e));
            (self.record_value(Ty::Obj(c)).is_none(), rare, k.name.starts_with("__"), k.generic.is_some())
        });
    }

    /// `$o_id`: the number of an object's class, or -1. Asking whether a value
    /// is a `$O` is a call into the runtime, but asking whether it is of a
    /// class that nothing extends compares two numbers, so these go first.
    fn object_id(&self, out: &mut String, arrays: &[(usize, bool)]) {
        const MOST: usize = 24;
        out.push_str("(func $o_id (param $v eqref) (result i32)\n");
        let none = |out: &mut String, t: &str| {
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (return (i32.const -1))))");
        };
        out.push_str("(if (i32.eqz (ref.test (ref struct) (local.get $v))) (then (return (i32.const -1))))\n");
        ["$Num", "$S", "$Und"].iter().for_each(|t| none(out, t));
        if self.has_closures() {
            none(out, "$CL");
        }
        let mut grows = arrays.iter().filter(|a| a.1).map(|a| format!("$V{}", a.0));
        grows.by_ref().take(1).for_each(|t| none(out, &t));
        let mut last: Vec<usize> = (0..self.classes.len()).filter(|&c| self.leaf(c)).collect();
        self.likely_first(&mut last);
        for c in last.into_iter().take(MOST) {
            let _ = writeln!(out, "(if (ref.test (ref ${}) (local.get $v)) (then (return (i32.const {c}))))", self.cname(c));
        }
        grows.for_each(|t| none(out, &t));
        let mask = self.class_number().replace('\n', " ");
        let _ = writeln!(out, "(block $no (result eqref) (return (struct.get $O 0 (br_on_cast_fail $no eqref (ref $O) (local.get $v))){mask}))\ndrop\n(i32.const -1))");
    }

    pub(super) fn view_funcs(&mut self) -> String {
        if !self.views {
            return String::new();
        }
        let mut out = String::from(ANY);
        let mut arrays: Vec<(usize, bool)> = (super::typed::STORES.len()..self.arrays.borrow().len()).map(|a| (a, self.grows(a))).collect();
        // Arrays of anything are looked for first.
        let Ty::Arr(any) = self.array(self.unknown()) else { unreachable!() };
        arrays.sort_by_key(|a| a.0 != any);
        let of = |a: usize, grows: bool| if grows { format!("$V{a}") } else { format!("$A{a}") };
        out.push_str(&self.site_text());
        // The class's number, of an object that is in `$v`; -1 for others.
        let id = "(local.set $id (call $o_id (local.get $v)))\n";
        let count = self.classes.len();
        self.object_id(&mut out, &arrays);

        out.push_str("(func $v_kind (param $v eqref) (result i32)\n(local $id i32)\n");
        for (test, k) in [("ref.is_null", 0), ("ref.test (ref $Und)", 1), ("ref.test (ref i31)", 2), ("ref.test (ref $Num)", 3), ("ref.test (ref $S)", 4)] {
            let _ = writeln!(out, "(if ({test} (local.get $v)) (then (return (i32.const {k}))))");
        }
        let any = of(any, self.grows(any));
        let _ = writeln!(out, "(if (ref.test (ref {any}) (local.get $v)) (then (return (i32.const 6))))");
        if self.has_closures() {
            out.push_str("(if (ref.test (ref $CL) (local.get $v)) (then (return (i32.const 5))))\n");
        }
        // Most objects of JavaScript are records.
        if let Some(c) = (0..count).find(|&c| self.in_javascript_program() && self.record_value(Ty::Obj(c)).is_some_and(|t| self.is_unknown(t))) {
            let _ = writeln!(out, "(if (ref.test (ref ${}) (local.get $v)) (then (return (i32.const 7))))", self.cname(c));
        }
        out.push_str(id);
        out.push_str(OBJECT);
        for c in (0..count).filter(|&c| self.is_tuple(c)) {
            let _ = writeln!(out, "(if (i32.eq (local.get $id) (i32.const {c})) (then (return (i32.const 6))))");
        }
        // A class with static members.
        for c in (0..count).filter(|&c| self.classes[c].name.ends_with(super::static_values::WHOLE)) {
            let _ = writeln!(out, "(if (i32.eq (local.get $id) (i32.const {c})) (then (return (i32.const 5))))");
        }
        out.push_str("(return (i32.const 7))))\n");
        for &(a, grows) in &arrays {
            let _ = writeln!(out, "(if (ref.test (ref {}) (local.get $v)) (then (return (i32.const 6))))", of(a, grows));
        }
        out.push_str("(i32.const 6))\n");

        if self.has_closures() {
            // The function that a class with static members is called by has
            // its other properties.
            out.push_str("(func $v_closure (param $v eqref) (result (ref $CL))\n(local $id i32)\n(if (ref.test (ref $CL) (local.get $v)) (then (return (ref.cast (ref $CL) (local.get $v)))))\n");
            out.push_str(id);
            for c in (0..count).filter(|&c| self.classes[c].name.ends_with(super::static_values::WHOLE)) {
                if let Some((i, _)) = self.field(c, super::objects::CALL) {
                    let name = self.cname(c);
                    let _ = writeln!(out, "(if (i32.eq (local.get $id) (i32.const {c})) (then (return (ref.cast (ref $CL) (struct.get ${name} {i} (ref.cast (ref ${name}) (local.get $v)))))))");
                }
            }
            out.push_str("unreachable)\n");
        }

        let test = if self.has_closures() { "(ref.test (ref $CL) (local.get $v))" } else { "(i32.const 0)" };
        let _ = writeln!(out, "(func $is_fn (param $v eqref) (result i32) {test})");

        // The number of a function in the table; -1 for anything else.
        out.push_str("(func $v_fn (param $v eqref) (result i32)\n");
        if self.has_closures() {
            let f = "(ref.cast (ref $CL) (local.get $v))";
            out.push_str("(if (ref.test (ref $CL) (local.get $v)) (then\n");
            if self.wraps_given() {
                // Also behind the functions that make an `any` one of a type.
                out.push_str("(local.set $v (call $fn_own (local.get $v)))\n(if (i32.eqz (ref.test (ref $CL) (local.get $v))) (then (return (call $v_fn (local.get $v)))))\n");
            } else if let Some(first) = self.first_adapter() {
                let _ = writeln!(out, "(if (i32.ge_u (struct.get $CL 0 {f}) (i32.const {first})) (then (return (call $v_fn (struct.get $CL 2 {f})))))");
            }
            let _ = writeln!(out, "(return (struct.get $CL 0 {f}))))");
            // The one in a function with properties.
            for c in 0..self.classes.len() {
                if let Some((i, Ty::Fn(_))) = self.field(c, super::objects::CALL) {
                    let c = self.cname(c);
                    let _ = writeln!(out, "(if (ref.test (ref ${c}) (local.get $v)) (then (return (call $v_fn (struct.get ${c} {i} (ref.cast (ref ${c}) (local.get $v)))))))");
                }
            }
        }
        out.push_str("(i32.const -1))\n");
        let own: Vec<(String, usize)> = self.fn_table.iter().map(|f| self.fn_names.get(f).map(|(n, k)| (super::globals::shown(n), *k)).unwrap_or_default()).collect();
        let shown: Vec<usize> = own.iter().map(|f| self.lit_index(f.0.encode_utf16().collect())).collect();
        let empty = self.lit_index(Vec::new());
        out.push_str("(func $v_fname (param $v eqref) (result (ref null $S))\n");
        Self::by_number(&mut out, own.len(), "(call $v_fn (local.get $v))", &mut |f| format!("(return (call $lit{}))", shown[f]));
        let _ = writeln!(out, "(call $lit{empty}))");
        let texts: Vec<Option<usize>> = self.fn_table.iter().map(|f| self.fn_sources.get(f).map(|t| t.encode_utf16().collect())).collect::<Vec<_>>().into_iter().map(|t| t.map(|t| self.lit_index(t))).collect();
        out.push_str("(func $v_fsource (param $v eqref) (result (ref null $S))\n");
        if texts.iter().any(|t| t.is_some()) {
            Self::by_number(&mut out, own.len(), "(call $v_fn (local.get $v))", &mut |f| texts[f].map_or(String::new(), |t| format!("(return (call $lit{t}))")));
        }
        let _ = writeln!(out, "(call $lit{empty}))");
        out.push_str("(func $v_flength (param $v eqref) (result i32) (i32.and (call $v_fkind (local.get $v)) (i32.const 65535)))\n");
        out.push_str("(func $v_fkind (param $v eqref) (result i32)\n");
        if self.fkinds() {
            out.push_str("(local $n i32)\n(if (ref.test (ref $CL) (local.get $v)) (then (local.set $n (array.get $A2 (global.get $fkinds) (struct.get $CL 0 (ref.cast (ref $CL) (local.get $v))))) (if (i32.ge_s (local.get $n) (i32.const 0)) (then (return (local.get $n))))))\n");
            let _ = writeln!(out, "(local.set $n (call $v_fn (local.get $v)))\n(if (i32.ge_u (local.get $n) (i32.const {})) (then (return (i32.const 0))))\n(i32.and (array.get $A2 (global.get $fkinds) (local.get $n)) (i32.const 0x7fffffff)))", own.len());
            let first = self.first_adapter().unwrap_or(usize::MAX);
            let _ = write!(out, "(global $fkinds (ref $A2) (array.new_fixed $A2 {}", own.len());
            for (f, (_, kind)) in own.iter().enumerate() {
                // One that is around another says nothing of itself.
                let around = f >= first || self.is_given(f);
                let _ = write!(out, " (i32.const {})", if around { i32::MIN } else { *kind as i32 });
            }
            out.push_str("))\n");
        } else {
            Self::by_number(&mut out, own.len(), "(call $v_fn (local.get $v))", &mut |f| format!("(return (i32.const {}))", own[f].1));
            out.push_str("(i32.const 0))\n");
        }

        // The name of its class; "" for an object type.
        out.push_str("(func $v_name (param $v eqref) (result (ref null $S))\n(local $id i32)\n");
        out.push_str(id);
        out.push_str(OBJECT);
        let names: Vec<String> = self
            .classes
            .iter()
            .map(|c| if c.object.is_some() { String::new() } else { c.generic.as_ref().map_or(c.shown.clone(), |g| if g.0 == super::records::PROXIED { "__Record".into() } else { g.0.clone() }) })
            .map(|n| self.own.get(&n).cloned().unwrap_or(n))
            .zip(&self.classes)
            .map(|(n, c)| {
                // `P.prototype.constructor = Q`
                let given = c.decl.body.iter().find_map(|m| match m {
                    ast::ClassMember::Method(m) if super::objects::prop_name(&m.key).as_deref() == Some(super::prototypes::CONSTRUCTOR) => match m.function.body.as_ref()?.stmts.first()? {
                        ast::Stmt::Return(ast::ReturnStmt { arg: Some(q), .. }) => q.as_ident().map(|q| q.sym.to_string()),
                        _ => None,
                    },
                    _ => None,
                });
                let n = given.map_or(n, |q| {
                    // Node only takes one that the object is an instance of.
                    let mut above = c.parent;
                    while let Some(p) = above.filter(|p| self.classes[*p].shown != q) {
                        above = self.classes[p].parent;
                    }
                    above.map_or(String::new(), |_| self.own.get(&q).cloned().unwrap_or(q))
                });
                // `exports.Q = function () { ... }` has the name of its parent.
                let (mut n, mut at, unnamed) = (n.clone(), c, n.is_empty());
                while let (true, true, Some(p)) = (n.is_empty(), at.object.is_none(), at.parent) {
                    at = &self.classes[p];
                    if at.shown.starts_with(super::lists::LIST) {
                        // An array is shown without its name.
                        break;
                    }
                    // `Map` and not `Map<unknown, unknown>`.
                    let shown = at.generic.as_ref().map_or(&at.shown, |g| &g.0);
                    n = self.own.get(shown).cloned().unwrap_or(shown.clone());
                }
                let known = !unnamed && super::class_values::KNOWN.contains(&&*n) && !n.ends_with("Error");
                // `__objectName` takes the mark away.
                let own = known && !["library.ts:", "node:"].iter().any(|f| (self.at)(c.decl.span).starts_with(f));
                if own { n + "%" } else { n }
            })
            .collect();
        let mut lits: Vec<usize> = names.iter().map(|n| self.lit_index(n.encode_utf16().collect())).collect();
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| format!("(return (call $lit{}))", lits[c]));
        let empty = self.lit_index(Vec::new());
        let _ = writeln!(out, "))\n(call $lit{empty}))");
        lits.clear();

        out.push_str("(func $v_length (param $v eqref) (result i32)\n");
        for &(a, grows) in &arrays {
            let get = if grows { format!("struct.get $V{a} 1") } else { "array.len".into() };
            let t = of(a, grows);
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (return ({get} (ref.cast (ref {t}) (local.get $v))))))");
        }
        out.push_str("(i32.const -1))\n(func $v_size (param $v eqref) (result i32)\n(local $id i32)\n");
        out.push_str("(local.set $id (call $v_length (local.get $v)))\n(if (i32.ge_s (local.get $id) (i32.const 0)) (then (return (local.get $id))))\n");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            if self.is_tuple(c) { self.tuple_length(c, "local.get $v", &|n| format!("i32.const {n}\nreturn")) } else { format!("(return (i32.const {}))", self.classes[c].fields.len()) }
        });
        out.push_str("))\n(i32.const 0))\n");

        let tables: Vec<Option<usize>> = (0..count).map(|c| self.field(c, super::grown::MORE).map(|f| f.0)).collect();
        out.push_str("(func $v_table (param $v eqref) (result eqref)\n(local $id i32)\n");
        if tables.iter().any(|t| t.is_some()) {
            out.push_str(id);
            Self::by_number(&mut out, count, "(local.get $id)", &mut |c| match tables[c] {
                Some(i) => format!("(return (struct.get ${} {i} (ref.cast (ref ${}) (local.get $v))))", self.cname(c), self.cname(c)),
                None => String::new(),
            });
        }
        out.push_str("(global.get $undef))\n");

        // The name of field `i`; "" if it is not there (an optional one).
        out.push_str("(func $v_key (param $v eqref) (param $i i32) (result (ref null $S))\n(local $id i32) (local $all i32)\n");
        let _ = writeln!(out, "(local.set $all (i32.and (local.get $i) (i32.const {ALL})))\n(local.set $i (i32.xor (local.get $i) (local.get $all)))");
        out.push_str(id);
        for c in 0..count {
            for i in 0..self.classes[c].fields.len() {
                let name = &self.classes[c].fields[i].0;
                let name = self.version(c, name).map_or(name.as_str(), |v| v.0);
                let name = name.strip_prefix("get.").or(name.strip_prefix("set.")).unwrap_or(name).encode_utf16().collect();
                lits.push(self.lit_index(name));
            }
        }
        let mut from = 0;
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let fields = &self.classes[c].fields;
            let mut inner = String::new();
            for (i, (name, ty)) in fields.iter().enumerate() {
                let _ = write!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then ");
                if self.private_field(c, name) || name.starts_with("set.") && !self.only_sets(c, name) {
                    let _ = writeln!(inner, "(return (call $lit{empty}))))");
                    continue;
                }
                if self.hidden(c, name) {
                    let _ = write!(inner, "(if (i32.eqz (local.get $all)) (then (return (call $lit{empty})))) ");
                }
                if self.can_lack(c, name, *ty) || self.added(c, name) {
                    let n = self.cname(c);
                    let get = format!("(struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v)))", i + 1);
                    let get = if self.begun(c, name) && !matches!(ty, Ty::Union(_)) {
                        format!("({} {get})", Self::begun_code(*ty).trim_end())
                    } else if *ty == Ty::Opt {
                        format!("(call $opt_box {get})")
                    } else {
                        get
                    };
                    let _ = write!(inner, "(if (i32.and (i32.eqz (local.get $all)) (ref.eq (global.get $undef) {get})) (then (return (call $lit{empty})))) ");
                }
                let _ = writeln!(inner, "(return (call $lit{}))))", lits[from + i]);
            }
            from += fields.len();
            inner
        });
        let _ = writeln!(out, "(call $lit{empty}))");

        out.push_str("(func $v_optional (param $v eqref) (param $i i32) (result i32)\n(local $id i32)\n");
        out.push_str(id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let mut inner = String::new();
            for (i, (name, ty)) in self.classes[c].fields.iter().enumerate() {
                if self.can_lack(c, name, *ty) || self.added(c, name) {
                    let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (return (i32.const 1))))");
                }
            }
            inner
        });
        out.push_str("(i32.const 0))\n");

        out.push_str("(func $v_accessor (param $v eqref) (param $i i32) (result i32)\n(local $id i32)\n");
        out.push_str(id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let fields = &self.classes[c].fields;
            let mut inner = String::new();
            for (i, (name, _)) in fields.iter().enumerate() {
                if self.only_sets(c, name) {
                    let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (return (i32.const 3))))");
                }
                let Some(name) = name.strip_prefix("get.") else { continue };
                let how = if fields.iter().any(|f| f.0.strip_prefix("set.") == Some(name)) { 2 } else { 1 };
                let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (return (i32.const {how}))))");
            }
            inner
        });
        out.push_str("(i32.const 0))\n");

        out.push_str("(func $v_value (param $v eqref) (param $i i32) (result eqref)\n(local $id i32)\n");
        for &(a, grows) in &arrays {
            let t = of(a, grows);
            let mut items = format!("(ref.cast (ref {t}) (local.get $v))");
            if grows {
                items = format!("(struct.get $V{a} 0 {items})");
            }
            let to = unions::to_union_code(self.elem(a)).replace('\n', " ");
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then {items} local.get $i array.get $A{a} {to} return))");
        }
        if self.stores.get() {
            // The hashes of a `Map` or `Set`.
            out.push_str("(if (ref.test (ref $A2) (local.get $v)) (then (return (struct.new $Num (f64.convert_i32_s (array.get $A2 (ref.cast (ref $A2) (local.get $v)) (local.get $i)))))))\n");
        }
        out.push_str(id);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| {
            let n = self.cname(c);
            let mut inner = String::new();
            for (i, (name, ty)) in self.classes[c].fields.iter().enumerate() {
                if let (true, Ty::Fn(f)) = (name.starts_with("get."), *ty) {
                    // What the getter of an object literal gives.
                    let get = format!("(struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v)))", i + 1);
                    let ret = self.sig_of(f).ret;
                    let to = if ret == Ty::Void { "(global.get $undef)".to_string() } else { unions::to_union_code(ret).replace('\n', " ") };
                    let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then {get} (struct.get $CL 0 {get}) (call_indirect $fns (type $FT{f})) {to} return))");
                    continue;
                }
                if self.only_sets(c, name) {
                    let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (global.get $undef) return))");
                    continue;
                }
                let to = self.field_as_any(c, name, *ty).replace('\n', " ");
                let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (struct.get ${n} {} (ref.cast (ref ${n}) (local.get $v))) {to} return))", i + 1);
            }
            inner
        });
        out.push_str("(ref.null none))\n");

        let plain = self.unknown();
        let plain = self.wt(self.array(plain));
        let one = plain.replacen("(ref null ", "(ref ", 1);
        let _ = writeln!(out, "(func $v_plain (param $v eqref) (result {plain})\n(block $no (result eqref) (return (br_on_cast_fail $no eqref {one} (local.get $v))))\ndrop\n(ref.null none))");

        // Element `i` of an array, and 1; 0 if it is no array.
        out.push_str("(func $v_at (param $v eqref) (param $i f64) (result eqref i32)\n(local $at i32)\n(local.set $at (i32.trunc_sat_f64_s (local.get $i)))\n");
        out.push_str("(if (f64.ne (f64.convert_i32_s (local.get $at)) (local.get $i)) (then (local.set $at (i32.const -1))))\n");
        for (k, &(a, grows)) in arrays.iter().enumerate() {
            if k == 1 {
                // After the lists of any values, and before the others.
                if let Some(&c) = self.class_ids.get("__Typed") {
                    let _ = writeln!(out, "local.get $v\nref.test (ref ${})\nif\n{}ref.null none\ni32.const 0\nreturn\nend", self.cname(c), self.typed_read_any("$v", "$at"));
                }
            }
            let t = of(a, grows);
            let v = format!("(ref.cast (ref {t}) (local.get $v))");
            let (len, items) = if grows { (format!("(struct.get {t} 1 {v})"), format!("(struct.get {t} 0 {v})")) } else { (format!("(array.len {v})"), v) };
            let to = unions::to_union_code(self.elem(a)).replace('\n', " ");
            let _ = writeln!(
                out,
                "(if (ref.test (ref {t}) (local.get $v)) (then
(if (i32.lt_u (local.get $at) {len}) (then {items} local.get $at array.get $A{a} {to} i32.const 1 return))
(return (global.get $undef) (i32.const 1))))"
            );
        }
        // Those of the classes that extend `Array`; a class that no other
        // extends needs only one test.
        for c in (0..count).filter(|&c| self.is_list(Ty::Obj(c)) && self.leaf(c)) {
            let n = self.cname(c);
            let (i, _) = self.field(c, "__l").expect("every list has it");
            let _ = writeln!(out, "(if (ref.test (ref ${n}) (local.get $v)) (then (return (call $v_at (struct.get ${n} {i} (ref.cast (ref ${n}) (local.get $v))) (local.get $i)))))");
        }
        out.push_str("(ref.null none) (i32.const 0))\n");

        out.push_str("(func $v_text (param $v eqref) (result eqref)\n(local $id i32)\n");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(&mut out, count, "(local.get $id)", &mut |c| match self.made_method(c, "toString") {
            Some((sig, d)) if sig.params.is_empty() && sig.ret != Ty::Void => {
                let to = unions::to_union_code(sig.ret).replace('\n', " ");
                format!("(return (call $m_{}_toString (ref.cast (ref ${}) (local.get $v))) {to})", self.classes[*d].name, self.cname(*d))
            }
            // `toString(encoding?: string)`
            Some((sig, d)) if !sig.rest && sig.ret != Ty::Void && sig.params.iter().all(|t| self.takes_undefined(*t)) => {
                let args: Vec<&str> = sig.params.iter().map(|t| self.undefined_of(*t)).collect();
                let of = format!("(ref.cast (ref ${}) (local.get $v))", self.cname(*d));
                format!("{of}\n{}\ncall $m_{}_toString\n{}\nreturn", args.join("\n"), self.classes[*d].name, unions::to_union_code(sig.ret))
            }
            _ => String::new(),
        });
        out.push_str("))\n(ref.null none))\n");

        if self.primitives {
            self.primitive_funcs(&mut out, count, id);
        }

        for (f, method) in [("$v_json", "toJSON"), ("$v_items", "__items")] {
            let of = |c: usize| self.made_method(c, method).filter(|(sig, _)| sig.params.is_empty() && sig.ret != Ty::Void);
            let _ = writeln!(out, "(func {f} (param $v eqref) (result eqref)\n(local $id i32)");
            if (0..count).any(|c| of(c).is_some()) {
                out.push_str(id);
                out.push_str(OBJECT);
                Self::by_number(&mut out, count, "(local.get $id)", &mut |c| match of(c) {
                    Some((sig, d)) => {
                        let to = unions::to_union_code(sig.ret).replace('\n', " ");
                        format!("(return (call $m_{}_{} (ref.cast (ref ${}) (local.get $v))) {to})", self.classes[*d].name, super::names::inside(method), self.cname(*d))
                    }
                    None => String::new(),
                });
                out.push_str("))\n");
            }
            out.push_str("(local.get $v))\n");
        }
        if self.copies {
            self.copy_funcs(&mut out, &arrays, id);
        }
        if self.quick_json {
            self.json_funcs(&mut out, &arrays);
        }
        out
    }

    /// What `structuredClone` is made of.
    /// Method `name` of class `c`, if it is not an abstract one: that has no
    /// code, and no object is a `c` itself.
    fn made_method(&self, c: usize, name: &str) -> Option<&(super::Sig, usize)> {
        self.classes[c].methods.get(name).filter(|(_, d)| self.method_decl(*d, name).is_none_or(|f| f.body.is_some()))
    }

    /// `$v_primitive` and `$v_tag`, for typed code; see `primitives.rs`.
    fn primitive_funcs(&mut self, out: &mut String, count: usize, id: &str) {
        use super::primitives::{CUSTOM, HINTS, TAG, TO_PRIMITIVE};
        // The method or function `name` of class `c`, given `$v` and `arg`.
        let call = |this: &Self, c: usize, name: &str, arg: &str| -> Option<String> {
            let n = this.cname(c);
            let (code, sig) = if let Some((sig, d)) = this.made_method(c, name) {
                let given = if sig.params.is_empty() { "" } else { arg };
                (format!("(call $m_{}_{} (ref.cast (ref ${}) (local.get $v)) {given})", this.classes[*d].name, super::names::inside(&name), this.cname(*d)), sig.clone())
            } else {
                let Some((i, Ty::Fn(f))) = this.field(c, name) else { return None };
                let sig = this.sig_of(f);
                let given = if sig.params.is_empty() { "" } else { arg };
                let own = format!("(local.set $f (struct.get ${n} {i} (ref.cast (ref ${n}) (local.get $v))))");
                let function = "(if (result eqref) (ref.is_null (local.get $f)) (then (local.get $v)) (else ";
                (format!("{own}\n{function}(call_indirect $fns (type $FT{f}) (local.get $f) {given} (struct.get $CL 0 (local.get $f)))"), sig)
            };
            let fits = sig.ret != Ty::Void && sig.params.iter().all(|p| *p == Ty::Str) && sig.params.len() <= !arg.is_empty() as usize;
            let to = unions::to_union_code(sig.ret).replace('\n', " ");
            let end = if code.contains("(else ") { "))" } else { "" };
            fits.then(|| if end.is_empty() { format!("(return {code} {to})") } else { format!("{code} {to}{end}\nreturn") })
        };
        let how = HINTS.map(|h| self.lit_index(h.encode_utf16().collect()));
        let closure = if self.has_closures() { "(local $f (ref null $CL))" } else { "" };
        let _ = writeln!(out, "(func $v_how (param $how i32) (result (ref null $S))\n(if (i32.eqz (local.get $how)) (then (return (call $lit{}))))\n(if (result (ref null $S)) (i32.eq (local.get $how) (i32.const 1)) (then (call $lit{})) (else (call $lit{}))))", how[0], how[1], how[2]);
        let _ = writeln!(out, "(func $v_primitive (param $v eqref) (param $how i32) (result eqref)\n(local $id i32) {closure}");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(out, count, "(local.get $id)", &mut |c| {
            // Dates and the library's others have their own ways.
            if self.classes[c].name.starts_with("__") || self.library_class(Ty::Obj(c), "Date").is_some() {
                return String::new();
            }
            let given = call(self, c, TO_PRIMITIVE, "(call $v_how (local.get $how))");
            given.or_else(|| call(self, c, "valueOf", "").map(|v| format!("(if (i32.ne (local.get $how) (i32.const 1)) (then {v}))"))).unwrap_or_default()
        });
        out.push_str("))\n(local.get $v))\n");
        let _ = writeln!(out, "(func $v_tag (param $v eqref) (result eqref)\n(local $id i32) {closure}");
        out.push_str(id);
        out.push_str(OBJECT);
        let getter = format!("get.{TAG}");
        Self::by_number(out, count, "(local.get $id)", &mut |c| match self.field(c, TAG) {
            Some((i, t)) if !matches!(t, Ty::Fn(_)) => {
                let (n, to) = (self.cname(c), unions::to_union_code(t).replace('\n', " "));
                format!("(return (struct.get ${n} {i} (ref.cast (ref ${n}) (local.get $v))) {to})")
            }
            _ => call(self, c, &getter, "").unwrap_or_default(),
        });
        out.push_str("))\n(ref.null none))\n");
        out.push_str("(func $v_custom (param $v eqref) (param $depth i32) (result eqref)\n(local $id i32)\n");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(out, count, "(local.get $id)", &mut |c| {
            let Some((sig, d)) = self.made_method(c, CUSTOM) else { return String::new() };
            // The options and `inspect` are not given.
            let given: Option<Vec<String>> = sig.params.iter().enumerate().map(|(i, p)| match p {
                Ty::Int if i == 0 => Some("(local.get $depth)".into()),
                Ty::Num | Ty::Opt if i == 0 => Some("(f64.convert_i32_s (local.get $depth))".into()),
                p if self.is_unknown(*p) => Some("(global.get $undef)".into()),
                _ => None,
            }).collect();
            let (Some(given), true) = (given, sig.ret != Ty::Void) else { return String::new() };
            let to = unions::to_union_code(sig.ret).replace('\n', " ");
            format!("(return (call $m_{}_{CUSTOM} (ref.cast (ref ${}) (local.get $v)) {}) {to})", self.classes[*d].name, self.cname(*d), given.join(" "))
        });
        out.push_str("))\n(local.get $v))\n");
    }

    fn copy_funcs(&self, out: &mut String, arrays: &[(usize, bool)], id: &str) {
        let count = self.classes.len();
        // Strings and numbers never change, and functions cannot be copied.
        let plain = |ty: Ty| matches!(ty, Ty::Int | Ty::Num | Ty::Opt | Ty::Bool | Ty::Str | Ty::Null | Ty::Undef);
        let of = |a: usize, grows: bool| if grows { format!("$V{a}") } else { format!("$A{a}") };

        out.push_str("(func $v_flat (param $v eqref) (result i32)\n(local $id i32)\n");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(out, count, "(local.get $id)", &mut |c| {
            let fields = &self.classes[c].fields;
            let special = fields.iter().any(|(n, _)| n.starts_with("get.") || n.starts_with("set."));
            let flat = if special { 2 } else { i32::from(fields.iter().all(|(_, t)| plain(*t))) };
            format!("(return (i32.const {flat}))")
        });
        out.push_str("))\n");
        for &(a, grows) in arrays.iter().filter(|(a, _)| !plain(self.elem(*a))) {
            let _ = writeln!(out, "(if (ref.test (ref {}) (local.get $v)) (then (return (i32.const 0))))", of(a, grows));
        }
        out.push_str("(i32.const 1))\n");

        for c in 0..count {
            let n = self.cname(c);
            let _ = write!(out, "(func $v_copy_{c} (param $o (ref ${n})) (result eqref)\n(struct.new ${n}");
            for i in 0..=self.classes[c].fields.len() {
                let _ = write!(out, " (struct.get ${n} {i} (local.get $o))");
            }
            out.push_str("))\n");
        }
        let all: Vec<(usize, bool)> = (0..super::typed::STORES.len()).map(|a| (a, false)).chain(arrays.iter().copied()).collect();
        for &(a, _) in &all {
            let t = super::typed::array_name(a);
            let _ = writeln!(
                out,
                "(func $v_copy_A{a} (param $a (ref {t})) (param $n i32) (result (ref {t}))
(local $to (ref null {t}))
(local.set $to (array.new_default {t} (local.get $n)))
(array.copy {t} {t} (local.get $to) (i32.const 0) (local.get $a) (i32.const 0) (local.get $n))
(ref.as_non_null (local.get $to)))"
            );
        }
        out.push_str("(func $v_copy (param $v eqref) (result eqref)\n(local $id i32)\n");
        out.push_str(id);
        out.push_str(OBJECT);
        Self::by_number(out, count, "(local.get $id)", &mut |c| {
            format!("(return (call $v_copy_{c} (ref.cast (ref ${}) (local.get $v))))", self.cname(c))
        });
        out.push_str("))\n");
        for &(a, grows) in &all {
            let t = if grows { format!("$V{a}") } else { super::typed::array_name(a) };
            let v = format!("(ref.cast (ref {t}) (local.get $v))");
            let copy = if grows {
                format!("(struct.new {t} (call $v_copy_A{a} (struct.get {t} 0 {v}) (struct.get {t} 1 {v})) (struct.get {t} 1 {v}){})", if self.spec.array_ids { " (i32.const 0)" } else { "" })
            } else {
                format!("(call $v_copy_A{a} {v} (array.len {v}))")
            };
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (return {copy})))");
        }
        out.push_str("(local.get $v))\n");

        let cast = |ty: Ty| match self.wt(ty).as_str() {
            "eqref" => "(local.get $x)".to_string(),
            t => format!("(ref.cast {t} (local.get $x))"),
        };
        let settable = |ty: Ty| !plain(ty) && !matches!(ty, Ty::Fn(_) | Ty::Void);
        out.push_str("(func $v_set (param $v eqref) (param $i i32) (param $x eqref)\n(local $id i32)\n");
        for &(a, grows) in arrays.iter().filter(|(a, _)| settable(self.elem(*a))) {
            let t = of(a, grows);
            let mut items = format!("(ref.cast (ref {t}) (local.get $v))");
            if grows {
                items = format!("(struct.get $V{a} 0 {items})");
            }
            let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $v)) (then (array.set $A{a} {items} (local.get $i) {}) (return)))", cast(self.elem(a)));
        }
        out.push_str(id);
        Self::by_number(out, count, "(local.get $id)", &mut |c| {
            let n = self.cname(c);
            let mut inner = String::new();
            for (i, (_, ty)) in self.classes[c].fields.iter().enumerate().filter(|(_, (_, ty))| settable(*ty)) {
                let _ = writeln!(inner, "(if (i32.eq (local.get $i) (i32.const {i})) (then (struct.set ${n} {} (ref.cast (ref ${n}) (local.get $v)) {}) (return)))", i + 1, cast(*ty));
            }
            inner
        });
        out.push_str("unreachable)\n");
    }
}
