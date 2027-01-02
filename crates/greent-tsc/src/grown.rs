//! JavaScript's classes whose instances get properties with names that are
//! only known when the program runs, as in `Object.assign(this, options)` and
//! `this[k] = v`. They get a field with a table for those that the class does
//! not declare. The library (its lines that start with `//%g `) reads and
//! stores there, and such instances are `any` in the program, so that every
//! read of another name asks the library.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The name of the field.
pub(super) const MORE: &str = "__more";

/// Whether a name that is only known at run time can be stored with `x[k]`.
fn computed(p: &ast::MemberProp) -> bool {
    matches!(p, ast::MemberProp::Computed(c) if !matches!(super::strip(&c.expr), ast::Expr::Lit(ast::Lit::Num(_))))
}

/// Whether `f` is `Array.prototype.push.call` or `[].push.call`.
fn borrowed(f: &ast::Expr) -> bool {
    let is = |p: &ast::MemberProp, names: &[&str]| matches!(p, ast::MemberProp::Ident(p) if names.contains(&&*p.sym));
    let ast::Expr::Member(call) = f else { return false };
    let ast::Expr::Member(push) = super::strip(&call.obj) else { return false };
    let array = match super::strip(&push.obj) {
        ast::Expr::Array(a) => a.elems.is_empty(),
        ast::Expr::Member(p) => p.obj.is_ident_ref_to("Array") && is(&p.prop, &["prototype"]),
        _ => false,
    };
    array && is(&call.prop, &["call", "apply"]) && is(&push.prop, &["push", "pop", "shift", "unshift"])
}

/// What `e` stores such names in: the `x` of `x[k] = v` or
/// `Object.assign(x, y)`.
fn target(e: &ast::Expr) -> Option<&ast::Expr> {
    match e {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if computed(&m.prop) => Some(super::strip(&m.obj)),
            _ => None,
        },
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "assign") => match c.args.first() {
            Some(a) if a.spread.is_none() => Some(super::strip(&a.expr)),
            _ => None,
        },
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperty") => match &c.args[..] {
            [a, k, _] if a.spread.is_none() && k.spread.is_none() && !(k.expr.is_lit() && a.expr.is_this()) => Some(super::strip(&a.expr)),
            _ => None,
        },
        // `Array.prototype.push.call(x, v)`
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if f.is_ident_ref_to("__onLike") => args.get(1).map(|a| super::strip(&a.expr)),
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if borrowed(f) => args.first().map(|a| super::strip(&a.expr)),
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperties") => c.args.first().map(|a| super::strip(&a.expr)),
        _ => None,
    }
}

/// Whether methods or the constructor store such names in `this`.
struct Grows(bool);

impl Visit for Grows {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if self.0 {
            return;
        }
        self.0 |= matches!(target(e), Some(ast::Expr::This(_)));
        // `this[0] = x`
        if let ast::Expr::Assign(ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) = e {
            self.0 |= m.obj.is_this() && matches!(&m.prop, ast::MemberProp::Computed(k) if matches!(super::strip(&k.expr), ast::Expr::Lit(ast::Lit::Num(_))));
        }
        e.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The names that are stored in `this`, and the functions that are called with
/// it: `init.call(this)`.
#[derive(Default)]
struct OnThis {
    names: HashSet<String>,
    calls: HashSet<String>,
}

/// Also after `this::take`.
fn is_this(e: &ast::Expr) -> bool {
    e.is_this() || matches!(e, ast::Expr::Ident(i) if &*i.sym == super::this::NAME)
}

impl Visit for OnThis {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = t {
            if is_this(obj) {
                self.names.insert(p.sym.to_string());
            }
        }
        t.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (ast::Callee::Expr(f), Some(this)) = (&c.callee, c.args.first()) {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(how), .. }) = &**f {
                if let (ast::Expr::Ident(f), "call" | "apply", true) = (super::strip(obj), &*how.sym, is_this(&this.expr)) {
                    self.calls.insert(f.sym.to_string());
                }
            }
        }
        if let (ast::Callee::Expr(call), [f, this, ..]) = (&c.callee, &c.args[..]) {
            if let (ast::Expr::Ident(call), ast::Expr::Ident(f), true) = (&**call, super::strip(&f.expr), is_this(&this.expr)) {
                if &*call.sym == "__callThis" {
                    self.calls.insert(f.sym.to_string());
                }
            }
        }
        c.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// What the functions that are declared anywhere store in their `this`.
#[derive(Default)]
struct Stores(HashMap<String, HashSet<String>>);

impl Stores {
    fn function(&mut self, name: &str, f: &ast::Function) {
        let mut on = OnThis::default();
        f.body.visit_with(&mut on);
        if !on.names.is_empty() {
            self.0.entry(name.to_string()).or_default().extend(on.names);
        }
    }
}

