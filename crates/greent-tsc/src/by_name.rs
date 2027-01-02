//! Methods of the language that JavaScript calls by a computed name, or
//! through a variable: `console[level](x)`, `Math[f](x)`, and
//! `const slice = Array.prototype.slice; slice.call(x)`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use swc_common::{EqIgnoreSpan, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{commonjs::settle, records::{arg, ident, text}};

/// `X.prototype.name` of a class that the language has.
fn borrowed(e: &ast::Expr) -> bool {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(_), .. }) = super::strip(e) else { return false };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**obj else { return false };
    &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(c) if matches!(&*c.sym, "Object" | "Array" | "String"))
}

/// The variables that hold such a method, with how often each name is there,
/// and how often it is only the object of `.call` or `.apply`.
#[derive(Default)]
struct Aliases {
    of: HashMap<String, ast::Expr>,
    all: HashMap<String, usize>,
    calls: HashMap<String, usize>,
}

fn called(c: &ast::CallExpr) -> Option<&ast::Ident> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match &**f {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&*p.sym, "call" | "apply") => obj.as_ident(),
        _ => None,
    }
}

impl Visit for Aliases {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            if borrowed(init) {
                self.of.insert(i.id.sym.to_string(), super::strip(init).clone());
            }
        }
        d.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        *self.all.entry(i.sym.to_string()).or_default() += 1;
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let Some(i) = called(c) {
            *self.calls.entry(i.sym.to_string()).or_default() += 1;
        }
        c.visit_children_with(self);
    }
}

struct Inline(HashMap<String, ast::Expr>);

impl VisitMut for Inline {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let Some(of) = called(c).and_then(|i| self.0.get(&*i.sym)).cloned() else { return };
        if let ast::Callee::Expr(f) = &mut c.callee {
            if let ast::Expr::Member(m) = &mut **f {
                *m.obj = of;
            }
        }
    }
    fn visit_mut_var_declarators(&mut self, ds: &mut Vec<ast::VarDeclarator>) {
        ds.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if self.0.contains_key(&*i.id.sym)));
        ds.visit_mut_children_with(self);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        stmts.retain(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.is_empty()));
    }
}

/// The strings of the program.
#[derive(Default)]
struct Texts(BTreeSet<String>);

impl Visit for Texts {
    fn visit_str(&mut self, s: &ast::Str) {
        self.0.insert(s.value.to_string_lossy().into_owned());
    }
    fn visit_prop_name(&mut self, n: &ast::PropName) {
        if let ast::PropName::Ident(i) = n {
            self.0.insert(i.sym.to_string());
        }
        n.visit_children_with(self);
    }
}

thread_local! {
    /// Whether methods are not looked up, and whether some were.
    static METHODS: (std::cell::Cell<bool>, std::cell::Cell<bool>) = const { (std::cell::Cell::new(false), std::cell::Cell::new(false)) };
}

/// Sets whether TypeScript goes without the look-up of methods by name. Gives
/// whether there was one since the last call.
pub(super) fn without_methods(without: bool) -> bool {
    METHODS.with(|m| {
        m.0.set(without);
        m.1.replace(false)
    })
}

/// Whether TypeScript goes without what such a look-up needs.
pub(super) fn goes_without() -> bool {
    METHODS.with(|m| m.0.get())
}

/// Notes that there is something of that kind: without it, the program may
/// compile where it does not now.
pub(super) fn note_methods() {
    METHODS.with(|m| m.1.set(true));
}

/// Whether the library's `__methodNamed` is needed in TypeScript.
pub(super) fn finds_methods(body: &[ast::ModuleItem]) -> bool {
    METHODS.with(|m| {
        let finds = !m.0.get() && reads_any(body);
        m.1.set(m.1.get() || finds);
        finds
    })
}

/// Whether TypeScript reads `x[k]` of an `x: any`, with a key that is only
/// known as it runs: `(this as any)["on" + name]`.
fn reads_any(body: &[ast::ModuleItem]) -> bool {
    fn is_any(t: &ast::TsType) -> bool {
        matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword)
    }
    #[derive(Default)]
    struct Reads {
        /// The names that are declared as `any`, and those whose elements
        /// are read.
        any: HashSet<String>,
        of: HashSet<String>,
        found: bool,
    }
    impl Visit for Reads {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            if i.type_ann.as_ref().is_some_and(|t| is_any(&t.type_ann)) {
                self.any.insert(i.id.sym.to_string());
            }
        }
        // `name in x`
        fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
            b.visit_children_with(self);
            if let (ast::BinaryOp::In, false, ast::Expr::Ident(i)) = (b.op, matches!(super::strip(&b.left), ast::Expr::Lit(_)), super::strip(&b.right)) {
                self.of.insert(i.sym.to_string());
            }
        }
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            m.visit_children_with(self);
            let ast::MemberProp::Computed(k) = &m.prop else { return };
            if matches!(super::strip(&k.expr), ast::Expr::Lit(_) | ast::Expr::Unary(_)) {
                return;
            }
            match super::strip(&m.obj) {
                ast::Expr::TsAs(a) => self.found |= is_any(&a.type_ann),
                ast::Expr::Ident(i) => drop(self.of.insert(i.sym.to_string())),
                _ => {}
            }
        }
    }
    let mut r = Reads::default();
    body.iter().for_each(|i| i.visit_with(&mut r));
    r.found || !r.any.is_disjoint(&r.of)
}

