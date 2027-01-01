//! `const proto = Array.prototype;` in JavaScript: what is left of the
//! prototypes of the language's own classes after the forms that need no
//! object (`X.prototype.m.call(x)`, `Object.create(X.prototype)` and
//! comparisons). Each becomes an object with the methods as functions of
//! their `this`, which is what `Object.getPrototypeOf` gives, too.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{by_name, modules, strip};

pub(super) const CLASSES: [&str; 21] = [
    "Array", "Boolean", "Date", "Error", "Function", "Map", "Number", "Object", "Promise", "RangeError", "ReferenceError", "RegExp", "Set", "String", "SyntaxError", "TypeError", "URIError", "EvalError",
    "WeakMap", "WeakSet", "Symbol",
];

/// `X` in `X.prototype`.
fn prototype(e: &ast::Expr) -> Option<&str> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(e) else { return None };
    (&*p.sym == "prototype").then(|| obj.as_ident()).flatten().map(|i| &*i.sym)
}

/// `X.prototype` for the classes of the language.
struct Prototypes<'n> {
    declared: &'n HashSet<String>,
    used: BTreeSet<&'static str>,
}

/// `X.prototype` for those of the program.
struct Whole<'c> {
    classes: &'c HashMap<String, (usize, usize)>,
    /// What each extends, and its methods.
    methods: &'c HashMap<String, (Option<String>, HashSet<String>)>,
    /// Those of its methods that the program can replace.
    replaced: HashMap<String, BTreeSet<String>>,
    used: BTreeSet<String>,
}

/// Where a prototype is a value.
trait Find {
    /// The class whose prototype `e` is, if it is one of these.
    fn class(&self, e: &ast::Expr) -> Option<String>;
    fn add(&mut self, class: &str);
    /// Whether `class.prototype.name` is known without the object.
    fn has(&self, class: &str, name: &str) -> bool;
}

impl Find for Prototypes<'_> {
    fn class(&self, e: &ast::Expr) -> Option<String> {
        prototype(e).filter(|c| !self.declared.contains(*c) && CLASSES.contains(c)).map(str::to_string)
    }
    fn add(&mut self, class: &str) {
        self.used.extend(CLASSES.into_iter().find(|c| *c == class));
    }
    fn has(&self, class: &str, name: &str) -> bool {
        by_name::methods(class, true).contains(&name) || modules::is_method(name)
    }
}

impl Find for Whole<'_> {
    fn class(&self, e: &ast::Expr) -> Option<String> {
        prototype(e).filter(|c| self.classes.contains_key(*c)).map(str::to_string)
    }
    fn add(&mut self, class: &str) {
        self.used.insert(class.into());
    }
    fn has(&self, class: &str, name: &str) -> bool {
        if self.replaced.get(class).is_some_and(|r| r.contains(name)) {
            return false;
        }
        let mut at = class;
        for _ in 0..1000 {
            // One of the language, or of a module of Node (`method_objects.rs`).
            let Some((parent, methods)) = self.methods.get(at) else { return at != class && !CLASSES.contains(&at) && !super::undeclared::of_node(at) };
            match parent {
                _ if methods.contains(name) => return true,
                Some(p) => at = p,
                None => return true,
            }
        }
        true
    }
}

fn stands(class: &str) -> String {
    format!("$$proto_{class}")
}

/// Visits `e` unless it is such a prototype.
fn but_one<F: Find + VisitMut>(f: &mut F, e: &mut ast::Expr) {
    if f.class(e).is_none() {
        e.visit_mut_with(f);
    }
}

fn put<F: Find>(f: &mut F, e: &mut ast::Expr) {
    if let Some(c) = f.class(e) {
        f.add(&c);
        *e = super::records::ident(&stands(&c), e.span());
    }
}

macro_rules! puts {
    ($of:ident) => {
        impl VisitMut for $of<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        let of_object = ["create", "setPrototypeOf"].iter().any(|n| super::is_member(&c.callee, "Object", n) || super::is_member(&c.callee, "Reflect", n));
        if let ast::Callee::Expr(f) = &mut c.callee {
            match &mut **f {
                // `X.prototype.m(x)`
                ast::Expr::Member(m) if self.class(&m.obj).is_some() => {
                    if matches!(&m.prop, ast::MemberProp::Ident(p) if of_all(&p.sym)) {
                        put(self, &mut m.obj);
                    }
                    m.prop.visit_mut_with(self);
                }
                f => f.visit_mut_with(self),
            }
        }
        for a in &mut c.args {
            if of_object {
                but_one(self, &mut a.expr);
            } else {
                a.visit_mut_with(self);
            }
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        // `Array.prototype.x = ...` adds to all arrays.
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left {
            but_one(self, &mut m.obj);
            m.prop.visit_mut_with(self);
            // `x.fn = C.prototype`
            if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                return a.right.visit_mut_with(self);
            }
        }
        but_one(self, &mut a.right);
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        use ast::BinaryOp as B;
        if matches!(b.op, B::EqEq | B::EqEqEq | B::NotEq | B::NotEqEq) {
            but_one(self, &mut b.left);
            but_one(self, &mut b.right);
        } else {
            b.visit_mut_children_with(self);
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            if let (Some(c), ast::MemberProp::Ident(p)) = (self.class(&m.obj), &m.prop) {
                if &*p.sym == "constructor" {
                    *e = super::records::ident(&c, e.span());
                    return;
                }
                if self.has(&c, &p.sym) {
                    return;
                }
            }
        }
        if self.class(e).is_some() {
            return put(self, e);
        }
        e.visit_mut_children_with(self);
    }
        }
    };
}

