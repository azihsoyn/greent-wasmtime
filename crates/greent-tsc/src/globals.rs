//! What the language gives by name, as values in JavaScript: `const m = Math`,
//! `{ setTimeout }` and `globalThis`. An object with the functions stands for
//! `Math`, `JSON`, `console` and `globalThis`, and an arrow function for the
//! others.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::undeclared;

/// Whether `name` is a function of the language.
pub(super) fn is_function(name: &str) -> bool {
    FUNCTIONS.iter().any(|f| f.0 == name)
}

/// Functions, and their parameters as values.
const FUNCTIONS: [(&str, &str); 21] = [
    ("setTimeout", "f, ms, ...a"),
    ("setInterval", "f, ms, ...a"),
    ("setImmediate", "f, ...a"),
    ("clearTimeout", "t"),
    ("clearInterval", "t"),
    ("clearImmediate", "t"),
    ("queueMicrotask", "f"),
    ("structuredClone", "x"),
    ("parseInt", "x, y"),
    ("parseFloat", "x"),
    ("isNaN", "x"),
    ("isFinite", "x"),
    ("encodeURIComponent", "x"),
    ("decodeURIComponent", "x"),
    ("encodeURI", "x"),
    ("decodeURI", "x"),
    ("escape", "x"),
    ("unescape", "x"),
    ("atob", "x"),
    ("btoa", "x"),
    ("eval", "x"),
];

const MATH: [&str; 34] = [
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "atan2", "cbrt", "ceil", "clz32", "cos", "cosh", "exp", "expm1", "floor", "fround", "hypot", "imul", "log", "log10", "log1p",
    "log2", "max", "min", "pow", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh", "trunc",
];
/// What is written in another way. Of the other functions, there are only
/// those that the program names, also in a string.
const CONSTANTS: &str = "random: () => Math.random(), E: 2.718281828459045, LN10: 2.302585092994046, LN2: 0.6931471805599453, LOG10E: 0.4342944819032518, LOG2E: 1.4426950408889634, \
    PI: 3.141592653589793, SQRT1_2: 0.7071067811865476, SQRT2: 1.4142135623730951";
const CONSOLE: [&str; 5] = ["log", "info", "debug", "warn", "error"];
/// The classes that can be values (`class_values.rs`).
pub(super) const CLASSES: [&str; 19] = ["Symbol", "Proxy", "String", "Number", "Boolean", "Object", "Array", "Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "Map", "Set", "WeakMap", "WeakSet", "Date", "RegExp", "Promise"];

/// The name that JavaScript gives the function in such a variable.
pub(super) fn shown(name: &str) -> String {
    let Some(own) = name.strip_prefix("$$") else { return super::modules::without_numbers(name.into()) };
    match own.split_once('_') {
        Some((of, method)) if STATICS.iter().any(|s| s.0 == of && s.1 == method) => method.into(),
        _ if super::known::is_function(own) => own.into(),
        _ => name.into(),
    }
}

fn value(name: &str) -> String {
    format!("$${name}")
}

fn is_global(name: &str) -> bool {
    matches!(name, "globalThis" | "global")
}

/// The names after dots and in strings, and those of the variables that are
/// stored in `globalThis`, or in any object.
#[derive(Default)]
struct Said {
    names: HashSet<String>,
    stored: HashSet<String>,
    everywhere: HashSet<String>,
    /// Whether `globalThis` is a value, and not only `globalThis.x`.
    value: bool,
}

impl Visit for Said {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let ast::MemberProp::Ident(p) = &m.prop {
            self.names.insert(p.sym.to_string());
            if matches!(&*m.obj, ast::Expr::Ident(o) if is_global(&o.sym)) {
                return;
            }
        }
        m.visit_children_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.value |= matches!(e, ast::Expr::Ident(i) if is_global(&i.sym));
        e.visit_children_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.names.insert(s.value.to_string_lossy().to_string());
    }
    fn visit_object_pat(&mut self, o: &ast::ObjectPat) {
        for p in &o.props {
            match p {
                ast::ObjectPatProp::Assign(p) => self.names.extend([p.key.sym.to_string()]),
                ast::ObjectPatProp::KeyValue(p) => self.names.extend(super::objects::prop_name(&p.key)),
                _ => {}
            }
        }
        o.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            if let ast::MemberProp::Ident(p) = &m.prop {
                self.everywhere.insert(p.sym.to_string());
                if matches!(&*m.obj, ast::Expr::Ident(o) if is_global(&o.sym)) {
                    self.stored.insert(p.sym.to_string());
                }
            }
        }
        a.visit_children_with(self);
    }
}

struct Values<'e> {
    /// What the files of TypeScript declare.
    elsewhere: &'e HashSet<String>,
    declared: HashSet<String>,
    stored: HashSet<String>,
    used: BTreeSet<&'static str>,
    /// Those of `STATICS`.
    statics: BTreeSet<usize>,
}

fn static_name(i: usize) -> String {
    format!("$${}_{}", STATICS[i].0, STATICS[i].1)
}

impl Values<'_> {
    /// The name of the object or function that stands for `name`.
    fn stands(&mut self, name: &str) -> Option<String> {
        if self.declared.contains(name) {
            return None;
        }
        let known = if is_global(name) {
            "globalThis"
        } else {
            let all = ["Math", "JSON", "console", "performance", "Reflect", "Atomics"].into_iter().chain(FUNCTIONS.iter().map(|f| f.0));
            all.into_iter().find(|n| *n == name)?
        };
        self.used.insert(known);
        Some(value(known))
    }

    fn of_global(&mut self, name: &str, span: Span) -> ast::Expr {
        self.used.insert("globalThis");
        let obj = Box::new(ident(&value("globalThis"), span));
        ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })
    }
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

/// `new Buffer(x)` and `Buffer(x)`.
fn new_buffer(of: &ast::Expr, args: Vec<ast::ExprOrSpread>, span: Span) -> ast::Expr {
    let f = ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new("__new".into(), span)) };
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args, ..Default::default() })
}