const MATH: [&str; 35] = [
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "cbrt", "ceil", "clz32", "cos", "cosh", "exp", "expm1", "floor", "fround", "hypot", "imul", "log", "log10", "log1p", "log2",
    "max", "min", "pow", "random", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh", "trunc",
];
/// The functions of `Object` that take one value.
const OF_ONE: [&str; 11] = [
    "entries", "freeze", "getOwnPropertyNames", "getPrototypeOf", "isExtensible", "isFrozen", "isSealed", "keys", "preventExtensions", "seal", "values",
];
const CONSOLE: [&str; 5] = ["log", "info", "debug", "error", "warn"];

struct Computed<'n> {
    texts: BTreeSet<String>,
    own: &'n HashSet<String>,
}

fn any(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    let kind = ast::TsKeywordTypeKind::TsAnyKeyword;
    Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })) }))
}

impl VisitMut for Computed<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(key), .. }) = &**f else { return };
        let ast::Expr::Ident(of) = &**obj else { return };
        if self.own.contains(&*of.sym) || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        let names: &[&str] = match &*of.sym {
            "console" => &CONSOLE,
            "Math" => &MATH,
            "Object" => &OF_ONE,
            _ => return,
        };
        let names: Vec<&str> = names.iter().copied().filter(|n| self.texts.contains(*n) || (1..n.len()).any(|i| self.texts.contains(&n[..i]) && self.texts.contains(&n[i..]))).collect();
        if names.is_empty() {
            return;
        }
        // `((k, a0) => k === "log" ? console.log(a0) : (void 0)())(key, x)`
        let span = c.span;
        let params: Vec<String> = std::iter::once("%k".to_string()).chain((0..c.args.len()).map(|i| format!("%k{i}"))).collect();
        let call = |f: ast::Expr, most: usize| ast::Expr::Call(ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(f)),
            args: params[1..].iter().take(most).map(|p| arg(ident(p, span))).collect(),
            ..Default::default()
        });
        let zero = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None })));
        let mut body = call(ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Void, arg: zero }), 0);
        for n in names.iter().rev() {
            let f = ast::MemberExpr { span, obj: obj.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new((*n).into(), span)) };
            let most = match *n {
                _ if &*of.sym == "console" => usize::MAX,
                "max" | "min" | "hypot" => usize::MAX,
                "atan2" | "pow" | "imul" => 2,
                "random" => 0,
                _ => 1,
            };
            let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(ident("%k", span)), right: Box::new(text(n, span)) };
            body = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(ast::Expr::Bin(test)), cons: Box::new(call(ast::Expr::Member(f), most)), alt: Box::new(body) });
        }
        let params = params.iter().map(|p| ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(p.as_str().into(), span), type_ann: any(span) })).collect();
        let f = ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() };
        let mut args = vec![arg((*key.expr).clone())];
        args.append(&mut c.args);
        let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) })));
        *e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
    }
}

/// The methods of the prototypes, and the static ones.
pub(super) fn methods(class: &str, on_prototype: bool) -> &'static [&'static str] {
    match (class, on_prototype) {
        ("Array", true) => &[
            "at", "concat", "copyWithin", "entries", "every", "fill", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap", "forEach", "includes", "indexOf", "join", "keys",
            "lastIndexOf", "map", "pop", "push", "reduce", "reduceRight", "reverse", "shift", "slice", "some", "sort", "splice", "toReversed", "toSorted", "toSpliced", "toString", "unshift", "values", "with",
        ],
        ("String", true) => &[
            "at", "charAt", "charCodeAt", "codePointAt", "concat", "endsWith", "includes", "indexOf", "lastIndexOf", "localeCompare", "match", "matchAll", "normalize", "padEnd", "padStart", "repeat",
            "replace", "replaceAll", "search", "slice", "split", "startsWith", "substr", "substring", "toLowerCase", "toString", "toUpperCase", "trim", "trimEnd", "trimStart", "valueOf",
        ],
        ("Date", true) => &["getTime", "getTimezoneOffset", "toISOString", "toJSON", "toString", "valueOf"],
        ("Object", true) => &["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toString", "valueOf"],
        ("Function", true) => &["apply", "bind", "call", "toString"],
        ("Object", false) => &[
            "assign", "create", "defineProperties", "defineProperty", "entries", "freeze", "fromEntries", "getOwnPropertyDescriptor", "getOwnPropertyDescriptors", "getOwnPropertyNames",
            "getOwnPropertySymbols", "getPrototypeOf", "groupBy", "hasOwn", "is", "isExtensible", "isFrozen", "isSealed", "keys", "preventExtensions", "seal", "setPrototypeOf", "values",
        ],
        ("Array", false) => &["from", "isArray", "of"],
        ("ArrayBuffer", false) => &["isView"],
        ("Symbol" | "Boolean", true) => &["toString", "valueOf"],
        ("Number", true) => &["toExponential", "toFixed", "toLocaleString", "toPrecision", "toString", "valueOf"],
        ("RegExp", true) => &["exec", "test", "toString"],
        ("Number", false) => &["isFinite", "isInteger", "isNaN", "isSafeInteger", "parseFloat", "parseInt"],
        ("String", false) => &["fromCharCode", "fromCodePoint", "raw"],
        ("Date", false) => &["UTC", "now", "parse"],
        ("Promise", false) => &["all", "allSettled", "any", "race", "reject", "resolve"],
        ("Math", false) => &MATH,
        ("Symbol", false) => &["for", "iterator", "asyncIterator", "keyFor", "toPrimitive", "toStringTag"],
        ("Reflect", false) => &["apply", "construct", "defineProperty", "get", "getPrototypeOf", "has", "ownKeys", "set"],
        _ => &[],
    }
}