puts!(Prototypes);
puts!(Whole);

const METHOD: &str = "$$p$";

/// The function that is `class.prototype.method` in all files.
pub(super) fn function(class: &str, method: &str) -> String {
    format!("{METHOD}{class}${method}")
}

/// The class and the method of such a function.
pub(super) fn method(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix(METHOD)?.split_once('$')
}

/// The methods that every object has.
pub(super) fn of_all(name: &str) -> bool {
    matches!(name, "hasOwnProperty" | "propertyIsEnumerable" | "isPrototypeOf" | "constructor")
}

/// How many parameters the methods with this name have.
pub(super) fn length(name: &str) -> usize {
    match name {
        "entries" | "keys" | "values" | "pop" | "shift" | "reverse" | "toReversed" | "flat" | "clear" | "toArray" | "normalize" | "isWellFormed" | "toWellFormed" | "valueOf" => 0,
        n if n.starts_with("get") && n != "get" || n.starts_with("trim") || n.starts_with("to") && !matches!(n, "toFixed" | "toExponential" | "toPrecision" | "toJSON" | "toSorted" | "toSpliced") => 0,
        "slice" | "splice" | "toSpliced" | "copyWithin" | "with" | "replace" | "replaceAll" | "split" | "substr" | "substring" | "padStart" | "padEnd" | "set" | "then" | "apply" => 2,
        "setMonth" | "setSeconds" | "setUTCMonth" | "setUTCSeconds" => 2,
        "setFullYear" | "setMinutes" | "setUTCFullYear" | "setUTCMinutes" => 3,
        "setHours" | "setUTCHours" => 4,
        _ => 1,
    }
}

/// Each file has its own copy of the functions that it uses (`by_name.rs`).
/// Takes them out, gives all uses the same name, and gives the classes and
/// methods. `old` is the name in the file.
fn join(files: &mut [Vec<ast::Stmt>], old: &dyn Fn(&str) -> String) -> BTreeSet<(String, String)> {
    let mut names = Names { old, found: BTreeSet::new() };
    for f in files {
        f.retain(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Fn(d)) if method(&d.ident.sym).is_some()));
        f.visit_mut_with(&mut names);
    }
    names.found
}

struct Names<'o> {
    old: &'o dyn Fn(&str) -> String,
    found: BTreeSet<(String, String)>,
}

impl VisitMut for Names<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if i.sym.starts_with(METHOD) {
            let old = (self.old)(&i.sym);
            let (class, name) = method(&old).expect("it starts like one");
            self.found.insert((class.into(), name.into()));
            i.sym = old.as_str().into();
        }
    }
}

/// Whether `x` is one of what the methods of `class` work on. `None` if `x`
/// cannot be asked twice.
pub(super) fn branded(class: &str, x: &ast::Expr) -> Option<ast::Expr> {
    if !matches!(strip(x), ast::Expr::Ident(_) | ast::Expr::This(_)) {
        return None;
    }
    let span = x.span();
    Some(match class {
        "String" | "Number" | "Boolean" | "Symbol" => super::this::call("__isPrimitive", vec![x.clone(), super::records::text(&class.to_lowercase(), span)], span),
        _ => {
            let right = Box::new(super::records::ident(class, span));
            ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(x.clone()), right })
        }
    })
}