impl Visit for Stores {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(&f.ident.sym, &f.function);
        f.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Fn(f))) = (&d.name, d.init.as_deref().map(super::strip)) {
            self.function(&i.id.sym, &f.function);
        }
        d.visit_children_with(self);
    }
}

#[derive(Default)]
struct Found {
    /// See `Stores`.
    stores: HashMap<String, HashSet<String>>,
    grown: HashSet<String>,
    parents: HashMap<String, String>,
    /// The classes of which a variable holds an instance.
    held: HashMap<String, HashSet<String>>,
    stored: HashSet<String>,
    protos: HashSet<String>,
    /// The functions that store such names in a parameter, with its place,
    /// and the variables that functions are given, by the names of both.
    puts: HashSet<(String, usize)>,
    given: Vec<(String, usize, String)>,
}

/// Whether a function stores such names in a variable.
struct PutsIn<'n>(&'n str, bool);

impl Visit for PutsIn<'_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.1 |= matches!(target(e), Some(ast::Expr::Ident(i)) if &*i.sym == self.0);
        if !self.1 {
            e.visit_children_with(self);
        }
    }
}

/// The variables that hold elements of `%args`, with their places.
#[derive(Default)]
struct OfArguments(Vec<(usize, String)>);

impl Visit for OfArguments {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        let (ast::Pat::Ident(i), Some(ast::Expr::Member(m))) = (&d.name, d.init.as_deref()) else { return };
        if let (ast::Expr::Ident(of), ast::MemberProp::Computed(k)) = (&*m.obj, &m.prop) {
            if let ("%args", ast::Expr::Lit(ast::Lit::Num(n))) = (&*of.sym, &*k.expr) {
                self.0.push((n.value as usize, i.id.sym.to_string()));
            }
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
}

impl Found {
    fn function(&mut self, name: String, f: &ast::Expr) {
        match super::strip(f) {
            ast::Expr::Fn(f) => self.puts_in(&name, f.function.params.iter().map(|p| &p.pat), &f.function.body),
            ast::Expr::Arrow(a) => self.puts_in(&name, a.params.iter(), &a.body),
            _ => {}
        }
    }
    fn puts_in<'p>(&mut self, name: &str, params: impl Iterator<Item = &'p ast::Pat>, body: &(impl for<'n> VisitWith<PutsIn<'n>> + VisitWith<OfArguments>)) {
        let mut places = Vec::new();
        for (at, p) in params.enumerate() {
            match p {
                ast::Pat::Ident(p) => places.push((at, p.id.sym.to_string())),
                // The parameters are elements of what stands for `arguments`.
                ast::Pat::Rest(_) => {
                    let mut own = OfArguments::default();
                    body.visit_with(&mut own);
                    places.extend(own.0);
                }
                _ => {}
            }
        }
        for (at, p) in places {
            let mut puts = PutsIn(&p, false);
            body.visit_with(&mut puts);
            if puts.1 {
                self.puts.insert((name.to_string(), at));
            }
        }
    }
}

/// `P.prototype[k] = f`, with a `k` that is only known when the program runs,
/// as `__protoPut("P", k, f)`.
#[derive(Default)]
pub(super) struct Puts {
    /// Parameters, and variables with what a function gives, are no classes:
    /// what they hold is known when the program runs (`open_functions.rs`).
    unknown: HashSet<String>,
    /// The class that each `C%bound` makes (`captures.rs`).
    bound: HashMap<String, String>,
    /// The classes that functions make, with what their constructors get for
    /// the function: each that is made has its own methods.
    makers: HashMap<String, String>,
    /// Those of these that got a method so.
    made: HashSet<String>,
}

impl Puts {
    fn with(&mut self, params: HashSet<String>, visit: impl FnOnce(&mut Self)) {
        let before = self.unknown.clone();
        self.unknown.extend(params);
        visit(self);
        self.unknown = before;
    }
}

const PUT: &str = "__protoPut";
/// `__protoOpen("P", proto, names)` lets the program store in the object that
/// stands for `P.prototype`.
pub(super) const OPEN: &str = "__protoOpen";

/// The parameter of the constructor of `c` that stands for the function around.
fn maker(c: &ast::Class) -> Option<String> {
    c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None })?.params.iter().find_map(|p| match p {
        ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Ident(i), .. }) if i.id.sym.starts_with("%of") => Some(i.id.sym.to_string()),
        _ => None,
    })
}