/// Whether the language gives texts, numbers or booleans a member `name`, also
/// one that is not supported.
pub(super) fn of_primitive(name: &str) -> bool {
    const MORE: [&str; 17] = [
        "anchor", "big", "blink", "bold", "fixed", "fontcolor", "fontsize", "italics", "link", "small", "strike", "sub", "sup", "isWellFormed", "toWellFormed", "hasOwnProperty", "propertyIsEnumerable",
    ];
    has_method(name) || MORE.contains(&name) || name == "isPrototypeOf" || name.starts_with("__")
}

/// `a.b.c` as it is written.
pub(super) fn shown(e: &ast::Expr) -> Option<String> {
    match super::strip(e) {
        ast::Expr::Ident(i) => Some(i.sym.split(['%', '$']).next().filter(|n| !n.is_empty())?.to_string()),
        ast::Expr::This(_) => Some("this".into()),
        ast::Expr::Member(m) => match &m.prop {
            ast::MemberProp::Ident(p) => Some(format!("{}.{}", shown(&m.obj)?, p.sym)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether some value of the language has a property of this name.
pub(super) fn has_method(name: &str) -> bool {
    const MORE: [&str; 9] = ["length", "constructor", "description", "toFixed", "toPrecision", "toExponential", "toLocaleString", "trimLeft", "trimRight"];
    MORE.contains(&name) || ["Array", "String", "Date", "Object", "Function"].iter().any(|c| methods(c, true).contains(&name)) || name.starts_with("toLocale")
}

/// The arguments of `new Date(...)` and `Date.UTC(...)` as numbers, if there
/// is more than one, and as something that `Date` knows otherwise.
fn of_date(e: &mut ast::Expr) {
    let (args, alone) = match e {
        ast::Expr::New(n) if matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Date") => match &mut n.args {
            Some(a) => (a, true),
            None => return,
        },
        ast::Expr::Call(c) if super::is_member(&c.callee, "Date", "UTC") => (&mut c.args, false),
        _ => return,
    };
    if args.iter().any(|a| a.spread.is_some()) {
        return;
    }
    let one = alone && args.len() == 1;
    for a in args {
        let span = a.expr.span();
        let x = std::mem::replace(&mut a.expr, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
        a.expr = match &*x {
            ast::Expr::Lit(ast::Lit::Num(_)) => x,
            ast::Expr::Lit(ast::Lit::Str(_)) if one => x,
            _ if one => Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident("__dateFrom", span))), args: vec![arg(*x)], ..Default::default() })),
            _ => Box::new(ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Plus, arg: x })),
        };
    }
}

/// `Symbol.iterator`, also as the name that `symbols.rs` gives it.
fn is_iterator(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Lit(ast::Lit::Str(s)) => s.value == *"@iterator",
        e => member_of(e) == Some(("Symbol", "iterator", false)),
    }
}

/// `x` in `x[Symbol.iterator]`
fn iterator_of(m: &ast::MemberExpr) -> Option<&ast::Expr> {
    let is = match &m.prop {
        ast::MemberProp::Computed(k) => is_iterator(&k.expr),
        ast::MemberProp::Ident(p) => &*p.sym == "@iterator",
        _ => false,
    };
    // `C.prototype[Symbol.iterator]` is a method of the class.
    let of_class = matches!(super::strip(&m.obj), ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(c) if !matches!(&*c.sym, "Array" | "String")));
    (is && !of_class).then_some(&*m.obj)
}

/// Whether a file of TypeScript looks for `Symbol.iterator` in something,
/// which may be an array or a string behind an `any`, or keeps that name in a
/// variable.
pub(super) fn asks_iterators(body: &[ast::ModuleItem]) -> bool {
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            self.0 |= iterator_of(m).is_some();
            m.visit_children_with(self);
        }
        fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
            self.0 |= b.op == ast::BinaryOp::In && is_iterator(&b.left);
            b.visit_children_with(self);
        }
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            self.0 |= d.init.as_deref().is_some_and(names_iterator);
            d.visit_children_with(self);
        }
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            self.0 |= r.arg.as_deref().is_some_and(names_iterator);
            r.visit_children_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= c.args.iter().any(|a| names_iterator(&a.expr));
            c.visit_children_with(self);
        }
    }
    fn names_iterator(e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Cond(c) => names_iterator(&c.cons) || names_iterator(&c.alt),
            ast::Expr::Bin(b) => names_iterator(&b.left) || names_iterator(&b.right),
            e => is_iterator(e),
        }
    }
    let mut asks = Asks(false);
    body.iter().for_each(|i| i.visit_with(&mut asks));
    asks.0
}