impl VisitMut for Values<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                if self.stored.contains(&*i.sym) && !self.declared.contains(&*i.sym) && !self.elsewhere.contains(&*i.sym) {
                    *e = self.of_global(&i.sym.clone(), i.span);
                } else if let Some(n) = self.stands(&i.sym) {
                    i.sym = n.into();
                }
                return;
            }
            ast::Expr::Member(m) => {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    let found = STATICS[PLAIN..].iter().position(|s| *s.0 == *o.sym && *s.1 == *p.sym);
                    if let (Some(i), false) = (found, self.declared.contains(&*o.sym)) {
                        self.statics.insert(PLAIN + i);
                        *e = ident(&static_name(PLAIN + i), m.span);
                        return;
                    }
                    if &*o.sym == "console" && !CONSOLE.contains(&&*p.sym) && !self.declared.contains("console") {
                        // What it does not have is `undefined`.
                        let of = self.stands("console").expect("it is one of them");
                        m.obj = Box::new(ident(&of, m.span));
                        return;
                    }
                    let known = is_global(&o.sym) && !self.declared.contains(&*o.sym) && !self.declared.contains(&*p.sym) && !self.stored.contains(&*p.sym);
                    if known && CLASSES.contains(&&*p.sym) {
                        *e = ident(&p.sym, m.span);
                        return;
                    }
                }
                self.visit_mut_member_expr(m);
                return;
            }
            ast::Expr::Call(c) => {
                let spread = c.args.iter().any(|a| a.spread.is_some());
                let function = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if FUNCTIONS.iter().any(|f| *f.0 == *i.sym));
                match &mut c.callee {
                    // `setTimeout(...a)` and `setTimeout.apply(x, a)` need a
                    // function that takes any arguments.
                    ast::Callee::Expr(f) if spread && function(f) => f.visit_mut_with(self),
                    ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if function(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "apply" | "call"))) => {
                        f.as_mut_member().expect("just seen").obj.visit_mut_with(self);
                    }
                    ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if !self.stored.contains(&*i.sym)) => {}
                    // `Math[f](x)` is for `by_name.rs`.
                    ast::Callee::Expr(f) if !spread && matches!(&**f, ast::Expr::Member(m) if m.prop.is_computed() && matches!(&*m.obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Math" | "JSON" | "console"))) => {
                        if let ast::Expr::Member(m) = &mut **f {
                            m.prop.visit_mut_with(self);
                        }
                    }
                    ast::Callee::Expr(f) if f.is_member() => {
                        if let ast::Expr::Member(m) = &mut **f {
                            self.visit_mut_member_expr(m);
                        }
                    }
                    f => f.visit_mut_with(self),
                }
                c.args.visit_mut_with(self);
                if let ast::Callee::Expr(f) = &c.callee {
                    if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "Buffer") && !self.declared.contains("Buffer") {
                        *e = new_buffer(f, std::mem::take(&mut c.args), c.span);
                    }
                }
                return;
            }
            ast::Expr::New(n) if matches!(&*n.callee, ast::Expr::Ident(_)) => {
                n.args.visit_mut_with(self);
                if matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Buffer") && !self.declared.contains("Buffer") {
                    *e = new_buffer(&n.callee, n.args.take().unwrap_or_default(), n.span);
                }
                return;
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && matches!(&*u.arg, ast::Expr::Ident(i) if !self.stored.contains(&*i.sym)) => return,
            _ => {}
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.prop.visit_mut_with(self);
        if let ast::Expr::Ident(o) = &*m.obj {
            if !self.declared.contains(&*o.sym) {
                match &m.prop {
                    ast::MemberProp::Ident(p) if is_global(&o.sym) => {
                        if self.declared.contains(&*p.sym) || !undeclared::of_node(&p.sym) {
                            let (name, span) = (p.sym.clone(), o.span);
                            *m = self.of_global(&name, span).expect_member();
                        }
                        return;
                    }
                    ast::MemberProp::Ident(_) => {
                        // `queueMicrotask.bind(x)`
                        if self.stored.contains(&*o.sym) || is_function(&o.sym) {
                            m.obj.visit_mut_with(self);
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }
        m.obj.visit_mut_with(self);
    }
    /// `{ setTimeout }`
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            let mut e = ast::Expr::Ident(i.clone());
            e.visit_mut_with(self);
            if !matches!(&e, ast::Expr::Ident(n) if n.sym == i.sym) {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(e) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

/// Replaces those values in all files of JavaScript, and gives the text of
/// what stands for them.
/// `elsewhere` has what the other files declare.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], outside: Option<&HashSet<String>>, elsewhere: &HashSet<String>) -> Option<String> {
    aliases(files, outside);
    let mut said = Said::default();
    files.iter().for_each(|f| f.visit_with(&mut said));
    let declared = undeclared::declared(files);
    if said.value && !declared.contains("globalThis") {
        // It can have any other name, such as `root`.
        said.stored.extend(std::mem::take(&mut said.everywhere));
    }
    let mut values = Values { elsewhere, declared, stored: said.stored, used: BTreeSet::new(), statics: BTreeSet::new() };
    values.stored.retain(|n| !undeclared::of_node(n));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut values));
    if values.used.is_empty() && values.statics.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    if values.used.contains("globalThis") {
        for n in ["Math", "JSON", "console", "performance", "Reflect", "Atomics"].into_iter().chain(FUNCTIONS.iter().map(|f| f.0)) {
            if said.names.contains(n) {
                values.used.insert(n);
                members.push(format!("{n}: {}", value(n)));
            }
        }
        members.extend(CLASSES.iter().filter(|n| said.names.contains(**n)).map(|n| format!("{n}: {n}")));
    }
    let mut out = String::new();
    for (name, params) in FUNCTIONS.iter().filter(|f| values.used.contains(f.0)) {
        let call = match *name {
            "setTimeout" | "setInterval" => format!("(__asJob(f), {name}(() => f(...a), ms))"),
            // As a value, which packages only look at.
            "eval" => "__noEval(x)".into(),
            "setImmediate" => format!("(__asJob(f), {name}(() => f(...a)))"),
            _ => format!("{name}({params})"),
        };
        let _ = writeln!(out, "const {} = ({params}) => {call};", value(name));
    }
    for &i in &values.statics {
        let _ = writeln!(out, "const {} = ({}) => {};", static_name(i), STATICS[i].2, STATICS[i].3);
    }
    let of = |of: &str| STATICS.iter().filter(|s| s.0 == of && said.names.contains(s.1)).map(|s| format!("{}: ({}) => {}", s.1, s.2, s.3)).collect::<Vec<_>>().join(", ");
    let given = |of: &str, names: &[&str]| names.iter().filter(|n| said.names.contains(**n)).map(|n| format!("{n}: {of}.{n}")).collect::<Vec<_>>().join(", ");
    for (name, members) in [("Math", format!("{CONSTANTS}, {}", given("Math", &MATH))), ("JSON", given("JSON", &["parse", "stringify"])), ("console", [given("console", &CONSOLE), of("console")].join(", ")), ("performance", "now: () => performance.now()".into()), ("Reflect", of("Reflect")), ("Atomics", of("Atomics"))] {
        if values.used.contains(name) {
            let _ = writeln!(out, "const {} = {{ {members} }};", value(name));
        }
    }
    if values.used.contains("globalThis") {
        let name = value("globalThis");
        let _ = writeln!(out, "const {name} = {{ {} }};\n{name}.globalThis = {name};", members.join(", "));
        if said.names.contains("global") {
            let _ = writeln!(out, "{name}.global = {name};");
        }
    }
    Some(out)
}

/// Whether `s` is one of those that `rewrite` made.
pub(super) fn made_here(s: &ast::Stmt) -> bool {
    let own = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if *i.sym == *value("globalThis"));
    match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().all(|d| matches!(&d.name, ast::Pat::Ident(i) if i.id.sym.starts_with("$$"))),
        ast::Stmt::Expr(e) => matches!(&*e.expr, ast::Expr::Assign(a) if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if own(&m.obj)) && own(&a.right)),
        _ => false,
    }
}