/// The text of those functions.
fn functions(methods: &BTreeSet<(String, String)>) -> String {
    let mut out = String::new();
    for (class, n) in methods {
        let (params, body) = match (&**class, &**n) {
            ("Object", "valueOf") => ("", "this".into()),
            ("Object", "toString") => ("", "Object.prototype.toString.call(this)".into()),
            ("Object", _) => ("a", format!("Object.prototype.{n}.call(this, a)")),
            // An object that is no list is one element.
            ("Array", "concat") => ("...a", "Array.isArray(this) ? Array.prototype.concat.apply(this, a) : [this].concat(...a)".into()),
            ("Array", n) if super::prototypes::on_object(n).is_some() => {
                let own = super::prototypes::on_object(n).unwrap_or_default();
                ("...a", format!("__kind(this) === 6 ? Array.prototype.{n}.apply(this, a) : ({own}).apply(this, a)"))
            }
            // `untyped.rs` knows which of these take any object with a length.
            ("Array", _) => ("...a", format!("Array.prototype.{n}.apply(this, a)")),
            ("String" | "Number" | "Boolean" | "Symbol", "valueOf" | "toString") => ("...a", format!("__branded(this, __isPrimitive(this, \"{}\"), \"{class}\", \"{n}\").{n}(...a)", class.to_lowercase())),
            ("Map" | "Set" | "WeakMap" | "WeakSet" | "Date", _) => ("...a", format!("__branded(this, this instanceof {class}, \"{class}\", \"{n}\").{n}(...a)")),
            _ => ("...a", format!("this.{n}(...a)")),
        };
        let _ = writeln!(out, "function {}({params}) {{ return {body}; }}", function(class, n));
    }
    out
}

/// Whether it extends `Error`.
fn of_error(class: &str) -> bool {
    class.len() > 5 && class.ends_with("Error")
}

/// The text of those objects.
fn text(used: &BTreeSet<&'static str>) -> String {
    let mut out = String::new();
    // The others have the methods of this one, too.
    let more = used.iter().any(|c| of_error(c));
    for class in std::iter::once(&"Object").chain(more.then_some(&"Error")).chain(used.iter().filter(|c| **c != "Object" && !(more && **c == "Error"))) {
        let mut names: BTreeSet<&str> = by_name::methods(class, true).iter().copied().collect();
        names.extend(modules::methods_of(class));
        let mut all: Vec<String> = names.iter().map(|n| format!("[\"{n}\", {}]", function(class, n))).collect();
        match *class {
            "Array" | "String" => all.push("[\"length\", 0]".into()),
            c if c.ends_with("Error") => all.extend([format!("[\"name\", \"{c}\"]"), "[\"message\", \"\"]".into()]),
            "Map" | "Set" => all.push(format!("[\"size\", undefined, {}]", getter(class, "size"))),
            _ => {}
        }
        let _ = writeln!(out, "const {} = __asPrototype({class}, {}, [{}]);", stands(class), match *class {
            "Object" => "undefined".into(),
            c if of_error(c) => stands("Error"),
            _ => stands("Object"),
        }, all.join(", "));
    }
    out
}

/// A function for the getter `name` that can be called on any instance.
fn getter(class: &str, name: &str) -> String {
    let own = stands(class);
    format!("function () {{ if (this === {own}) throw new TypeError(\"a getter of a prototype was read without an instance\"); return this[\"{name}\"]; }}")
}

/// What a getter gives if that is the same for all: `prototypes.rs` writes
/// `P.prototype.x = 1` as one.
fn same_for_all(f: &ast::Function, top: &HashSet<String>) -> Option<String> {
    let [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] = &f.body.as_ref()?.stmts[..] else { return None };
    match strip(e) {
        ast::Expr::Ident(i) if top.contains(&*i.sym) => Some(i.sym.to_string()),
        ast::Expr::Lit(ast::Lit::Bool(b)) => Some(b.value.to_string()),
        ast::Expr::Lit(ast::Lit::Null(_)) => Some("null".into()),
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(format!("{:?}", n.value)),
        ast::Expr::Lit(ast::Lit::Str(s)) => s.value.as_str().filter(|s| s.chars().all(|c| c.is_ascii() && !c.is_ascii_control())).map(quoted),
        _ => None,
    }
}

/// `x.prototype` of an `x` that is not the name of a class.
struct Read<'n> {
    classes: &'n HashSet<&'n str>,
    found: bool,
}

/// "prototype"
fn names_it(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str() == Some("prototype"))
}

impl Visit for Read<'_> {
    /// `['String', 'prototype', 'slice']`, whose parts something reads in turn.
    /// Lists of names to refuse have "__proto__", too.
    fn visit_array_lit(&mut self, a: &ast::ArrayLit) {
        let all = || a.elems.iter().flatten().map(|e| strip(&e.expr));
        let refused = all().any(|e| matches!(e, ast::Expr::Lit(ast::Lit::Str(s)) if matches!(s.value.as_str(), Some("__proto__" | "constructor"))));
        self.found |= !refused && all().any(names_it);
        a.visit_children_with(self);
    }
    /// `const p = "prototype";`
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        self.found |= d.init.as_deref().is_some_and(names_it);
        d.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
            self.found |= !matches!(strip(&m.obj), ast::Expr::Ident(i) if self.classes.contains(&*i.sym) || CLASSES.contains(&&*i.sym));
        }
        m.visit_children_with(self);
    }
    /// What the base makes of it.
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (ast::Callee::Expr(f), [x]) = (&c.callee, &c.args[..]) {
            self.found |= f.is_ident_ref_to("__protoIn") && !matches!(strip(&x.expr), ast::Expr::Ident(i) if self.classes.contains(&*i.sym));
        }
        c.visit_children_with(self);
    }
    // `F.prototype = x`
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => m.visit_children_with(self),
            t => t.visit_children_with(self),
        }
    }
}