/// `P.prototype[k] = f` in all files.
pub(super) fn puts(files: &mut [Vec<ast::Stmt>]) {
    let mut puts = Puts::default();
    let mut times: HashMap<String, usize> = HashMap::new();
    for s in files.iter().flatten() {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            if let Some(of) = maker(&c.class) {
                *times.entry(of.clone()).or_default() += 1;
                puts.makers.insert(c.ident.sym.to_string(), of);
            }
        }
    }
    puts.makers.retain(|_, of| times[of] == 1);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut puts));
    if puts.made.is_empty() {
        return;
    }
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        if !puts.made.contains(&*c.ident.sym) {
            continue;
        }
        let of = &puts.makers[&*c.ident.sym];
        for m in &mut c.class.body {
            let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), span, .. }) = m else { continue };
            let args = vec![ast::Expr::This(ast::ThisExpr { span: *span }), super::records::ident(of, *span)];
            let above = b.stmts.iter().position(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)))));
            let held = b.stmts.iter().position(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Assign(a) if a.right.is_ident_ref_to(of))));
            let at = above.max(held).map_or(0, |at| at + 1);
            b.stmts.insert(at, ast::Stmt::Expr(ast::ExprStmt { span: *span, expr: Box::new(super::this::call("__protoHere", args, *span)) }));
        }
    }
}

impl VisitMut for Puts {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.iter().for_each(|s| super::captures::bound_in(s, &mut self.bound));
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.with(super::nested::heads(&f.params).into_iter().collect(), |v| f.visit_mut_children_with(v));
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        self.with(super::nested::heads(&a.params).into_iter().collect(), |v| a.visit_mut_children_with(v));
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let (ast::Pat::Ident(i), Some(ast::Expr::Call(_))) = (&d.name, d.init.as_deref().map(super::strip)) {
            self.unknown.insert(i.id.sym.to_string());
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Assign(a) = e else { return };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return };
        let (ast::Expr::Member(p), ast::MemberProp::Computed(k)) = (super::strip(&m.obj), &m.prop) else { return };
        let (ast::Expr::Ident(class), ast::MemberProp::Ident(prototype)) = (&*p.obj, &p.prop) else { return };
        if a.op != ast::AssignOp::Assign || &*prototype.sym != "prototype" || super::strip(&k.expr).is_lit() || self.unknown.contains(&*class.sym) {
            return;
        }
        let class = ast::Ident { sym: self.bound.get(&*class.sym).map_or(class.sym.clone(), |c| c.as_str().into()), ..class.clone() };
        let name = super::records::text(&class.sym, class.span);
        let mut args = vec![name, (*k.expr).clone(), (*a.right).clone()];
        if let Some(of) = self.makers.get(&*class.sym) {
            self.made.insert(class.sym.to_string());
            args.push(super::records::ident(of, class.span));
        }
        *e = super::this::call(PUT, args, a.span);
    }
}

/// `P.prototype.x = v` that no other pass took, for a class of the program
/// that has no such member: as `__protoPut("P", "x", v)`.
struct Left<'c> {
    classes: &'c HashMap<String, (Option<String>, HashSet<String>)>,
    /// Those with `P.prototype.constructor = P`.
    constructors: HashSet<String>,
}

impl Left<'_> {
    /// Whether `class` is one of these and nothing in its line has `x`.
    fn lacks(&self, class: &str, x: &str) -> bool {
        let mut at = Some(class);
        for _ in 0..1000 {
            let Some(c) = at else { return true };
            let Some((parent, names)) = self.classes.get(c) else { return c != class && super::known::kind(c).is_none() && !super::undeclared::of_node(c) };
            if names.contains(x) {
                return false;
            }
            at = parent.as_deref();
        }
        false
    }
}

impl VisitMut for Left<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Assign(a) = e else { return };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return };
        let (Some(class), ast::MemberProp::Ident(x)) = (super::prototypes::prototype(&m.obj), &m.prop) else { return };
        // That is so already.
        if a.op == ast::AssignOp::Assign && &*x.sym == "constructor" && self.classes.contains_key(class) && matches!(super::strip(&a.right), ast::Expr::Ident(i) if *i.sym == *class) {
            self.constructors.insert(class.to_string());
            *e = (*a.right).clone();
            return;
        }
        if a.op != ast::AssignOp::Assign || &*x.sym == "constructor" || !self.lacks(class, &x.sym) {
            return;
        }
        let args = vec![super::records::text(class, m.span), super::records::text(&x.sym, x.span), (*a.right).clone()];
        *e = super::this::call(PUT, args, a.span);
    }
}

pub(super) fn left(files: &mut [Vec<ast::Stmt>]) {
    let mut classes = HashMap::new();
    for s in files.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let names = c.class.body.iter().filter_map(|m| match m {
            ast::ClassMember::Method(m) if !m.is_static => super::objects::prop_name(&m.key),
            ast::ClassMember::ClassProp(p) if !p.is_static => super::objects::prop_name(&p.key),
            _ => None,
        });
        let parent = c.class.super_class.as_deref().map(|p| p.as_ident().map_or(String::new(), |i| i.sym.to_string()));
        classes.insert(c.ident.sym.to_string(), (parent, names.collect()));
    }
    let mut left = Left { classes: &classes, constructors: HashSet::new() };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut left));
    let constructors = left.constructors;
    for s in files.iter_mut().flatten() {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            if constructors.contains(&*c.ident.sym) {
                c.class.body.push(super::shown::constructor());
            }
        }
    }
}