/// Whether `e` can be written twice.
fn repeats(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Array(a) => a.elems.is_empty(),
        ast::Expr::Lit(ast::Lit::Str(_)) => true,
        e => super::untyped::plain(e),
    }
}

/// `own`, which is `x[Symbol.iterator]`, or the one of an array or string.
fn iterator(x: ast::Expr, own: ast::Expr, span: Span) -> ast::Expr {
    let of_list = super::this::call("__listIterator", vec![x], span);
    let either = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: Box::new(of_list), right: Box::new(own) });
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(either) })
}

/// `Function("return this")()`
/// The arguments of `new Function(a, text)` and `Function(a, text)`.
pub(super) fn made_function(e: &ast::Expr) -> Option<&[ast::ExprOrSpread]> {
    let is = |f: &ast::Expr| matches!(f, ast::Expr::Ident(i) if &*i.sym == "Function");
    let args = match super::strip(e) {
        ast::Expr::New(n) if is(&n.callee) => n.args.as_deref().unwrap_or_default(),
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if is(f) => args,
        _ => return None,
    };
    args.iter().all(|a| a.spread.is_none()).then_some(args)
}

pub(super) fn all_globals(e: &ast::Expr) -> bool {
    let ast::Expr::Call(c) = super::strip(e) else { return false };
    let ast::Callee::Expr(f) = &c.callee else { return false };
    let (f, args) = match super::strip(f) {
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) => (f, &args[..]),
        ast::Expr::New(n) => (&n.callee, n.args.as_deref().unwrap_or_default()),
        _ => return false,
    };
    c.args.is_empty()
        && matches!(super::strip(f), ast::Expr::Ident(i) if &*i.sym == "Function")
        && matches!(args, [a] if matches!(super::strip(&a.expr), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.to_string_lossy().trim_end_matches(';') == "return this"))
}

/// `X.prototype.name` or `X.name`: the class, the name, and whether it is the
/// first of these.
fn member_of(e: &ast::Expr) -> Option<(&str, &str, bool)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(name), .. }) = super::strip(e) else { return None };
    match &**obj {
        ast::Expr::Ident(c) => Some((&c.sym, &name.sym, false)),
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident().map(|c| (&*c.sym, &*name.sym, true)),
        _ => None,
    }
}

/// Methods of the language that a program looks for before it uses them, as in
/// `Array.prototype.some ? Array.prototype.some : function ...`, and methods
/// of prototypes as values.
struct Looked<'n> {
    own: &'n HashSet<String>,
    /// The functions that are needed for the values, by their names.
    made: BTreeMap<String, (String, String)>,
}

/// What the language and every engine have.
const FUNCTIONS: &str = "Symbol Promise Map Set WeakMap WeakSet Array Object String Number Boolean Function Date RegExp Error TypeError Uint8Array Int32Array Float64Array ArrayBuffer Proxy BigInt parseInt parseFloat isNaN setTimeout clearTimeout setInterval queueMicrotask structuredClone URL";
const OBJECTS: &str = "JSON Math Reflect console process globalThis Intl";

/// What `Reflect` has.
const REFLECT: [&str; 14] = [
    "apply", "construct", "defineProperty", "deleteProperty", "get", "getOwnPropertyDescriptor", "getPrototypeOf", "has", "isExtensible", "ownKeys", "preventExtensions", "set", "setPrototypeOf", "toString",
];

/// What `Symbol` has.
const SYMBOL: [&str; 21] = [
    "asyncDispose", "asyncIterator", "dispose", "for", "hasInstance", "isConcatSpreadable", "iterator", "keyFor", "length", "match", "matchAll", "name", "prototype", "replace", "search", "species",
    "split", "toPrimitive", "toString", "toStringTag", "unscopables",
];

