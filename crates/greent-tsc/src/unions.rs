//! Unions such as `number | string`: an `eqref`. A number is boxed in a
//! `$Num` struct, a boolean is an `i31ref`, and the rest are their own
//! references. `typeof`, `instanceof` and comparing with `null` narrow a
//! variable in the branches they guard (and after an `if` that leaves).

use swc_common::Spanned;
use swc_ecma_ast as ast;

use super::{Compiler, Func, R, Ty};

/// The classes of Node that are missing here.
pub(super) const MISSING: [&str; 14] = [
    "Blob", "BroadcastChannel", "CompressionStream", "DecompressionStream", "File", "FormData", "Headers", "MessagePort", "ReadableStream", "Request", "Response", "TransformStream", "WebSocket", "WritableStream",
];

/// What `typeof` says of a value of this (non-union) type.
pub(super) fn type_of(t: Ty) -> &'static str {
    match t {
        Ty::Int | Ty::Num | Ty::Opt => "number",
        Ty::Str | Ty::Lit(_) => "string",
        Ty::Bool => "boolean",
        Ty::Fn(_) => "function",
        Ty::Obj(_) | Ty::Arr(_) | Ty::Any | Ty::Null => "object",
        Ty::Void | Ty::Undef => "undefined",
        Ty::Union(_) => unreachable!(),
    }
}

fn order(t: &Ty) -> (u8, usize) {
    match *t {
        Ty::Null => (0, 0),
        Ty::Undef => (0, 1),
        Ty::Bool => (1, 0),
        Ty::Int | Ty::Num | Ty::Opt => (2, 0),
        Ty::Str | Ty::Lit(_) => (3, 0),
        Ty::Obj(c) => (4, c),
        Ty::Arr(a) => (5, a),
        Ty::Fn(f) => (6, f),
        Ty::Any => (7, 0),
        Ty::Void | Ty::Union(_) => (8, 0),
    }
}