/// The class in `__protoPut("P", ...)`.
fn put_in(e: &ast::Expr) -> Option<String> {
    let ast::Expr::Call(c) = e else { return None };
    if !matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == PUT || &*i.sym == OPEN)) {
        return None;
    }
    match &*c.args.first()?.expr {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

struct AnyPut(bool);

impl Visit for AnyPut {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.0 |= put_in(e).is_some();
        if !self.0 {
            e.visit_children_with(self);
        }
    }
}

/// Whether the program has a `__protoPut`.
pub(super) fn protos(files: &[Vec<ast::Stmt>]) -> bool {
    let mut found = AnyPut(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// Whether a prototype can get a `toJSON` with a `__protoPut`.
pub(super) fn late_json(files: &[Vec<ast::Stmt>]) -> bool {
    #[derive(Default)]
    struct Found {
        named: bool,
        computed: bool,
        word: bool,
    }
    impl Visit for Found {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let (true, [_, k, ..]) = (matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to(PUT) || f.is_ident_ref_to(OPEN)), &c.args[..]) {
                match super::strip(&k.expr) {
                    ast::Expr::Lit(ast::Lit::Str(s)) => self.named |= s.value == *"toJSON",
                    _ => self.computed = true,
                }
            }
            c.visit_children_with(self);
        }
        fn visit_ident_name(&mut self, i: &ast::IdentName) {
            self.word |= &*i.sym == "toJSON";
        }
        fn visit_str(&mut self, s: &ast::Str) {
            self.word |= s.value == *"toJSON";
        }
    }
    let mut found = Found::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.named || found.computed && found.word
}

/// The classes in whose prototypes the program stores with a `__protoPut`.
pub(super) fn put(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    struct Put(HashSet<String>);
    impl Visit for Put {
        fn visit_expr(&mut self, e: &ast::Expr) {
            self.0.extend(put_in(e));
            e.visit_children_with(self);
        }
    }
    let mut found = Put(HashSet::new());
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

fn made(e: &ast::Expr) -> Option<String> {
    // `Object.create(P.prototype)`
    if let ast::Expr::Call(c) = e {
        let proto = c.args.first().filter(|_| super::is_member(&c.callee, "Object", "create"))?;
        return match super::strip(&proto.expr) {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => last_name(obj),
            _ => None,
        };
    }
    let ast::Expr::New(n) = e else { return None };
    last_name(&n.callee)
}

impl Visit for Found {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let name = c.ident.sym.to_string();
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            self.parents.insert(name.clone(), p.sym.to_string());
        }
        let mut grows = Grows(false);
        let mut on = OnThis::default();
        for m in &c.class.body {
            match m {
                ast::ClassMember::Constructor(k) => k.body.visit_with(&mut on),
                ast::ClassMember::Method(m) if !m.is_static => {
                    m.function.body.visit_with(&mut on);
                    on.names.extend(super::objects::prop_name(&m.key));
                }
                ast::ClassMember::ClassProp(p) if !p.is_static => on.names.extend(super::objects::prop_name(&p.key)),
                _ => {}
            }
            match m {
                ast::ClassMember::Constructor(k) => k.body.visit_with(&mut grows),
                ast::ClassMember::Method(m) if !m.is_static => m.function.body.visit_with(&mut grows),
                ast::ClassMember::PrivateMethod(m) if !m.is_static => m.function.body.visit_with(&mut grows),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_with(&mut grows),
                _ => {}
            }
        }
        // A function that the constructor calls with `this` can store more.
        let more = on.calls.iter().filter_map(|f| self.stores.get(f)).flatten().any(|n| !on.names.contains(n));
        if grows.0 || more {
            self.grown.insert(name);
        }
        c.visit_children_with(self);
    }

    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(c)) = (&d.name, d.init.as_deref().and_then(made)) {
            self.held.entry(i.id.sym.to_string()).or_default().insert(c);
        }
        if let (ast::Pat::Ident(i), Some(f)) = (&d.name, d.init.as_deref()) {
            self.function(i.id.sym.to_string(), f);
        }
        d.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.puts_in(&f.ident.sym, f.function.params.iter().map(|p| &p.pat), &f.function.body);
        f.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            if let Some(name) = last_name(&ast::Expr::Member(m.clone())) {
                self.function(name, &a.right);
            }
        }
        a.visit_children_with(self);
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let Some(name) = last_name(f) {
                for (at, a) in c.args.iter().enumerate().take_while(|(_, a)| a.spread.is_none()) {
                    if let ast::Expr::Ident(i) = super::strip(&a.expr) {
                        self.given.push((name.clone(), at, i.sym.to_string()));
                    }
                }
            }
        }
        c.visit_children_with(self);
    }

    fn visit_expr(&mut self, e: &ast::Expr) {
        if let Some(class) = put_in(e) {
            self.grown.insert(class.clone());
            self.protos.insert(class);
        }
        match target(e) {
            Some(ast::Expr::Ident(i)) => drop(self.stored.insert(i.sym.to_string())),
            Some(x) => self.grown.extend(made(x)),
            None => {}
        }
        e.visit_children_with(self);
    }
}