impl Looked<'_> {
    /// Whether `e` is something that `Symbol` or `Reflect` does not have.
    fn lacks(&self, e: &ast::Expr) -> bool {
        match member_of(e) {
            Some(("Symbol", n, false)) => !SYMBOL.contains(&n) && !self.own.contains("Symbol"),
            Some(("Reflect", n, false)) => !REFLECT.contains(&n) && !self.own.contains("Reflect"),
            _ => false,
        }
    }
    /// `typeof Symbol !== "undefined"`, in either order.
    fn known_type(&self, b: &ast::BinExpr) -> Option<bool> {
        let same = match b.op {
            ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => true,
            ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => false,
            _ => return None,
        };
        let (of, text) = match (super::strip(&b.left), super::strip(&b.right)) {
            (ast::Expr::Unary(u), ast::Expr::Lit(ast::Lit::Str(s))) | (ast::Expr::Lit(ast::Lit::Str(s)), ast::Expr::Unary(u)) if u.op == ast::UnaryOp::TypeOf => (super::strip(&u.arg), s),
            _ => return None,
        };
        let is = match of {
            ast::Expr::Ident(i) if self.own.contains(&*i.sym) => return None,
            ast::Expr::Ident(i) if FUNCTIONS.split(' ').any(|n| *n == *i.sym) => "function",
            ast::Expr::Ident(i) if OBJECTS.split(' ').any(|n| *n == *i.sym) => "object",
            e if self.is_there(e) && !matches!(member_of(e), Some(("Symbol", n, _)) if !matches!(n, "for" | "keyFor")) => "function",
            _ => return None,
        };
        Some((text.value == *is) == same)
    }
    /// `x` in `Object(x)`.
    fn made_object<'e>(&self, e: &'e ast::Expr) -> Option<&'e ast::Expr> {
        let ast::Expr::Call(c) = super::strip(e) else { return None };
        match (&c.callee, &c.args[..]) {
            (ast::Callee::Expr(f), [x]) if x.spread.is_none() && !self.own.contains("Object") => matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "Object").then_some(&*x.expr),
            _ => None,
        }
    }
    /// `x` and `name` in `x.name === Object.prototype.name`.
    fn inherits(&self, l: &ast::Expr, r: &ast::Expr) -> Option<(ast::Expr, String)> {
        let (x, of) = if matches!(member_of(r), Some(("Object", _, true))) { (l, r) } else { (r, l) };
        let Some(("Object", name @ ("toString" | "valueOf"), true)) = member_of(of) else { return None };
        match super::strip(x) {
            ast::Expr::Member(m) if member_of(x).is_none_or(|m| !m.2) && !self.own.contains("Object") && matches!(&m.prop, ast::MemberProp::Ident(p) if *p.sym == *name) => Some(((*m.obj).clone(), name.to_string())),
            _ => None,
        }
    }
    fn is_there(&self, e: &ast::Expr) -> bool {
        member_of(e).is_some_and(|(class, name, on)| !self.own.contains(class) && (methods(class, on).contains(&name) || on && super::modules::methods_of(class).contains(&name)))
    }
}

/// `typeof x === "string"`
pub(super) fn type_is(x: ast::Expr, name: &str) -> ast::Expr {
    let span = Span::default();
    let kind = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: Box::new(x) });
    ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(kind), right: Box::new(text(name, span)) })
}

/// `__kind(x) === 6`
pub(super) fn kind_is(x: ast::Expr, kind: f64) -> ast::Expr {
    let span = Span::default();
    let right = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: kind, raw: None })));
    ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(super::this::call("__kind", vec![x], span)), right })
}

