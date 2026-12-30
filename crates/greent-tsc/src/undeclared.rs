//! Names that JavaScript reads and that nothing declares: a program throws a
//! `ReferenceError` when it comes there. A name that Node has, and that is not
//! supported here, stays an error of the compiler.

use std::collections::{BTreeSet, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{strip, Compiler, Func};

/// The global names of Node that there are here, those of a CommonJS module,
/// and those of the language that are no variables. JavaScript that uses
/// another name, such as `ReadableStream`, throws a `ReferenceError` when it
/// does.
const NODE: &str = "Object Function Array Number parseFloat parseInt Infinity NaN undefined Boolean String Symbol Date Promise RegExp Error AggregateError EvalError \
    RangeError ReferenceError SyntaxError TypeError URIError globalThis JSON Math Intl ArrayBuffer Atomics Uint8Array Int8Array Uint16Array Int16Array \
    Uint32Array Int32Array BigUint64Array BigInt64Array Uint8ClampedArray Float32Array Float64Array DataView Map BigInt Set Iterator WeakMap WeakSet Proxy \
    Reflect FinalizationRegistry WeakRef decodeURI decodeURIComponent encodeURI encodeURIComponent escape unescape eval isFinite isNaN console process \
    global Buffer clearImmediate setImmediate URL URLSearchParams DOMException QuotaExceededError AbortController AbortSignal Event EventTarget \
    CustomEvent TextEncoder TextDecoder clearInterval clearTimeout setInterval setTimeout queueMicrotask structuredClone atob btoa performance crypto \
    SharedArrayBuffer require module exports __filename __dirname arguments";

/// The names that expressions read, and those that anything declares.
#[derive(Default)]
struct Found {
    read: HashSet<String>,
    declared: HashSet<String>,
    stored: HashSet<String>,
}

impl Visit for Found {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => {
                self.read.insert(i.sym.to_string());
            }
            ast::Expr::Fn(f) => self.declared.extend(f.ident.iter().map(|i| i.sym.to_string())),
            ast::Expr::Class(c) => self.declared.extend(c.ident.iter().map(|i| i.sym.to_string())),
            _ => {}
        }
        e.visit_children_with(self);
    }
    fn visit_import_specifier(&mut self, i: &ast::ImportSpecifier) {
        self.declared.insert(i.local().sym.to_string());
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declared.insert(i.sym.to_string());
        i.visit_children_with(self);
    }
    /// `{ a }` and `{ a = 1 }`
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared.insert(p.key.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        // `x += 1` reads it first.
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left else { return a.visit_children_with(self) };
        if a.op == ast::AssignOp::Assign {
            self.stored.insert(i.sym.to_string());
        }
        a.right.visit_with(self);
    }
    fn visit_decl(&mut self, d: &ast::Decl) {
        let name = match d {
            ast::Decl::Fn(f) => Some(&f.ident),
            ast::Decl::Class(c) => Some(&c.ident),
            ast::Decl::TsEnum(e) => Some(&e.id),
            _ => None,
        };
        self.declared.extend(name.map(|i| i.sym.to_string()));
        d.visit_children_with(self);
    }
}

/// The names that `x = 1` stores in and that nothing declares.
pub(super) fn only_stored(stmts: &[ast::Stmt]) -> BTreeSet<String> {
    let mut found = Found::default();
    stmts.visit_with(&mut found);
    let Found { declared, stored, .. } = found;
    stored.into_iter().filter(|n| !declared.contains(n) && !of_node(n)).collect()
}

/// Whether Node has this name.
pub(super) fn of_node(name: &str) -> bool {
    NODE.split_whitespace().any(|n| n == name)
}

/// The names that these files declare anywhere.
pub(super) fn declared(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    let mut found = Found::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.declared
}

/// The names that `module` declares anywhere.
pub(super) fn declared_in(module: &ast::Module) -> HashSet<String> {
    let mut found = Found::default();
    module.visit_with(&mut found);
    found.declared
}