impl<'a> Compiler<'a> {
    /// What `typeof` says of a value of type `t`.
    pub(super) fn type_name(&self, t: Ty) -> &'static str {
        if self.is_symbol(t) { "symbol" } else if self.is_bigint(t) { "bigint" } else if self.callable(t) { "function" } else { type_of(t) }
    }

    /// The type of a value of any of `members`: one of them, a nullable
    /// reference (`C | null`), or a union.
    pub(super) fn union_of(&self, members: Vec<Ty>) -> Ty {
        let mut flat = Vec::new();
        let opt = members.contains(&Ty::Opt);
        for m in members {
            match m {
                Ty::Union(u) => flat.extend(self.unions.borrow()[u].iter().copied()),
                Ty::Int => flat.push(Ty::Num),
                Ty::Opt => flat.extend([Ty::Num, Ty::Undef]),
                m => flat.push(m),
            }
        }
        flat.sort_by_key(order);
        flat.dedup();
        if flat.contains(&Ty::Any) {
            flat.retain(|t| !matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)));
        }
        // `T[] | [O] | [T[]]`, where `T` is any type.
        if self.erases() && flat.iter().any(|t| matches!(t, Ty::Arr(k) if self.is_unknown(self.elem(*k)))) {
            flat.retain(|t| !matches!(t, Ty::Obj(c) if self.is_tuple(*c) && self.classes[*c].fields.len() < 2));
        }
        match flat.as_slice() {
            [Ty::Undef, Ty::Num] if opt => return Ty::Opt,
            [t] => return *t,
            [Ty::Null, t @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))] => return *t,
            _ => {}
        }
        let mut unions = self.unions.borrow_mut();
        let i = match unions.iter().position(|u| *u == flat) {
            Some(i) => i,
            None => {
                unions.push(flat);
                unions.len() - 1
            }
        };
        Ty::Union(i)
    }

    pub(super) fn members(&self, u: usize) -> Vec<Ty> {
        self.unions.borrow()[u].clone()
    }

    /// Whether a value of type `got` is a value of union `u`.
    pub(super) fn in_union(&self, u: usize, got: Ty) -> bool {
        let members = self.members(u);
        match got {
            Ty::Opt => self.in_union(u, Ty::Num) && self.in_union(u, Ty::Undef),
            Ty::Union(v) => self.members(v).iter().all(|g| self.in_union(u, *g)),
            Ty::Null => members.iter().any(|m| matches!(m, Ty::Null | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))),
            g => members.iter().any(|m| *m != Ty::Null && self.assignable(*m, g)),
        }
    }

    /// Turns the value of type `got` on the stack into a union's `eqref`.
    pub(super) fn to_union(&self, func: &mut Func, got: Ty) {
        func.code.push_str(to_union_code(got));
    }

    /// Turns a union's `eqref` on the stack into a value of member (or
    /// narrower union) `t`; traps if it is not one.
    pub(super) fn from_union(&self, func: &mut Func, t: Ty) {
        match t {
            Ty::Num => func.emit("ref.cast (ref $Num)\nstruct.get $Num 0"),
            Ty::Bool => func.emit("ref.cast (ref i31)\ni31.get_s"),
            Ty::Opt => func.emit("call $opt_take"),
            Ty::Int => func.emit("call $opt_int"),
            Ty::Str if self.lost_strings() => func.emit("call $any_text"),
            Ty::Str => func.emit("ref.cast (ref $S)"),
            Ty::Union(_) | Ty::Any => {}
            Ty::Null => func.emit("drop\nref.null none"),
            Ty::Undef => func.emit("drop\nglobal.get $undef"),
            // `pages?: never`, which has no value
            Ty::Void => func.emit("unreachable"),
            t => func.emit(&format!("ref.cast {}", self.wt(t))),
        }
    }

    /// Whether the `eqref` on the stack holds a value of member `t`.
    fn test(&self, func: &mut Func, t: Ty) {
        match t {
            Ty::Num | Ty::Int => func.emit("ref.test (ref $Num)"),
            Ty::Opt => func.emit("call $opt_is"),
            Ty::Bool => func.emit("ref.test (ref i31)"),
            Ty::Str | Ty::Lit(_) => func.emit("ref.test (ref $S)"),
            Ty::Null => func.emit("ref.is_null"),
            Ty::Undef => func.emit("ref.test (ref $Und)"),
            Ty::Obj(c) => func.emit(&self.is_class(c)),
            Ty::Arr(a) if self.grows(a) => func.emit(&format!("ref.test (ref $V{a})")),
            Ty::Arr(a) => func.emit(&format!("ref.test (ref $A{a})")),
            Ty::Fn(f) => func.emit(&format!("i32.const {f}\ncall $fn_is")),
            Ty::Any => func.emit("call $is_any"),
            Ty::Void | Ty::Union(_) => func.emit("drop\ni32.const 0"),
        }
    }

    /// `typeof x === "name"` on a union `eqref` on the stack, as an i32.
    /// Whether what is on the stack is a function or a class.
    fn test_function(&mut self, func: &mut Func) {
        self.views = true;
        let with_fields: Vec<usize> = (0..self.classes.len()).filter(|&c| self.callable(Ty::Obj(c))).collect();
        if with_fields.is_empty() {
            return func.emit("call $is_fn");
        }
        let v = func.temp(self.unknown());
        func.emit(&format!("local.tee {v}\ncall $is_fn"));
        with_fields.iter().for_each(|c| func.emit(&format!("local.get {v}\n{}\ni32.or", self.is_class(*c))));
    }

    fn test_typeof(&mut self, func: &mut Func, u: usize, name: &str) {
        if self.members(u).contains(&Ty::Any) {
            self.views = true;
            let with_fields: Vec<usize> = (0..self.classes.len()).filter(|&c| self.callable(Ty::Obj(c))).collect();
            if name == "function" {
                return self.test_function(func);
            }
            let symbol = self.class_ids.get("__Symbol").copied().filter(|_| matches!(name, "symbol" | "object") && self.has_symbols());
            let big = self.bigint_class().filter(|_| matches!(name, "bigint" | "object"));
            let fields = with_fields.into_iter().filter(|_| name == "object");
            if symbol.is_some() || big.is_some() || fields.clone().next().is_some() {
                let v = func.temp(self.unknown());
                func.emit(&format!("local.set {v}\ni32.const 0"));
                for c in symbol.into_iter().chain(big).chain(fields) {
                    func.emit(&format!("local.get {v}\n{}\ni32.or", self.is_class(c)));
                }
                if name == "object" {
                    func.emit(&format!("i32.eqz\nlocal.get {v}\ncall $is_any\ni32.and"));
                    let others: Vec<Ty> = self.members(u).into_iter().filter(|m| *m != Ty::Any && self.type_name(*m) == name).collect();
                    if !others.is_empty() {
                        func.emit(&format!("local.get {v}"));
                        self.test_any(func, &others);
                        func.emit("i32.or");
                    }
                }
                return;
            }
        }
        let hits: Vec<Ty> = self.members(u).into_iter().filter(|m| self.type_name(*m) == name).collect();
        self.test_any(func, &hits);
    }

    /// Whether the `eqref` on the stack holds a value of any of `hits`.
    pub(super) fn test_any(&self, func: &mut Func, hits: &[Ty]) {
        if let [t] = hits {
            return self.test(func, *t);
        }
        let t = format!("$ut{}", func.raw_locals.len());
        func.raw_locals.push((t.clone(), "eqref".into()));
        func.emit(&format!("local.set {t}\ni32.const 0"));
        for h in hits {
            func.emit(&format!("local.get {t}"));
            self.test(func, *h);
            func.emit("i32.or");
        }
    }

    /// `typeof e`, as a string.
    pub(super) fn type_of_expr(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        if self.undeclared(func, e) {
            return Ok(self.string_units(func, "undefined".encode_utf16().collect()));
        }
        // A name of the language, and a class, are no values, but their kinds
        // are known.
        if let ast::Expr::Ident(i) = super::strip(e) {
            let bound = func.binding(&i.sym).is_some() || self.globals.contains_key(&*i.sym) || self.top_vars.contains_key(&*i.sym);
            let class = self.class_ids.contains_key(&*i.sym) || self.generic_classes.contains_key(&*i.sym);
            let kind = if class { Some("function") } else { super::known::kind(&i.sym) };
            if let Some(kind) = kind.filter(|_| !bound && !self.fns.contains_key(&*i.sym)) {
                return Ok(self.string_units(func, kind.encode_utf16().collect()));
            }
        }
        // A method with types of its own is no value, but its kind is known.
        if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(e) {
            if let Ok(Ty::Obj(c)) = self.type_aside(func, obj) {
                if self.field(c, &p.sym).is_none() && self.classes[c].generic_methods.contains_key(&*p.sym) {
                    self.expr(func, obj)?;
                    func.emit("drop");
                    return Ok(self.string_units(func, "function".encode_utf16().collect()));
                }
            }
        }
        // `typeof xs.slice`
        if let ast::Expr::Member(m) = super::strip(e) {
            if self.is_list_method(func, m) {
                self.expr(func, &m.obj)?;
                func.emit("drop");
                return Ok(self.string_units(func, "function".encode_utf16().collect()));
            }
        }
        // `typeof xs[i]` past the end, and of a field that is not there yet.
        if !self.in_javascript && !func.name.starts_with("__") && matches!(super::strip(e), ast::Expr::Member(_)) {
            func.missing = super::records::Missing::Undefined;
        }
        let ty = self.expr(func, e)?;
        func.missing = super::records::Missing::Trap;
        let ty = self.boxed(func, ty);
        let Ty::Union(u) = ty else {
            if ty == Ty::Str && self.spec.null_strings && !func.name.starts_with("__") {
                let [null, string] = [if self.lost_strings() { "undefined" } else { "object" }, "string"].map(|t| self.lit_index(t.encode_utf16().collect()));
                func.emit(&format!("ref.is_null\nif (result (ref null $S))\ncall $lit{null}\nelse\ncall $lit{string}\nend"));
                return Ok(Ty::Str);
            }
            // `C || {}` with a class that is a value.
            let with_fields = (0..self.classes.len()).any(|c| self.callable(Ty::Obj(c)));
            let empty = matches!(ty, Ty::Obj(c) if self.classes[c].object.is_some() && !self.callable(ty) && self.classes[c].fields.iter().all(|f| f.0.starts_with("__")));
            if (ty == Ty::Any || empty) && self.in_javascript && !func.name.starts_with("__") && (with_fields || self.has_closures()) {
                self.test_function(func);
                func.emit("if (result (ref null $S))");
                self.string_units(func, "function".encode_utf16().collect());
                func.emit("else");
                self.string_units(func, "object".encode_utf16().collect());
                func.emit("end");
                return Ok(Ty::Str);
            }
            // `null` has the same type here in a `bigint | null`.
            let nullable = matches!(ty, Ty::Fn(_)) || matches!(ty, Ty::Obj(_)) && self.type_name(ty) != "object";
            if nullable && !func.name.starts_with("__") && !self.in_javascript {
                let [null, other] = ["object", self.type_name(ty)].map(|t| self.lit_index(t.encode_utf16().collect()));
                func.emit(&format!("ref.is_null\nif (result (ref null $S))\ncall $lit{null}\nelse\ncall $lit{other}\nend"));
                return Ok(Ty::Str);
            }
            if ty != Ty::Void {
                func.emit("drop");
            }
            return Ok(self.string_units(func, self.type_name(ty).encode_utf16().collect()));
        };
        let t = format!("$ut{}", func.raw_locals.len());
        func.raw_locals.push((t.clone(), "eqref".into()));
        func.emit(&format!("local.set {t}"));
        let mut names: Vec<&str> = self.members(u).iter().map(|m| self.type_name(*m)).collect();
        if self.members(u).contains(&Ty::Any) {
            if self.has_symbols() {
                names.push("symbol");
            }
            if self.bigint_class().is_some() {
                names.push("bigint");
            }
            names.push("function");
        }
        names.dedup();
        // Test each name but the last; the last is what is left.
        let last = names.pop().unwrap();
        let lost = self.spec.lost_unions && !func.name.starts_with("__") && last != "undefined" && !names.contains(&"undefined");
        if lost {
            func.emit(&format!("local.get {t}"));
            self.test(func, Ty::Undef);
            func.emit("if (result (ref null $S))");
            self.string_units(func, "undefined".encode_utf16().collect());
            func.emit("else");
        }
        for name in &names {
            func.emit(&format!("local.get {t}"));
            self.test_typeof(func, u, name);
            func.emit("if (result (ref null $S))");
            self.string_units(func, name.encode_utf16().collect());
            func.emit("else");
        }
        self.string_units(func, last.encode_utf16().collect());
        for _ in 0..names.len() + usize::from(lost) {
            func.emit("end");
        }
        Ok(Ty::Str)
    }

    /// `xs.slice`, a method of an array, in TypeScript.
    fn is_list_method(&mut self, func: &mut Func, m: &ast::MemberExpr) -> bool {
        !self.in_javascript && super::array_likes::method(&m.prop) && matches!(self.type_aside(func, &m.obj), Ok(Ty::Arr(_)))
    }

    /// `typeof x === "name"` (or `!==`) with `x` a union: a test, not a
    /// string comparison. `None` if `b` is not that.
    pub(super) fn typeof_compare(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Option<Ty>> {
        let Some((arg, name, negate)) = typeof_test(b) else { return Ok(None) };
        let unbound = |n: &str| func.binding(n).is_none() && !self.globals.contains_key(n) && !self.top_vars.contains_key(n);
        let of_language = |n: &str| self.class_ids.contains_key(n) || self.generic_classes.contains_key(n) || super::known::kind(n).is_some();
        if self.undeclared(func, arg) || matches!(super::strip(arg), ast::Expr::Ident(i) if unbound(&i.sym) && of_language(&i.sym)) {
            return Ok(None);
        }
        // A method can come from the prototype.
        if matches!(&*name, "function" | "undefined") && self.may_inherit(func, arg).is_some() {
            return Ok(None);
        }
        if matches!(super::strip(arg), ast::Expr::Member(m) if self.is_list_method(func, m)) {
            return Ok(None);
        }
        let before = std::mem::take(&mut func.code);
        if let ast::Expr::Member(m) = super::strip(arg) {
            // `typeof xs[i] === "function"` past the end
            let list = m.prop.is_computed() && !self.in_javascript && !func.name.starts_with("__") && matches!(self.type_aside(func, &m.obj), Ok(Ty::Arr(_)));
            func.missing = if list { super::records::Missing::Undefined } else { super::records::Missing::Key };
        }
        let ty = self.expr_raw(func, arg);
        let code = std::mem::replace(&mut func.code, before);
        let Ty::Union(u) = ty?.0 else { return Ok(None) };
        func.code.push_str(&code);
        self.test_typeof(func, u, &name);
        if negate {
            func.emit("i32.eqz");
        }
        Ok(Some(Ty::Bool))
    }

    /// Whether `e` is a name that JavaScript code has nowhere declared, for
    /// `typeof`.
    fn undeclared(&self, func: &Func, e: &ast::Expr) -> bool {
        let ast::Expr::Ident(i) = super::strip(e) else { return false };
        let is = self.loose_arrays(func) && self.is_unknown_name(func, &i.sym);
        if is {
            self.absent.borrow_mut().insert(i.sym.to_string());
        }
        is
    }

    pub(super) fn is_unknown_name(&self, func: &Func, n: &str) -> bool {
        n != "undefined"
            && func.binding(n).is_none()
            && !self.globals.contains_key(n)
            && !self.top_vars.contains_key(n)
            && !self.fns.contains_key(n)
            && !self.generics.contains_key(n)
            && !self.class_ids.contains_key(n)
            && !self.generic_classes.contains_key(n)
    }

    /// The use of a name that is nowhere declared, after a `typeof` of it: it
    /// throws if the program comes there.
    pub(super) fn absent(&mut self, func: &mut Func, span: swc_common::Span, name: &str) -> R<Ty> {
        let unknown = self.unknown();
        func.emit("global.get $undef");
        self.library_call(func, span, "__notDefined", unknown, vec![super::records::arg(super::records::text(name, span))], None)?;
        Ok(unknown)
    }

    /// The class called `name`, or every instance of it if it is generic.
    pub(super) fn classes_named(&self, name: &str) -> Option<Vec<Ty>> {
        if self.generic_classes.contains_key(name) {
            let of = |c: &super::Class| matches!(&c.generic, Some((g, _)) if g == name);
            return Some((0..self.classes.len()).filter(|&c| of(&self.classes[c])).map(Ty::Obj).collect());
        }
        self.class_ids.get(name).map(|&c| vec![Ty::Obj(c)])
    }

    /// The field of class `c` for the object that holds the function that `c` is
    /// as a value.
    fn maker_of(&self, c: usize) -> Option<(usize, Ty)> {
        let start = super::captures::maker_field(self.classes[c].decl.span.lo.0);
        let name = self.classes[c].fields.iter().map(|f| &f.0).find(|n| n.starts_with(&start))?.clone();
        self.field(c, &name)
    }

    /// The function that `e` is, if it is one with properties.
    fn function_in(&mut self, func: &mut Func, e: &ast::Expr) -> Option<ast::Expr> {
        let ty = self.type_aside(func, e).ok()?;
        self.call_type(ty)?;
        let prop = ast::MemberProp::Ident(ast::IdentName::new(super::objects::CALL.into(), e.span()));
        Some(ast::Expr::Member(ast::MemberExpr { span: e.span(), obj: Box::new(e.clone()), prop }))
    }

    /// `x instanceof C` where `C` is made: only by the same call of the
    /// function around, which `maker` stands for.
    fn instance_of_own(&mut self, func: &mut Func, b: &ast::BinExpr, class: &ast::Ident, maker: &ast::Ident) -> R<Ty> {
        let of: Vec<(usize, usize, usize)> = self.classes_named(&class.sym).into_iter().flatten().filter_map(|t| match t {
            Ty::Obj(c) => match self.maker_of(c)? {
                (idx, Ty::Obj(of)) => Some((c, idx, of)),
                _ => None,
            },
            _ => None,
        }).collect();
        // Nothing compiled so far has made one, so the type of the maker is not
        // known: `() => new C()` comes later.
        let later = |t: &Ty| matches!(t, Ty::Obj(c) if self.maker_of(*c).is_some_and(|m| m.1 == Ty::Undef));
        if of.is_empty() && self.classes_named(&class.sym).is_some_and(|all| all.iter().all(later)) {
            return self.instance_of(func, &ast::BinExpr { right: Box::new(ast::Expr::Ident(class.clone())), ..b.clone() });
        }
        if of.is_empty() || func.binding(&maker.sym).is_none() && self.is_absent(func, &maker.sym) {
            return self.err(b.span, format!("`instanceof` with `{}`, a class that a function makes, is not supported here yet", super::captures::plain_name(&class.sym)));
        }
        let unknown = self.unknown();
        let ty = self.expr(func, &b.left)?;
        self.coerce(func, b.left.span(), unknown, ty)?;
        let x = func.temp(unknown);
        func.emit(&format!("local.set {x}"));
        for (c, idx, kind) in &of {
            func.emit(&format!("local.get {x}"));
            self.test(func, Ty::Obj(*c));
            func.emit(&format!("if (result i32)\nlocal.get {x}\nref.cast (ref ${})", self.cname(*c)));
            func.emit(&self.get_field(*c, *idx));
            func.scopes.push(Default::default());
            self.bind_local(func, "%made", Ty::Obj(*kind));
            let same = ast::BinExpr { span: b.span, op: ast::BinaryOp::EqEqEq, left: Box::new(super::records::ident("%made", b.span)), right: Box::new(ast::Expr::Ident(maker.clone())) };
            let r = self.expr(func, &ast::Expr::Bin(same));
            func.scopes.pop();
            r?;
            func.emit("else");
        }
        func.emit("i32.const 0");
        func.emit(&"\nend".repeat(of.len())[1..]);
        Ok(Ty::Bool)
    }

    /// `x instanceof C`, for an object or a union `x`.
    pub(super) fn instance_of(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        // A class made in a function, of which each call makes another one
        // (`captures.rs`).
        let mut several = false;
        if let Some((class, maker)) = super::captures::asked(&b.right) {
            return self.instance_of_own(func, b, class, maker);
        }
        let maker = match &*b.right {
            ast::Expr::Ident(c) if self.in_javascript || self.classes_named(&c.sym).is_some() && func.binding(&c.sym).is_none() => None,
            _ if self.in_javascript => None,
            e => match self.type_aside(func, e) {
                Ok(Ty::Fn(f)) => Some(self.sig_of(f).ret),
                // With static members.
                Ok(Ty::Obj(c)) => match self.field(c, super::objects::CALL) {
                    Some((_, Ty::Fn(f))) => Some(self.sig_of(f).ret),
                    _ => None,
                },
                // One of several classes.
                Ok(Ty::Union(u)) if self.members(u).iter().all(|t| matches!(t, Ty::Fn(_)) || self.call_type(*t).is_some()) => {
                    several = true;
                    None
                }
                // `x instanceof c` with an `any`
                Ok(t) if self.is_unknown(t) => {
                    several = true;
                    Some(t)
                }
                _ => None,
            },
        };
        // Where only an interface is known, any of them.
        let shown = |c: usize| matches!(self.maker_of(c), Some((_, Ty::Obj(_))));
        let makers: Vec<usize> = match maker {
            Some(Ty::Obj(c)) if shown(c) => vec![c],
            Some(ty) if self.is_unknown(ty) || matches!(ty, Ty::Obj(c) if self.classes[c].object.is_some()) => (0..self.classes.len()).filter(|&c| shown(c)).collect(),
            _ => Vec::new(),
        };
        if !makers.is_empty() {
            let unknown = self.unknown();
            let ty = self.expr(func, &b.left)?;
            self.coerce(func, b.left.span(), unknown, ty)?;
            let x = func.temp(unknown);
            func.emit(&format!("local.set {x}"));
            for &c in &makers {
                let Some((idx, Ty::Obj(of))) = self.maker_of(c) else { unreachable!("just checked") };
                func.emit(&format!("local.get {x}"));
                self.test(func, Ty::Obj(c));
                func.emit(&format!("if (result i32)\nlocal.get {x}\nref.cast (ref ${})", self.cname(c)));
                func.emit(&self.get_field(c, idx));
                let f = self.field(of, "f").expect("it is `declared_maker`").0;
                func.emit(&self.get_field(of, f));
                func.scopes.push(Default::default());
                self.bind_local(func, "%made", unknown);
                let same = ast::BinExpr { span: b.span, op: ast::BinaryOp::EqEqEq, left: Box::new(super::records::ident("%made", b.span)), right: b.right.clone() };
                let r = self.expr(func, &ast::Expr::Bin(same));
                func.scopes.pop();
                r?;
                func.emit("else");
            }
            if makers.len() == 1 && matches!(maker, Some(Ty::Obj(c)) if c == makers[0]) {
                func.emit("i32.const 0");
            } else {
                func.emit(&format!("local.get {x}"));
                let right = self.function_in(func, &b.right).unwrap_or_else(|| (*b.right).clone());
                self.library_call(func, b.span, "__isInstance", unknown, vec![super::records::arg(right)], None)?;
            }
            func.emit(&"\nend".repeat(makers.len())[1..]);
            return Ok(Ty::Bool);
        }
        if !self.in_javascript && !matches!(&*b.right, ast::Expr::Ident(c) if func.binding(&c.sym).is_none() && self.classes_named(&c.sym).is_some()) {
            if several {
                let unknown = self.unknown();
                let ty = self.expr(func, &b.left)?;
                self.coerce(func, b.left.span(), unknown, ty)?;
                return self.library_call(func, b.span, "__isInstance", unknown, vec![super::records::arg((*b.right).clone())], None);
            }
            if let Some(right) = self.function_in(func, &b.right) {
                return self.instance_of(func, &ast::BinExpr { right: Box::new(right), ..b.clone() });
            }
        }
        let ast::Expr::Ident(c) = &*b.right else {
            // `x instanceof types.Item`
            if !self.in_javascript && matches!(self.type_aside(func, &b.right), Ok(Ty::Fn(_))) {
                let unknown = self.unknown();
                let ty = self.expr(func, &b.left)?;
                self.coerce(func, b.left.span(), unknown, ty)?;
                return self.library_call(func, b.span, "__isInstance", unknown, vec![super::records::arg((*b.right).clone())], None);
            }
            return self.err(b.right.span(), "`instanceof` needs a class name");
        };
        // A variable that holds one.
        if !self.in_javascript && func.binding(&c.sym).is_some_and(|(_, ty, _)| matches!(ty, Ty::Fn(_))) {
            let unknown = self.unknown();
            let ty = self.expr(func, &b.left)?;
            self.coerce(func, b.left.span(), unknown, ty)?;
            return self.library_call(func, b.span, "__isInstance", unknown, vec![super::records::arg((*b.right).clone())], None);
        }
        let Some(classes) = self.classes_named(&c.sym) else {
            if !self.in_javascript && matches!(self.type_aside(func, &b.right), Ok(Ty::Fn(_))) {
                let unknown = self.unknown();
                let ty = self.expr(func, &b.left)?;
                self.coerce(func, b.left.span(), unknown, ty)?;
                return self.library_call(func, b.span, "__isInstance", unknown, vec![super::records::arg((*b.right).clone())], None);
            }
            // One of Node's that is missing here: a program that makes none
            // compiles, and nothing is an instance.
            if MISSING.contains(&&*c.sym) && !self.class_ids.contains_key(&*c.sym) {
                self.effect(func, &b.left)?;
                func.emit("i32.const 0");
                return Ok(Ty::Bool);
            }
            // A browser's, for one: using the name is an error.
            if self.is_absent(func, &c.sym) {
                self.effect(func, &b.left)?;
                self.absent(func, c.span, &c.sym)?;
                func.emit("drop\ni32.const 0");
                return Ok(Ty::Bool);
            }
            return self.err(c.span, format!("`{}` is not a class", c.sym));
        };
        match self.expr_raw(func, &b.left)?.0 {
            ty if self.is_unknown(ty) && self.has_proxies() && self.loose_arrays(func) => {
                self.library_call(func, b.span, "__unproxied", ty, Vec::new(), None)?;
                self.test_any(func, &classes);
            }
            Ty::Obj(_) | Ty::Union(_) | Ty::Null | Ty::Any => self.test_any(func, &classes),
            _ if self.loose_arrays(func) => func.emit("drop\ni32.const 0"),
            t => return self.err(b.left.span(), format!("{} is never an instance of a class", self.tn(t))),
        }
        Ok(Ty::Bool)
    }

    /// `x.constructor === C` and `Object.getPrototypeOf(x) === C.prototype` in
    /// TypeScript, for a class of the program.
    pub(super) fn made_by(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Option<Ty>> {
        let negate = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => false,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => true,
            _ => return Ok(None),
        };
        let named = |e: &'_ ast::Expr, name: &str| match super::strip(e) {
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == name) => Some((*m.obj).clone()),
            _ => None,
        };
        let of = |x: &ast::Expr, c: &ast::Expr| {
            if let Some(x) = named(x, "constructor") {
                return Some((x, super::strip(c).clone()));
            }
            let ast::Expr::Call(call) = super::strip(x) else { return None };
            let [x] = &call.args[..] else { return None };
            Some(((*x.expr).clone(), named(c, "prototype")?)).filter(|_| super::is_member(&call.callee, "Object", "getPrototypeOf"))
        };
        if self.in_javascript {
            return Ok(None);
        }
        if let Some(ty) = self.same_method(func, b, negate)? {
            return Ok(Some(ty));
        }
        let Some((x, ast::Expr::Ident(class))) = of(&b.left, &b.right).or_else(|| of(&b.right, &b.left)) else { return Ok(None) };
        if func.binding(&class.sym).is_some() {
            return Ok(None);
        }
        let Some(classes) = self.classes_named(&class.sym) else { return Ok(None) };
        let ids: Vec<usize> = classes.iter().filter_map(|t| if let Ty::Obj(c) = t { Some(*c) } else { None }).collect();
        if !matches!(self.type_aside(func, &x)?, Ty::Obj(_) | Ty::Union(_)) || ids.iter().any(|c| self.classes[*c].object.is_some()) {
            return Ok(None);
        }
        let ty = self.expr(func, &x)?;
        let unknown = self.unknown();
        self.coerce(func, x.span(), unknown, ty)?;
        let own = func.temp(unknown);
        func.emit(&format!("local.tee {own}"));
        self.test_any(func, &classes);
        let below: Vec<Ty> = (0..self.classes.len()).filter(|k| !ids.contains(k) && ids.iter().any(|c| self.subclass(*k, *c))).map(Ty::Obj).collect();
        if !below.is_empty() {
            func.emit(&format!("local.get {own}"));
            self.test_any(func, &below);
            func.emit("i32.eqz\ni32.and");
        }
        if negate {
            func.emit("i32.eqz");
        }
        Ok(Some(Ty::Bool))
    }

    /// `x.m === C.prototype.m`: whether no class between that of `x` and `C`
    /// has an `m` of its own.
    fn same_method(&mut self, func: &mut Func, b: &ast::BinExpr, negate: bool) -> R<Option<Ty>> {
        fn split(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
            match super::strip(e) {
                ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => Some((&**obj, &*p.sym)),
                _ => None,
            }
        }
        let (Some((l, name)), Some((r, other))) = (split(&b.left), split(&b.right)) else { return Ok(None) };
        let class = |e: &ast::Expr| match split(e) {
            Some((c, "prototype")) => super::strip(c).as_ident().filter(|c| func.binding(&c.sym).is_none()).map(|c| c.sym.to_string()),
            _ => None,
        };
        let (x, Some(class)) = (match class(&r) {
            Some(c) => (l, Some(c)),
            None => (r, class(&l)),
        }) else { return Ok(None) };
        let Some(classes) = self.classes_named(&class).filter(|_| name == other && class_free(x)) else { return Ok(None) };
        let of = |t: &Ty| if let Ty::Obj(c) = t { self.classes[*c].methods.get(name).map(|m| m.1) } else { None };
        let Some(from) = classes.iter().map(of).collect::<Option<Vec<usize>>>() else { return Ok(None) };
        let has = matches!(self.type_aside(func, x)?, Ty::Obj(c) if self.classes[c].methods.contains_key(name));
        if !has {
            return Ok(None);
        }
        let own = |k: usize| self.classes[k].methods.get(name).is_some_and(|m| m.1 == k);
        let below: Vec<Ty> = (0..self.classes.len()).filter(|k| !from.contains(k) && own(*k) && from.iter().any(|c| self.subclass(*k, *c))).map(Ty::Obj).collect();
        let from: Vec<Ty> = from.into_iter().map(Ty::Obj).collect();
        let ty = self.expr(func, x)?;
        let unknown = self.unknown();
        self.coerce(func, x.span(), unknown, ty)?;
        let value = func.temp(unknown);
        func.emit(&format!("local.tee {value}"));
        self.test_any(func, &from);
        if !below.is_empty() {
            func.emit(&format!("local.get {value}"));
            self.test_any(func, &below);
            func.emit("i32.eqz\ni32.and");
        }
        if negate {
            func.emit("i32.eqz");
        }
        Ok(Some(Ty::Bool))
    }

    /// The `$Num` type, if a union is used.
    pub(super) fn union_type_defs(&self) -> &'static str {
        if self.unions.borrow().is_empty() { "" } else { "(type $Num (struct (field f64)))\n" }
    }

    /// A union as a condition: JavaScript's truthiness of what it holds.
    pub(super) fn union_cond(&mut self, func: &mut Func) {
        self.use_str_fn("$u_truthy");
        func.emit("call $u_truthy");
    }
}