/// Static methods as functions: the class, the name, the parameters and the
/// body. The last ones are not values elsewhere (`untyped.rs`).
const STATICS: [(&str, &str, &str, &str); 89] = [
    ("Object", "keys", "x", "Object.keys(x)"),
    ("Object", "values", "x", "Object.values(x)"),
    ("Object", "entries", "x", "Object.entries(x)"),
    ("Object", "fromEntries", "x", "Object.fromEntries(x)"),
    ("Object", "freeze", "x", "Object.freeze(x)"),
    ("Object", "is", "x, y", "Object.is(x, y)"),
    ("Array", "isArray", "x", "Array.isArray(x)"),
    ("Number", "isInteger", "x", "Number.isInteger(x)"),
    ("Number", "isSafeInteger", "x", "Number.isSafeInteger(x)"),
    ("Number", "isNaN", "x", "Number.isNaN(x)"),
    ("Number", "isFinite", "x", "Number.isFinite(x)"),
    ("Number", "parseFloat", "x", "parseFloat(x)"),
    ("Number", "parseInt", "x, y", "parseInt(x, y)"),
    ("String", "fromCharCode", "...a", "String.fromCharCode(...a)"),
    ("Object", "assign", "x, ...a", "Object.assign(x, ...a)"),
    ("Object", "hasOwn", "x, k", "Object.hasOwn(x, k)"),
    ("Object", "setPrototypeOf", "x, p", "Object.setPrototypeOf(x, p)"),
    ("Array", "of", "...a", "a"),
    ("Array", "from", "x, f", "f === undefined ? Array.from(x) : Array.from(x, f)"),
    ("String", "fromCodePoint", "...a", "String.fromCodePoint(...a)"),
    ("Date", "now", "", "Date.now()"),
    ("Date", "parse", "x", "Date.parse(x)"),
    ("Date", "UTC", "y, m = 0, d = 1, h = 0, i = 0, s = 0, n = 0", "Date.UTC(y, m, d, h, i, s, n)"),
    ("Promise", "resolve", "x", "Promise.resolve(x)"),
    ("Promise", "reject", "x", "Promise.reject(x)"),
    ("Promise", "all", "x", "Promise.all([...x])"),
    ("Promise", "allSettled", "x", "Promise.allSettled([...x])"),
    ("Promise", "race", "x", "Promise.race([...x])"),
    ("Promise", "any", "x", "Promise.any([...x])"),
    ("Object", "getPrototypeOf", "x", "Object.getPrototypeOf(x)"),
    ("Object", "create", "x, p", "p === undefined ? x === null ? Object.create(null) : Object.create(x) : Object.create(x, p)"),
    ("Object", "defineProperty", "x, k, p", "Object.defineProperty(x, k, p)"),
    ("Object", "getOwnPropertyNames", "x", "Object.getOwnPropertyNames(x)"),
    ("Object", "getOwnPropertySymbols", "x", "Object.getOwnPropertySymbols(x)"),
    ("Math", "random", "", "Math.random()"),
    ("performance", "now", "", "performance.now()"),
    ("Symbol", "for", "x", "Symbol.for(String(x))"),
    ("Symbol", "keyFor", "x", "Symbol.keyFor(x)"),
    ("Reflect", "apply", "f, x, a", "Reflect.apply(f, x, a)"),
    ("Reflect", "construct", "f, a", "Reflect.construct(f, a)"),
    ("Reflect", "defineProperty", "x, k, p", "Reflect.defineProperty(x, k, p)"),
    ("Reflect", "deleteProperty", "x, k", "Reflect.deleteProperty(x, k)"),
    ("Reflect", "get", "x, k", "Reflect.get(x, k)"),
    ("Reflect", "getOwnPropertyDescriptor", "x, k", "Reflect.getOwnPropertyDescriptor(x, k)"),
    ("Reflect", "getPrototypeOf", "x", "Reflect.getPrototypeOf(x)"),
    ("Reflect", "has", "x, k", "Reflect.has(x, k)"),
    ("Reflect", "ownKeys", "x", "Reflect.ownKeys(x)"),
    ("Reflect", "set", "x, k, v", "Reflect.set(x, k, v)"),
    ("URL", "canParse", "x, y", "URL.canParse(x, y)"),
    ("URL", "parse", "x, y", "URL.parse(x, y)"),
    ("console", "trace", "...a", "console.trace(...a)"),
    ("console", "assert", "x, ...a", "console.assert(x, ...a)"),
    ("console", "group", "...a", "console.group(...a)"),
    ("console", "groupCollapsed", "...a", "console.groupCollapsed(...a)"),
    ("console", "groupEnd", "", "console.groupEnd()"),
    ("console", "time", "x", "console.time(x)"),
    ("console", "timeEnd", "x", "console.timeEnd(x)"),
    ("console", "timeLog", "x, ...a", "console.timeLog(x, ...a)"),
    ("console", "count", "x", "console.count(x)"),
    ("console", "countReset", "x", "console.countReset(x)"),
    ("console", "table", "x, y", "console.table(x, y)"),
    ("console", "dir", "x, y", "console.dir(x, y || {})"),
    ("Object", "getOwnPropertyDescriptor", "x, k", "Object.getOwnPropertyDescriptor(x, k)"),
    ("Object", "getOwnPropertyDescriptors", "x", "Object.getOwnPropertyDescriptors(x)"),
    ("Object", "defineProperties", "x, p", "Object.defineProperties(x, p)"),
    ("Object", "isFrozen", "x", "Object.isFrozen(x)"),
    ("Object", "isSealed", "x", "Object.isSealed(x)"),
    ("Object", "isExtensible", "x", "Object.isExtensible(x)"),
    ("Object", "seal", "x", "Object.seal(x)"),
    ("Object", "preventExtensions", "x", "Object.preventExtensions(x)"),
    ("Object", "groupBy", "x, f", "Object.groupBy(x, f)"),
    ("Map", "groupBy", "x, f", "Map.groupBy(x, f)"),
    ("ArrayBuffer", "isView", "x", "ArrayBuffer.isView(x)"),
    ("Reflect", "setPrototypeOf", "x, p", "Reflect.setPrototypeOf(x, p)"),
    ("Reflect", "isExtensible", "x", "Reflect.isExtensible(x)"),
    ("Reflect", "preventExtensions", "x", "Reflect.preventExtensions(x)"),
    ("Promise", "withResolvers", "", "Promise.withResolvers()"),
    ("Atomics", "load", "t, i", "Atomics.load(t, i)"),
    ("Atomics", "store", "t, i, v", "Atomics.store(t, i, v)"),
    ("Atomics", "add", "t, i, v", "Atomics.add(t, i, v)"),
    ("Atomics", "sub", "t, i, v", "Atomics.sub(t, i, v)"),
    ("Atomics", "and", "t, i, v", "Atomics.and(t, i, v)"),
    ("Atomics", "or", "t, i, v", "Atomics.or(t, i, v)"),
    ("Atomics", "xor", "t, i, v", "Atomics.xor(t, i, v)"),
    ("Atomics", "exchange", "t, i, v", "Atomics.exchange(t, i, v)"),
    ("Atomics", "compareExchange", "t, i, v, w", "Atomics.compareExchange(t, i, v, w)"),
    ("Atomics", "wait", "t, i, v, n", "Atomics.wait(t, i, v, n)"),
    ("Atomics", "notify", "t, i, n", "Atomics.notify(t, i, n)"),
    ("Atomics", "isLockFree", "n", "Atomics.isLockFree(n)"),
];
/// Those of `Buffer`, where it is a value.
const OF_BUFFER: [(&str, &str, &str, &str); 9] = [
    ("Buffer", "from", "x, y, z", "Buffer.from(x, y, z)"),
    ("Buffer", "alloc", "n, x, y", "Buffer.alloc(n, x, y)"),
    ("Buffer", "allocUnsafe", "n", "Buffer.allocUnsafe(n)"),
    ("Buffer", "allocUnsafeSlow", "n", "Buffer.allocUnsafe(n)"),
    ("Buffer", "concat", "x, n", "Buffer.concat(x, n)"),
    ("Buffer", "isBuffer", "x", "Buffer.isBuffer(x)"),
    ("Buffer", "byteLength", "x, y", "Buffer.byteLength(x, y)"),
    ("Buffer", "compare", "x, y", "Buffer.compare(x, y)"),
    ("Buffer", "isEncoding", "x", "Buffer.isEncoding(x)"),
];
const PLAIN: usize = 14;
const NUMBERS: [&str; 7] = ["MAX_SAFE_INTEGER", "MIN_SAFE_INTEGER", "MAX_VALUE", "MIN_VALUE", "EPSILON", "POSITIVE_INFINITY", "NEGATIVE_INFINITY"];

