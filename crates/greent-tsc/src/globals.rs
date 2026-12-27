//! What the language gives by name, as values in JavaScript: `const m = Math`,
//! `{ setTimeout }` and `globalThis`. An object with the functions stands for
//! `Math`, `JSON`, `console` and `globalThis`, and an arrow function for the
//! others.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::undeclared;

/// Functions, and their parameters as values.
const FUNCTIONS: [(&str, &str); 19] = [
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
const CLASSES: [&str; 14] = ["String", "Number", "Boolean", "Object", "Array", "Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "Map", "Set", "WeakMap", "Date"];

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

struct Values {
    declared: HashSet<String>,
    stored: HashSet<String>,
    used: BTreeSet<&'static str>,
}

impl Values {
    /// The name of the object or function that stands for `name`.
    fn stands(&mut self, name: &str) -> Option<String> {
        if self.declared.contains(name) {
            return None;
        }
        let known = if is_global(name) {
            "globalThis"
        } else {
            let all = ["Math", "JSON", "console"].into_iter().chain(FUNCTIONS.iter().map(|f| f.0));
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

impl VisitMut for Values {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                if self.stored.contains(&*i.sym) && !self.declared.contains(&*i.sym) {
                    *e = self.of_global(&i.sym.clone(), i.span);
                } else if let Some(n) = self.stands(&i.sym) {
                    i.sym = n.into();
                }
                return;
            }
            ast::Expr::Member(m) => {
                self.visit_mut_member_expr(m);
                return;
            }
            ast::Expr::Call(c) => {
                match &mut c.callee {
                    ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if !self.stored.contains(&*i.sym)) => {}
                    // `Math[f](x)` is for `by_name.rs`.
                    ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if m.prop.is_computed() && matches!(&*m.obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Math" | "JSON" | "console"))) => {
                        if let ast::Expr::Member(m) = &mut **f {
                            m.prop.visit_mut_with(self);
                        }
                    }
                    f => f.visit_mut_with(self),
                }
                c.args.visit_mut_with(self);
                return;
            }
            ast::Expr::New(n) if matches!(&*n.callee, ast::Expr::Ident(_)) => {
                n.args.visit_mut_with(self);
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
                        if self.stored.contains(&*o.sym) {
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
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) -> Option<String> {
    let mut said = Said::default();
    files.iter().for_each(|f| f.visit_with(&mut said));
    let declared = undeclared::declared(files);
    if said.value && !declared.contains("globalThis") {
        // It can have any other name, such as `root`.
        said.stored.extend(std::mem::take(&mut said.everywhere));
    }
    let mut values = Values { declared, stored: said.stored, used: BTreeSet::new() };
    values.stored.retain(|n| !undeclared::of_node(n));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut values));
    if values.used.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    if values.used.contains("globalThis") {
        for n in ["Math", "JSON", "console"].into_iter().chain(FUNCTIONS.iter().map(|f| f.0)) {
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
            "setTimeout" | "setInterval" => format!("{name}(() => f(...a), ms)"),
            "setImmediate" => format!("{name}(() => f(...a))"),
            _ => format!("{name}({params})"),
        };
        let _ = writeln!(out, "const {} = ({params}) => {call};", value(name));
    }
    let given = |of: &str, names: &[&str]| names.iter().filter(|n| said.names.contains(**n)).map(|n| format!("{n}: {of}.{n}")).collect::<Vec<_>>().join(", ");
    for (name, members) in [("Math", format!("{CONSTANTS}, {}", given("Math", &MATH))), ("JSON", given("JSON", &["parse", "stringify"])), ("console", given("console", &CONSOLE))] {
        if values.used.contains(name) {
            let _ = writeln!(out, "const {} = {{ {members} }};", value(name));
        }
    }
    if values.used.contains("globalThis") {
        let name = value("globalThis");
        let _ = writeln!(out, "const {name} = {{ {} }};\n{name}.globalThis = {name};", members.join(", "));
    }
    Some(out)
}
