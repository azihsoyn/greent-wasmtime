//! What JavaScript asks about the language itself, answered when compiling:
//! `typeof Symbol === "function"`, `Object.hasOwn || function ...`,
//! `if (Error.captureStackTrace)`. Published code does so to run in old
//! browsers. What is not chosen is dropped.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

const CLASSES: &str = "Function Object Array Number String Boolean Symbol Date Promise RegExp Error TypeError RangeError SyntaxError ReferenceError EvalError URIError Map Set WeakMap WeakSet \
    WeakRef FinalizationRegistry Proxy ArrayBuffer DataView Int8Array Uint8Array Uint8ClampedArray Int16Array Uint16Array Int32Array Uint32Array Float32Array Float64Array BigInt64Array BigUint64Array BigInt \
    TextEncoder TextDecoder URL URLSearchParams Buffer AbortController AbortSignal Event EventTarget CustomEvent";
const FUNCTIONS: &str = "setTimeout setInterval setImmediate clearTimeout clearInterval clearImmediate queueMicrotask structuredClone parseInt parseFloat isNaN isFinite \
    encodeURIComponent decodeURIComponent encodeURI decodeURI escape unescape atob btoa";
const OBJECTS: &str = "Atomics Math JSON console Reflect Intl performance globalThis process";
/// Names of Node or of browsers that programs do not have here.
const ABSENT: &str = "MessageChannel BroadcastChannel fetch window document navigator screen CSS localStorage sessionStorage XMLHttpRequest \
    ActiveXObject importScripts define Deno Bun requestAnimationFrame msCrypto WebAssembly UIEvent MouseEvent KeyboardEvent";
/// Members of those that there are.
const MEMBERS: [(&str, &str); 12] = [
    ("Object", "keys values entries fromEntries freeze isFrozen seal isSealed preventExtensions isExtensible is assign hasOwn create setPrototypeOf defineProperty defineProperties getPrototypeOf \
        getOwnPropertyNames getOwnPropertySymbols getOwnPropertyDescriptor getOwnPropertyDescriptors prototype"),
    ("Array", "isArray from of prototype"),
    ("ArrayBuffer", "isView prototype"),
    ("Number", "isInteger isSafeInteger isNaN isFinite parseFloat parseInt MAX_SAFE_INTEGER MIN_SAFE_INTEGER MAX_VALUE EPSILON prototype"),
    ("String", "fromCharCode fromCodePoint raw prototype"),
    ("Error", "captureStackTrace prototype"),
    ("Symbol", "for keyFor iterator asyncIterator toPrimitive toStringTag hasInstance prototype"),
    ("Date", "now parse UTC prototype"),
    ("Promise", "resolve reject all allSettled race any withResolvers prototype"),
    ("Buffer", "from alloc allocUnsafe allocUnsafeSlow concat isBuffer isEncoding byteLength compare"),
    ("Math", "imul clz32 fround trunc sign cbrt log2 log10 hypot"),
    ("JSON", "parse stringify"),
];

fn among(list: &str, name: &str) -> bool {
    list.split_whitespace().any(|n| n == name)
}