/// The cases of `__classMember` for a class of the language: those of its
/// static members that the program names. Some need the code of `reflect.ts`.
pub(super) fn members(class: &str, files: &[Vec<ast::Stmt>], reflects: bool) -> String {
    let mut said = Said::default();
    files.iter().for_each(|f| f.visit_with(&mut said));
    let mut out = String::new();
    for &(_, name, params, body) in STATICS.iter().chain(&OF_BUFFER).filter(|s| s.0 == class && said.names.contains(s.1)) {
        let body = match name {
            "create" | "getPrototypeOf" | "defineProperty" if !reflects => continue,
            "create" => "__create(x, p)",
            "getPrototypeOf" => "__protoOf(x, x === null || x === undefined ? x : x.constructor)",
            "defineProperty" => "__define(x, k, p)",
            _ => body,
        };
        let typed: Vec<String> = params.split(", ").filter(|p| !p.is_empty()).map(|p| match p.split_once(" = ") {
            Some((p, v)) => format!("{p}: any = {v}"),
            None if p.starts_with("...") => format!("{p}: any[]"),
            None => format!("{p}?: any"),
        }).collect();
        let _ = write!(out, " case \"{name}\": return ({}): any => {body};", typed.join(", "));
    }
    if class == "Symbol" {
        for n in ["iterator", "asyncIterator", "toPrimitive", "toStringTag"].into_iter().filter(|n| said.names.contains(*n)) {
            let _ = write!(out, " case \"{n}\": return Symbol.{n};");
        }
    }
    if class == "Number" {
        for n in NUMBERS.iter().filter(|n| said.names.contains(**n)) {
            let _ = write!(out, " case \"{n}\": return Number.{n};");
        }
    }
    out
}

/// How often each name is declared or stored in.
#[derive(Default)]
struct Counts(HashMap<String, usize>);

impl Counts {
    fn add(&mut self, i: &ast::Ident) {
        *self.0.entry(i.sym.to_string()).or_default() += 1;
    }
}

impl Visit for Counts {
    fn visit_import_specifier(&mut self, i: &ast::ImportSpecifier) {
        self.add(i.local());
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.add(&i.id);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.add(&p.key.id);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.add(&f.ident);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(&c.ident);
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        f.ident.iter().for_each(|i| self.add(i));
        f.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        c.ident.iter().for_each(|i| self.add(i));
        c.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        u.arg.as_ident().into_iter().for_each(|i| self.add(i));
        u.visit_children_with(self);
    }
}

/// What a variable can be another name of.
pub(super) const ALIASED: [&str; 26] = [
    "Function", "Object", "Array", "Number", "String", "Boolean", "Date", "Promise", "Map", "Set", "WeakMap", "WeakSet", "RegExp", "Symbol", "Error", "TypeError", "RangeError", "SyntaxError",
    "ReferenceError", "Reflect", "Math", "JSON", "console", "Intl", "Buffer", "performance",
];

/// `const O = Object` makes `O` another name, and `const { keys } = Object`
/// is `const keys = Object.keys`.
struct Aliases<'n> {
    counts: HashMap<String, usize>,
    outside: Option<&'n HashSet<String>>,
    /// What each is another name of.
    of: HashMap<String, ast::Expr>,
    /// Variables that say whether the language has something.
    answers: HashMap<String, bool>,
    /// In TypeScript, which says that the language has what is named.
    typed: bool,
    /// The classes of the file: `const B = Box` is another name for one too.
    classes: HashSet<String>,
}