/// The classes with such instances, and those of them that get the field.
#[derive(Default)]
pub(super) struct Grown {
    pub(super) all: HashSet<String>,
    pub(super) own: HashSet<String>,
    /// Those that get methods with computed names.
    pub(super) protos: HashSet<String>,
    /// The classes that each class extends, the nearest first.
    pub(super) above: HashMap<String, Vec<String>>,
}

impl Grown {
    /// The classes whose late methods the instances of `name` have.
    pub(super) fn chain<'n>(&'n self, name: &'n str) -> Vec<&'n str> {
        let above = self.above.get(name).into_iter().flatten();
        std::iter::once(name).chain(above.map(|n| &**n)).filter(|n| self.protos.contains(*n)).collect()
    }
}

/// `given` are more classes with such instances, which the inference found.
pub(super) fn grown(files: &[Vec<ast::Stmt>], given: &HashSet<String>) -> Grown {
    let mut stores = Stores::default();
    files.iter().for_each(|f| f.visit_with(&mut stores));
    let mut found = Found { stores: stores.0, ..Default::default() };
    files.iter().for_each(|f| f.visit_with(&mut found));
    for (f, at, x) in std::mem::take(&mut found.given) {
        if found.puts.contains(&(f, at)) {
            found.stored.insert(x);
        }
    }
    let held: Vec<String> = found.stored.iter().filter_map(|x| found.held.get(x)).flatten().cloned().collect();
    found.grown.extend(held);
    found.grown.extend(given.iter().cloned());
    found.grown.extend(super::reach::defined(files));
    found.grown.extend(found.parents.keys().filter(|c| super::base::is_bridge(c)).cloned().collect::<Vec<_>>());
    // Typed arrays have elements only.
    super::typed::names().filter(|n| !found.parents.contains_key(*n)).for_each(|n| _ = found.grown.remove(n));
    // Whether a class that `name` extends is one of them.
    let above = |name: &String| {
        let mut at = name;
        for _ in 0..found.parents.len() {
            let Some(p) = found.parents.get(at) else { return false };
            // These two have no table of their own.
            if found.grown.contains(p) && !matches!(&**p, "Map" | "Set") {
                return true;
            }
            at = p;
        }
        false
    };
    let own = found.grown.iter().filter(|n| !above(n)).cloned().collect();
    let all = found.parents.keys().filter(|n| above(n)).chain(&found.grown).cloned().collect();
    let mut above = HashMap::new();
    for name in found.parents.keys() {
        let mut line: Vec<String> = Vec::new();
        let mut at = name;
        while let Some(p) = found.parents.get(at).filter(|p| !line.contains(p)) {
            line.push(p.clone());
            at = p;
        }
        above.insert(name.clone(), line);
    }
    // A class whose methods instances can replace (`own_methods.rs`) hides what
    // the prototypes above it got, so it is in the line of these, too.
    let replaced = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Method(m) if super::objects::prop_name(&m.key).is_some_and(|n| n.ends_with(super::own_methods::OWN)));
    let mut protos = found.protos;
    let hiding = files.iter().flatten().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) if c.class.body.iter().any(replaced) => Some(c.ident.sym.to_string()),
        _ => None,
    });
    let hiding: Vec<String> = hiding.filter(|c| above.get(c).is_some_and(|l| l.iter().any(|p| protos.contains(p)))).collect();
    protos.extend(hiding);
    Grown { all, own, protos, above }
}

/// The statements of a constructor before the first that stores such a name,
/// or that calls the constructor of a class where that is done. What they
/// store become fields; the rest goes to the table, which keeps the order.
pub(super) fn before(c: &ast::Class, above: bool) -> &[ast::Stmt] {
    let body = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { k.body.as_ref() } else { None });
    let Some(body) = body.filter(|_| !above) else { return &[] };
    let grows = |s: &ast::Stmt| {
        let mut grows = Grows(false);
        s.visit_with(&mut grows);
        grows.0
    };
    let n = body.stmts.iter().position(grows).unwrap_or(body.stmts.len());
    &body.stmts[..n]
}

struct Tables(bool);

impl Visit for Tables {
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        self.0 |= matches!(&p.key, ast::PropName::Ident(k) if &*k.sym == MORE);
        p.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        self.0 |= matches!(&p.key, ast::PropName::Ident(n) if *n.sym == *MORE);
        p.visit_children_with(self);
    }
}