/// `X.m`, which every program has, or `X.prototype.m`; also `{}.m` and `[].m`
/// for those of `Object` and `Array`.
pub(super) fn member(e: &ast::Expr, declared: &dyn Fn(&str) -> bool) -> Option<ast::Expr> {
    let ast::Expr::Member(m) = strip(e) else { return None };
    // An array is iterated by its `values`.
    if let ast::MemberProp::Computed(k) = &m.prop {
        let iterator = matches!(strip(&k.expr), ast::Expr::Member(s) if matches!((&*s.obj, &s.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) if &*o.sym == "Symbol" && &*p.sym == "iterator"));
        let prop = ast::MemberProp::Ident(ast::IdentName::new("values".into(), m.span));
        let values = ast::Expr::Member(ast::MemberExpr { span: m.span, obj: m.obj.clone(), prop });
        return (iterator && !declared("Symbol")).then(|| member(&values, declared)).flatten().filter(|f| of_prototype(f, "Array"));
    }
    let ast::MemberProp::Ident(p) = &m.prop else { return None };
    match strip(&m.obj) {
        // `Object` has these from its prototype.
        ast::Expr::Ident(o) if &*o.sym == "Object" && matches!(&*p.sym, "hasOwnProperty" | "propertyIsEnumerable" | "isPrototypeOf") => {
            let nothing = ast::Expr::Object(ast::ObjectLit { span: m.span, props: Vec::new() });
            member(&ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(nothing), prop: m.prop.clone() }), declared)
        }
        ast::Expr::Ident(o) => {
            let has = MEMBERS.iter().any(|(c, names)| *c == &*o.sym && among(names, &p.sym)) || &*p.sym == "prototype" && among(CLASSES, &o.sym);
            (has && !declared(&o.sym)).then(|| strip(e).clone())
        }
        ast::Expr::Member(of) if matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") => {
            matches!(strip(&of.obj), ast::Expr::Ident(o) if among(CLASSES, &o.sym) && !declared(&o.sym)).then(|| strip(e).clone())
        }
        x => {
            let class = match x {
                ast::Expr::Object(o) if o.props.is_empty() => "Object",
                ast::Expr::Array(a) if a.elems.is_empty() => "Array",
                _ => return None,
            };
            if declared(class) {
                return None;
            }
            if &*p.sym == "constructor" {
                return Some(ident(class, m.span));
            }
            let of = ident(class, m.span);
            let of = ast::MemberExpr { span: m.span, obj: Box::new(of), prop: ast::MemberProp::Ident(ast::IdentName::new("prototype".into(), m.span)) };
            Some(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(ast::Expr::Member(of)), prop: m.prop.clone() }))
        }
    }
}

/// Whether `f` is `X.prototype.m`.
fn of_prototype(f: &ast::Expr, class: &str) -> bool {
    matches!(f, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Member(p) if matches!(&*p.obj, ast::Expr::Ident(o) if &*o.sym == class)))
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

pub(super) fn boolean(value: bool, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value }))
}

/// The names of the `var`s in something that is dropped.
#[derive(Default)]
struct Vars(Vec<ast::Ident>);

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            struct Names<'v>(&'v mut Vec<ast::Ident>);
            impl Visit for Names<'_> {
                fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
                    self.0.push(i.id.clone());
                }
                fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
                    self.0.push(p.key.id.clone());
                }
                fn visit_expr(&mut self, _: &ast::Expr) {}
            }
            v.decls.iter().for_each(|d| d.name.visit_with(&mut Names(&mut self.0)));
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

pub(super) struct Known<'d> {
    pub(super) declared: &'d dyn Fn(&str) -> bool,
    /// Variables that hold such an answer.
    pub(super) answers: &'d HashMap<String, bool>,
    pub(super) changed: bool,
}

