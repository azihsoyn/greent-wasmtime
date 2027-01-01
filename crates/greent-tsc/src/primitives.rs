//! `valueOf`, `[Symbol.toPrimitive]` and the `toString` of object literals in
//! JavaScript: what an object is to an operator. A program that defines one
//! gets `__primitive` in its library, and calls of it where the library turns
//! values into numbers and strings. Others do not have it.

use std::collections::BTreeSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::objects::prop_name;

pub(super) const TO_PRIMITIVE: &str = "@@:Symbol.toPrimitive";
pub(super) const TAG: &str = "@@:Symbol.toStringTag";
/// The function of the library that says that the program has one of these.
pub(super) const PRIMITIVE: &str = "__primitive";

/// The key that `Object.defineProperty(x, key, ...)` defines, or `__member`,
/// which defines the methods of classes on the common base (`base.rs`).
pub(super) fn defined_key(c: &ast::CallExpr) -> Option<String> {
    if !super::is_member(&c.callee, "Object", "defineProperty") && !matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__member")) {
        return None;
    }
    let key = super::strip(&c.args.get(1)?.expr);
    super::symbols::key_of(key).or_else(|| match key {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    })
}

#[derive(Default)]
struct Defined(BTreeSet<String>);

impl Visit for Defined {
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        if !m.is_static && m.kind == ast::MethodKind::Method {
            self.0.extend(prop_name(&m.key).filter(|n| n == "valueOf" || n == TO_PRIMITIVE));
        }
        m.visit_children_with(self);
    }
    /// `new String(x)`, whose class is in the library.
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__wrapped")) {
            self.0.insert("valueOf".into());
        }
        self.0.extend(defined_key(c).filter(|n| ["valueOf", "toString", TO_PRIMITIVE].contains(&n.as_str())));
        c.visit_children_with(self);
    }
    /// `o.valueOf = ...`
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            let key = match &m.prop {
                ast::MemberProp::Ident(p) => Some(p.sym.to_string()),
                ast::MemberProp::Computed(c) => prop_name(&ast::PropName::Computed(c.clone())),
                _ => None,
            };
            self.0.extend(key.filter(|n| ["valueOf", "toString", TO_PRIMITIVE].contains(&n.as_str())));
        }
        a.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        let key = match p {
            ast::Prop::KeyValue(p) => prop_name(&p.key),
            ast::Prop::Method(m) => prop_name(&m.key),
            _ => None,
        };
        self.0.extend(key.filter(|n| ["valueOf", "toString", TO_PRIMITIVE].contains(&n.as_str())));
        p.visit_children_with(self);
    }
}

