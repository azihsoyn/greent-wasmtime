//! Classes as values in JavaScript: `const C = A`, `{ a: A }`, `new C()`,
//! `x instanceof C` and `x.constructor`. A class as a value is a function
//! that makes an instance, and its number (`names.rs`) says which class it
//! is; `library.ts` asks functions that are written here for the rest.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{nested::{Global, Rename}, objects::prop_name, records::{arg, ident}, strip};

/// The number of the first class is this one in the kind of a function.
pub(super) const FIRST: usize = 1 << 20;

/// Functions of the language that can be values. The first ones are also
/// known where they are given to a function (`desugar.rs`).
pub(super) const KNOWN: [&str; 56] = ["String", "Number", "Boolean", "Object", "Array", "Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "URIError", "EvalError", "Map", "Set", "WeakMap", "WeakSet", "Date", "RegExp", "Promise", "Uint8Array", "Uint16Array", "Uint32Array", "Int8Array", "Int16Array", "Int32Array", "Float32Array", "Float64Array", "Uint8ClampedArray", "ArrayBuffer", "DataView", "Symbol", "Proxy",
    "URL", "URLSearchParams", "TextEncoder", "TextDecoder", "AbortController", "AbortSignal", "EventTarget", "Event", "CustomEvent", "DOMException", "Function", "Buffer", "WeakRef", "FinalizationRegistry", "BigInt", "BigInt64Array", "BigUint64Array", "SharedArrayBuffer", "AggregateError", "Iterator", "PerformanceEntry", "MessageChannel", "MessagePort", "Worker"];

/// Methods that only call the function that they get.
const CALLS_BACK: [&str; 13] = ["map", "filter", "some", "every", "find", "findIndex", "findLast", "findLastIndex", "flatMap", "forEach", "from", "then", "replace"];

/// The static members of each class of `files`, and what it extends.
struct Statics {
    of: HashMap<String, HashSet<String>>,
    parent: HashMap<String, String>,
    /// Those that the program gives each class.
    own: HashMap<String, HashSet<String>>,
}

impl Statics {
    /// The class that `name` of class `c` comes from.
    fn origin(&self, c: &str, name: &str) -> Option<&String> {
        let mut at = c;
        loop {
            if self.of.get(at)?.contains(name) {
                return Some(self.of.get_key_value(at)?.0);
            }
            at = self.parent.get(at)?;
        }
    }
}

fn is_static(m: &ast::ClassMember) -> Option<String> {
    match m {
        ast::ClassMember::Method(m) if m.is_static => prop_name(&m.key),
        ast::ClassMember::ClassProp(p) if p.is_static => prop_name(&p.key),
        _ => None,
    }
}

/// Whether there is a `this` of the function itself.
#[derive(Default)]
struct This(bool);

impl Visit for This {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `this` in a static method of the class. `.1` is whether the constructor
/// takes variables of a function, so that the class alone is not the value.
struct Is<'c>(&'c ast::Ident, bool);

impl VisitMut for Is<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            let span = t.span;
            *e = if self.1 { super::this::call("__lostThis", Vec::new(), span) } else { ast::Expr::Ident(ast::Ident::new_no_ctxt(self.0.sym.clone(), span)) };
            return;
        }
        if let ast::Expr::Member(m) = e {
            if let ast::Expr::This(t) = &*m.obj {
                *m.obj = ast::Expr::Ident(ast::Ident::new_no_ctxt(self.0.sym.clone(), t.span));
                m.prop.visit_mut_with(self);
                return;
            }
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// What the flag for static field `x` of class `B` starts with, if the program
/// stores in `B.x`, which `B` has from `A`: `B` has one of its own only then.
const OWN: &str = "__own_";

/// `B.x`, and what `B` has it from.
fn of_class(e: &ast::Expr) -> Option<(&ast::Ident, &ast::IdentName)> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => match &**obj {
            ast::Expr::Ident(c) => Some((c, p)),
            _ => None,
        },
        _ => None,
    }
}

fn target(a: &ast::AssignTarget) -> Option<ast::Expr> {
    match a {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => Some(ast::Expr::Member(m.clone())),
        _ => None,
    }
}

fn member_of(class: &str, name: &str, span: Span) -> ast::MemberExpr {
    let obj = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(class.into(), span)));
    ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) }
}

fn store(class: &str, name: &str, value: ast::Expr, span: Span) -> ast::Expr {
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member_of(class, name, span)));
    ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) })
}

fn yes(span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }))
}

/// The static fields that are stored in through a class which has them from
/// another.
struct Stored<'s> {
    all: &'s Statics,
    fields: &'s HashMap<String, HashMap<String, Option<ast::Expr>>>,
    found: BTreeMap<String, BTreeMap<String, Option<ast::Expr>>>,
}

impl Stored<'_> {
    fn stores(&mut self, e: &ast::Expr) {
        if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(e) {
            // `this.constructor.x = 1`, or a variable with a class.
            if !matches!(&**obj, ast::Expr::This(_)) && !matches!(&**obj, ast::Expr::Ident(i) if self.all.of.contains_key(&*i.sym)) {
                for c in self.all.parent.keys() {
                    let from = self.all.origin(c, &p.sym).filter(|f| *f != c);
                    if let Some(value) = from.and_then(|f| self.fields.get(f)?.get(&*p.sym)) {
                        self.found.entry(c.clone()).or_default().insert(p.sym.to_string(), value.clone());
                    }
                }
            }
        }
        let Some((c, p)) = of_class(e) else { return };
        let Some(from) = self.all.origin(&c.sym, &p.sym).filter(|f| **f != *c.sym) else { return };
        if let Some(value) = self.fields.get(from).and_then(|f| f.get(&*p.sym)) {
            self.found.entry(c.sym.to_string()).or_default().insert(p.sym.to_string(), value.clone());
        }
    }
}

impl Visit for Stored<'_> {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let Some(t) = target(&a.left) {
            self.stores(&t);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.stores(&u.arg);
        u.visit_children_with(self);
    }
}

/// Uses of those fields.
struct Shadows<'s> {
    all: &'s Statics,
    of: &'s BTreeMap<String, BTreeMap<String, Option<ast::Expr>>>,
}

impl Shadows<'_> {
    fn has(&self, class: &str, name: &str) -> bool {
        self.of.get(class).is_some_and(|f| f.contains_key(name))
    }
    fn uses<'e>(&self, e: &'e ast::Expr) -> Option<(&'e ast::Ident, &'e ast::IdentName)> {
        of_class(e).filter(|(c, p)| self.has(&c.sym, &p.sym))
    }
    /// `B.x` as `B.__own_x ? B.x : A.x`.
    fn read(&self, class: &str, name: &str, span: Span) -> ast::Expr {
        let own = ast::Expr::Member(member_of(class, name, span));
        if !self.has(class, name) {
            return own;
        }
        let test = Box::new(ast::Expr::Member(member_of(class, &format!("{OWN}{name}"), span)));
        let alt = Box::new(self.read(&self.all.parent[class], name, span));
        let cond = ast::Expr::Cond(ast::CondExpr { span, test, cons: Box::new(own), alt });
        ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(cond) })
    }
    /// `B.x = v`, after which `B` has it.
    fn set(&self, class: &str, name: &str, value: ast::Expr, span: Span) -> ast::Expr {
        let all = [store(class, name, value, span), store(class, &format!("{OWN}{name}"), yes(span), span), ast::Expr::Member(member_of(class, name, span))];
        let all = ast::Expr::Seq(ast::SeqExpr { span, exprs: all.into_iter().map(Box::new).collect() });
        ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(all) })
    }
    /// `e`, which changes `B.x`, once `B` has it.
    fn change(&self, class: &str, name: &str, e: ast::Expr, span: Span) -> ast::Expr {
        let first = self.set(class, name, self.read(class, name, span), span);
        let all = ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![Box::new(first), Box::new(e)] });
        ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(all) })
    }
}