impl Known<'_> {
    fn has(&self, list: &str, name: &str) -> bool {
        among(list, name) && !(self.declared)(name)
    }

    /// `Array.prototype[name]` as a function that calls the method of that
    /// name of its `this`.
    fn any_method_of(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(k), span }) = e else { return None };
        let ast::Expr::Member(ast::MemberExpr { obj: class, prop: ast::MemberProp::Ident(p), .. }) = strip(obj) else { return None };
        let fits = &*p.sym == "prototype" && matches!(strip(class), ast::Expr::Ident(c) if matches!(&*c.sym, "Array" | "String") && !(self.declared)(&c.sym));
        if !fits || !k.expr.is_ident() {
            return None;
        }
        let span = *span;
        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: k.expr.clone() });
        let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop })));
        let args = vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(ident("%args", span)) }];
        let call = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(call)) })], ..Default::default() };
        let rest = ast::Pat::Ident(ast::Ident::new_no_ctxt("%args".into(), span).into());
        let pat = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(rest), type_ann: None });
        let params = vec![ast::Param { span, decorators: Vec::new(), pat }];
        Some(ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(ast::Function { span, params, body: Some(body), ..Default::default() }) }))
    }

    /// What `typeof e` gives.
    fn type_of(&self, e: &ast::Expr) -> Option<&'static str> {
        match strip(e) {
            ast::Expr::Ident(i) if self.has(CLASSES, &i.sym) || self.has(FUNCTIONS, &i.sym) => Some("function"),
            ast::Expr::Ident(i) if self.has("eval", &i.sym) => Some("function"),
            ast::Expr::Ident(i) if self.has(OBJECTS, &i.sym) => Some("object"),
            ast::Expr::Ident(i) if self.has(ABSENT, &i.sym) => Some("undefined"),
            e @ ast::Expr::Member(m) => {
                let ast::MemberProp::Ident(p) = &m.prop else { return None };
                if matches!(strip(&m.obj), ast::Expr::Ident(o) if &*o.sym == "performance" && !(self.declared)("performance")) {
                    return (&*p.sym == "now").then_some("function");
                }
                member(e, self.declared)?;
                let of_class = matches!(strip(&m.obj), ast::Expr::Ident(_));
                match &*p.sym {
                    "prototype" => Some("object"),
                    "iterator" | "asyncIterator" | "toPrimitive" | "toStringTag" | "hasInstance" => Some("symbol"),
                    n if n.starts_with(|c: char| c.is_ascii_uppercase()) && n != "UTC" => Some("number"),
                    _ if of_class => Some("function"),
                    "encode" | "decode" if matches!(strip(&m.obj), ast::Expr::Member(c) if matches!(&*c.obj, ast::Expr::Ident(i) if i.sym.starts_with("Text"))) => Some("function"),
                    // Not every method that is asked for is there.
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether `e`, which does nothing, is truthy.
    pub(super) fn truth(&self, e: &ast::Expr) -> Option<bool> {
        match strip(e) {
            ast::Expr::Lit(ast::Lit::Bool(b)) => Some(b.value),
            ast::Expr::Ident(i) if self.answers.contains_key(&*i.sym) => self.answers.get(&*i.sym).copied(),
            // `globalThis.UIEvent ? globalThis.UIEvent : require("./UIEvent")`
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&**obj, ast::Expr::Ident(g) if &*g.sym == "globalThis" && !(self.declared)("globalThis")) && p.sym.ends_with("Event") && self.has(ABSENT, &p.sym) => Some(false),
            e @ (ast::Expr::Ident(_) | ast::Expr::Member(_)) => self.type_of(e).filter(|t| *t != "undefined" && *t != "number").map(|_| true),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.truth(&u.arg).map(|t| !t),
            ast::Expr::Bin(b) => match b.op {
                ast::BinaryOp::LogicalAnd => match (self.truth(&b.left), self.truth(&b.right)) {
                    (Some(false), _) => Some(false),
                    (Some(true), r) => r,
                    _ => None,
                },
                ast::BinaryOp::LogicalOr => match (self.truth(&b.left), self.truth(&b.right)) {
                    (Some(true), _) => Some(true),
                    (Some(false), r) => r,
                    _ => None,
                },
                // `"captureStackTrace" in Error`
                ast::BinaryOp::In => match (strip(&b.left), strip(&b.right)) {
                    (ast::Expr::Lit(ast::Lit::Str(s)), of @ ast::Expr::Ident(_)) => {
                        let prop = ast::MemberProp::Ident(ast::IdentName::new(s.value.as_str()?.into(), b.span));
                        member(&ast::Expr::Member(ast::MemberExpr { span: b.span, obj: Box::new(of.clone()), prop }), self.declared).map(|_| true)
                    }
                    _ => None,
                },
                ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => self.equal(&b.left, &b.right),
                ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => self.equal(&b.left, &b.right).map(|t| !t),
                _ => None,
            },
            _ => None,
        }
    }

    fn equal(&self, l: &ast::Expr, r: &ast::Expr) -> Option<bool> {
        let one = |l: &ast::Expr, r: &ast::Expr| {
            if let (ast::Expr::Unary(u), ast::Expr::Lit(ast::Lit::Str(s))) = (strip(l), strip(r)) {
                return (u.op == ast::UnaryOp::TypeOf).then(|| self.type_of(&u.arg)).flatten().map(|t| s.value.as_str() == Some(t));
            }
            let nothing = match strip(r) {
                ast::Expr::Ident(i) => &*i.sym == "undefined",
                ast::Expr::Unary(u) => u.op == ast::UnaryOp::Void && u.arg.is_lit(),
                _ => false,
            };
            (nothing && strip(l).is_member() && self.type_of(l).is_some()).then_some(false)
        };
        // `global.Object === Object`
        let same = matches!((strip(l), strip(r)), (ast::Expr::Ident(a), ast::Expr::Ident(b)) if a.sym == b.sym && (self.has(CLASSES, &a.sym) || self.has(OBJECTS, &a.sym)));
        one(l, r).or_else(|| one(r, l)).or_else(|| same.then_some(true))
    }

    /// What a variable holds that is set to `e`, a question about the
    /// language.
    pub(super) fn answer(&self, e: &ast::Expr) -> Option<bool> {
        if Self::asks(e) { self.truth(e) } else { None }
    }

    /// Whether `e` is something that `truth` answers with more than a name.
    fn asks(e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => Self::asks(&b.left) && Self::asks(&b.right),
            e => matches!(e, ast::Expr::Bin(_) | ast::Expr::Unary(_)),
        }
    }
}