/// Whether a program reads the prototype of a class that it holds in a
/// variable.
pub(super) fn read(files: &[Vec<ast::Stmt>]) -> bool {
    let named: HashSet<&str> = files.iter().flatten().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some(&*c.ident.sym),
        ast::Stmt::Decl(ast::Decl::Fn(f)) => Some(&*f.ident.sym),
        _ => None,
    }).collect();
    let mut read = Read { classes: &named, found: false };
    files.iter().for_each(|f| f.visit_with(&mut read));
    read.found
}

/// The classes that are values, and those of whose prototypes something is
/// stored in.
#[derive(Default)]
struct Values {
    used: HashSet<String>,
    changed: HashSet<String>,
    /// Those that are named in any way.
    named: HashSet<String>,
    /// Whether the class of an object is asked for.
    constructor: bool,
}

impl Visit for Values {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                self.used.insert(i.sym.to_string());
            }
            ast::Expr::New(n) if n.callee.is_ident() => {
                self.named.extend(n.callee.as_ident().map(|i| i.sym.to_string()));
                n.args.visit_with(self);
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.right.is_ident() => b.left.visit_with(self),
            e => e.visit_children_with(self),
        }
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.constructor |= matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor");
        match &*m.obj {
            ast::Expr::Ident(i) => _ = self.named.insert(i.sym.to_string()),
            e => e.visit_with(self),
        }
        m.prop.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.named.insert(i.sym.to_string());
    }
    fn visit_class(&mut self, c: &ast::Class) {
        if !c.super_class.as_ref().is_some_and(|p| p.is_ident()) {
            c.super_class.visit_with(self);
        }
        c.body.visit_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.changed.extend(prototype(&m.obj).map(str::to_string));
        }
        a.visit_children_with(self);
    }
}

/// `x.hasOwnProperty` as a value: the method of `Object.prototype`, if `x` has
/// no other.
struct OfAll;

impl OfAll {
    fn member(&mut self, m: &mut ast::MemberExpr) {
        m.obj.visit_mut_with(self);
        m.prop.visit_mut_with(self);
    }
}

impl VisitMut for OfAll {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(e) => match &mut **e {
                ast::Expr::Member(m) => self.member(m),
                e => e.visit_mut_with(self),
            },
            c => c.visit_mut_children_with(self),
        }
    }
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => self.member(m),
            t => t.visit_mut_children_with(self),
        }
    }
    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        match &mut *u.arg {
            ast::Expr::Member(m) if matches!(u.op, ast::UnaryOp::Delete | ast::UnaryOp::TypeOf) => self.member(m),
            e => e.visit_mut_with(self),
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Member(m) = &*e else { return };
        let ast::MemberProp::Ident(p) = &m.prop else { return };
        let (span, name, x) = (m.span, p.sym.to_string(), (*m.obj).clone());
        if prototype(&x).is_some() || matches!(strip(&x), ast::Expr::This(_)) || matches!(strip(&x), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) {
            return;
        }
        let f = super::records::ident(&function("Object", &name), span);
        *e = match &*name {
            "hasOwnProperty" | "propertyIsEnumerable" | "isPrototypeOf" => super::this::call("__ownOrOfObject", vec![x, super::records::text(&name, span), f], span),
            "toString" | "valueOf" if strip(&x).is_ident() => super::this::call("__orOfObject", vec![x, e.clone(), f], span),
            _ => return,
        };
    }
}

/// Those whose prototypes are only told apart (`__Prototype` in
/// `reflect.ts`).
const OTHERS: [&str; 26] = [
    "AggregateError", "Buffer", "Uint8Array", "Uint16Array", "Uint32Array", "Int8Array", "Int16Array", "Int32Array", "Float32Array", "Float64Array", "Uint8ClampedArray", "BigInt64Array", "BigUint64Array",
    "ArrayBuffer", "SharedArrayBuffer", "DataView", "URL", "URLSearchParams", "TextEncoder", "TextDecoder", "AbortController", "AbortSignal", "EventTarget", "Event", "WeakRef", "Iterator",
];

struct Named<'n>(&'n HashSet<String>);