impl VisitMut for Shadows<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        match e {
            ast::Expr::Assign(a) => {
                if let Some(t) = target(&a.left) {
                    if let Some((c, p)) = self.uses(&t) {
                        a.right.visit_mut_with(self);
                        let right = (*a.right).clone();
                        *e = match a.op {
                            ast::AssignOp::Assign => self.set(&c.sym, &p.sym, right, span),
                            ast::AssignOp::AndAssign | ast::AssignOp::OrAssign | ast::AssignOp::NullishAssign => {
                                let (left, right) = (self.read(&c.sym, &p.sym, span), self.set(&c.sym, &p.sym, right, span));
                                ast::Expr::Bin(ast::BinExpr { span, op: a.op.to_update().expect("it has one"), left: Box::new(left), right: Box::new(right) })
                            }
                            _ => self.change(&c.sym, &p.sym, ast::Expr::Assign(a.clone()), span),
                        };
                        return;
                    }
                }
            }
            ast::Expr::Update(u) => {
                if let Some((c, p)) = self.uses(&u.arg) {
                    *e = self.change(&c.sym, &p.sym, ast::Expr::Update(u.clone()), span);
                    return;
                }
            }
            ast::Expr::Call(call) => {
                // `Object.hasOwn(B, "x")` and `B.hasOwnProperty("x")`
                let (of, key) = match (&call.callee, &call.args[..]) {
                    (f, [of, key]) if super::is_member(f, "Object", "hasOwn") => (Some(&*of.expr), Some(key)),
                    (ast::Callee::Expr(f), [key]) => (of_class(f).filter(|f| &*f.1.sym == "hasOwnProperty").and(f.as_member()).map(|m| &*m.obj), Some(key)),
                    _ => (None, None),
                };
                if let (Some(ast::Expr::Ident(c)), Some(ast::Expr::Lit(ast::Lit::Str(k)))) = (of, key.map(|k| &*k.expr)) {
                    let k = k.value.to_string_lossy();
                    if let Some(own) = self.all.own.get(&*c.sym) {
                        *e = match self.has(&c.sym, &k) {
                            true => ast::Expr::Member(member_of(&c.sym, &format!("{OWN}{k}"), span)),
                            false => ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: own.contains(&*k) || matches!(&*k, "name" | "length" | "prototype") })),
                        };
                        return;
                    }
                }
            }
            _ => {
                if let Some((c, p)) = self.uses(e) {
                    *e = self.read(&c.sym, &p.sym, span);
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
    }
}

/// `B.x` as `A.x`, if `B` has it from `A`.
struct Origins<'s>(&'s Statics);

impl VisitMut for Origins<'_> {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        if let (ast::Expr::Ident(c), ast::MemberProp::Ident(p)) = (&mut *m.obj, &m.prop) {
            if let Some(from) = self.0.origin(&c.sym, &p.sym) {
                c.sym = from.as_str().into();
            }
        }
    }
}

fn classes(files: &[Vec<ast::Stmt>]) -> impl Iterator<Item = &ast::ClassDecl> {
    files.iter().flatten().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c) } else { None })
}

/// `new.target` in a constructor: the class of what is made.
struct Target(bool);

impl VisitMut for Target {
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let old = std::mem::replace(&mut self.0, true);
        c.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let old = std::mem::replace(&mut self.0, false);
        f.visit_mut_children_with(self);
        self.0 = old;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let (true, ast::Expr::MetaProp(m)) = (self.0, &*e) {
            if m.kind == ast::MetaPropKind::NewTarget {
                let prop = ast::MemberProp::Ident(ast::IdentName::new("constructor".into(), m.span));
                *e = ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: m.span })), prop });
            }
        }
    }
}

/// `new.target` in TypeScript. `Object.setPrototypeOf(this, C.prototype)` in
/// the constructor of `C`, which old compilers need for classes of errors, is left out:
/// a `this` has its prototype.
pub(super) fn targets(m: &mut ast::Module) {
    /// The class around, by its name.
    struct Prototypes(Option<String>);
    impl Prototypes {
        fn sets_own(&self, s: &ast::Stmt) -> bool {
            let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return false };
            let ast::Expr::Call(c) = &**expr else { return false };
            let own = |e: &ast::Expr| match e {
                ast::Expr::Ident(i) => self.0.as_deref() == Some(&*i.sym),
                ast::Expr::MetaProp(m) => m.kind == ast::MetaPropKind::NewTarget,
                _ => false,
            };
            let prototype = |e: &ast::Expr| matches!(e, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") && own(&m.obj));
            super::is_member(&c.callee, "Object", "setPrototypeOf") && matches!(&c.args[..], [this, of] if this.expr.is_this() && prototype(&of.expr))
        }
    }
    impl VisitMut for Prototypes {
        fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
            let old = self.0.replace(c.ident.sym.to_string());
            c.visit_mut_children_with(self);
            self.0 = old;
        }
        fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
            if let Some(b) = &mut c.body {
                b.stmts.retain(|s| !self.sets_own(s));
            }
            c.visit_mut_children_with(self);
        }
    }
    m.visit_mut_with(&mut Prototypes(None));
    m.visit_mut_with(&mut Target(false));
}

/// `this` in the static blocks of a class is the class, and what they store in
/// it is declared.
fn set_in_blocks(c: &mut ast::ClassDecl) {
    struct Sets<'c>(&'c str, Vec<ast::IdentName>);
    impl Visit for Sets<'_> {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    if &*o.sym == self.0 {
                        self.1.push(p.clone());
                    }
                }
            }
            a.visit_children_with(self);
        }
    }
    let mut sets = Sets(&c.ident.sym, Vec::new());
    let takes = super::captures::taken(&c.class) > 0;
    for m in &mut c.class.body {
        if let ast::ClassMember::StaticBlock(b) = m {
            b.body.visit_mut_with(&mut Is(&c.ident, takes));
            b.body.visit_with(&mut sets);
        }
    }
    let mut known: HashSet<String> = c.class.body.iter().filter_map(is_static).collect();
    let new: Vec<ast::ClassMember> = (sets.1.into_iter())
        .filter(|p| known.insert(p.sym.to_string()))
        .map(|p| ast::ClassMember::ClassProp(ast::ClassProp { span: p.span, key: ast::PropName::Ident(p), is_static: true, ..Default::default() }))
        .collect();
    c.class.body.splice(0..0, new);
}

/// What `Object.keys` leaves out while it is `undefined`.
const LATE: &str = "%late";

/// What classes of Node have.
const HELD: [&str; 5] = ["defaultMaxListeners", "from", "of", "on", "once"];

/// Those that have no `from`.
const WITHOUT: [&str; 4] = ["Error", "EventEmitter", "Stream", "Writable"];

/// `delete C.x` of such a field.
struct Deletes<'f>(&'f BTreeMap<String, Vec<ast::IdentName>>);