/// Whether nothing that `b` declares ends with it.
fn plain(b: &ast::BlockStmt) -> bool {
    b.stmts.iter().all(|s| match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) => v.kind == ast::VarDeclKind::Var,
        ast::Stmt::Decl(_) => false,
        _ => true,
    })
}

impl VisitMut for Known<'_> {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        // `[].concat(x)` is about that array.
        match c {
            ast::Callee::Expr(f) => match &mut **f {
                ast::Expr::Member(m) => {
                    if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "propertyIsEnumerable") && !m.obj.is_member() {
                        m.prop = ast::MemberProp::Ident(ast::IdentName::new("hasOwnProperty".into(), m.span));
                    }
                    m.visit_mut_children_with(self);
                }
                f => f.visit_mut_with(self),
            },
            c => c.visit_mut_children_with(self),
        }
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        // The global object has it from `Object.prototype`.
        if matches!(e, ast::Expr::Ident(i) if &*i.sym == "toString" && !(self.declared)("toString")) {
            let span = swc_common::Spanned::span(e);
            let prop = ast::MemberProp::Ident(ast::IdentName::new("toString".into(), span));
            let nothing = ast::Expr::Object(ast::ObjectLit { span, props: Vec::new() });
            *e = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(nothing), prop });
        }
        if let Some(new) = self.any_method_of(e) {
            *e = new;
            self.changed = true;
            return;
        }
        // Node has both names.
        if e.is_ident_ref_to("global") && !(self.declared)("global") && !(self.declared)("globalThis") {
            *e = ident("globalThis", e.span());
            self.changed = true;
        }
        // `globalThis.Buffer?.isBuffer(x)`: there is a `Buffer`.
        if let Some(new) = self.global(e).or_else(|| self.there(e)) {
            *e = new;
            self.changed = true;
        }
        // `{}.toString` and others by the name that they have here.
        if e.is_member() {
            if let Some(f) = member(e, self.declared).filter(|f| !swc_common::EqIgnoreSpan::eq_ignore_span(f, e)) {
                *e = f;
                self.changed = true;
            }
        }
        let new = match e {
            ast::Expr::Cond(c) => match self.truth(&c.test) {
                Some(true) => (*c.cons).clone(),
                Some(false) => (*c.alt).clone(),
                None => return,
            },
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => match self.truth(&b.left) {
                Some(t) if t == (b.op == ast::BinaryOp::LogicalAnd) => (*b.right).clone(),
                Some(_) => (*b.left).clone(),
                None => return,
            },
            _ => match self.answer(e) {
                Some(t) => boolean(t, swc_common::Spanned::span(e)),
                None => return,
            },
        };
        *e = new;
        self.changed = true;
    }

    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut rest = std::mem::take(stmts).into_iter();
        while let Some(mut s) = rest.next() {
            let asked = s.is_if_stmt();
            s.visit_mut_with(self);
            match s {
                ast::Stmt::Block(b) if asked && plain(&b) => stmts.extend(b.stmts),
                s => stmts.push(s),
            }
            // `if (true) return;`: what comes next never runs.
            if asked && matches!(stmts.last(), Some(ast::Stmt::Return(_) | ast::Stmt::Throw(_))) {
                break;
            }
        }
        if rest.len() > 0 {
            let mut vars = Vars::default();
            let (kept, dropped): (Vec<_>, Vec<_>) = rest.partition(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_))));
            dropped.iter().for_each(|s| s.visit_with(&mut vars));
            stmts.extend(kept);
            stmts.extend(vars.0.into_iter().map(|i| {
                let d = ast::VarDeclarator { span: i.span, name: ast::Pat::Ident(i.into()), init: None, definite: false };
                ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, decls: vec![d], ..Default::default() })))
            }));
        }
    }

    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        for mut i in std::mem::take(items) {
            let asked = matches!(&i, ast::ModuleItem::Stmt(ast::Stmt::If(_)));
            i.visit_mut_with(self);
            match i {
                ast::ModuleItem::Stmt(ast::Stmt::Block(b)) if asked && plain(&b) => items.extend(b.stmts.into_iter().map(ast::ModuleItem::Stmt)),
                i => items.push(i),
            }
        }
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        self.choose(s);
    }
}

