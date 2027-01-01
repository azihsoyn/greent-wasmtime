//! The classes of a JavaScript program that need not go to the common base
//! (`base.rs`): all that is done with them is known, so they stay classes,
//! which are much faster.
//!
//! A class at the top of a file is one of these if
//! - its name is declared once, and only used in `new C()`, `x instanceof C`,
//!   `class D extends C` and for static members that it has;
//! - it extends nothing, or another one of these, and so do all others that
//!   extend it: one that is not takes its whole group with it;
//! - it has no computed names, no static blocks, and no `new.target`,
//!   `super.x` that is not called, or `this[x] = y`;
//! - its static members do not use `this`, which passes the class on;
//! - it has no member that the language itself reads or calls, as `toString`;
//! - no file stores over one of its methods or deletes one of its members, or
//!   looks at prototypes and constructors.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{objects::prop_name, strip};

/// A class that is kept, and the names of its methods and fields.
struct Kept {
    name: String,
    methods: HashSet<String>,
    fields: HashSet<String>,
}

thread_local! {
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
    static STORED: RefCell<HashSet<String>> = RefCell::default();
    static DELETED: RefCell<HashSet<String>> = RefCell::default();
    /// Whether a file looks at prototypes.
    static LOOKS: Cell<bool> = const { Cell::new(false) };
    /// The classes that turned out not to be certain, by file and name.
    static NOT: RefCell<HashSet<String>> = RefCell::default();
}

/// What a file does with the members of objects.
#[derive(Default)]
struct Acts {
    stored: HashSet<String>,
    deleted: HashSet<String>,
    looks: bool,
}

/// The members that the language reads or calls.
const CALLED: [&str; 11] = ["toString", "valueOf", "toLocaleString", "toJSON", "then", "next", "return", "throw", "length", "inspect", "name"];

const LOOKED_AT: [&str; 10] = [
    "constructor", "__proto__", "setPrototypeOf", "getPrototypeOf", "isPrototypeOf", "defineProperty", "defineProperties", "getOwnPropertyDescriptor", "getOwnPropertyDescriptors",
    "__defineGetter__",
];

impl Acts {
    fn target(&mut self, e: &ast::Expr, deleted: bool) {
        let ast::Expr::Member(m) = strip(e) else { return };
        let name = match &m.prop {
            ast::MemberProp::Ident(p) => p.sym.to_string(),
            ast::MemberProp::PrivateName(_) => return,
            ast::MemberProp::Computed(c) => match strip(&c.expr) {
                ast::Expr::Lit(ast::Lit::Str(s)) => s.value.to_string_lossy().into_owned(),
                _ => return,
            },
        };
        if deleted { self.deleted.insert(name) } else { self.stored.insert(name) };
    }
}

impl Visit for Acts {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.target(&ast::Expr::Member(m.clone()), false);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.target(&u.arg, false);
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete {
            self.target(&u.arg, true);
        }
        u.visit_children_with(self);
    }
    // `[a.b] = c` and `for (a.b of c)`.
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            self.target(e, false);
        }
        p.visit_children_with(self);
    }
    fn visit_constructor(&mut self, c: &ast::Constructor) {
        c.params.visit_with(self);
        c.body.visit_with(self);
    }
    // A copy of an instance is a plain object.
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.looks |= &*i.sym == "structuredClone" || LOOKED_AT.contains(&&*i.sym);
    }
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.looks |= LOOKED_AT.contains(&&*i.sym);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.looks |= s.value.as_str().is_some_and(|s| LOOKED_AT.contains(&s));
    }
}

/// How often names are declared, and what is done with them besides what a
/// certain class allows.
#[derive(Default)]
struct Uses {
    declared: HashMap<String, usize>,
    passed: HashSet<String>,
    statics: Vec<(String, String)>,
}

impl Uses {
    /// `e` in a place where a class may be.
    fn allowed(&mut self, e: &ast::Expr) {
        if !e.is_ident() {
            e.visit_with(self);
        }
    }
    fn declare(&mut self, i: &ast::Ident) {
        *self.declared.entry(i.sym.to_string()).or_default() += 1;
    }
}