impl VisitMut for Deletes<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::Delete, arg, span }) = &*e else { return };
        let Some((c, p)) = of_class(arg).filter(|(c, p)| self.0.get(&*c.sym).is_some_and(|f| f.iter().any(|f| f.sym == p.sym))) else { return };
        let unset = store(&c.sym, &p.sym, ident("undefined", *span), *span);
        *e = ast::Expr::Paren(ast::ParenExpr { span: *span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span: *span, exprs: vec![Box::new(unset), Box::new(yes(*span))] })) });
    }
}

/// `C.x = 1` in another file or in a function, where `C` has no `x` yet:
/// `x` is a static field from the start.
fn set_later(files: &mut [Vec<ast::Stmt>]) {
    struct Sets<'c> {
        /// The parents of the classes, and their static members.
        classes: &'c HashMap<String, (Option<String>, HashSet<String>)>,
        found: BTreeMap<String, Vec<ast::IdentName>>,
    }
    impl Visit for Sets<'_> {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            a.visit_children_with(self);
            let Some((c, p)) = target(&a.left).as_ref().and_then(of_class).map(|(c, p)| (c.clone(), p.clone())) else { return };
            if a.op != ast::AssignOp::Assign || super::function_props::OF_ALL.contains(&&*p.sym) || p.sym.starts_with(['%', '@']) {
                return;
            }
            let mut at = Some(c.sym.to_string());
            for _ in 0..1000 {
                let Some(name) = at else { break };
                let Some((parent, has)) = self.classes.get(&name) else {
                    // A class of the language or of Node.
                    let of = name.split('$').next().unwrap_or_default();
                    let has = HELD.contains(&&*p.sym) && !(matches!(&*p.sym, "from" | "of") && WITHOUT.contains(&of));
                    if *name == *c.sym || has {
                        return;
                    }
                    break;
                };
                if has.contains(&*p.sym) {
                    return;
                }
                at = parent.clone();
            }
            let found = self.found.entry(c.sym.to_string()).or_default();
            if found.iter().all(|f| f.sym != p.sym) {
                found.push(p);
            }
        }
    }
    let about = classes(files).map(|c| {
        // `?` is no name of a class.
        let parent = c.class.super_class.as_deref().map(|p| strip(p).as_ident().map_or("?".into(), |i| i.sym.to_string()));
        (c.ident.sym.to_string(), (parent, c.class.body.iter().filter_map(is_static).collect()))
    });
    let about: HashMap<_, _> = about.collect();
    let mut sets = Sets { classes: &about, found: BTreeMap::new() };
    files.iter().for_each(|f| f.visit_with(&mut sets));
    let mut found = sets.found;
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Deletes(&found)));
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let Some(new) = found.remove(&*c.ident.sym).filter(|_| super::captures::taken(&c.class) == 0) else { continue };
        let field = |p: ast::IdentName| ast::ClassMember::ClassProp(ast::ClassProp { span: p.span, key: ast::PropName::Ident(p), is_static: true, ..Default::default() });
        c.class.body.extend(new.into_iter().flat_map(|p| [field(ast::IdentName::new(format!("{LATE}{}", p.sym).into(), p.span)), field(p)]));
    }
}

/// Gives each class the static methods with a `this` that it has from
/// others, and names the class in place of `this` in all of them.
pub(super) fn statics(files: &mut [Vec<ast::Stmt>]) {
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Target(false)));
    for s in files.iter_mut().flatten() {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            set_in_blocks(c);
        }
    }
    set_later(files);
    let mut all = Statics { of: HashMap::new(), parent: HashMap::new(), own: HashMap::new() };
    let mut with_this: HashMap<String, Vec<ast::ClassMember>> = HashMap::new();
    for c in classes(files) {
        let name = c.ident.sym.to_string();
        all.of.insert(name.clone(), c.class.body.iter().filter_map(is_static).collect());
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            all.parent.insert(name.clone(), p.sym.to_string());
        }
        let uses = |m: &&ast::ClassMember| {
            let mut this = This::default();
            if let ast::ClassMember::Method(m) = m {
                m.function.body.visit_with(&mut this);
                m.function.params.visit_with(&mut this);
            }
            this.0 && is_static(m).is_some()
        };
        with_this.insert(name, c.class.body.iter().filter(uses).cloned().collect());
    }
    if all.of.values().all(|s| s.is_empty()) {
        return;
    }
    all.own = all.of.clone();
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let name = c.ident.sym.to_string();
        let mut own = all.of[&name].clone();
        let mut at = &name;
        let mut far = 0;
        while let Some(p) = all.parent.get(at).filter(|_| far < 100) {
            for m in with_this.get(p).into_iter().flatten() {
                if own.insert(is_static(m).expect("it is static")) {
                    c.class.body.push(m.clone());
                }
            }
            (at, far) = (p, far + 1);
        }
        let takes = super::captures::taken(&c.class) > 0;
        for m in &mut c.class.body {
            match m {
                ast::ClassMember::Method(m) if m.is_static => {
                    m.function.params.visit_mut_with(&mut Is(&c.ident, takes));
                    m.function.body.visit_mut_children_with(&mut Is(&c.ident, takes));
                }
                ast::ClassMember::ClassProp(p) if p.is_static => p.value.visit_mut_with(&mut Is(&c.ident, takes)),
                _ => {}
            }
        }
    }
    all.of = classes(files).map(|c| (c.ident.sym.to_string(), c.class.body.iter().filter_map(is_static).collect())).collect();
    shadows(files, &mut all);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Origins(&all)));
}

/// Declares the static fields that a class gets when the program stores in
/// one that it has from another class.
fn shadows(files: &mut [Vec<ast::Stmt>], all: &mut Statics) {
    let field = |m: &ast::ClassMember| match m {
        ast::ClassMember::ClassProp(p) if p.is_static => prop_name(&p.key).map(|n| (n, p.value.as_deref().filter(|v| v.is_lit()).cloned())),
        _ => None,
    };
    let fields = classes(files).map(|c| (c.ident.sym.to_string(), c.class.body.iter().filter_map(field).collect())).collect();
    let mut stored = Stored { all: &*all, fields: &fields, found: BTreeMap::new() };
    files.iter().for_each(|f| f.visit_with(&mut stored));
    let found = stored.found;
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Shadows { all: &*all, of: &found }));
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let Some(new) = found.get(&*c.ident.sym) else { continue };
        let span = c.class.span;
        let declare = |name: String, value: Option<ast::Expr>| {
            let key = ast::PropName::Ident(ast::IdentName::new(name.into(), span));
            ast::ClassMember::ClassProp(ast::ClassProp { span, key, value: value.map(Box::new), is_static: true, ..Default::default() })
        };
        let no = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false }));
        let members = new.iter().flat_map(|(n, v)| [declare(n.clone(), v.clone()), declare(format!("{OWN}{n}"), Some(no.clone()))]);
        c.class.body.splice(0..0, members);
        all.of.get_mut(&*c.ident.sym).expect("every class is there").extend(new.keys().flat_map(|n| [n.clone(), format!("{OWN}{n}")]));
    }
}

/// `A.prototype.m` as a value: a function with the body of the method.
struct Methods<'c> {
    classes: &'c HashMap<String, ast::ClassDecl>,
    /// The functions that are needed, by their names.
    found: BTreeMap<String, ast::FnDecl>,
    /// Methods that classes get besides, with the class and the name.
    added: BTreeMap<(String, String), ast::ClassMethod>,
}

/// Whether a method uses `super` or something private.
#[derive(Default)]
struct Bound(bool);