impl Known<'_> {
    /// `globalThis.X` as `X`, if every program has that.
    fn global(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), span }) = e else { return None };
        let fits = matches!(&**obj, ast::Expr::Ident(g) if &*g.sym == "globalThis") && !(self.declared)("globalThis") && (self.has(CLASSES, &p.sym) || self.has(FUNCTIONS, &p.sym));
        // `global.global === global`
        let itself = obj.is_ident_ref_to("globalThis") && !(self.declared)("globalThis") && matches!(&*p.sym, "global" | "globalThis");
        (fits || itself).then(|| ident(if itself { "globalThis" } else { &p.sym }, *span))
    }

    /// `X?.m` as `X.m`.
    fn there(&self, e: &ast::Expr) -> Option<ast::Expr> {
        let has = |m: &ast::MemberExpr| matches!(strip(&m.obj), ast::Expr::Ident(i) if self.has(CLASSES, &i.sym) || self.has(OBJECTS, &i.sym));
        let ast::Expr::OptChain(o) = e else { return None };
        match &*o.base {
            ast::OptChainBase::Member(m) if o.optional && has(m) => Some(ast::Expr::Member(m.clone())),
            // What is around it was part of the chain.
            ast::OptChainBase::Member(m) if !o.optional && !m.obj.is_opt_chain() => Some(ast::Expr::Member(m.clone())),
            ast::OptChainBase::Call(c) if !o.optional && !c.callee.is_opt_chain() => {
                Some(ast::Expr::Call(ast::CallExpr { span: c.span, ctxt: c.ctxt, callee: ast::Callee::Expr(c.callee.clone()), args: c.args.clone(), type_args: c.type_args.clone() }))
            }
            // `Object.hasOwn?.(x, k)`
            ast::OptChainBase::Call(c) if member(&c.callee, &|n| (self.declared)(n)).is_some() => {
                Some(ast::Expr::Call(ast::CallExpr { span: c.span, ctxt: c.ctxt, callee: ast::Callee::Expr(c.callee.clone()), args: c.args.clone(), type_args: c.type_args.clone() }))
            }
            _ => None,
        }
    }

    /// The branch of an `if` whose test is known.
    fn choose(&mut self, s: &mut ast::Stmt) {
        let ast::Stmt::If(i) = s else { return };
        let Some(answer) = self.truth(&i.test) else { return };
        let span = i.span;
        let nothing = || Box::new(ast::Stmt::Empty(ast::EmptyStmt { span }));
        let alt = i.alt.take().unwrap_or_else(nothing);
        let cons = std::mem::replace(&mut i.cons, nothing());
        let (kept, dropped) = if answer { (cons, alt) } else { (alt, cons) };
        let mut vars = Vars::default();
        dropped.visit_with(&mut vars);
        self.changed = true;
        *s = *kept;
        if !vars.0.is_empty() {
            let decls = vars.0.into_iter().map(|i| ast::VarDeclarator { span, name: ast::Pat::Ident(i.into()), init: None, definite: false }).collect();
            let decl = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, decls, ..Default::default() })));
            *s = ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![decl, std::mem::replace(s, *nothing())], ..Default::default() });
        }
    }
}