impl Aliases<'_> {
    fn global(&self, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Ident(i) = super::strip(e) else { return None };
        let n = match self.of.get(&*i.sym) {
            Some(ast::Expr::Ident(n)) => &*n.sym,
            Some(_) => return None,
            None => &*i.sym,
        };
        let known = ALIASED.contains(&n) || FUNCTIONS.iter().any(|f| f.0 == n);
        (known && !self.counts.contains_key(n)).then(|| n.to_string())
    }

    /// Whether `e` is a class of the language or its prototype.
    fn has_members(&self, e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Member(m) => matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && self.global(&m.obj).is_some(),
            e => self.global(e).is_some_and(|n| ALIASED.contains(&&*n)),
        }
    }
}

impl VisitMut for Aliases<'_> {
    fn visit_mut_var_decl(&mut self, d: &mut ast::VarDecl) {
        let mut decls = Vec::new();
        for d in std::mem::take(&mut d.decls) {
            let simple = |p: &ast::ObjectPatProp| match p {
                ast::ObjectPatProp::Assign(p) => p.value.is_none(),
                ast::ObjectPatProp::KeyValue(p) => p.key.is_ident() && p.value.is_ident(),
                ast::ObjectPatProp::Rest(_) => false,
            };
            match (&d.name, &d.init) {
                (ast::Pat::Object(o), Some(init)) if self.has_members(init) && o.props.iter().all(simple) => {
                    for p in &o.props {
                        let (key, name) = match p {
                            ast::ObjectPatProp::Assign(p) => (p.key.sym.clone(), p.key.clone()),
                            ast::ObjectPatProp::KeyValue(p) => (p.key.clone().expect_ident().sym, p.value.clone().expect_ident()),
                            ast::ObjectPatProp::Rest(_) => unreachable!("it is simple"),
                        };
                        let prop = ast::MemberProp::Ident(ast::IdentName::new(key, name.span));
                        let init = ast::Expr::Member(ast::MemberExpr { span: name.span, obj: init.clone(), prop });
                        decls.push(ast::VarDeclarator { span: name.span, name: ast::Pat::Ident(name), init: Some(Box::new(init)), definite: false });
                    }
                }
                (ast::Pat::Ident(i), Some(init)) => {
                    let once = self.counts.get(&*i.sym) == Some(&1) && !self.outside.is_some_and(|o| o.contains(&*i.sym));
                    if once {
                        let counts = &self.counts;
                        let declared = |n: &str| counts.contains_key(n);
                        if let Some(n) = self.global(init) {
                            self.of.insert(i.sym.to_string(), ident(&n, i.span));
                        } else if let Some(m) = super::known::member(init, &declared) {
                            self.of.insert(i.sym.to_string(), m);
                        } else if matches!(super::strip(init), ast::Expr::Ident(c) if self.classes.contains(&*c.sym)) {
                            self.of.insert(i.sym.to_string(), at(init, i.span));
                        } else if matches!(super::strip(init), ast::Expr::Ident(b) if &*b.sym == "BigInt" && !declared("BigInt")) {
                            self.of.insert(i.sym.to_string(), at(init, i.span));
                        } else if self.typed && matches!(super::strip(init), ast::Expr::Member(m) if self.has_members(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym != "prototype")) {
                            self.of.insert(i.sym.to_string(), at(init, i.span));
                        } else if let Some(answer) = (super::known::Known { declared: &declared, answers: &self.answers, changed: false }).answer(init) {
                            self.answers.insert(i.sym.to_string(), answer);
                        }
                    }
                    decls.push(d);
                }
                _ => decls.push(d),
            }
        }
        d.decls = decls;
        d.visit_mut_children_with(self);
    }
}

/// `e`, a name or members of one, as if it were written at `span`.
fn at(e: &ast::Expr, span: Span) -> ast::Expr {
    match super::strip(e) {
        ast::Expr::Ident(i) => ident(&i.sym, span),
        ast::Expr::Member(m) => match &m.prop {
            ast::MemberProp::Ident(p) => ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(at(&m.obj, span)), prop: ast::MemberProp::Ident(ast::IdentName::new(p.sym.clone(), span)) }),
            _ => unreachable!("only names"),
        },
        _ => unreachable!("only names"),
    }
}

/// Puts the names that `Aliases` found in the place of the others.
struct Direct(HashMap<String, ast::Expr>);

impl VisitMut for Direct {
    // The names of members of types are expressions too.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        p.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        m.params.visit_mut_with(self);
        m.type_ann.visit_mut_with(self);
    }
    fn visit_mut_var_decl(&mut self, d: &mut ast::VarDecl) {
        d.decls.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if self.0.contains_key(&*i.sym)));
        d.visit_mut_children_with(self);
    }
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.is_empty()) {
            *s = ast::Stmt::Empty(ast::EmptyStmt { span: Span::default() });
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if let Some(n) = self.0.get(&*i.sym) {
                *e = at(n, i.span);
                return;
            }
        }
        e.visit_mut_children_with(self);
        undeclared::plain_object(e);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if let Some(n) = self.0.get(&*i.sym) {
                let value = Box::new(at(n, i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span)), value });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

/// Gives variables that are other names for something of the language a name
/// that no other variable has, `Counts` of whose names is not 1.
struct Apart {
    again: HashMap<String, usize>,
    /// Names that keep theirs, as others import them.
    kept: HashSet<String>,
    made: usize,
    typed: bool,
}

impl Apart {
    /// Gives the names in `stmts` that it changed, with their new ones.
    fn scope(&mut self, stmts: &mut Vec<ast::Stmt>) -> Vec<(String, String)> {
        let mut names: Vec<String> = Vec::new();
        for d in stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Var(v)) = s { Some(&v.decls) } else { None }).flatten() {
            if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
                let builtin = |n: &str| ALIASED.contains(&n) && !self.again.contains_key(n);
                let of_language = matches!(super::strip(init), ast::Expr::Ident(i) if builtin(&i.sym)) || super::known::member(init, &|n| self.again.contains_key(n)).is_some()
                    || self.typed && matches!(super::strip(init), ast::Expr::Member(m) if m.prop.is_ident() && matches!(&*m.obj, ast::Expr::Ident(i) if builtin(&i.sym)));
                let of_language = of_language || matches!(super::strip(init), ast::Expr::Ident(i) if &*i.sym == "BigInt" && !self.again.contains_key("BigInt"));
                let of_language = of_language && !(self.typed && i.type_ann.is_some());
                if of_language && self.again.contains_key(&*i.id.sym) && !self.kept.contains(&*i.id.sym) {
                    names.push(i.id.sym.to_string());
                }
            }
        }
        let mut changed = Vec::new();
        for n in names {
            let mut own = Counts::default();
            stmts.iter().filter(|s| matches!(s, ast::Stmt::Decl(_))).for_each(|s| match s {
                ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().for_each(|d| d.name.visit_with(&mut own)),
                ast::Stmt::Decl(ast::Decl::Fn(f)) => own.add(&f.ident),
                _ => {}
            });
            if own.0.get(&n) == Some(&1) && !super::nested::changes(stmts, &n) {
                self.made += 1;
                let new = format!("{n}%u{}", self.made);
                stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut super::nested::Global::one(&n, &new)));
                changed.push((n, new));
            }
        }
        changed
    }
}