impl Visit for Bound {
    fn visit_super(&mut self, _: &ast::Super) {
        self.0 = true;
    }
    fn visit_private_name(&mut self, _: &ast::PrivateName) {
        self.0 = true;
    }
}

impl Methods<'_> {
    /// Whether a class that extends `class` has another method `name`.
    fn overridden(&self, class: &str, name: &str) -> bool {
        let parent = |c: &ast::ClassDecl| c.class.super_class.as_deref().and_then(|p| p.as_ident()).map(|i| i.sym.to_string());
        self.classes.values().filter(|c| &*c.ident.sym != class && c.class.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && prop_name(&m.key).as_deref() == Some(name)))).any(|c| {
            let mut at = parent(c);
            for _ in 0..1000 {
                match at {
                    Some(p) if p == class => return true,
                    Some(p) => at = self.classes.get(&p).and_then(parent),
                    None => return false,
                }
            }
            false
        })
    }
}

/// `super.m(x)` as `P.prototype.m.call(this, x)`.
struct NoSuper<'p>(&'p ast::Ident);

impl VisitMut for NoSuper<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        let ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(name), .. }) = &**f else { return };
        let span = c.span;
        let of = |obj: ast::Expr, name: ast::IdentName| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(name) });
        let named = |n: &str| ast::IdentName::new(n.into(), span);
        let method = of(of(ast::Expr::Ident(self.0.clone()), named("prototype")), name.clone());
        **f = of(method, named("call"));
        c.args.insert(0, ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::This(ast::ThisExpr { span })) });
    }
}

/// `function (...a) { return this.name(...a); }`, for a method that a function
/// outside of its class cannot be. It is that of the class of the instance.
///
/// The inference knows functions and variables by where they are: this is the
/// `n`th that is made, after all source.
fn calls(name: &str, n: usize) -> Box<ast::Function> {
    let place = |k: usize| {
        let at = swc_common::BytePos(u32::MAX / 2 + 100 + (n * 2 + k) as u32);
        swc_common::Span::new(at, at)
    };
    let span = place(0);
    let this = Box::new(ast::Expr::This(ast::ThisExpr { span }));
    let f = ast::MemberExpr { span, obj: this, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
    let args = vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(ident("a", span)) }];
    let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args, ..Default::default() });
    let rest = ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(ast::Ident::new_no_ctxt("a".into(), place(1)).into())), type_ann: None };
    let params = vec![ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Rest(rest) }];
    let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(call)) })];
    Box::new(ast::Function { span, params, body: Some(ast::FunctionBody { span, stmts, ..Default::default() }), ..Default::default() })
}

impl VisitMut for Methods<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Member(m) = &*e else { return };
        // `["@iterator"]` is the name of a symbol.
        let name = match &m.prop {
            ast::MemberProp::Ident(p) => p.clone(),
            ast::MemberProp::Computed(k) => match super::strip(&k.expr) {
                ast::Expr::Lit(ast::Lit::Str(s)) if s.value.to_string_lossy().starts_with('@') => ast::IdentName::new((&*s.value.to_string_lossy()).into(), k.span),
                _ => return,
            },
            _ => return,
        };
        let ast::Expr::Member(of) = &*m.obj else { return };
        let (ast::Expr::Ident(c), true) = (&*of.obj, matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) else { return };
        let mut at = self.classes.get(&*c.sym);
        for _ in 0..1000 {
            let Some(c) = at else { return };
            let method = c.class.body.iter().find_map(|k| match k {
                ast::ClassMember::Method(k) if !k.is_static && k.kind == ast::MethodKind::Method && prop_name(&k.key).as_deref() == Some(&*name.sym) => Some(k),
                _ => None,
            });
            if let Some(method) = method {
                let mut bound = Bound::default();
                method.function.visit_with(&mut bound);
                let mut free = None;
                let mut called = name.sym.to_string();
                if bound.0 {
                    let mut function = method.function.clone();
                    if let Some(parent) = c.class.super_class.as_deref().and_then(|p| p.as_ident()) {
                        function.visit_mut_with(&mut NoSuper(parent));
                    }
                    let mut bound = Bound::default();
                    function.visit_with(&mut bound);
                    if !bound.0 {
                        free = Some(function);
                    } else if self.overridden(&c.ident.sym, &name.sym) {
                        // `this.m()` would call the other one, so the class
                        // has this one under another name, too.
                        called = format!("{}%by%{}", name.sym, c.ident.sym);
                        let mut own = method.clone();
                        own.key = ast::PropName::Ident(ast::IdentName::new(called.as_str().into(), method.key.span()));
                        self.added.insert((c.ident.sym.to_string(), called.clone()), own);
                    }
                }
                let new = format!("{}%{}", super::names::inside(&name.sym), c.ident.sym);
                let ident = ast::Ident::new_no_ctxt(new.as_str().into(), m.span);
                if !self.found.contains_key(&new) {
                    let function = if let Some(f) = free { f } else if bound.0 { calls(&called, self.found.len()) } else { method.function.clone() };
                    self.found.insert(new.clone(), ast::FnDecl { ident: ident.clone(), declare: false, function: function.clone() });
                    // It can use others.
                    let mut function = function;
                    function.visit_mut_with(self);
                    self.found.get_mut(&new).expect("just added").function = function;
                }
                *e = ast::Expr::Ident(ident);
                return;
            }
            at = match c.class.super_class.as_deref() {
                Some(ast::Expr::Ident(p)) => self.classes.get(&*p.sym),
                None => {
                    // `if (A.prototype.m)` of a class without it.
                    let has = c.class.body.iter().any(|k| matches!(k, ast::ClassMember::Method(k) if prop_name(&k.key).as_deref() == Some(&*name.sym)));
                    if !has && matches!(&*name.sym, "toString" | "toLocaleString" | "valueOf" | "hasOwnProperty" | "isPrototypeOf" | "propertyIsEnumerable") {
                        // Every object has it, and the program can give the
                        // prototype another one while it runs.
                        let new = format!("{}%{}", name.sym, c.ident.sym);
                        let id = ast::Ident::new_no_ctxt(new.as_str().into(), m.span);
                        if !self.found.contains_key(&new) {
                            let function = calls(&name.sym, self.found.len());
                            self.found.insert(new, ast::FnDecl { ident: id.clone(), declare: false, function });
                        }
                        *e = ast::Expr::Ident(id);
                    } else if !has && !super::by_name::has_method(&name.sym) {
                        *e = ident("undefined", m.span);
                    }
                    return;
                }
                _ => None,
            };
        }
    }
}

/// Makes functions of the methods that are read from a prototype. Gives
/// their names, each with the method's.
pub(super) fn methods(files: &mut [Vec<ast::Stmt>]) -> Vec<(String, String)> {
    let all: HashMap<String, ast::ClassDecl> = classes(files).map(|c| (c.ident.sym.to_string(), c.clone())).collect();
    let mut methods = Methods { classes: &all, found: BTreeMap::new(), added: BTreeMap::new() };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut methods));
    if !methods.added.is_empty() {
        for s in files.iter_mut().flatten() {
            let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
            let own = methods.added.iter().filter(|m| m.0 .0 == *c.ident.sym).map(|m| ast::ClassMember::Method(m.1.clone()));
            c.class.body.extend(own);
        }
    }
    if let Some(f) = files.first_mut() {
        let names = methods.found.keys().map(|n| (n.clone(), super::names::outside(n.split('%').next().unwrap_or_default()))).collect();
        f.extend(methods.found.into_values().map(|f| ast::Stmt::Decl(ast::Decl::Fn(f))));
        return names;
    }
    Vec::new()
}