/// Whether a class has the field.
/// The names of variables and properties that get an array, and of those in
/// whose properties something is stored.
#[derive(Default)]
struct Lists {
    arrays: HashSet<String>,
    stored: HashSet<String>,
    /// `Object.assign([], ...)`
    assigned: bool,
    /// The variables that hold symbols, and the names in indices.
    symbols: HashSet<String>,
    /// The variables `x` in `x[k] = []`.
    sorted: HashSet<String>,
    indices: HashSet<String>,
    /// The variables that hold what a function gives, and whether some
    /// function gives a new `RegExp` or another of those that are no arrays.
    results: HashSet<String>,
    gives: bool,
    /// The functions that store in properties of a parameter, and those that
    /// are called with a new array: `list.push([a, b])`.
    changing: HashSet<String>,
    called: HashSet<String>,
    /// The functions with the names of the variables that they are called with.
    passed: HashSet<(String, String)>,
}

fn plain(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => plain(&p.expr),
        ast::Expr::TsAs(a) => plain(&a.expr),
        e => e,
    }
}

/// `value` of `x = y = value`
fn last_value(e: &ast::Expr) -> &ast::Expr {
    match plain(e) {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => last_value(&a.right),
        e => e,
    }
}

fn last_name(e: &ast::Expr) -> Option<String> {
    match plain(e) {
        ast::Expr::Ident(i) => Some(i.sym.to_string()),
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => Some(p.sym.to_string()),
        _ => None,
    }
}

impl Lists {
    fn given(&mut self, name: Option<String>, value: &ast::Expr) {
        let value = last_value(value);
        if let (Some(name), ast::Expr::Fn(f)) = (&name, value) {
            self.function(name, &f.function);
        }
        if closed(value) {
            self.arrays.extend(name);
        } else if plain(value).is_call() {
            self.results.extend(name);
        }
    }
}

impl Lists {
    fn function(&mut self, name: &str, f: &ast::Function) {
        let mut inside = Lists::default();
        f.body.visit_with(&mut inside);
        if f.params.iter().any(|p| matches!(&p.pat, ast::Pat::Ident(i) if inside.stored.contains(&*i.id.sym))) {
            self.changing.insert(name.into());
        }
    }
}

/// The classes whose elements are numbers.
pub(super) const TYPED: [&str; 12] =
    ["Buffer", "Uint8Array", "Uint8ClampedArray", "Uint16Array", "Uint32Array", "Int8Array", "Int16Array", "Int32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array"];

/// Whether `e` makes an array, or an object of the language that has no place
/// for more properties.
fn closed(e: &ast::Expr) -> bool {
    match plain(e) {
        ast::Expr::Array(_) | ast::Expr::Lit(ast::Lit::Regex(_)) => true,
        ast::Expr::New(n) => matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Array" | "RegExp" | "Map" | "Set" | "Promise" | "Date") || TYPED.contains(&&*i.sym)),
        ast::Expr::Cond(c) => closed(&c.cons) || closed(&c.alt),
        ast::Expr::Call(c) if ["from", "alloc", "allocUnsafe", "concat"].iter().any(|n| super::is_member(&c.callee, "Buffer", n)) => true,
        ast::Expr::Call(c) => ["resolve", "reject", "all", "race", "any", "allSettled"].iter().any(|n| super::is_member(&c.callee, "Promise", n)),
        _ => false,
    }
}

impl Visit for Lists {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (true, Some(to)) = (super::is_member(&c.callee, "Object", "assign"), c.args.first()) {
            self.assigned |= closed(&to.expr);
        }
        if let (ast::Callee::Expr(f), true) = (&c.callee, c.args.iter().any(|a| a.spread.is_none() && closed(&a.expr))) {
            self.called.extend(last_name(f));
        }
        if let ast::Callee::Expr(f) = &c.callee {
            let names = c.args.iter().filter(|a| a.spread.is_none()).filter_map(|a| last_name(&a.expr));
            self.passed.extend(last_name(f).into_iter().flat_map(|f| names.clone().map(move |n| (f.clone(), n))));
        }
        // `const { promise } = Promise.withResolvers()`
        if super::is_member(&c.callee, "Promise", "withResolvers") {
            self.arrays.insert("promise".into());
        }
        c.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(&f.ident.sym, &f.function);
        f.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        if let Some(name) = super::objects::prop_name(&m.key) {
            self.function(&name, &m.function);
        }
        m.visit_children_with(self);
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.gives |= r.arg.as_deref().is_some_and(|e| closed(e) && !plain(e).is_array());
        r.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            if let ast::Expr::Call(c) = plain(init) {
                if matches!(&c.callee, ast::Callee::Expr(f) if matches!(plain(f), ast::Expr::Ident(s) if &*s.sym == "Symbol")) || super::is_member(&c.callee, "Symbol", "for") {
                    self.symbols.insert(i.id.sym.to_string());
                }
            }
            self.given(Some(i.id.sym.to_string()), init);
        }
        if let ast::Pat::Object(o) = &d.name {
            for p in &o.props {
                if let ast::ObjectPatProp::KeyValue(kv) = p {
                    if super::objects::prop_name(&kv.key).as_deref() == Some("promise") {
                        self.arrays.extend(kv.value.as_ident().map(|i| i.id.sym.to_string()));
                    }
                }
            }
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.given(Some(i.id.sym.to_string()), &a.right),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                self.given(last_name(&ast::Expr::Member(m.clone())), &a.right);
                if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym != "length") {
                    self.stored.extend(last_name(&m.obj));
                }
                // `x[symbol] = v`
                self.assigned |= matches!((&m.prop, plain(&m.obj)), (ast::MemberProp::Ident(p), ast::Expr::Ident(_)) if p.sym.starts_with("@@:"));
                if let (ast::MemberProp::Computed(k), ast::Expr::Ident(of)) = (&m.prop, plain(&m.obj)) {
                    // `lists[k] || (lists[k] = [])`, where `k` can be `NaN`.
                    if plain(&k.expr).is_ident() && plain(&a.right).is_array() {
                        self.sorted.insert(of.sym.to_string());
                    }
                    if &*of.sym != "exports" {
                        self.indices.extend(plain(&k.expr).as_ident().map(|i| i.sym.to_string()));
                    }
                }
            }
            _ => {}
        }
        a.visit_children_with(self);
    }
}