impl VisitMut for Named<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let Some(c) = prototype(e).filter(|c| OTHERS.contains(c) && !self.0.contains(*c)) {
            let (name, span) = (c.to_string(), e.span());
            *e = super::this::call("__prototype", vec![super::records::ident(&name, span)], span);
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// Puts such objects in all files, and gives the methods that have functions.
/// `old` is the name that a file has for a name, and `parse` reads a text.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], old: &dyn Fn(&str) -> String, parse: &mut dyn FnMut(&str, String) -> Vec<ast::Stmt>) -> BTreeSet<(String, String)> {
    let made = of_classes(files, parse);
    let any = !made.is_empty();
    for (file, at, text) in made.into_iter().rev() {
        let mut stmts = parse("prototype.js", text);
        stmts.visit_mut_with(&mut Renamed);
        files[file].splice(at..at, stmts);
    }
    if any {
        // `C.prototype["a-b"]`
        super::prototypes::quoted(files);
    }
    let declared = super::undeclared::declared(files);
    let mut prototypes = Prototypes { declared: &declared, used: BTreeSet::new() };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut prototypes));
    let mut used = prototypes.used;
    if read(files) {
        used.extend(values(files, &declared));
    }
    if !used.is_empty() {
        let stmts = parse("prototypes.js", text(&used));
        files[0].splice(0..0, stmts);
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut OfAll));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Named(&declared)));
    let methods = join(files, old);
    if !methods.is_empty() {
        let stmts = parse("methods.js", functions(&methods));
        files[0].splice(0..0, stmts);
    }
    methods
}

/// The classes of the language that are values.
fn values(files: &[Vec<ast::Stmt>], declared: &HashSet<String>) -> Vec<&'static str> {
    let mut values = Values::default();
    files.iter().for_each(|f| f.visit_with(&mut values));
    CLASSES.into_iter().filter(|c| (values.used.contains(*c) || values.constructor && (values.named.contains(*c) || matches!(*c, "Array" | "Object" | "RegExp"))) && !declared.contains(*c)).collect()
}

/// The names of properties that something other than `this` or a known
/// prototype gets.
#[derive(Default)]
struct StoredNames {
    names: HashSet<String>,
    /// Those of functions in object literals, which an object gets if the
    /// program copies them all.
    literal: HashSet<String>,
    copies: bool,
}

impl StoredNames {
    fn all(self) -> HashSet<String> {
        let mut all = self.names;
        if self.copies {
            all.extend(self.literal);
        }
        all
    }
}

impl Visit for StoredNames {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) = &a.left {
            if a.op == ast::AssignOp::Assign && !matches!(strip(obj), ast::Expr::This(_)) && prototype(obj).is_none() {
                self.names.insert(p.sym.to_string());
            }
        }
        self.copies |= matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(_), .. })));
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let known = matches!(c.args.first(), Some(a) if a.spread.is_none() && strip(&a.expr).is_object());
        self.copies |= !known && ["assign", "defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n));
        c.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        let key = match p {
            ast::Prop::Method(m) => Some(&m.key),
            ast::Prop::KeyValue(kv) if matches!(strip(&kv.value), ast::Expr::Fn(_) | ast::Expr::Arrow(_)) => Some(&kv.key),
            _ => None,
        };
        self.literal.extend(key.and_then(super::objects::prop_name));
        p.visit_children_with(self);
    }
}

/// What the name of a method gets that the program can replace, for the one
/// that the class has at first.
const FIRST: &str = "%first";

/// Lets the program replace those methods of a class whose names it stores
/// somewhere: the method calls what the prototype got, if there is something.
fn replaceable(name: &str, class: &mut ast::Class, stored: &HashSet<String>, related: &dyn Fn(&str) -> bool, parse: &mut dyn FnMut(&str, String) -> Vec<ast::Stmt>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut more = Vec::new();
    for m in &mut class.body {
        let ast::ClassMember::Method(m) = m else { continue };
        let ast::PropName::Ident(key) = &mut m.key else { continue };
        if m.is_static || m.kind != ast::MethodKind::Method || !stored.contains(&*key.sym) || key.sym.starts_with('@') && *key.sym != *"@iterator" {
            continue;
        }
        let x = key.sym.to_string();
        let rest = m.function.params.iter().any(|p| matches!(p.pat, ast::Pat::Rest(_)));
        let (params, args) = if rest {
            ("...a".into(), "...a".to_string())
        } else if related(&x) {
            let names: Vec<String> = (0..m.function.params.len()).map(|i| format!("p{i}")).collect();
            (names.join(", "), names.join(", "))
        } else {
            (String::new(), "...arguments".into())
        };
        let text = format!("class C {{ {x}({params}) {{ const f = __protoNow({}, {}); return f === undefined ? this.{x}{FIRST}({args}) : __callThis(f, this, [{args}]); }} }}\n", quoted(name), quoted(&x));
        let mut stmts = parse("replaced.js", text.replace('%', RENAMED).replace('@', AT));
        stmts.visit_mut_with(&mut Renamed);
        let Some(ast::Stmt::Decl(ast::Decl::Class(c))) = stmts.pop() else { continue };
        for new in c.class.body {
            if let ast::ClassMember::Method(mut new) = new {
                new.is_override = m.is_override;
                more.push(ast::ClassMember::Method(new));
            }
        }
        key.sym = format!("{x}{FIRST}").into();
        out.insert(x);
    }
    class.body.extend(more);
    out
}