/// The names that `module` reads and does not declare anywhere, also not in
/// another function, without those of Node and of this compiler.
pub(super) fn names(module: &ast::Module) -> HashSet<String> {
    let mut found = Found::default();
    module.visit_with(&mut found);
    let node: HashSet<&str> = NODE.split_whitespace().collect();
    let Found { read, declared, stored } = found;
    read.into_iter().filter(|n| !declared.contains(n) && !stored.contains(n) && !node.contains(&**n) && !n.starts_with("__") && !n.contains(['%', '@', '$', '.'])).collect()
}

impl Compiler<'_> {
    /// Whether nothing has this name, and the code is JavaScript or asks for
    /// it with `typeof`.
    pub(super) fn is_absent(&self, func: &Func, name: &str) -> bool {
        if self.absent.borrow().contains(name) {
            return true;
        }
        self.loose_arrays(func) && self.nowhere.contains(name) && self.is_unknown_name(func, name)
    }
}

/// `hasOwnProperty.call(x, k)`: the global object inherits these from
/// `Object.prototype`. Also `new Object()`.
struct OfGlobal;

impl swc_ecma_visit::VisitMut for OfGlobal {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(e, self);
        plain_object(e);
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(m, self);
        let ast::Expr::Ident(i) = &*m.obj else { return };
        let calls = matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "call" | "apply" | "bind"));
        if calls && OF_GLOBAL.contains(&&*i.sym) {
            let part = |obj: ast::Expr, name: &str| ast::Expr::Member(ast::MemberExpr { span: i.span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), i.span)) });
            m.obj = Box::new(part(part(super::records::ident("Object", i.span), "prototype"), &i.sym));
        }
    }
}

/// `new Object()` as `{}`, and `new Object(x)` as `Object(x)`.
pub(super) fn plain_object(e: &mut ast::Expr) {
    let ast::Expr::New(n) = e else { return };
    if !matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Object") {
        return;
    }
    let args = n.args.take().unwrap_or_default();
    *e = match args.is_empty() {
        true => ast::Expr::Object(ast::ObjectLit { span: n.span, props: Vec::new() }),
        false => ast::Expr::Call(ast::CallExpr { span: n.span, callee: ast::Callee::Expr(n.callee.clone()), args, ..Default::default() }),
    };
}

const OF_GLOBAL: [&str; 3] = ["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable"];

pub(super) fn of_global(module: &mut ast::Module) {
    let own = declared_in(module);
    if !own.contains("Object") && !OF_GLOBAL.iter().any(|n| own.contains(*n)) {
        swc_ecma_visit::VisitMutWith::visit_mut_with(module, &mut OfGlobal);
    }
}

/// `X` in `typeof X === "undefined"`
fn asked_for(e: &ast::Expr) -> Option<&ast::Ident> {
    let ast::Expr::Bin(b) = strip(e) else { return None };
    let (ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq, ast::Expr::Unary(u), ast::Expr::Lit(ast::Lit::Str(s))) = (b.op, strip(&b.left), strip(&b.right)) else { return None };
    match strip(&u.arg) {
        ast::Expr::Ident(i) if u.op == ast::UnaryOp::TypeOf && s.value == *"undefined" => Some(i),
        _ => None,
    }
}

/// `if (typeof X === "undefined") { P.prototype = ...; }` for an `X` that
/// nothing has, which only the page around would give: without the `if`, so
/// that the statements say what the class is.
struct Settled(HashSet<String>);

impl VisitMut for Settled {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let stores = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(_)));
        let fits = |s: &ast::Stmt| match s {
            ast::Stmt::If(ast::IfStmt { test, cons, alt: None, .. }) => asked_for(test).is_some_and(|x| self.0.contains(&*x.sym)) && matches!(&**cons, ast::Stmt::Block(b) if b.stmts.iter().all(stores)),
            _ => false,
        };
        if !stmts.iter().any(fits) {
            return;
        }
        for s in std::mem::take(stmts) {
            match s {
                ast::Stmt::If(i) if fits(&ast::Stmt::If(i.clone())) => {
                    if let ast::Stmt::Block(b) = *i.cons {
                        stmts.extend(b.stmts);
                    }
                }
                s => stmts.push(s),
            }
        }
    }
}

pub(super) fn settled(module: &mut ast::Module) {
    module.visit_mut_with(&mut Settled(names(module)));
}