/// Whether arrays may have properties with names: the library keeps them in
/// the lines that start with `//%r `.
/// Second, whether an index may be `NaN`.
pub(super) fn on_lists(files: &[Vec<ast::Stmt>]) -> (bool, bool) {
    let mut found = Lists::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    let holds = |n: &String| found.arrays.contains(n) || found.gives && found.results.contains(n);
    let odd = found.sorted.iter().any(|x| found.arrays.contains(x));
    let any = odd || found.assigned || found.symbols.iter().any(|s| found.indices.contains(s)) || found.changing.iter().any(|f| found.called.contains(f)) || found.stored.iter().any(holds) || found.passed.iter().any(|(f, n)| found.changing.contains(f) && holds(n));
    (any, odd)
}

/// Whether a program stores properties with names in values that are not its
/// own `this`. On the base these can be objects of the language:
/// `promise.cancel = f`, `Object.assign(map, { a })`.
pub(super) fn on_others(files: &[Vec<ast::Stmt>]) -> bool {
    struct Others(bool);
    impl Visit for Others {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                let own = match plain(&m.obj) {
                    ast::Expr::This(_) => true,
                    ast::Expr::Ident(i) => matches!(&*i.sym, "exports" | "module"),
                    ast::Expr::Member(o) => matches!(&o.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "prototype" | "exports")),
                    _ => false,
                };
                let named = match &m.prop {
                    ast::MemberProp::Ident(p) => !matches!(&*p.sym, "length" | "lastIndex" | "prototype"),
                    ast::MemberProp::Computed(c) => matches!(plain(&c.expr), ast::Expr::Lit(ast::Lit::Str(_))),
                    ast::MemberProp::PrivateName(_) => false,
                };
                self.0 |= !own && named;
            }
            a.visit_children_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= super::is_member(&c.callee, "Object", "assign") || matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__matchList"));
            c.visit_children_with(self);
        }
    }
    let mut found = Others(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// Variables that start below 0, and the names in the indices that something
/// is stored at.
#[derive(Default)]
struct Below {
    negative: HashSet<String>,
    indices: HashSet<String>,
    /// `x[-1] = v`
    found: bool,
}

/// Whether a value that `e` can give is written with a minus: `-n` and
/// `Math.max(a, -n)`.
fn minus(e: &ast::Expr) -> bool {
    match plain(e) {
        ast::Expr::Unary(u) => u.op == ast::UnaryOp::Minus,
        ast::Expr::Call(c) if super::is_member(&c.callee, "Math", "max") || super::is_member(&c.callee, "Math", "min") => c.args.iter().any(|a| minus(&a.expr)),
        _ => false,
    }
}

impl Visit for Below {
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            for d in &v.decls {
                if let (ast::Pat::Ident(i), true) = (&d.name, d.init.as_deref().is_some_and(minus)) {
                    self.negative.insert(i.id.sym.to_string());
                }
            }
        }
        f.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(k), .. })) = &a.left {
            match plain(&k.expr) {
                ast::Expr::Ident(i) => drop(self.indices.insert(i.sym.to_string())),
                e => self.found |= minus(e),
            }
        }
        a.visit_children_with(self);
    }
}

/// Whether a program stores elements below 0 in arrays, as far as its text
/// tells: `for (let i = -n; ...) x[i] = v`. In JavaScript they are properties
/// with names, and the lines that start with `//%d ` read them.
pub(super) fn below_lists(files: &[Vec<ast::Stmt>]) -> bool {
    let mut found = Below::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.found || found.negative.iter().any(|n| found.indices.contains(n))
}

pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    let mut found = Tables(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// Makes `this` an `any`, but for the members that the class has, and for
/// plain reads of others, which `member` takes from the table.
pub(super) struct Loose<'a>(pub(super) &'a dyn Fn(&str) -> bool);