/// `C.prototype` as a value, for classes of the program: puts a variable in
/// its place, and gives the text of its declaration with where it belongs,
/// the file and the statement.
fn of_classes(files: &mut [Vec<ast::Stmt>], parse: &mut dyn FnMut(&str, String) -> Vec<ast::Stmt>) -> Vec<(usize, usize, String)> {
    let mut values = Values::default();
    files.iter().for_each(|f| f.visit_with(&mut values));
    let all: HashMap<String, (usize, usize)> = files
        .iter()
        .enumerate()
        .flat_map(|(f, s)| s.iter().enumerate().filter_map(move |(i, s)| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some((c.ident.sym.to_string(), (f, i))) } else { None }))
        // The base keeps the prototypes of its own, which are there once their
        // file runs.
        .filter(|(n, _)| !values.changed.contains(n) && !super::base::is_bridge(n))
        .collect();
    let methods: HashMap<String, (Option<String>, HashSet<String>)> = files
        .iter()
        .flatten()
        .filter_map(|s| {
            let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { return None };
            let names = c.class.body.iter().filter_map(|m| if let ast::ClassMember::Method(m) = m { super::objects::prop_name(&m.key).filter(|_| !m.is_static) } else { None });
            Some((c.ident.sym.to_string(), (c.class.super_class.as_deref().and_then(|p| p.as_ident()).map(|p| p.sym.to_string()), names.collect())))
        })
        .collect();
    let mut whole = Whole { classes: &all, methods: &methods, replaced: HashMap::new(), used: BTreeSet::new() };
    let read = read(files);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut whole));
    let (opened, listed) = super::reach::opened(files);
    whole.used.extend(opened.into_iter().filter(|c| all.contains_key(c)));
    if !whole.used.is_empty() {
        let mut stored = StoredNames::default();
        files.iter().for_each(|f| f.visit_with(&mut stored));
        let stored = stored.all();
        for name in &whole.used {
            let (f, i) = all[name];
            let ast::Stmt::Decl(ast::Decl::Class(c)) = &mut files[f][i] else { continue };
            // Methods that others override, or that do so, have the same
            // parameters as these.
            let line = |c: &String| {
                let mut out = vec![c.clone()];
                while let Some(p) = out.last().and_then(|at| methods.get(at)).and_then(|m| m.0.clone()).filter(|p| !out.contains(p)) {
                    out.push(p);
                }
                out
            };
            let above = line(name);
            let related: HashSet<&String> = methods.iter().filter(|(c, _)| *c != name && (above.contains(c) || line(c).contains(name))).flat_map(|(_, m)| &m.1).collect();
            let names = replaceable(name, &mut c.class, &stored, &|x| related.contains(&x.to_string()), parse);
            whole.replaced.insert(name.clone(), names);
        }
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut whole));
    }
    let replaced = std::mem::take(&mut whole.replaced);
    let mut used = whole.used;
    // Those that get something with a computed name: `C.prototype[s] = x`.
    let mut open = used.clone();
    open.extend(super::grown::put(files));
    used.extend(listed.into_iter().filter(|c| all.contains_key(c)));
    if read {
        used.extend(all.keys().filter(|n| values.constructor || values.used.contains(*n)).cloned());
    }
    let top: HashSet<String> = files.iter().flat_map(|f| super::nested::direct(f.iter())).collect();
    // Those that they extend, too.
    let mut out: Vec<(String, (usize, usize), Option<String>, String)> = Vec::new();
    let mut left: Vec<String> = used.into_iter().collect();
    let mut done = HashSet::new();
    while let Some(name) = left.pop() {
        let at = all[&name];
        if !done.insert(name.clone()) {
            continue;
        }
        let ast::Stmt::Decl(ast::Decl::Class(c)) = &files[at.0][at.1] else { continue };
        let parent = c.class.super_class.as_deref().and_then(|p| strip(p).as_ident()).map(|p| p.sym.to_string()).filter(|p| all.contains_key(p));
        let under = match c.class.super_class.as_deref().map(strip) {
            None => "Object.prototype".into(),
            Some(ast::Expr::Ident(p)) if all.contains_key(&*p.sym) => {
                left.push(p.sym.to_string());
                stands(&p.sym)
            }
            Some(ast::Expr::Ident(p)) if super::undeclared::of_node(&p.sym) => format!("{}.prototype", p.sym),
            // One of a module of Node.
            Some(ast::Expr::Ident(_)) => "Object.prototype".into(),
            Some(_) => continue,
        };
        let mut members: Vec<(String, [Option<String>; 3])> = Vec::new();
        let mut enumerable = HashSet::new();
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(key) = super::objects::prop_name(&m.key).filter(|_| !m.is_static) else { continue };
            // An older one, which only the program's own functions call.
            if key.contains('%') && !key.starts_with('%') {
                continue;
            }
            let k = quoted(&key);
            // The one that the class has, where instances can have others
            // (`own_methods.rs`): `this` can be something else here.
            let behind = format!("{key}{}", super::own_methods::OWN);
            let own = if c.class.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && super::objects::prop_name(&m.key).is_some_and(|k| k == behind))) {
                behind
            } else if replaced.get(&name).is_some_and(|r| r.contains(&key)) {
                format!("{key}{FIRST}")
            } else {
                key.clone()
            };
            let (i, text) = match m.kind {
                ast::MethodKind::Method if !key.starts_with(|c: char| c.is_ascii_digit()) && key.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$')) => (0, format!("{name}.prototype.{own}")),
                ast::MethodKind::Method => (0, format!("{name}.prototype[{}]", quoted(&own))),
                ast::MethodKind::Getter => (1, same_for_all(&m.function, &top).map_or_else(|| getter(&name, &key), |x| format!("function () {{ return {x}; }}"))),
                ast::MethodKind::Setter => (2, format!("function (v) {{ this[{k}] = v; }}")),
            };
            let at = members.iter().position(|m| m.0 == key).unwrap_or_else(|| {
                members.push((key.clone(), [None, None, None]));
                members.len() - 1
            });
            if m.is_override {
                enumerable.insert(members[at].0.clone());
            }
            members[at].1[i] = Some(text);
        }
        let members: Vec<String> = members
            .into_iter()
            .map(|(key, parts)| {
                let [value, get, set] = parts.map(|p| p.unwrap_or("undefined".into()));
                let shown = if enumerable.contains(&key) { ", true" } else { "" };
                format!("[{}, {value}, {get}, {set}{shown}]", quoted(&key))
            })
            .collect();
        let mut text = format!("const {} = __asPrototype({name}, {under}, [{}]);\n", stands(&name), members.join(", "));
        if open.contains(&name) {
            // Calls of the methods that it has do not look there.
            let (mut taken, mut at) = (BTreeSet::from(["constructor".to_string()]), Some(name.clone()));
            for _ in 0..1000 {
                let Some((parent, names)) = at.as_ref().and_then(|c| methods.get(c)) else { break };
                taken.extend(names.iter().cloned());
                at = parent.clone();
            }
            let taken: Vec<String> = taken.iter().filter(|n| !replaced.get(&name).is_some_and(|r| r.contains(*n))).map(|n| quoted(n)).collect();
            text += &format!("{}({}, {}, [{}]);\n", super::grown::OPEN, quoted(&name), stands(&name), taken.join(", "));
        }
        out.push((name, (at.0, at.1 + 1), parent, text.replace('%', RENAMED)));
    }
    let early = early(files, &out);
    for (name, own, ..) in &mut out {
        if let Some(at) = early.get(name) {
            own.1 = own.1.min(*at);
        }
    }
    made(files, &done, &open);
    // The prototype of a parent that comes later, as the copies of `bases.rs`
    // can have, is made first.
    let mut texts: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let mut at: HashMap<String, (usize, usize)> = HashMap::new();
    while !out.is_empty() {
        let before = out.len();
        out.retain(|(name, own, parent, text)| {
            let place = match parent {
                Some(p) => match at.get(p) {
                    Some(&p) => p.max(*own),
                    None => return true,
                },
                None => *own,
            };
            texts.entry(place).or_default().push_str(text);
            at.insert(name.clone(), place);
            false
        });
        if out.len() == before {
            break;
        }
    }
    texts.into_iter().map(|((f, i), t)| (f, i, t)).collect()
}