/// Every name that a pattern, an import or a function declares.
#[derive(Default)]
struct Declared(HashSet<String>);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
}

/// The classes of typed arrays, maps and so on that the program makes
/// instances of.
#[derive(Default)]
struct Made(HashSet<String>);

impl Visit for Made {
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        if let ast::Expr::Ident(i) = strip(&n.callee) {
            if i.sym.ends_with("Array") || matches!(&*i.sym, "Map" | "Set" | "Date" | "RegExp" | "ArrayBuffer") {
                self.0.insert(i.sym.to_string());
            }
        }
        n.visit_children_with(self);
    }
}

/// What the names of classes end with while their uses are looked at.
const MARK: &str = "%class";

struct Values {
    declared: HashSet<String>,
    /// The classes whose constructor has a parameter before a rest parameter.
    fixed: HashSet<String>,
    /// The classes that are used as values.
    used: Vec<String>,
    /// Whether there is an `x.constructor`.
    constructor: bool,
    /// Whether there is a `new x.constructor(...)`.
    makes: bool,
    /// Whether the name of a constructor is only known at run time.
    renamed: bool,
    /// Whether a prototype got a `constructor` that is another class.
    given: bool,
    /// The static members that each class has, if all that it extends is
    /// known. Others are asked of its value: they can have been stored with a
    /// computed name, or are `undefined`.
    open: HashMap<String, HashSet<String>>,
}

/// The static members of `all`, for `open`.
fn members_of(all: &[ast::ClassDecl]) -> HashMap<String, HashSet<String>> {
    let by_name: HashMap<&str, &ast::ClassDecl> = all.iter().map(|c| (&*c.ident.sym, c)).collect();
    let line = |c: &ast::ClassDecl| {
        let (mut found, mut at) = (HashSet::new(), c);
        for _ in 0..=all.len() {
            found.extend(at.class.body.iter().filter_map(|m| match m {
                ast::ClassMember::PrivateMethod(_) | ast::ClassMember::PrivateProp(_) => None,
                m => is_static(m),
            }));
            match at.class.super_class.as_deref().map(strip) {
                None => return Some((c.ident.sym.to_string(), found)),
                Some(ast::Expr::Ident(p)) => at = by_name.get(&*p.sym)?,
                _ => return None,
            }
        }
        None
    };
    all.iter().filter_map(line).collect()
}

impl Values {
    fn class(&self, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Ident(i) = strip(e) else { return None };
        if let Some(c) = i.sym.strip_suffix(MARK) {
            return Some(c.to_string());
        }
        ((KNOWN.contains(&&*i.sym) || super::intl::is_class(&i.sym)) && !self.declared.contains(&*i.sym)).then(|| i.sym.to_string())
    }

    /// Whether `e` can only be a class by its value.
    fn computed(&self, e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Ident(i) => !i.sym.ends_with(MARK) && self.declared.contains(&*i.sym),
            ast::Expr::Member(_) | ast::Expr::Call(_) | ast::Expr::Cond(_) | ast::Expr::Bin(_) | ast::Expr::OptChain(_) => true,
            _ => false,
        }
    }

    /// Whether `new A(...args)` spreads what is only known at run time over
    /// parameters.
    fn spreads(&self, n: &ast::NewExpr) -> bool {
        let list = |a: &ast::ExprOrSpread| a.spread.is_some() && !matches!(strip(&a.expr), ast::Expr::Array(_));
        self.class(&n.callee).is_some_and(|c| self.fixed.contains(&c)) && n.args.iter().flatten().any(list)
    }

    /// Visits what is called.
    fn callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(f) => self.named(f),
            c => c.visit_mut_with(self),
        }
    }

    /// Visits what has a class in a place where only its name can be.
    fn named(&mut self, e: &mut Box<ast::Expr>) {
        if self.class(e).is_none() {
            e.visit_mut_with(self);
        }
    }
}

fn call(f: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(f, span))), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

impl VisitMut for Values {
    /// `({ constructor }) => ...`
    fn visit_mut_object_pat(&mut self, p: &mut ast::ObjectPat) {
        self.constructor |= p.props.iter().any(|p| match p {
            ast::ObjectPatProp::Assign(a) => &*a.key.id.sym == "constructor",
            ast::ObjectPatProp::KeyValue(kv) => super::objects::prop_name(&kv.key).as_deref() == Some("constructor"),
            ast::ObjectPatProp::Rest(_) => false,
        });
        p.visit_mut_children_with(self);
    }
    /// Its key is an expression, but not a value.
    fn visit_mut_ts_property_signature(&mut self, _: &mut ast::TsPropertySignature) {}
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.super_class.iter_mut().for_each(|e| self.named(e));
        c.body.visit_mut_with(self);
    }

    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            let e = ast::Expr::Ident(i.clone());
            if let Some(c) = self.class(&e) {
                let key = ast::PropName::Ident(ast::IdentName::new(c.into(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(e) });
            }
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        self.callee(&mut c.callee);
        // `xs.map(String)` needs only a function, not the class.
        let called = matches!(&c.callee, ast::Callee::Expr(f) if matches!(strip(f), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if CALLS_BACK.contains(&&*p.sym))));
        for a in &mut c.args {
            if !called || !matches!(&*a.expr, ast::Expr::Ident(i) if KNOWN[..3].contains(&&*i.sym)) {
                a.visit_mut_with(self);
            }
        }
    }

    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        // `A.prototype.on`, a method that `A` has from a class of Node.
        if let (ast::Expr::Member(of), ast::MemberProp::Ident(_)) = (strip(&m.obj), &m.prop) {
            if matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                if let Some(c) = self.class(&of.obj) {
                    let member = ast::MemberExpr { obj: Box::new(ident(&c, of.obj.span())), ..of.clone() };
                    m.obj = Box::new(ast::Expr::Member(member));
                    return;
                }
            }
        }
        match &m.prop {
            // It can be one of those with computed names.
            ast::MemberProp::Ident(p) if !super::function_props::OF_ALL.contains(&&*p.sym) && self.class(&m.obj).and_then(|c| self.open.get(&c)).is_some_and(|s| !s.contains(&*p.sym)) => m.obj.visit_mut_with(self),
            ast::MemberProp::Ident(p) if &*p.sym == "toString" && self.class(&m.obj).is_some_and(|c| self.open.get(&c).is_none_or(|s| !s.contains("toString"))) => m.obj.visit_mut_with(self),
            // What a class has as a value is asked of the value.
            ast::MemberProp::Ident(p) if !matches!(&*p.sym, "name" | "length") => self.named(&mut m.obj),
            ast::MemberProp::PrivateName(_) => self.named(&mut m.obj),
            _ => m.obj.visit_mut_with(self),
        }
        m.prop.visit_mut_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if let Some(c) = self.class(e) {
            let n = self.used.iter().position(|u| *u == c).unwrap_or_else(|| {
                self.used.push(c);
                self.used.len() - 1
            });
            *e = ident(&format!("__class{n}"), span);
            return;
        }
        match e {
            ast::Expr::New(n) if self.computed(&n.callee) || self.spreads(n) => {
                // `new x.constructor(3)` for an array or a plain object.
                if matches!(strip(&n.callee), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") && !m.obj.is_this()) {
                    self.makes = true;
                    for c in ["Array", "Object"] {
                        if !self.declared.contains(c) && !self.used.iter().any(|u| u == c) {
                            self.used.push(c.into());
                        }
                    }
                }
                let elems = n.args.take().unwrap_or_default().into_iter().map(Some).collect();
                *e = call("__construct", vec![(*n.callee).clone(), ast::Expr::Array(ast::ArrayLit { span, elems })], span);
            }
            ast::Expr::New(n) => {
                self.named(&mut n.callee);
                n.args.visit_mut_with(self);
                return;
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf => {
                if self.computed(&b.right) {
                    *e = call("__isInstance", vec![(*b.left).clone(), (*b.right).clone()], span);
                } else {
                    b.left.visit_mut_with(self);
                    return;
                }
            }
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") => {
                self.constructor = true;
                *e = call(if self.given { "__givenConstructor" } else { "__constructorOf" }, vec![(*m.obj).clone()], span);
            }
            // `x.constructor.name` needs no class.
            ast::Expr::Member(m) if !self.renamed && matches!((&*m.obj, &m.prop), (ast::Expr::Member(c), ast::MemberProp::Ident(p)) if &*p.sym == "name" && matches!(&c.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor")) => {
                if let ast::Expr::Member(c) = &mut *m.obj {
                    c.obj.visit_mut_with(self);
                }
                return;
            }
            _ => {}
        }
        e.visit_mut_children_with(self);
    }
}