/// Which of these methods the program defines.
pub(super) fn defined(files: &[Vec<ast::Stmt>]) -> BTreeSet<String> {
    let mut found = Defined::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// What `[Symbol.toPrimitive]` is given, by the numbers `__ownPrimitive` takes.
pub(super) const HINTS: [&str; 3] = ["default", "string", "number"];

/// The library for the typed files `body`, where the compiler finds the
/// methods of a class, if JavaScript has not asked for its own.
pub(super) fn typed(mut text: String, body: &[ast::ModuleItem]) -> String {
    let mut found = Defined::default();
    body.iter().for_each(|i| i.visit_with(&mut found));
    found.0.remove("toString");
    if !found.0.is_empty() && !text.contains("function __primitive(") {
        text = text.replace("//% ", "")
            + "function __primitive(x: unknown, how: string): unknown { return __kind(x) !== 7 || __typeName(x) === \"__BigInt\" ? x : __ownPrimitive(x, how === \"string\" ? 1 : how === \"number\" ? 2 : 0); }\n\
               function __textOf(x: unknown): string { return __text(__primitive(x, \"default\")); }\n";
    }
    let mut tags = Tags(TAG, false);
    body.iter().for_each(|i| i.visit_with(&mut tags));
    if tags.1 && !text.contains("function __tagOf(") {
        text = text.replace("//%t ", "")
            + "function __tagOf(x: unknown): string { const tag: unknown = __kind(x) !== 7 ? null : __ownTag(x); return typeof tag === \"string\" ? tag : \"\"; }\n";
    }
    let mut custom = Tags(CUSTOM, false);
    body.iter().for_each(|i| i.visit_with(&mut custom));
    if custom.1 && !text.contains("function __ownInspect(") {
        text = text.replace("//%k ", "")
            + "function __ownInspect(x: unknown, level: number): string | null { const v: unknown = __ownCustom(x, 2 - level); return v === x ? null : v !== null && typeof v === \"object\" ? __inspect(v) : __text(v); }\n";
    }
    text
}

/// Whether a class of the program extends `Date`.
pub(super) fn extends_date(body: &[ast::ModuleItem]) -> bool {
    struct Extends(bool);
    impl Visit for Extends {
        fn visit_class(&mut self, c: &ast::Class) {
            self.0 |= c.super_class.as_deref().is_some_and(|p| super::strip(p).is_ident_ref_to("Date"));
            c.visit_children_with(self);
        }
    }
    let mut found = Extends(false);
    body.iter().for_each(|i| i.visit_with(&mut found));
    found.0
}

/// The key of `util.inspect.custom`.
pub(super) const CUSTOM: &str = "@@:for:nodejs.util.inspect.custom";

struct Tags(&'static str, bool);

impl Visit for Tags {
    /// `Object.defineProperty(P.prototype, Symbol.toStringTag, { ... })`
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // On the common base, a class can have it from a variable.
        self.1 |= defined_key(c).is_some_and(|k| k == self.0) || super::base::on() && super::symbols::key_of(&ast::Expr::Call(c.clone())).is_some_and(|k| k == self.0);
        c.visit_children_with(self);
    }
    fn visit_prop_name(&mut self, p: &ast::PropName) {
        // `desugar.rs` has renamed the getters.
        self.1 |= prop_name(p).is_some_and(|n| n.strip_prefix("get.").unwrap_or(&n) == self.0);
        p.visit_children_with(self);
    }
    fn visit_member_prop(&mut self, p: &ast::MemberProp) {
        self.1 |= matches!(p, ast::MemberProp::Ident(p) if &*p.sym == self.0);
        p.visit_children_with(self);
    }
}

/// Whether the program names a property with this key, such as `TAG`.
pub(super) fn has_key(files: &[Vec<ast::Stmt>], key: &'static str) -> bool {
    let mut found = Tags(key, false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.1
}

/// The library with the methods for `util.inspect.custom` called, in the lines
/// that start with `//%k `.
pub(super) fn customized(text: &str, named: &str) -> String {
    text.replace("//%k ", "")
        + &format!(
            "function __ownInspect(x: unknown, level: number): string | null {{ const of: any = x, f: any = of.{named}; if (typeof f !== \"function\") return null;\n\
             const options: any = {{ depth: 2 - level }}, inspect: any = (v: any) => __inspect(v), v: any = __callThis(f, x, [2 - level, options, inspect]);\n\
             return v === x ? null : v !== null && typeof v === \"object\" ? __inspect(v) : __text(v); }}\n"
        )
}

/// The library with those tags read, in the lines that start with `//%t `.
pub(super) fn tagged(text: &str, named: &str) -> String {
    let mut out = String::with_capacity(text.len() + 256);
    for line in text.lines() {
        out.push_str(line.trim_start().strip_prefix("//%t ").unwrap_or(line));
        out.push('\n');
    }
    out + &format!("function __tagOf(x: unknown): string {{ if (__kind(x) !== 7) return \"\"; const of: any = x, tag: unknown = of.{named}; return typeof tag === \"string\" ? tag : \"\"; }}\n")
}

/// The library with these methods called; `named` stands for the method with
/// a name that cannot be written after a dot.
pub(super) fn library(text: &str, defined: &BTreeSet<String>, named: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1024);
    for line in text.lines() {
        match line.trim_start().strip_prefix("//% ") {
            Some(code) => out.push_str(code),
            None => out.push_str(line),
        }
        out.push('\n');
    }
    let given = |f: &str, how: &str| format!(" {{ const f: any = of.{f}; if (typeof f === \"function\") {{ const p: any = __callThis(f, x, [{how}]); if (__kind(p) < 5 || __typeName(p) === \"__BigInt\") return p; }} }}");
    let first = if defined.contains(TO_PRIMITIVE) { given(named, "how") } else { String::new() };
    let of_errors = if text.contains("\nfunction __errorsText(") { " { const e: unknown = __errorsText(x); if (e !== undefined) return e; }" } else { "" };
    let (value, text) = (given("valueOf", ""), format!("{of_errors}{}", given("toString", "")));
    out.push_str(&format!(
        "function {PRIMITIVE}(x: unknown, how: string): unknown {{\n\
         if (__kind(x) !== 7) return x;\n\
         const name = __typeName(x);\n\
         if (name === \"Date\" || name === \"__Symbol\" || name === \"__BigInt\" || name === \"RegExp\") return x;\n\
         const of: any = x;{first}\n\
         if (how === \"string\") {{{text} }} else {{{value}{text} }}\n\
         return x;\n}}\n\
         function __textOf(x: unknown): string {{ return __text({PRIMITIVE}(x, \"default\")); }}\n"
    ));
    out
}