/// The first statement that uses the prototype of a class, or of one that
/// extends it, where that comes before the class: a function can stand below.
fn early(files: &[Vec<ast::Stmt>], all: &[(String, (usize, usize), Option<String>, String)]) -> HashMap<String, usize> {
    struct Uses<'n> {
        names: HashMap<String, &'n str>,
        found: HashSet<&'n str>,
    }
    impl Visit for Uses<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.found.extend(self.names.get(&*i.sym));
        }
    }
    let mut out: HashMap<String, usize> = HashMap::new();
    for (n, file) in files.iter().enumerate() {
        let here: HashMap<&str, (usize, Option<&str>)> = all.iter().filter(|c| c.1.0 == n).map(|c| (&*c.0, (c.1.1, c.2.as_deref()))).collect();
        let last = here.values().map(|c| c.0).max().unwrap_or(0);
        let mut uses = Uses { names: here.keys().map(|c| (stands(c), *c)).collect(), found: HashSet::new() };
        for (i, s) in file.iter().enumerate().take(last) {
            if matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_))) {
                continue;
            }
            s.visit_with(&mut uses);
            for name in uses.found.drain() {
                let mut at = Some(name);
                for _ in 0..1000 {
                    let Some((own, parent)) = at.and_then(|c| here.get(c)) else { break };
                    if i < *own {
                        out.entry(at.expect("it is there").into()).or_insert(i);
                    }
                    at = *parent;
                }
            }
        }
    }
    out
}