/// The functions that say what the classes are that are values.
pub(super) struct Found {
    /// Their text. `$C{n}` stands for `names[n]`.
    pub(super) text: String,
    pub(super) names: Vec<String>,
    /// The name of each class that is a value, and the number for `names.rs`.
    pub(super) shown: Vec<(String, usize)>,
    /// The same for functions of the program that make instances
    /// (`captures.rs`), by where they start.
    pub(super) bound: Vec<(u32, (String, usize))>,
}

/// What such a function gives, without the type that it may be given as.
pub(super) fn made(e: &ast::Expr) -> &ast::Expr {
    match strip(e) {
        ast::Expr::TsAs(a) => made(&a.expr),
        e => e,
    }
}

/// The functions that `captures.rs` makes for classes that use variables of
/// functions, and those classes.
#[derive(Default)]
struct Makers(Vec<(u32, String)>);

impl Visit for Makers {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Arrow(a))) = (&d.name, d.init.as_deref()) {
            if i.id.sym.ends_with(super::captures::BOUND) {
                let new = match &*a.body {
                    ast::ArrowFunctionBody::Expr(e) => made(e),
                    _ => unreachable!("it is made with an expression"),
                };
                if let ast::Expr::New(ast::NewExpr { callee, .. }) = new {
                    if let ast::Expr::Ident(c) = &**callee {
                        self.0.push((a.span.lo.0, c.sym.trim_end_matches(MARK).to_string()));
                    }
                }
            }
        }
        d.visit_children_with(self);
    }
}

/// The functions that `library.ts` has for a program without such classes.
pub(super) const ASKED: [&str; 4] = ["__classIs", "__classMember", "__classOf", "__classStore"];

/// Gives variable `.0` the name `.1`.
pub(super) struct Renamed<'n>(pub(super) &'n str, pub(super) &'n str);

impl VisitMut for Renamed<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if *i.sym == *self.0 {
            i.sym = self.1.into();
        }
    }
}

/// Gives `$C{n}` the names of the classes.
pub(super) struct Named<'n>(pub(super) &'n [String]);

impl VisitMut for Named<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some(n) = i.sym.strip_prefix("$C").and_then(|n| n.parse::<usize>().ok()) {
            i.sym = self.0[n].as_str().into();
        } else if self.0.iter().any(|n| **n == *i.sym) && !super::undeclared::of_node(&i.sym) && !KNOWN.contains(&&*i.sym) && !super::intl::is_class(&i.sym) {
            // A parameter here would hide the class of the program.
            i.sym = format!("{}$in", i.sym).into();
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
            *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(i.clone())) });
        }
        p.visit_mut_children_with(self);
    }
}