impl VisitMut for Loose<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => {
                let span = t.span;
                let type_ann = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e.clone()), type_ann });
            }
            ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::This(_), ast::MemberProp::Ident(_))) => {}
            e => e.visit_mut_children_with(self),
        }
    }

    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(e) => self.stored(e),
            c => c.visit_mut_children_with(self),
        }
    }

    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        match p {
            ast::Pat::Expr(e) => self.stored(e),
            p => p.visit_mut_children_with(self),
        }
    }

    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        self.stored(&mut u.arg);
    }

    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete { self.stored(&mut u.arg) } else { u.arg.visit_mut_with(self) }
    }

    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        let has = match &m.prop {
            ast::MemberProp::Ident(p) => (self.0)(&p.sym),
            ast::MemberProp::PrivateName(_) => true,
            ast::MemberProp::Computed(_) => false,
        };
        if matches!(&*m.obj, ast::Expr::This(_)) && has {
            return;
        }
        m.visit_mut_children_with(self);
    }

    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

impl Loose<'_> {
    /// `this.x` in a place where more is done with it than to read it.
    fn stored(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) => self.visit_mut_member_expr(m),
            e => e.visit_mut_with(self),
        }
    }
}

/// The setters of classes, by their names.
#[derive(Default)]
struct Setters(std::collections::BTreeMap<String, Vec<String>>);

impl Visit for Setters {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let name = match &m.key {
                ast::PropName::Ident(p) => p.sym.to_string(),
                ast::PropName::Str(s) => s.value.to_string_lossy().into_owned(),
                _ => continue,
            };
            // `desugar.rs` may have renamed them.
            let name = match name.strip_prefix("set.") {
                Some(n) => n.to_string(),
                None if m.kind == ast::MethodKind::Setter => name,
                None => continue,
            };
            let plain = |n: &str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
            if !m.is_static && plain(&name) {
                self.0.entry(name).or_default().push(c.ident.sym.to_string());
            }
        }
        c.visit_children_with(self);
    }
}

/// The library with the setters of the program's classes, for `x[k] = v`, in
/// the lines that start with `//%s `. `$C{n}` stands for the `n`th name that is
/// given: some cannot be written.
pub(super) fn with_setters(text: String, files: &[Vec<ast::Stmt>]) -> (String, Vec<String>) {
    let mut found = Setters::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    if found.0.is_empty() {
        return (text, Vec::new());
    }
    let mut classes = Vec::new();
    let mut cases = String::new();
    for (n, of) in found.0 {
        cases += &format!(" case \"{n}\":");
        for c in of {
            cases += &format!(" if (x instanceof $C{}) {{ x.{n} = v; return true; }}", classes.len());
            classes.push(c);
        }
        cases += " break;";
    }
    let f = format!("function __setterNamed(x: any, key: string, v: any): boolean {{ switch (key) {{{cases} }} return false; }}\n");
    (text.replace("//%s ", "") + &f, classes)
}

/// Whether TypeScript has an `any` or an `unknown`: an object that was one can
/// have more than the type that it is taken as.
pub(super) fn has_any(body: &[ast::ModuleItem]) -> bool {
    struct Any(bool);
    impl Visit for Any {
        fn visit_ts_keyword_type(&mut self, k: &ast::TsKeywordType) {
            self.0 |= matches!(k.kind, ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword);
        }
        // `JSON.parse` gives an `any`.
        fn visit_callee(&mut self, c: &ast::Callee) {
            self.0 |= super::is_member(c, "JSON", "parse");
            c.visit_children_with(self);
        }
    }
    let mut any = Any(false);
    body.iter().for_each(|i| i.visit_with(&mut any));
    any.0
}

/// Whether errors may be given names that are only known at run time: files
/// that make some, and that store such names in what is not `this` or an
/// object literal.
pub(super) fn on_errors(files: &[Vec<ast::Stmt>]) -> bool {
    #[derive(Default)]
    struct Finds {
        makes: bool,
        stores: bool,
    }
    impl Visit for Finds {
        fn visit_expr(&mut self, e: &ast::Expr) {
            self.stores |= matches!(target(e), Some(t) if !matches!(t, ast::Expr::This(_) | ast::Expr::Object(_) | ast::Expr::Fn(_) | ast::Expr::Arrow(_)));
            let of = match e {
                ast::Expr::New(n) => Some(super::strip(&n.callee)),
                ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") => match c.args.first().map(|a| super::strip(&a.expr)) {
                    Some(ast::Expr::Member(m)) => Some(super::strip(&m.obj)),
                    _ => None,
                },
                _ => None,
            };
            self.makes |= matches!(of, Some(ast::Expr::Ident(i)) if super::prototypes::is_error(&i.sym));
            e.visit_children_with(self);
        }
    }
    let mut found = Finds::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.makes && found.stores
}