/// `Util.TextEncoder || TextEncoder`, once the imports are resolved: the first
/// of the two, which every program has.
pub(super) fn first_of_two(files: &mut [Vec<ast::Stmt>]) {
    struct First(HashSet<String>);
    impl VisitMut for First {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Bin(ast::BinExpr { op: ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing, left, .. }) = strip(e) else { return };
            let class = |i: &ast::Ident| i.sym.starts_with(|c: char| c.is_ascii_uppercase()) && !self.0.contains(&*i.sym) && kind(&i.sym) == Some("function");
            if matches!(strip(left), ast::Expr::Ident(i) if class(i)) {
                *e = strip(left).clone();
            }
        }
        fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
            n.visit_mut_children_with(self);
            if let ast::Expr::Ident(c) = strip(&n.callee) {
                *n.callee = ast::Expr::Ident(c.clone());
            }
        }
    }
    let mut first = First(super::undeclared::declared(files));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut first));
}

/// Whether the language has a function or class with this name.
pub(super) fn is_function(name: &str) -> bool {
    name == "eval" || CLASSES.split_whitespace().chain(FUNCTIONS.split_whitespace()).any(|n| n == name)
}

/// Whether something asks for the `typeof` of a name of the language.
struct Asked<'k, 'd>(&'k Known<'d>, bool);

impl Visit for Asked<'_, '_> {
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        self.1 |= u.op == ast::UnaryOp::TypeOf && strip(&u.arg).is_ident() && self.0.type_of(&u.arg).is_some();
        u.visit_children_with(self);
    }
}

/// `typeof X` in TypeScript, for a name `X` of the language or of browsers:
/// the answer, and only the branch that it chooses.
struct Typeof<'d>(Known<'d>);

impl Typeof<'_> {
    fn chosen(&self, test: &ast::Expr) -> Option<bool> {
        let mut asked = Asked(&self.0, false);
        test.visit_with(&mut asked);
        if asked.1 { self.0.truth(test) } else { None }
    }
}

impl VisitMut for Typeof<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let kept = match e {
            ast::Expr::Cond(c) => self.chosen(&c.test).map(|t| if t { c.cons.clone() } else { c.alt.clone() }),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => {
                let and = b.op == ast::BinaryOp::LogicalAnd;
                self.chosen(&b.left).map(|t| if t == and { b.right.clone() } else { Box::new(boolean(t, b.span)) })
            }
            _ => None,
        };
        if let Some(kept) = kept {
            *e = ast::Expr::Paren(ast::ParenExpr { span: swc_common::Spanned::span(e), expr: kept });
        }
        let span = swc_common::Spanned::span(e);
        if let Some(t) = self.chosen(e).filter(|_| matches!(e, ast::Expr::Bin(_) | ast::Expr::Unary(_))) {
            *e = boolean(t, span);
        }
        if let ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::TypeOf, arg, .. }) = e {
            if let Some(t) = strip(arg).is_ident().then(|| self.0.type_of(arg)).flatten() {
                *e = super::records::text(t, span);
            }
        }
        e.visit_mut_children_with(self);
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        if let ast::Stmt::If(i) = s {
            if self.chosen(&i.test).is_some() {
                self.0.choose(s);
            }
        }
        s.visit_mut_children_with(self);
    }
}

/// Takes out `declare const TextEncoder: any;` and the like, as the program
/// has these.
pub(super) fn ambient(m: &mut ast::Module) {
    let has = |n: &str| kind(n).is_some();
    m.body.retain_mut(|i| {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i else { return true };
        match d {
            ast::Decl::Var(v) if v.declare => {
                v.decls.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if has(&i.id.sym)));
                !v.decls.is_empty()
            }
            ast::Decl::Fn(f) => !(f.declare && has(&f.ident.sym)),
            ast::Decl::Class(c) => !(c.declare && has(&c.ident.sym)),
            _ => true,
        }
    });
}