impl Visit for Uses {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declare(&i.id);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declare(&p.key.id);
        p.value.visit_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.declare(&f.ident);
        f.function.visit_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        f.ident.iter().for_each(|i| self.declare(i));
        f.function.visit_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.declare(&c.ident);
        c.class.visit_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        c.ident.iter().for_each(|i| self.declare(i));
        c.class.visit_with(self);
    }
    fn visit_import_decl(&mut self, d: &ast::ImportDecl) {
        d.specifiers.iter().for_each(|s| self.declare(s.local()));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        c.super_class.iter().for_each(|p| self.allowed(p));
        c.body.visit_with(self);
        c.decorators.visit_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.allowed(&n.callee);
        n.args.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        b.left.visit_with(self);
        if b.op == ast::BinaryOp::InstanceOf { self.allowed(&b.right) } else { b.right.visit_with(self) }
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match (&*m.obj, &m.prop) {
            (ast::Expr::Ident(c), ast::MemberProp::Ident(p)) => self.statics.push((c.sym.to_string(), p.sym.to_string())),
            (_, p) => {
                m.obj.visit_with(self);
                p.visit_with(self);
            }
        }
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.passed.insert(i.sym.to_string());
    }
}

/// Whether the body of a class has what only the base knows.
#[derive(Default)]
struct Odd(bool);

impl Visit for Odd {
    fn visit_meta_prop_expr(&mut self, _: &ast::MetaPropExpr) {
        self.0 = true;
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        match &c.callee {
            // `super.m()`
            ast::Callee::Expr(f) if matches!(&**f, ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(_), .. })) => {}
            f => f.visit_with(self),
        }
        c.args.visit_with(self);
    }
    // Its private names are not those of the base.
    fn visit_class(&mut self, _: &ast::Class) {
        self.0 = true;
    }
    fn visit_super_prop_expr(&mut self, _: &ast::SuperPropExpr) {
        self.0 = true;
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. })) = &a.left {
            self.0 |= obj.is_this();
        }
        a.visit_children_with(self);
    }
}

/// Whether a static member uses `this`, which is the class.
fn has_this(m: &ast::ClassMember) -> bool {
    struct This(bool);
    impl Visit for This {
        fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
            self.0 = true;
        }
    }
    let mut this = This(false);
    m.visit_with(&mut this);
    this.0
}

/// Whether `body` gives a value back, other than from functions in it.
fn returns(body: &ast::FunctionBody) -> bool {
    struct Returns(bool);
    impl Visit for Returns {
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            self.0 |= r.arg.is_some();
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    }
    let mut r = Returns(false);
    body.visit_with(&mut r);
    r.0
}

/// A class with its static names, and what it extends.
struct Known {
    kept: Kept,
    statics: HashSet<String>,
    parent: Option<String>,
}

fn known(name: &str, c: &ast::Class) -> Option<Known> {
    let parent = match c.super_class.as_deref() {
        Some(ast::Expr::Ident(p)) => Some(p.sym.to_string()),
        Some(_) => return None,
        None => None,
    };
    let mut odd = Odd(!c.decorators.is_empty());
    c.body.visit_with(&mut odd);
    if odd.0 {
        return None;
    }
    let (mut methods, mut fields, mut statics) = (HashSet::new(), HashSet::new(), HashSet::new());
    let plain = |k: &ast::PropName| if k.is_computed() { None } else { prop_name(k) };
    for m in &c.body {
        match m {
            ast::ClassMember::Constructor(k) => {
                if k.body.as_ref().is_some_and(returns) {
                    return None;
                }
            }
            ast::ClassMember::Method(ast::ClassMethod { is_static: true, .. }) | ast::ClassMember::ClassProp(ast::ClassProp { is_static: true, .. }) | ast::ClassMember::PrivateMethod(ast::PrivateMethod { is_static: true, .. }) | ast::ClassMember::PrivateProp(ast::PrivateProp { is_static: true, .. }) if has_this(m) => return None,
            ast::ClassMember::Method(m) => _ = if m.is_static { statics.insert(plain(&m.key)?) } else { methods.insert(plain(&m.key)?) },
            ast::ClassMember::ClassProp(p) => _ = if p.is_static { statics.insert(plain(&p.key)?) } else { fields.insert(plain(&p.key)?) },
            ast::ClassMember::PrivateMethod(_) | ast::ClassMember::PrivateProp(_) | ast::ClassMember::Empty(_) => {}
            _ => return None,
        }
    }
    // These are what every function has.
    if ["name", "length", "prototype", "caller", "arguments", "call", "apply", "bind", "toString"].iter().any(|n| statics.contains(*n)) {
        return None;
    }
    let mut acts = Acts::default();
    c.body.visit_with(&mut acts);
    fields.extend(acts.stored);
    if CALLED.iter().any(|n| methods.contains(*n) || fields.contains(*n)) {
        return None;
    }
    Some(Known { kept: Kept { name: name.into(), methods, fields }, statics, parent })
}