/// What `e` is, if it only has `true` and `false` in it.
pub(super) fn constant(e: &ast::Expr) -> Option<bool> {
    match super::strip(e) {
        ast::Expr::Lit(ast::Lit::Bool(b)) => Some(b.value),
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => constant(&u.arg).map(|v| !v),
        ast::Expr::Bin(b) => match (b.op, constant(&b.left), constant(&b.right)) {
            (ast::BinaryOp::LogicalAnd, Some(a), Some(b)) => Some(a && b),
            (ast::BinaryOp::LogicalAnd, Some(false), _) => Some(false),
            (ast::BinaryOp::LogicalOr, Some(a), Some(b)) => Some(a || b),
            (ast::BinaryOp::LogicalOr, Some(true), _) => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `var` or a function is declared in `s`, which is there outside too.
struct Declares(bool);

impl Visit for Declares {
    fn visit_var_decl(&mut self, d: &ast::VarDecl) {
        self.0 |= d.kind == ast::VarDeclKind::Var;
    }
    fn visit_fn_decl(&mut self, _: &ast::FnDecl) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
}

impl VisitMut for Looked<'_> {
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        // `const { slice } = Array.prototype`
        let mut all = Vec::new();
        for d in std::mem::take(&mut v.decls) {
            let of = |x: &str| methods(x, true).is_empty() || self.own.contains(x);
            let known = d.init.as_deref().is_some_and(|e| matches!(e, ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(c), ast::MemberProp::Ident(p)) if &*p.sym == "prototype" && !of(&c.sym))));
            let parts = match (&d.name, &d.init) {
                (ast::Pat::Object(o), Some(from)) if known => {
                    let part = |p: &ast::ObjectPatProp| {
                        let (key, name) = match p {
                            ast::ObjectPatProp::Assign(a) if a.value.is_none() => (a.key.id.sym.to_string(), ast::Pat::Ident(a.key.clone())),
                            ast::ObjectPatProp::KeyValue(kv) if kv.value.is_ident() => (super::objects::prop_name(&kv.key)?, (*kv.value).clone()),
                            _ => return None,
                        };
                        let prop = ast::MemberProp::Ident(ast::IdentName::new(key.into(), d.span));
                        let value = ast::Expr::Member(ast::MemberExpr { span: d.span, obj: from.clone(), prop });
                        Some(ast::VarDeclarator { span: d.span, name, init: Some(Box::new(value)), definite: false })
                    };
                    o.props.iter().map(part).collect::<Option<Vec<_>>>()
                }
                _ => None,
            };
            match parts {
                Some(parts) => all.extend(parts),
                None => all.push(d),
            }
        }
        v.decls = all;
        v.visit_mut_children_with(self);
    }
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        // `typeof Symbol !== "undefined" && (f.x = 1)`
        while let ast::Stmt::Expr(e) = s {
            let ast::Expr::Bin(b) = super::strip(&e.expr) else { return };
            match (b.op, constant(&b.left)) {
                (ast::BinaryOp::LogicalAnd, Some(true)) => e.expr = Box::new(super::strip(&b.right).clone()),
                (ast::BinaryOp::LogicalAnd, Some(false)) => *s = ast::Stmt::Empty(ast::EmptyStmt { span: e.span }),
                _ => return,
            }
        }
        let ast::Stmt::If(i) = s else { return };
        let mut declares = Declares(false);
        i.visit_with(&mut declares);
        // `if (!Array.prototype.includes) ...` is for other engines.
        if i.alt.is_none() && constant(&i.test) == Some(false) && !declares.0 {
            *s = ast::Stmt::Empty(ast::EmptyStmt { span: i.span });
        }
    }
    // The left side is no value.
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) if member_of(&ast::Expr::Member(m.clone())).is_some() => {}
            t => t.visit_mut_children_with(self),
        }
    }
    fn visit_mut_if_stmt(&mut self, i: &mut ast::IfStmt) {
        settle(&mut i.test, &|e| self.is_there(e));
        i.visit_mut_children_with(self);
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        // `Array.prototype.concat(x)` is called on an empty array.
        if let (ast::Callee::Expr(f), false) = (&mut c.callee, self.own.contains("Array")) {
            if let ast::Expr::Member(m) = &mut **f {
                if !matches!(&m.prop, ast::MemberProp::Ident(p) if super::builtin_protos::of_all(&p.sym)) && matches!(&*m.obj, ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(c) if &*c.sym == "Array")) {
                    *m.obj = ast::Expr::Array(ast::ArrayLit { span: m.obj.span(), elems: Vec::new() });
                }
            }
        }
        // `X.prototype.f.call(x)` and `X.f(x)` are no values.
        match &mut c.callee {
            ast::Callee::Expr(f) if self.lacks(f) => **f = super::this::call("__notThere", vec![text("this", f.span())], f.span()),
            ast::Callee::Expr(f) if member_of(f).is_some() => {}
            ast::Callee::Expr(f) => match &mut **f {
                ast::Expr::Member(m) if member_of(&m.obj).is_some_and(|m| m.2) && matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "call" | "apply")) => {}
                f => f.visit_mut_with(self),
            },
            _ => {}
        }
        c.args.visit_mut_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if all_globals(e) && !self.own.contains("Function") {
            *e = ident("globalThis", e.span());
            return;
        }
        // `x[Symbol.iterator]()`
        if let ast::Expr::Call(c) = e {
            if let (ast::Callee::Expr(f), []) = (&mut c.callee, &c.args[..]) {
                if let ast::Expr::Member(m) = &mut **f {
                    if iterator_of(m).is_some_and(repeats) {
                        m.obj.visit_mut_with(self);
                        *e = super::this::call("__iterateOnce", vec![(*m.obj).clone()], c.span);
                        return;
                    }
                }
            }
        }
        if let Some(args) = made_function(e).filter(|_| !self.own.contains("Function")) {
            let args = args.iter().map(|a| (*a.expr).clone()).collect();
            *e = super::this::call("__noFunction", args, e.span());
        }
        if let ast::Expr::New(n) = e {
            if let ast::Expr::Ident(c) = &*n.callee {
                if matches!(&*c.sym, "String" | "Number" | "Boolean") && !self.own.contains(&*c.sym) {
                    let args = std::iter::once(text(&c.sym, n.span)).chain(n.args.iter().flatten().map(|a| (*a.expr).clone())).take(2).collect();
                    *e = super::this::call("__noWrapper", args, n.span);
                }
            }
        }
        if !self.own.contains("Date") {
            of_date(e);
            // A text of now, whatever its arguments are.
            if let ast::Expr::Call(c) = e {
                if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "Date")) {
                    let now = ast::Expr::New(ast::NewExpr { span: c.span, callee: Box::new(ident("Date", c.span)), args: Some(Vec::new()), ..Default::default() });
                    let of = ast::MemberExpr { span: c.span, obj: Box::new(now), prop: ast::MemberProp::Ident(ast::IdentName::new("toString".into(), c.span)) };
                    c.callee = ast::Callee::Expr(Box::new(ast::Expr::Member(of)));
                    c.args.clear();
                }
            }
        }
        let span = e.span();
        // `Function.prototype.call.call(f, ...)` is `f.call(...)`, and so for
        // `apply` and `bind`.
        if let ast::Expr::Call(c) = &mut *e {
            let of = |m: &ast::MemberExpr| {
                let Some(("Function", name @ ("call" | "apply" | "bind"), true)) = member_of(&m.obj) else { return None };
                matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "call").then(|| name.to_string())
            };
            let name = match &c.callee {
                ast::Callee::Expr(f) => f.as_member().and_then(of),
                _ => None,
            };
            if let Some(name) = name.filter(|_| !self.own.contains("Function") && c.args.first().is_some_and(|a| a.spread.is_none())) {
                let f = c.args.remove(0).expr;
                let obj = Box::new(ast::Expr::Paren(ast::ParenExpr { span: f.span(), expr: f }));
                c.callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })));
            }
        }
        // `Function.prototype.toString.call(f)`
        if let ast::Expr::Call(c) = &*e {
            if let (ast::Callee::Expr(f), [ast::ExprOrSpread { spread: None, expr: x }]) = (&c.callee, &c.args[..]) {
                let of = |m: &ast::MemberExpr| matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "call") && member_of(&m.obj) == Some(("Function", "toString", true));
                if matches!(&**f, ast::Expr::Member(m) if of(m)) && !self.own.contains("Function") {
                    let mut x = (**x).clone();
                    x.visit_mut_with(self);
                    *e = super::this::call("__sourceOf", vec![x], span);
                    return;
                }
            }
        }
        let there = |e: &ast::Expr| self.is_there(e);
        // `Symbol.observable`, which only some libraries add.
        if self.lacks(e) {
            *e = ident("undefined", span);
            return;
        }
        match e {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd) => settle(&mut b.left, &there),
            ast::Expr::Cond(c) => settle(&mut c.test, &there),
            ast::Expr::Bin(b) if self.known_type(b).is_some() => {
                *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: self.known_type(b).expect("it was there") }));
                return;
            }
            // Every value has these.
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && matches!(&*u.arg, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "toString" | "valueOf" | "hasOwnProperty")) && matches!(&*m.obj, ast::Expr::Ident(i) if !matches!(&*i.sym, "Object" | "Number" | "String"))) => {
                let ast::Expr::Member(m) = &*u.arg else { unreachable!("just checked") };
                *e = super::this::call("__typeofCommon", vec![(*m.obj).clone(), (*u.arg).clone()], span);
                return;
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && there(&u.arg) => {
                let symbol = matches!(member_of(&u.arg), Some(("Symbol", name, false)) if !matches!(name, "for" | "keyFor"));
                *e = text(if symbol { "symbol" } else { "function" }, span);
                return;
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => settle(&mut u.arg, &there),
            // `x[Symbol.iterator]`, which arrays and strings have too.
            ast::Expr::OptChain(ast::OptChainExpr { base, .. }) if matches!(&**base, ast::OptChainBase::Member(m) if iterator_of(m).is_some_and(super::untyped::plain)) => {
                let ast::OptChainBase::Member(m) = &**base else { unreachable!("just checked") };
                let none = ast::BinExpr { span, op: ast::BinaryOp::EqEq, left: m.obj.clone(), right: Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span }))) };
                let own = iterator((*m.obj).clone(), ast::Expr::Member(m.clone()), span);
                let c = ast::CondExpr { span, test: Box::new(ast::Expr::Bin(none)), cons: Box::new(ident("undefined", span)), alt: Box::new(own) };
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Cond(c)) });
                return;
            }
            ast::Expr::Member(m) if iterator_of(m).is_some_and(repeats) => {
                let x = (*m.obj).clone();
                *e = iterator(x, std::mem::replace(e, ident("undefined", span)), span);
                return;
            }
            // `Symbol.iterator in x` and `Symbol.iterator in Object(x)`
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::In && is_iterator(&b.left) && repeats(self.made_object(&b.right).unwrap_or(&b.right)) => {
                let made = self.made_object(&b.right).cloned();
                let any = made.is_some();
                let x = made.unwrap_or_else(|| (*b.right).clone());
                let key = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: b.left.clone() });
                let own = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x.clone()), prop: key });
                let is = |op, l: ast::Expr, r: ast::Expr| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(l), right: Box::new(r) });
                let null = || ast::Expr::Lit(ast::Lit::Null(ast::Null { span }));
                let has = is(ast::BinaryOp::NotEq, iterator(x.clone(), own, span), null());
                let has = if any { is(ast::BinaryOp::LogicalAnd, is(ast::BinaryOp::NotEq, x, null()), has) } else { has };
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(has) });
                return;
            }
            // `x.toString === Object.prototype.toString`
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq | ast::BinaryOp::EqEq | ast::BinaryOp::NotEq) && self.inherits(&b.left, &b.right).is_some() => {
                let (x, name) = self.inherits(&b.left, &b.right).expect("it was there");
                let test = super::this::call("__inheritsPlain", vec![x, text(&name, span)], span);
                let not = matches!(b.op, ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq);
                *e = if not { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(test) }) } else { test };
            }
            // `Object(x) === x`
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq) && [(&b.left, &b.right), (&b.right, &b.left)].iter().any(|(o, x)| self.made_object(o).is_some_and(|o| o.is_ident() && o.eq_ignore_span(x))) => {
                let x = if self.made_object(&b.left).is_some() { b.right.clone() } else { b.left.clone() };
                let test = super::this::call("__isObject", vec![*x], span);
                let not = b.op == ast::BinaryOp::NotEqEq;
                *e = if not { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(test) }) } else { test };
                return;
            }
            ast::Expr::Call(_) if self.made_object(e).is_some() => {
                let mut x = self.made_object(e).expect("it was there").clone();
                x.visit_mut_with(self);
                *e = super::this::call("__asObject", vec![x], span);
                return;
            }
            // `null != Object.isFrozen`
            ast::Expr::Bin(b) => {
                let nothing = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Null(_))) || matches!(super::strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined") || matches!(super::strip(e), ast::Expr::Unary(u) if u.op == ast::UnaryOp::Void);
                let value = match b.op {
                    ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => false,
                    ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => true,
                    _ => return e.visit_mut_children_with(self),
                };
                if nothing(&b.left) && there(&b.right) || nothing(&b.right) && there(&b.left) {
                    *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value }));
                    return;
                }
            }
            ast::Expr::Member(_) if there(e) => {
                if let Some((class, name, true)) = member_of(e) {
                    let f = super::builtin_protos::function(class, name);
                    self.made.insert(f.clone(), (class.to_string(), name.to_string()));
                    *e = ident(&f, span);
                }
                return;
            }
            _ => {}
        }
        e.visit_mut_children_with(self);
    }
}