/// `let f = () => {}` as a `const`, if nothing stores in `f`. Functions above
/// it can use it then.
struct Constant(HashSet<String>);

impl VisitMut for Constant {
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        let fixed = |d: &ast::VarDeclarator| matches!(&d.name, ast::Pat::Ident(i) if !self.0.contains(&*i.id.sym)) && matches!(d.init.as_deref(), Some(ast::Expr::Arrow(_) | ast::Expr::Fn(_)));
        if v.kind == ast::VarDeclKind::Let && v.decls.iter().all(fixed) {
            v.kind = ast::VarDeclKind::Const;
        }
        v.visit_mut_children_with(self);
    }
}

impl VisitMut for Apart {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.scope(stmts);
        stmts.visit_mut_children_with(self);
    }
}

/// The names that `module` exports.
fn exported(module: &ast::Module) -> HashSet<String> {
    struct Exported(HashSet<String>);
    impl Visit for Exported {
        fn visit_export_decl(&mut self, e: &ast::ExportDecl) {
            let mut counts = Counts::default();
            e.visit_with(&mut counts);
            self.0.extend(counts.0.into_keys());
        }
        fn visit_named_export(&mut self, e: &ast::NamedExport) {
            for s in &e.specifiers {
                if let ast::ExportSpecifier::Named(ast::ExportNamedSpecifier { orig: ast::ModuleExportName::Ident(i), .. }) = s {
                    self.0.insert(i.sym.to_string());
                }
            }
        }
    }
    let mut exported = Exported(HashSet::new());
    module.visit_with(&mut exported);
    exported.0
}

/// The names of classes, and the names that types ask for with `typeof`.
#[derive(Default)]
struct Classes(HashSet<String>, HashSet<String>);

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_ts_type_query(&mut self, q: &ast::TsTypeQuery) {
        if let ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) = &q.expr_name {
            self.1.insert(i.sym.to_string());
        }
    }
}

/// `const { sqrt } = Math` and `const log = console.log` in a file of
/// TypeScript: each use is one of `Math.sqrt`. One with a type of its own
/// keeps it.
pub(super) fn aliases_typed(module: &mut ast::Module) {
    let exported = exported(module);
    struct Typed<'c>(&'c mut HashMap<String, usize>);
    impl Visit for Typed<'_> {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            if i.type_ann.is_some() {
                *self.0.entry(i.id.sym.to_string()).or_default() += 1;
            }
        }
    }
    let count = |module: &ast::Module| {
        let mut counts = Counts::default();
        module.visit_with(&mut counts);
        module.visit_with(&mut Typed(&mut counts.0));
        counts.0
    };
    let mut found = Aliases { counts: count(module), outside: Some(&exported), of: HashMap::new(), answers: HashMap::new(), typed: true, classes: HashSet::new() };
    // `const { keys } = Object` as `const keys = Object.keys`, which has the
    // name once.
    module.visit_mut_with(&mut found);
    found.of.clear();
    // Two functions that each have a `const { floor } = Math`.
    let mut again = count(module);
    again.retain(|_, n| *n > 1);
    module.visit_mut_with(&mut Apart { again, made: 0, typed: true, kept: HashSet::new() });
    found.counts = count(module);
    let mut classes = Classes::default();
    module.visit_with(&mut classes);
    classes.0.retain(|n| found.counts.get(n) == Some(&1));
    // `typeof B` and `B` in types are not looked at.
    for n in classes.1 {
        *found.counts.entry(n).or_default() += 1;
    }
    found.classes = classes.0;
    while {
        module.visit_mut_with(&mut found);
        !found.of.is_empty()
    } {
        module.visit_mut_with(&mut Direct(std::mem::take(&mut found.of)));
    }
}

/// `const flatMap = mergeMap`, where `mergeMap` is a generic function of the
/// program: each use is one of `mergeMap`, so that calls can choose what its
/// type parameters stand for, and one of its overloads.
pub(super) fn generic_functions(body: &mut Vec<ast::ModuleItem>) {
    let mut generic: HashSet<String> = HashSet::new();
    let mut overloads: HashMap<String, usize> = HashMap::new();
    for i in &*body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i {
            if f.function.body.is_none() {
                *overloads.entry(f.ident.sym.to_string()).or_default() += 1;
            }
            if f.function.type_params.is_some() {
                generic.insert(f.ident.sym.to_string());
            }
        }
    }
    // `const ok = Result.ok`, a generic static method.
    let mut statics: HashSet<(String, String)> = HashSet::new();
    for i in &*body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        for m in &c.class.body {
            if let ast::ClassMember::Method(m) = m {
                if let (true, ast::MethodKind::Method, Some(k), Some(_)) = (m.is_static, m.kind, m.key.as_ident(), &m.function.type_params) {
                    statics.insert((c.ident.sym.to_string(), k.sym.to_string()));
                }
            }
        }
    }
    if generic.is_empty() && statics.is_empty() {
        return;
    }
    // Locals can have the name of such a constant: it gets one of its own.
    let member = |d: &ast::VarDeclarator| {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = d.init.as_deref()? else { return None };
        let known = statics.contains(&(obj.as_ident()?.sym.to_string(), p.sym.to_string()));
        d.name.as_ident().filter(|x| known && x.type_ann.is_none()).map(|x| x.id.sym.to_string())
    };
    let mut held: Vec<String> = Vec::new();
    for i in &*body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i {
            held.extend(v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const).filter_map(member));
        }
    }
    for n in held {
        let new = format!("{n}%static");
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut super::nested::Global::one(&n, &new)));
    }
    let (mut counts, mut asked) = (Counts::default(), Classes::default());
    for i in &*body {
        i.visit_with(&mut counts);
        i.visit_with(&mut asked);
    }
    let once = |n: &str| counts.0.get(n).copied() == Some(overloads.get(n).copied().unwrap_or(0) + 1) && !asked.1.contains(n);
    generic.retain(|n| once(n));
    statics.retain(|(c, _)| once(c));
    let mut found: HashMap<String, ast::Expr> = HashMap::new();
    for i in &*body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let ast::Pat::Ident(x) = &d.name else { continue };
            if x.type_ann.is_some() || !once(&x.id.sym) {
                continue;
            }
            if let Some(ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) = d.init.as_deref() {
                if obj.as_ident().is_some_and(|c| statics.contains(&(c.sym.to_string(), p.sym.to_string()))) {
                    found.insert(x.id.sym.to_string(), d.init.as_deref().expect("just read").clone());
                }
            }
            let Some(ast::Expr::Ident(of)) = d.init.as_deref() else { continue };
            if let Some(e @ ast::Expr::Member(_)) = found.get(&*of.sym) {
                let e = e.clone();
                found.insert(x.id.sym.to_string(), e);
                continue;
            }
            // Also another name of another name.
            let of = match found.get(&*of.sym) {
                Some(ast::Expr::Ident(first)) => first.sym.to_string(),
                _ => of.sym.to_string(),
            };
            if generic.contains(&of) {
                found.insert(x.id.sym.to_string(), ident(&of, x.id.span));
            }
        }
    }
    if !found.is_empty() {
        let mut direct = Direct(found);
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut direct));
    }
}