/// Answers what a file of TypeScript asks with `typeof`.
pub(super) fn typeofs(m: &mut ast::Module) {
    // `declare const window: any` declares nothing.
    let (told, made): (Vec<_>, Vec<_>) = m.body.iter().partition(|i| {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i else { return false };
        match d {
            ast::Decl::Var(v) => v.declare,
            ast::Decl::Fn(f) => f.declare,
            ast::Decl::Class(c) => c.declare,
            _ => false,
        }
    });
    drop(told);
    let declared = super::undeclared::declared_in(&ast::Module { body: made.into_iter().cloned().collect(), ..Default::default() });
    let declared = |n: &str| declared.contains(n);
    m.visit_mut_with(&mut Typeof(Known { declared: &declared, answers: &HashMap::new(), changed: false }));
}

/// `typeof` of what the language or Node has with this name.
pub(super) fn kind(name: &str) -> Option<&'static str> {
    match name {
        n if is_function(n) => Some("function"),
        n if among(OBJECTS, n) => Some("object"),
        _ => None,
    }
}

/// Functions of the language that are values in TypeScript, with the types of
/// their parameters: `xs.map(Math.floor)`.
const VALUES: [(&str, &str, &str); 14] = [
    ("Math", "number", "abs acos acosh asin asinh atan atanh cbrt ceil clz32 cos cosh exp expm1 floor fround log log10 log1p log2 round sign sin sinh sqrt tan tanh trunc"),
    ("Math", "number,number", "atan2 imul pow"),
    ("Math", "...number", "hypot max min"),
    ("Number", "unknown", "isFinite isInteger isNaN isSafeInteger"),
    ("Number", "string", "parseFloat"),
    ("Number", "string,number?", "parseInt"),
    ("Array", "unknown", "isArray"),
    ("Object", "unknown,unknown", "is"),
    ("String", "...number", "fromCharCode fromCodePoint"),
    ("JSON", "unknown", "stringify"),
    ("Date", "string", "parse"),
    ("Date", "", "now"),
    ("performance", "", "now"),
    ("Math", "", "random"),
];

struct Values(std::collections::HashSet<String>);

impl Values {
    /// The types of the parameters of `e`, if it is one of `VALUES`.
    fn found(&self, e: &ast::Expr) -> Option<&'static str> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = e else { return None };
        let of = obj.as_ident().filter(|of| !self.0.contains(&*of.sym))?;
        VALUES.iter().find(|(o, _, names)| **o == *of.sym && names.split(' ').any(|n| *n == *p.sym)).map(|v| v.1)
    }

    /// `Math.max.apply(null, xs)` as `Math.max(...xs)`, and `call` likewise.
    fn applied(&self, c: &mut ast::CallExpr) {
        let ast::Callee::Expr(callee) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(how), .. }) = &**callee else { return };
        if self.found(obj).is_none() || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        let f = obj.clone();
        match (&*how.sym, c.args.len()) {
            ("call", 1..) => _ = c.args.remove(0),
            ("apply", 2) => {
                c.args.remove(0);
                c.args[0].spread = Some(c.span);
            }
            _ => return,
        }
        c.callee = ast::Callee::Expr(f);
    }
}