pub(super) fn looked(module: &mut ast::Module) {
    let own = super::undeclared::declared_in(module);
    let mut looked = Looked { own: &own, made: BTreeMap::new() };
    module.visit_mut_with(&mut looked);
    let span = Span::default();
    let on = |of: ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
    let this = || ast::Expr::This(ast::ThisExpr { span });
    let call = |f: ast::Expr, args| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
    for (id, (class, name)) in looked.made.into_iter().rev() {
        let id = ast::Ident::new_no_ctxt(id.as_str().into(), span);
        let a = ast::Ident::new_no_ctxt("a".into(), span);
        let (param, value) = if class == "Object" && name != "valueOf" {
            let f = on(on(ident("Object", span), "prototype"), &name);
            let args = std::iter::once(this()).chain((name != "toString").then(|| ident("a", span)));
            (ast::Pat::Ident(a.into()), call(on(f, "call"), args.map(arg).collect()))
        } else {
            let rest = ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(a.into())), type_ann: None };
            let all = ast::ExprOrSpread { spread: Some(span), expr: Box::new(ident("a", span)) };
            // `untyped.rs` knows which of these take any object with a length.
            let value = if class == "Array" {
                let of = on(on(on(ident("Array", span), "prototype"), &name), "apply");
                call(of, vec![arg(this()), arg(ident("a", span))])
            } else {
                call(on(this(), &name), vec![all])
            };
            (ast::Pat::Rest(rest), value)
        };
        let body = vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) })];
        let params = vec![ast::Param { span, decorators: Vec::new(), pat: param }];
        let function = Box::new(ast::Function { span, params, body: Some(ast::FunctionBody { span, stmts: body, ..Default::default() }), ..Default::default() });
        module.body.insert(0, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(ast::FnDecl { ident: id, declare: false, function }))));
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], own: &HashSet<String>) {
    for f in files.iter_mut() {
        let mut aliases = Aliases::default();
        f.visit_with(&mut aliases);
        let Aliases { mut of, all, calls } = aliases;
        // Its declaration is the only other place.
        of.retain(|n, _| all.get(n) == Some(&(calls.get(n).copied().unwrap_or(0) + 1)));
        if !of.is_empty() {
            f.visit_mut_with(&mut Inline(of));
        }
    }
    let mut texts = Texts::default();
    files.iter().for_each(|f| f.visit_with(&mut texts));
    let mut computed = Computed { texts: texts.0, own };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut computed));
}