/// Whether `e` is not `C.prototype` itself.
fn class_free(e: &ast::Expr) -> bool {
    !matches!(super::strip(e), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype")
}

/// The code that turns a value of type `t` into a union's `eqref`.
pub(super) fn to_union_code(t: Ty) -> &'static str {
    match t {
        Ty::Int => "f64.convert_i32_s\nstruct.new $Num\n",
        Ty::Num => "struct.new $Num\n",
        Ty::Opt => "call $opt_box\n",
        Ty::Bool => "ref.i31\n",
        Ty::Str => super::strings::TEXT_AS_ANY,
        _ => "",
    }
}

/// What `x === "a"` and the like say of `x` when they hold: its `typeof`.
pub(super) fn literal_test(b: &ast::BinExpr, negate: bool) -> Option<(&ast::Expr, &'static str)> {
    use ast::BinaryOp as B;
    if !matches!((b.op, negate), (B::EqEqEq, false) | (B::NotEqEq, true)) {
        return None;
    }
    let kind = |e: &ast::Expr| match super::strip(e) {
        ast::Expr::Lit(ast::Lit::Str(_)) => Some("string"),
        ast::Expr::Lit(ast::Lit::Num(_)) => Some("number"),
        ast::Expr::Lit(ast::Lit::Bool(_)) => Some("boolean"),
        _ => None,
    };
    match (kind(&b.left), kind(&b.right)) {
        (None, Some(k)) => Some((&b.left, k)),
        (Some(k), None) => Some((&b.right, k)),
        _ => None,
    }
}