/// A class in a function has a prototype for each that the function makes, where
/// `captures.rs` keeps the class of an instance: after `%of.f = C%bound`, and
/// in the constructors of those that are `open`.
fn made(files: &mut [Vec<ast::Stmt>], classes: &HashSet<String>, open: &BTreeSet<String>) {
    struct Made<'a> {
        classes: &'a HashSet<String>,
        /// The class that each `C%bound` makes.
        bound: HashMap<String, String>,
    }
    fn assigned(s: &ast::Stmt) -> Option<&ast::AssignExpr> {
        match s {
            ast::Stmt::Expr(e) => e.expr.as_assign(),
            _ => None,
        }
    }
    /// `() => name`: that of a copy whose parent comes later is not there yet.
    fn late(name: &str, span: swc_common::Span) -> ast::Expr {
        let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(super::records::ident(name, span))));
        ast::Expr::Arrow(ast::ArrowExpr { span, body, ..Default::default() })
    }
    impl VisitMut for Made<'_> {
        fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
            stmts.iter().for_each(|s| super::captures::bound_in(s, &mut self.bound));
            let mut at = 0;
            while at < stmts.len() {
                let class = super::captures::given(&stmts[at], &self.bound).filter(|c| self.classes.contains(&c.1));
                at += 1;
                if let Some((bound, class)) = class {
                    let span = bound.span;
                    let args = vec![ast::Expr::Ident(bound), late(&stands(&class), span), super::records::text(&class, span)];
                    stmts.insert(at, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(super::this::call("__protoMade", args, span)) }));
                    at += 1;
                }
            }
            stmts.visit_mut_children_with(self);
        }
    }
    let mut makes = Made { classes, bound: HashMap::new() };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut makes));
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        if !open.contains(&*c.ident.sym) || !classes.contains(&*c.ident.sym) {
            continue;
        }
        for m in &mut c.class.body {
            let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) = m else { continue };
            let of = b.stmts.iter().enumerate().find_map(|(i, s)| {
                let of = assigned(s)?.right.as_ident().filter(|m| m.sym.starts_with("%of"))?;
                Some((i, of.clone()))
            });
            if let Some((i, of)) = of {
                let span = of.span;
                let args = vec![ast::Expr::This(ast::ThisExpr { span }), ast::Expr::Ident(of)];
                // The constructor of the parent gives the table of its own class.
                let above = b.stmts.iter().position(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)))));
                b.stmts.insert(above.map_or(i, |at| at.max(i)) + 1, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(super::this::call("__protoOn", args, span)) }));
            }
        }
    }
}

/// For `%` in the names of classes that share theirs with another file's,
/// which cannot be parsed.
const RENAMED: &str = "$pc$";

/// The same for the `@` of `@iterator`.
const AT: &str = "$at$";

struct Renamed;

/// The name that `text` stands for, if that is another.
fn renamed(text: &str) -> Option<String> {
    (text.contains(RENAMED) || text.contains(AT)).then(|| text.replace(RENAMED, "%").replace(AT, "@"))
}

impl VisitMut for Renamed {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some(x) = renamed(&i.sym) {
            i.sym = x.into();
        }
    }
    fn visit_mut_ident_name(&mut self, i: &mut ast::IdentName) {
        if let Some(x) = renamed(&i.sym) {
            i.sym = x.into();
        }
    }
    fn visit_mut_str(&mut self, s: &mut ast::Str) {
        if let Some(x) = renamed(&s.value.to_string_lossy()) {
            s.value = x.into();
            s.raw = None;
        }
    }
}

/// `text` as a string of JavaScript.
fn quoted(text: &str) -> String {
    format!("{text:?}")
}