/// `x instanceof Array`, `Function`, `Object` and the classes of strings and
/// numbers, of which there are no objects here.
struct Instances(HashSet<String>, bool);

impl VisitMut for Instances {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = &*e else { return };
        let ast::Expr::Ident(class) = super::strip(&b.right) else { return };
        if b.op != ast::BinaryOp::InstanceOf || self.0.contains(&*class.sym) {
            return;
        }
        let (x, span) = ((*b.left).clone(), b.span);
        let not = |x| ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: x }));
        let new = match &*class.sym {
            "Array" => {
                // Two parentheses tell `prototypes.rs` that the program did
                // not write `isArray`.
                let paren = |e| ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(e) });
                let x = if self.1 { paren(paren(x)) } else { x };
                let f = ast::MemberExpr { span, obj: Box::new(ident("Array", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("isArray".into(), span)) };
                ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args: vec![arg(x)], ..Default::default() })
            }
            "Function" => {
                let kind = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: Box::new(x) });
                ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(kind), right: Box::new(text("function", span)) })
            }
            "Object" => super::this::call("__isObject", vec![x], span),
            // `wrappers.rs`
            "String" | "Number" | "Boolean" if self.1 => return,
            "String" | "Number" | "Boolean" | "BigInt" | "Symbol" => ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(x), Box::new(not(false))] }),
            _ => return,
        };
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(new) });
    }
}

pub(super) fn instances(module: &mut ast::Module, javascript: bool) {
    let own = super::undeclared::declared_in(module);
    module.visit_mut_with(&mut Instances(own, javascript));
}