impl Values {
    /// `Object.prototype.hasOwnProperty.call(o, k)` as `Object.hasOwn(o, k)`,
    /// `Object.prototype.toString.call(x)` as the library's `__tag(x)`, and
    /// `Array.prototype.slice.call(x, 1)` as `Array.from(x).slice(1)`.
    fn on_prototype(&self, c: &ast::CallExpr) -> Option<ast::Expr> {
        fn name(m: &ast::MemberExpr) -> &str {
            if let ast::MemberProp::Ident(p) = &m.prop { &p.sym } else { "" }
        }
        let ast::Callee::Expr(callee) = &c.callee else { return None };
        let of = callee.as_member().filter(|m| name(m) == "call")?.obj.as_member()?;
        let class = of.obj.as_member().filter(|p| name(p) == "prototype")?.obj.as_ident().filter(|i| !self.0.contains(&*i.sym))?;
        let (this, rest) = c.args.split_first()?;
        if c.args.iter().any(|a| a.spread.is_some()) {
            return None;
        }
        let of_class = |prop: &str| {
            let obj = Box::new(ast::Expr::Ident(class.clone()));
            ast::Expr::Member(ast::MemberExpr { span: of.span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(prop.into(), of.span)) })
        };
        let call = |f: ast::Expr, args: Vec<ast::ExprOrSpread>| ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() };
        let new = match (&*class.sym, name(of), rest) {
            ("Object", "toString", _) => call(ast::Expr::Ident(ast::Ident::new_no_ctxt("__tag".into(), of.span)), vec![this.clone()]),
            // The fields of objects can all be listed here.
            ("Object", "hasOwnProperty" | "propertyIsEnumerable", [_]) => call(of_class("hasOwn"), c.args.clone()),
            // Not those that change the array, as they are to change `x`.
            ("Array", "at" | "every" | "filter" | "find" | "findIndex" | "flatMap" | "forEach" | "includes" | "indexOf" | "join" | "lastIndexOf" | "map" | "reduce" | "reduceRight" | "slice" | "some", _) => {
                let obj = Box::new(ast::Expr::Call(call(of_class("from"), vec![this.clone()])));
                call(ast::Expr::Member(ast::MemberExpr { span: of.span, obj, prop: of.prop.clone() }), rest.to_vec())
            }
            _ => return None,
        };
        Some(ast::Expr::Call(new))
    }
}

impl VisitMut for Values {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        // `Math.max(a)` is a call as it is; so is `Math.max.apply(...)`.
        if matches!(c, ast::Callee::Expr(e) if matches!(&**e, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(_)) || matches!(&*m.obj, ast::Expr::Member(m) if m.obj.is_ident()))) {
            return;
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Call(c) = e {
            self.applied(c);
            if let Some(new) = self.on_prototype(c) {
                *e = new;
            }
        }
        e.visit_mut_children_with(self);
        if let ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::TypeOf, arg, span }) = &*e {
            // `typeof Math.max`: the argument became an arrow just now.
            if matches!(&**arg, ast::Expr::Arrow(_)) {
                *e = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: *span, value: "function".into(), raw: None }));
            }
            return;
        }
        let (Some(params), span) = (self.found(e), e.span()) else { return };
        let (mut pats, mut args) = (Vec::new(), Vec::new());
        for (i, t) in params.split(',').filter(|t| !t.is_empty()).enumerate() {
            let id = ast::Ident::new_no_ctxt(format!("%v{i}_{}", span.lo.0).into(), span);
            let kind = match t.trim_start_matches('.').trim_end_matches('?') {
                "number" => ast::TsKeywordTypeKind::TsNumberKeyword,
                "string" => ast::TsKeywordTypeKind::TsStringKeyword,
                _ => ast::TsKeywordTypeKind::TsUnknownKeyword,
            };
            let ty = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind }));
            let ann = |ty| Some(Box::new(ast::TsTypeAnn { span, type_ann: ty }));
            let value = Box::new(ast::Expr::Ident(id.clone()));
            if t.starts_with('.') {
                let ty = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: ty }));
                let arg = Box::new(ast::Pat::Ident(ast::BindingIdent { id, type_ann: None }));
                pats.push(ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg, type_ann: ann(ty) }));
                args.push(ast::ExprOrSpread { spread: Some(span), expr: value });
            } else {
                let id = ast::Ident { optional: t.ends_with('?'), ..id };
                pats.push(ast::Pat::Ident(ast::BindingIdent { id, type_ann: ann(ty) }));
                args.push(ast::ExprOrSpread { spread: None, expr: value });
            }
        }
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(e.clone())), args, ..Default::default() });
        // The type of `now` in `{ now = Date.now } = {}`.
        let number = || Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsNumberKeyword }));
        let return_type = params.is_empty().then(|| Box::new(ast::TsTypeAnn { span, type_ann: number() }));
        *e = ast::Expr::Arrow(ast::ArrowExpr { span, params: pats, return_type, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(call))), ..Default::default() });
    }
}

/// Makes functions of those of the language that a TypeScript file uses as
/// values.
pub(super) fn values(m: &mut ast::Module) {
    let mut own = super::nested::Heads::default();
    m.visit_with(&mut own);
    let decls = m.body.iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None });
    own.0.extend(super::nested::direct(decls));
    m.visit_mut_with(&mut Values(own.0));
}