/// `typeof x === "name"` and the like: `x`, the name, and whether it is
/// `!==` or `!=`.
pub(super) fn typeof_test(b: &ast::BinExpr) -> Option<(&ast::Expr, String, bool)> {
    use ast::BinaryOp as B;
    let negate = match b.op {
        B::EqEqEq | B::EqEq => false,
        B::NotEqEq | B::NotEq => true,
        _ => return None,
    };
    let pick = |a: &'_ ast::Expr, s: &'_ ast::Expr| -> Option<(String, String)> {
        let ast::Expr::Unary(u) = super::strip(a) else { return None };
        if u.op != ast::UnaryOp::TypeOf {
            return None;
        }
        let ast::Expr::Lit(ast::Lit::Str(s)) = super::strip(s) else { return None };
        Some((String::new(), s.value.to_string_lossy().into_owned()))
    };
    let (arg, name) = if let Some((_, n)) = pick(&b.left, &b.right) {
        let ast::Expr::Unary(u) = super::strip(&b.left) else { unreachable!() };
        (&*u.arg, n)
    } else if let Some((_, n)) = pick(&b.right, &b.left) {
        let ast::Expr::Unary(u) = super::strip(&b.right) else { unreachable!() };
        (&*u.arg, n)
    } else {
        return None;
    };
    Some((arg, name, negate))
}