/// The parameter for `arguments.length`.
const COUNT: &str = "%count";

/// How a function uses `arguments`.
#[derive(Default)]
struct Arguments {
    lengths: usize,
    all: usize,
}

fn counts_arguments(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "length" && matches!(&**obj, ast::Expr::Ident(i) if &*i.sym == "arguments"))
}

impl Visit for Arguments {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.lengths += usize::from(counts_arguments(e));
        e.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.all += usize::from(&*i.sym == "arguments");
    }
    // They have their own.
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Puts the parameter in the place of `arguments.length`.
struct Counted;

impl VisitMut for Counted {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if counts_arguments(e) {
            *e = ident(COUNT, swc_common::Spanned::span(e));
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// How often the functions are named, and how often as `f(a, b)`.
struct Called<'n> {
    of: &'n HashSet<String>,
    named: HashMap<String, usize>,
    called: HashMap<String, usize>,
}

impl Visit for Called<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let (ast::Expr::Ident(i), true) = (&**f, c.args.iter().all(|a| a.spread.is_none())) {
                if self.of.contains(&*i.sym) {
                    *self.called.entry(i.sym.to_string()).or_default() += 1;
                }
            }
        }
        c.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.of.contains(&*i.sym) {
            *self.named.entry(i.sym.to_string()).or_default() += 1;
        }
    }
}

struct Tell<'n>(&'n HashSet<String>);

impl VisitMut for Tell<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if self.0.contains(&*i.sym))) {
            let count = ast::Number { span: c.span, value: c.args.len() as f64, raw: None };
            c.args.insert(0, super::records::arg(ast::Expr::Lit(ast::Lit::Num(count))));
        }
    }
}

/// `arguments.length` in a function of TypeScript whose uses are all calls:
/// each call says how many arguments it has.
pub(super) fn argument_counts(body: &mut Vec<ast::ModuleItem>) {
    fn function(i: &ast::ModuleItem) -> Option<&ast::FnDecl> {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) => Some(f),
            _ => None,
        }
    }
    let mut found: HashSet<String> = HashSet::new();
    let mut declared: HashMap<String, usize> = HashMap::new();
    for f in body.iter().filter_map(function) {
        *declared.entry(f.ident.sym.to_string()).or_default() += 1;
        let mut uses = Arguments::default();
        f.function.params.visit_with(&mut uses);
        f.function.body.visit_with(&mut uses);
        let this = f.function.this_param.is_some() || matches!(f.function.params.first().map(|p| &p.pat), Some(ast::Pat::Ident(b)) if matches!(&*b.id.sym, "this" | "%this"));
        if uses.lengths > 0 && uses.lengths == uses.all && !this {
            found.insert(f.ident.sym.to_string());
        }
    }
    if found.is_empty() {
        return;
    }
    let mut counts = Counts::default();
    let mut called = Called { of: &found, named: HashMap::new(), called: HashMap::new() };
    for i in &*body {
        i.visit_with(&mut counts);
        i.visit_with(&mut called);
    }
    let own: HashSet<String> = found
        .iter()
        .filter(|n| {
            let of = declared[*n];
            counts.0.get(*n) == Some(&of) && called.named.get(*n) == Some(&(of + called.called.get(*n).copied().unwrap_or(0)))
        })
        .cloned()
        .collect();
    for i in &mut *body {
        i.visit_mut_with(&mut Tell(&own));
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i else { continue };
        if !own.contains(&*f.ident.sym) {
            continue;
        }
        let span = f.ident.span;
        f.function.params.insert(0, count_param(span));
        f.function.body.iter_mut().for_each(|b| b.visit_mut_children_with(&mut Counted));
    }
}

/// Where the names are in a program: all of the places, and those that are
/// calls as `x.name(a, b)`.
struct Members<'n> {
    of: &'n HashSet<String>,
    named: HashMap<String, usize>,
    called: HashMap<String, usize>,
}

/// The name in `x.name(a, b)`.
fn called_member(c: &ast::CallExpr) -> Option<&str> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match &**f {
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if c.args.iter().all(|a| a.spread.is_none()) => Some(&p.sym),
        _ => None,
    }
}

impl Members<'_> {
    fn name(&mut self, n: &str) {
        if self.of.contains(n) {
            *self.named.entry(n.to_string()).or_default() += 1;
        }
    }
}

impl Visit for Members<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let Some(n) = called_member(c).filter(|n| self.of.contains(*n)) {
            *self.called.entry(n.to_string()).or_default() += 1;
        }
        c.visit_children_with(self);
    }
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.name(&i.sym);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.name(&i.sym);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.name(&s.value.to_string_lossy());
    }
}

struct TellMember<'n>(&'n HashSet<String>);

impl VisitMut for TellMember<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if called_member(c).is_some_and(|n| self.0.contains(n)) {
            let count = ast::Number { span: c.span, value: c.args.len() as f64, raw: None };
            c.args.insert(0, super::records::arg(ast::Expr::Lit(ast::Lit::Num(count))));
        }
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.visit_mut_children_with(self);
        if !matches!(&m.key, ast::PropName::Ident(k) if self.0.contains(&*k.sym)) {
            return;
        }
        m.function.params.insert(0, count_param(m.span));
        m.function.body.iter_mut().for_each(|b| b.visit_mut_children_with(&mut Counted));
    }
}

fn count_param(span: swc_common::Span) -> ast::Param {
    let number = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsNumberKeyword });
    let mut p = ast::BindingIdent::from(ast::Ident::new_no_ctxt(COUNT.into(), span));
    p.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(number) }));
    ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(p) }
}