/// Replaces the classes that are used as values in `files`, whose types have
/// been added. `shown` gives the name that a class was declared with.
/// `reflects`: whether the program has the code of `reflect.ts`.
pub(super) fn replace(files: &mut [Vec<ast::Stmt>], shown: impl Fn(&str) -> String, reflects: bool, source: &dyn Fn(&ast::Class) -> (Option<String>, bool)) -> Option<Found> {
    let mut declared = Declared::default();
    files.iter().for_each(|f| f.visit_with(&mut declared));
    let all: Vec<ast::ClassDecl> = classes(files).cloned().collect();
    // Locals can hide them.
    for c in &all {
        let name = c.ident.sym.to_string();
        let marked = format!("{name}{MARK}");
        files.iter_mut().flatten().for_each(|s| s.visit_mut_with(&mut Global::one(&name, &marked)));
    }
    let own = |c: &ast::ClassDecl| {
        c.class.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None }).map(|k| {
            matches!(k.params.first(), Some(ast::ParamOrTsParamProp::Param(p)) if !matches!(p.pat, ast::Pat::Rest(_)))
        })
    };
    let mut fixed: HashSet<String> = all.iter().filter(|c| own(c) == Some(true)).map(|c| c.ident.sym.to_string()).collect();
    loop {
        let from = |c: &&ast::ClassDecl| own(c).is_none() && matches!(c.class.super_class.as_deref(), Some(ast::Expr::Ident(p)) if fixed.contains(p.sym.trim_end_matches(MARK)));
        let more: Vec<String> = all.iter().filter(from).map(|c| c.ident.sym.to_string()).filter(|c| !fixed.contains(c)).collect();
        if more.is_empty() {
            break;
        }
        fixed.extend(more);
    }
    let mut bound = Makers::default();
    files.iter().for_each(|f| f.visit_with(&mut bound));
    let open = members_of(&all);
    let given = all.iter().flat_map(|c| &c.class.body).any(|m| matches!(m, ast::ClassMember::Method(m) if super::objects::prop_name(&m.key).as_deref() == Some(super::prototypes::CONSTRUCTOR)));
    let mut values = Values { open, fixed, declared: declared.0, used: Vec::new(), constructor: false, makes: false, renamed: given || super::set_protos::renamed(files), given };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut values));
    let mut used = values.used;
    // On the base, any of these can be what makes an object, or its prototype.
    if values.constructor && !values.makes && super::base::on() {
        values.makes = true;
        used.extend(["Array", "Object"].into_iter().filter(|c| !values.declared.contains(*c)).map(String::from).filter(|c| !used.contains(c)).collect::<Vec<_>>());
    }
    if values.makes {
        // Other arrays that the program has.
        let mut made = Made::default();
        files.iter().for_each(|f| f.visit_with(&mut made));
        used.extend(KNOWN.iter().filter(|c| made.0.contains(**c) && !values.declared.contains(**c)).map(|c| c.to_string()).filter(|c| !used.contains(c)).collect::<Vec<_>>());
    }
    if values.constructor {
        for c in &all {
            if !used.iter().any(|u| *u == *c.ident.sym) {
                used.push(c.ident.sym.to_string());
            }
        }
    }
    for c in &all {
        let name = c.ident.sym.to_string();
        let marked = format!("{name}{MARK}");
        files.iter_mut().flatten().for_each(|s| s.visit_mut_with(&mut Rename(&marked, &name)));
    }
    for (_, c) in &bound.0 {
        if !used.contains(c) {
            used.push(c.clone());
        }
    }
    if used.is_empty() {
        return None;
    }
    let by_name: HashMap<&str, &ast::ClassDecl> = all.iter().map(|c| (&*c.ident.sym, c)).collect();
    // A class, those that it extends, and the first that is not declared.
    let line = |name: &str| {
        let (mut line, mut at) = (Vec::new(), name.to_string());
        while let Some(c) = by_name.get(&*at).filter(|_| line.len() < 1000) {
            line.push(*c);
            match c.class.super_class.as_deref().map(strip) {
                Some(ast::Expr::Ident(p)) => at = p.sym.to_string(),
                _ => return (line, None),
            }
        }
        (line, Some(at))
    };
    let mut names = used.clone();
    let (mut text, mut is, mut member, mut store_in, mut numbers) = (String::new(), String::new(), String::new(), String::new(), Vec::new());
    let prototypes = super::builtin_protos::read(files);
    let by_base = super::bases::asks(files);
    for (n, name) in used.iter().enumerate() {
        let (line, foreign) = line(name);
        // The constructor that it has, or has from another class.
        let made = line.iter().find_map(|c| c.class.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None }));
        let (mut params, mut rest, mut length) = (0, false, 0);
        if let Some(k) = made {
            let pats: Vec<&ast::Pat> = k.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&p.pat) } else { None }).collect();
            rest = matches!(pats.last(), Some(ast::Pat::Rest(_)));
            params = pats.len() - rest as usize;
            length = pats.iter().take_while(|p| !matches!(p, ast::Pat::Assign(_) | ast::Pat::Rest(_))).count();
        } else {
            match foreign.as_deref() {
                None => {}
                Some("Map" | "WeakMap" | "Set" | "WeakSet" | "Symbol") => params = 1,
                Some("Proxy" | "AggregateError") => (params, length) = (2, 2),
                // How many they get matters.
                Some("Array" | super::lists::LIST | super::lists::LIST_OF) => (rest, length) = (true, 1),
                Some("Date") => (params, length) = (7, 7),
                Some("PerformanceEntry") => (params, length) = (5, 0),
                Some("AbortController" | "AbortSignal" | "EventTarget" | "TextEncoder" | "MessageChannel" | "MessagePort") => {}
                Some("URLSearchParams" | "TextDecoder") => params = 1,
                Some(_) if line.is_empty() && KNOWN[..5].contains(&&**name) => (params, length) = (1, 1),
                Some(_) => (params, length) = (2, 1),
            }
        }
        let types = match &**name {
            "Map" | "WeakMap" if line.is_empty() => "<any, any>",
            "Set" | "WeakSet" | "WeakRef" | "FinalizationRegistry" if line.is_empty() => "<any>",
            _ => "",
        };
        let mut takes: Vec<String> = (0..params).map(|i| format!("a{i}?: any")).collect();
        let mut gives: Vec<String> = (0..params).map(|i| format!("a{i}")).collect();
        if rest {
            takes.push("...r: any[]".into());
            gives.push("...r".into());
        }
        let (make, test) = match &**name {
            // `String()` is not `String(undefined)`.
            "String" | "Number" if line.is_empty() => {
                takes = vec!["...r: any[]".into()];
                (format!("r.length === 0 ? {} : {name}(r[0])", if name.as_str() == "String" { "\"\"" } else { "0" }), "false")
            }
            "Boolean" if line.is_empty() => ("Boolean(a0)".into(), "false"),
            "Symbol" if line.is_empty() => ("Symbol(a0)".into(), "false"),
            "BigInt" if line.is_empty() => ("BigInt(a0)".into(), "false"),
            "Buffer" if line.is_empty() => ("Buffer.__new(a0, a1)".into(), ""),
            "Iterator" if line.is_empty() => ("__noFunctionMade()".into(), "x instanceof Iterator"),
            "Proxy" if line.is_empty() => ("__proxy(a0, a1)".into(), "false"),
            "Function" if line.is_empty() => ("__noFunctionMade()".into(), "typeof x === \"function\""),
            "Object" if line.is_empty() => ("a0 === undefined || a0 === null ? __plainObject() : a0".into(), "typeof x === \"function\" || (typeof x === \"object\" && x !== null)"),
            "Array" if line.is_empty() => {
                takes = vec!["...r: any[]".into()];
                ("r.length === 1 && typeof r[0] === \"number\" ? new Array<any>(r[0]) : r".into(), "Array.isArray(x)")
            }
            "Uint8Array" | "Uint16Array" | "Uint32Array" | "Int8Array" | "Int16Array" | "Int32Array" | "Float32Array" | "Float64Array" | "Uint8ClampedArray" if line.is_empty() => {
                takes.push("a2?: any".into());
                (format!("a0 instanceof ArrayBuffer ? new {name}(a0, a1 === undefined ? undefined : Number(a1), a2 === undefined ? undefined : Number(a2)) : new {name}(typeof a0 === \"object\" ? Array.from(a0 as any).map((v: any): number => Number(v)) : a0 === undefined ? 0 : Number(a0))"), "")
            }
            "RegExp" if line.is_empty() => ("a0 instanceof RegExp ? new RegExp(a0.source, a1 === undefined ? a0.flags : String(a1)) : new RegExp(a0 === undefined ? \"(?:)\" : String(a0), a1 === undefined ? \"\" : String(a1))".into(), "x instanceof RegExp"),
            "ArrayBuffer" if line.is_empty() => ("new ArrayBuffer(Number(a0))".into(), ""),
            "DataView" if line.is_empty() => {
                takes.push("a2?: any".into());
                ("new DataView(a0, a1, a2)".into(), "")
            }
            "Promise" if line.is_empty() => ("new Promise<any>(a0)".into(), "x instanceof Promise"),
            _ if line.first().is_some_and(|c| super::makers::asks(&c.class)) => (format!("new $C{n}({}).{}()", gives.join(", "), super::makers::MADE), ""),
            _ => (format!("new $C{n}{types}({})", gives.join(", ")), ""),
        };
        // Each call of the function around makes another class.
        let by = line.first().and_then(|c| super::captures::made_by_of(&c.class));
        let test = match by {
            Some(by) => format!("x instanceof $C{n} && x.{by}().f === f"),
            None if test.is_empty() => format!("x instanceof $C{n}"),
            None => test.to_string(),
        };
        let _ = writeln!(text, "const __class{n}: any = ({}): any => ({make});", takes.join(", "));
        let _ = writeln!(is, "case {n}: return {test};");
        numbers.push((name.strip_prefix("__Intl_").map_or_else(|| shown(name), String::from), length + FIRST * (n + 1)));
        let prototype = if reflects && prototypes { format!(" case \"prototype\": return __prototype(__class{n});") } else { String::new() };
        if line.is_empty() {
            // `TypeError` extends `Error`.
            let parent = used.iter().position(|u| u == "Error").filter(|_| name != "Error" && name.ends_with("Error")).map_or(String::new(), |k| format!(" case \"%parent\": return __class{k};"));
            // It is shown as a function.
            let _ = writeln!(member, "case {n}: switch (key) {{ case \"%extends\": return \"%\";{parent}{prototype}{} }} break;", super::globals::members(name, files, reflects));
            continue;
        }
        let from = line.get(1).map(|c| c.ident.sym.to_string()).or(foreign);
        let parent = from.as_ref().and_then(|p| used.iter().position(|u| u == p)).map_or(String::new(), |k| format!(" case \"%parent\": return __class{k};"));
        let mut keys = from.map_or(String::new(), |p| format!("case \"%extends\": return \" extends {}\";", if p.starts_with("__List") { "Array".into() } else { shown(&p) })) + &parent + &prototype;
        if by_base {
            let _ = write!(keys, " case \"%name\": return {name:?};");
        }
        let (text, function) = line.first().map(|c| source(&c.class)).unwrap_or_default();
        if function {
            keys.push_str(" case \"%function\": return true;");
        }
        if let Some(s) = text {
            let _ = write!(keys, " case \"%source\": return {s:?};");
        }
        let mut seen = HashSet::new();
        let (mut fields, mut unset) = (String::new(), String::new());
        // The fields that a class may have of its own as the program runs.
        let mut may: HashMap<String, String> = HashMap::new();
        let mut sets = String::new();
        let mut set = HashSet::new();
        for (far, c) in line.into_iter().enumerate() {
            let marked = |by: &str| -> HashSet<String> { c.class.body.iter().filter_map(is_static).filter_map(|n| n.strip_prefix(by).map(str::to_string)).collect() };
            let (flags, late) = (marked(OWN), marked(LATE));
            for m in &c.class.body {
                let Some(key) = is_static(m) else { continue };
                let setter = matches!(m, ast::ClassMember::Method(m) if m.kind == ast::MethodKind::Setter);
                let plain = !key.is_empty() && !key.starts_with(|c: char| c.is_ascii_digit()) && key.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'));
                if key.starts_with(OWN) || key.starts_with(LATE) {
                    continue;
                }
                if plain && far == 0 && matches!(m, ast::ClassMember::ClassProp(_)) {
                    let own = if flags.contains(&key) { format!(" $C{n}.{OWN}{key} = true;") } else { String::new() };
                    let _ = write!(sets, " case \"{key}\": $C{n}.{key} = v;{own} return true;");
                }
                if setter && plain && set.insert(key.clone()) {
                    names.push(c.ident.sym.to_string());
                    let _ = write!(sets, " case \"{key}\": $C{}.{key} = v; return true;", names.len() - 1);
                }
                if flags.contains(&key) && !seen.contains(&key) {
                    names.push(c.ident.sym.to_string());
                    let k = names.len() - 1;
                    let _ = write!(may.entry(key.clone()).or_default(), " if ($C{k}.{OWN}{key}) return $C{k}.{key};");
                    if far == 0 && plain {
                        let _ = write!(fields, "{key}: $C{k}.{key}, ");
                        let _ = write!(unset, "if (!$C{k}.{OWN}{key}) delete all.{key}; ");
                    }
                    continue;
                }
                if !setter && plain && seen.insert(key.clone()) {
                    names.push(c.ident.sym.to_string());
                    let own = may.get(&key).map_or("", |m| m);
                    let _ = write!(keys, " case \"{key}\":{own} return $C{}.{key};", names.len() - 1);
                    if far == 0 && matches!(m, ast::ClassMember::ClassProp(_)) {
                        let k = names.len() - 1;
                        let _ = write!(fields, "{key}: $C{k}.{key}, ");
                        if late.contains(&key) {
                            let _ = write!(unset, "if (all.{key} === undefined) delete all.{key}; ");
                        }
                    }
                }
            }
        }
        if !fields.is_empty() {
            let _ = write!(keys, " case \"%fields\": {{ const all: Record<string, any> = {{ {fields} }}; {unset}return all; }}");
        }
        if !sets.is_empty() {
            let _ = writeln!(store_in, "case {n}: switch (key) {{ {sets} }} break;");
        }
        if !keys.is_empty() {
            let _ = writeln!(member, "case {n}: switch (key) {{ {keys} }} break;");
        }
    }
    let _ = writeln!(text, "function __classIs(n: number, x: any, f: any): boolean {{ switch (n) {{ {is} }} return false; }}");
    if given {
        // That of a class whose prototype got another one (`prototypes.rs`).
        let _ = writeln!(text, "function __givenConstructor(x: any): any {{ const c: any = typeof x === \"object\" && x !== null ? x.{} : undefined; return c === undefined ? __constructorOf(x) : c; }}", super::prototypes::CONSTRUCTOR);
    }
    let _ = writeln!(text, "function __classMember(n: number, key: string): any {{ switch (n) {{ {member} }} return undefined; }}");
    let _ = writeln!(text, "function __classStore(n: number, key: string, v: any): boolean {{ switch (n) {{ {store_in} }} return false; }}");
    // The classes that extend others first.
    let mut order: Vec<usize> = (0..used.len()).filter(|n| by_name.contains_key(&*used[*n])).collect();
    order.sort_by_key(|n| std::cmp::Reverse(line(&used[*n]).0.len()));
    // A class with variables of a function is not known by its instances.
    let taken = |name: &str| by_name.get(name).map_or(0, |c| super::captures::taken(&c.class));
    let of: String = order
        .iter()
        .map(|n| match (taken(&used[*n]), by_name.get(&*used[*n]).and_then(|c| super::captures::made_by_of(&c.class))) {
            (_, Some(by)) => format!("if (x instanceof $C{n}) return x.{by}().f;\n"),
            (0, None) => format!("if (x instanceof $C{n}) return __class{n};\n"),
            _ => format!("if (x instanceof $C{n}) throw new TypeError(\"`constructor` of a class that uses variables of a function is not supported yet\");\n"),
        })
        .collect();
    let known = |name: &str, test: &str| match used.iter().position(|u| u == name && !by_name.contains_key(name)) {
        Some(n) => format!("if ({test}) return __class{n};\n"),
        None => String::new(),
    };
    let first = known("String", "typeof x === \"string\"") + &known("Number", "typeof x === \"number\"") + &known("Boolean", "typeof x === \"boolean\"") + &known("Symbol", "typeof x === \"symbol\"") + &known("BigInt", "typeof x === \"bigint\"") + &known("Array", "Array.isArray(x)");
    let mut last: String = KNOWN[6..].iter().filter(|k| !matches!(**k, "Symbol" | "BigInt" | "Proxy")).map(|k| match *k {
        // A `Buffer` is one, too.
        "Uint8Array" => known(k, "x instanceof Uint8Array && __typeName(x) !== \"Buffer\""),
        k => known(k, &format!("x instanceof {k}")),
    }).collect();
    last.extend(used.iter().filter(|u| super::intl::is_class(u)).map(|u| known(u, &format!("x instanceof {u}"))));
    // One of the language that the program does not name is not `Error`.
    let others = "[\"TypeError\", \"RangeError\", \"SyntaxError\", \"ReferenceError\", \"URIError\", \"EvalError\", \"AggregateError\", \"DOMException\"]";
    last += &known("Error", &format!("x instanceof Error && !{others}.includes(__className(x))"));
    last += &(known("Function", "typeof x === \"function\"") + &known("Object", "__isPlain(x)"));
    let of = if values.constructor { first + &of + &last } else { String::new() };
    let _ = writeln!(text, "function __classOf(x: any): any {{ {of} return undefined; }}");
    let bound = bound.0.into_iter().map(|(at, c)| {
        let n = used.iter().position(|u| *u == c).expect("it was added");
        let (name, number) = &numbers[n];
        (at, (name.clone(), number - taken(&c)))
    });
    let bound = bound.collect();
    Some(Found { text, names, shown: numbers, bound })
}