/// The names of the classes of a file that stay classes. `file` tells files
/// apart.
pub(super) fn classes(module: &ast::Module, file: &str) -> HashSet<String> {
    let mut acts = Acts::default();
    module.visit_with(&mut acts);
    STORED.with_borrow_mut(|s| s.extend(acts.stored));
    DELETED.with_borrow_mut(|d| d.extend(acts.deleted));
    LOOKS.set(LOOKS.get() | acts.looks);
    let mut all: HashMap<String, Known> = HashMap::new();
    // Every class that extends a name, also those that are in functions.
    struct Heirs(Vec<(String, Option<String>)>);
    impl Visit for Heirs {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.add(&c.class, Some(c.ident.sym.to_string()));
            c.class.visit_children_with(self);
        }
        fn visit_class(&mut self, c: &ast::Class) {
            self.add(c, None);
            c.visit_children_with(self);
        }
    }
    impl Heirs {
        fn add(&mut self, c: &ast::Class, name: Option<String>) {
            if let Some(ast::Expr::Ident(p)) = c.super_class.as_deref() {
                self.0.push((p.sym.to_string(), name));
            }
        }
    }
    for i in &module.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i {
            if let Some(k) = known(&c.ident.sym, &c.class) {
                all.insert(c.ident.sym.to_string(), k);
            }
        }
    }
    if all.is_empty() || LOOKS.get() {
        return HashSet::new();
    }
    let (mut uses, mut heirs) = (Uses::default(), Heirs(Vec::new()));
    module.visit_with(&mut uses);
    module.visit_with(&mut heirs);
    all.retain(|n, _| uses.declared.get(n) == Some(&1) && !uses.passed.contains(n) && !NOT.with_borrow(|not| not.contains(&format!("{file}:{n}"))));
    loop {
        let has = |c: &str, p: &str| {
            let mut at = Some(c);
            while let Some(k) = at.and_then(|n| all.get(n)) {
                if k.statics.contains(p) {
                    return true;
                }
                at = k.parent.as_deref();
            }
            false
        };
        let gone: BTreeSet<String> = all
            .iter()
            .filter(|(n, k)| {
                k.parent.as_ref().is_some_and(|p| !all.contains_key(p))
                    || heirs.0.iter().any(|(p, by)| p == *n && !by.as_ref().is_some_and(|b| all.contains_key(b)))
                    || uses.statics.iter().any(|(c, p)| c == *n && !has(c, p))
            })
            .map(|(n, _)| n.clone())
            .collect();
        if gone.is_empty() {
            break;
        }
        all.retain(|n, _| !gone.contains(n));
    }
    let names = all.keys().cloned().collect();
    KEPT.with_borrow_mut(|kept| kept.extend(all.into_values().map(|k| Kept { name: format!("{file}:{}", k.kept.name), ..k.kept })));
    names
}

/// What `read` gives, which reads all files. If a file that came later does
/// what makes a class uncertain, the files are read again.
pub(super) fn with<T>(read: impl Fn() -> T) -> T {
    NOT.take();
    LOOKS.set(false);
    loop {
        (KEPT.take(), STORED.take(), DELETED.take());
        let out = read();
        let (kept, stored, deleted) = (KEPT.take(), STORED.take(), DELETED.take());
        let wrong: Vec<String> = kept
            .into_iter()
            .filter(|k| LOOKS.get() || k.methods.iter().any(|m| stored.contains(m) || deleted.contains(m)) || k.fields.iter().any(|f| deleted.contains(f)))
            .map(|k| k.name)
            .collect();
        if wrong.is_empty() {
            return out;
        }
        NOT.with_borrow_mut(|n| n.extend(wrong));
    }
}