/// `argument_counts` for the static methods of a class whose name is there
/// once, if the program only calls them, as `C.m(a, b)`.
fn static_argument_counts(body: &mut [ast::ModuleItem]) {
    type Of = (String, String);
    fn named(e: &ast::Expr) -> Option<Of> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = e else { return None };
        Some((obj.as_ident()?.sym.to_string(), p.sym.to_string()))
    }
    fn called(c: &ast::CallExpr) -> Option<Of> {
        let ast::Callee::Expr(f) = &c.callee else { return None };
        named(f).filter(|_| c.args.iter().all(|a| a.spread.is_none()))
    }
    #[derive(Default)]
    struct Uses(HashMap<Of, isize>);
    impl Visit for Uses {
        fn visit_expr(&mut self, e: &ast::Expr) {
            if let Some(of) = named(e) {
                *self.0.entry(of).or_default() += 1;
            }
            e.visit_children_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let Some(of) = called(c) {
                *self.0.entry(of).or_default() -= 1;
            }
            c.visit_children_with(self);
        }
    }
    struct Tell<'n>(&'n HashSet<Of>);
    impl VisitMut for Tell<'_> {
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            c.visit_mut_children_with(self);
            if called(c).is_some_and(|of| self.0.contains(&of)) {
                let count = ast::Number { span: c.span, value: c.args.len() as f64, raw: None };
                c.args.insert(0, super::records::arg(ast::Expr::Lit(ast::Lit::Num(count))));
            }
        }
    }
    fn method<'c>(c: &str, m: &'c mut ast::ClassMember) -> Option<(Of, &'c mut ast::ClassMethod)> {
        let ast::ClassMember::Method(m) = m else { return None };
        let k = m.key.as_ident()?.sym.to_string();
        (m.is_static && m.kind == ast::MethodKind::Method && m.function.this_param.is_none()).then(|| ((c.to_string(), k), m))
    }
    let mut found: HashSet<Of> = HashSet::new();
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        for (of, m) in c.class.body.iter_mut().filter_map(|m| method(&c.ident.sym, m)) {
            let mut uses = Arguments::default();
            m.function.params.visit_with(&mut uses);
            m.function.body.visit_with(&mut uses);
            if uses.lengths > 0 && uses.lengths == uses.all {
                found.insert(of);
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let (mut counts, mut uses) = (Counts::default(), Uses::default());
    for i in &*body {
        i.visit_with(&mut counts);
        i.visit_with(&mut uses);
    }
    found.retain(|of| counts.0.get(&of.0) == Some(&1) && uses.0.get(of).is_none_or(|n| *n == 0));
    for i in body.iter_mut() {
        i.visit_mut_with(&mut Tell(&found));
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        for (of, m) in c.class.body.iter_mut().filter_map(|m| method(&c.ident.sym, m)) {
            if found.contains(&of) {
                m.function.params.insert(0, count_param(m.span));
                m.function.body.iter_mut().for_each(|b| b.visit_mut_children_with(&mut Counted));
            }
        }
    }
}

/// `argument_counts` for methods whose name nothing else in the program has.
pub(super) fn method_argument_counts(body: &mut Vec<ast::ModuleItem>) {
    static_argument_counts(body);
    #[derive(Default)]
    struct Find(HashSet<String>);
    impl Visit for Find {
        fn visit_class_method(&mut self, m: &ast::ClassMethod) {
            m.visit_children_with(self);
            let ast::PropName::Ident(k) = &m.key else { return };
            let mut uses = Arguments::default();
            m.function.params.visit_with(&mut uses);
            m.function.body.visit_with(&mut uses);
            if m.kind == ast::MethodKind::Method && m.function.this_param.is_none() && uses.lengths > 0 && uses.lengths == uses.all {
                self.0.insert(k.sym.to_string());
            }
        }
    }
    let mut found = Find::default();
    body.iter().for_each(|i| i.visit_with(&mut found));
    if found.0.is_empty() {
        return;
    }
    let mut members = Members { of: &found.0, named: HashMap::new(), called: HashMap::new() };
    body.iter().for_each(|i| i.visit_with(&mut members));
    let own: HashSet<String> = found.0.iter().filter(|n| members.named.get(*n).copied() == Some(1 + members.called.get(*n).copied().unwrap_or(0))).cloned().collect();
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut TellMember(&own)));
}

/// `aliases` for a file of JavaScript before anything else looks at it.
pub(super) fn aliases_in(module: &mut ast::Module) {
    let exported = exported(module);
    let mut counts = Counts::default();
    module.visit_with(&mut counts);
    counts.0.retain(|_, n| *n > 1);
    let assigned = super::captures::assigned(module);
    module.visit_mut_with(&mut Constant(assigned));
    // The statements between imports and exports.
    let mut apart = Apart { again: counts.0, made: 0, typed: false, kept: exported.clone() };
    let mut others = Vec::new();
    let mut stmts = Vec::new();
    for (n, i) in std::mem::take(&mut module.body).into_iter().enumerate() {
        match i {
            ast::ModuleItem::Stmt(s) => stmts.push(s),
            i => others.push((n, i)),
        }
    }
    let changed = apart.scope(&mut stmts);
    stmts.visit_mut_children_with(&mut apart);
    module.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
    for (n, mut i) in others {
        i.visit_mut_children_with(&mut apart);
        for (old, new) in &changed {
            i.visit_mut_with(&mut super::nested::Global::one(old, new));
        }
        module.body.insert(n, i);
    }
    aliases(std::slice::from_mut(module), Some(&exported));
}

fn aliases<N>(files: &mut [N], outside: Option<&HashSet<String>>)
where
    N: VisitWith<Counts> + VisitWith<Classes>,
    N: for<'n> VisitMutWith<Aliases<'n>> + VisitMutWith<Direct> + for<'d> VisitMutWith<super::known::Known<'d>>,
{
    let mut counts = Counts::default();
    files.iter().for_each(|f| f.visit_with(&mut counts));
    let mut classes = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut classes));
    classes.0.retain(|n| counts.0.get(n) == Some(&1));
    let mut found = Aliases { counts: counts.0, outside, of: HashMap::new(), answers: HashMap::new(), typed: false, classes: classes.0 };
    // One can say more about another.
    loop {
        let before = found.answers.len();
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut found));
        let more = !found.of.is_empty() || found.answers.len() > before;
        if !found.of.is_empty() {
            let mut direct = Direct(std::mem::take(&mut found.of));
            files.iter_mut().for_each(|f| f.visit_mut_with(&mut direct));
        }
        let counts = &found.counts;
        let declared = |n: &str| counts.contains_key(n);
        let mut known = super::known::Known { declared: &declared, answers: &found.answers, changed: false };
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut known));
        if !known.changed && !more {
            break;
        }
    }
}
