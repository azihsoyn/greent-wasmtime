//! Methods that a program replaces in one instance, in JavaScript:
//! `a.m = function () { ... }` and `this[k] = f`, where the class has a
//! method `m`. The function goes to the table of the instance (`grown.rs`).
//! The method of the class gets the name `m%own`, and `m` becomes one that
//! looks in the table first.
//!
//! For names that are computed, that is only done for methods whose names the
//! program has as a key of an object or as a string.

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::this::call;

/// What the name of the method of the class ends with.
pub(super) const OWN: &str = "%own";

/// The classes of the library whose methods are called directly.
pub(super) const LIBRARY: [&str; 5] = ["Date", "Map", "Set", "RegExp", "Promise"];

/// `date.getTimezoneOffset = f`: the library's `Date` looks in the table of
/// the instance first, for the methods that the program replaces.
/// What the language calls itself is not one of them.
pub(super) fn of_dates(library: String, body: &[ast::ModuleItem]) -> String {
    let mut stored = Stored::default();
    body.iter().for_each(|i| i.visit_with(&mut stored));
    let Some((before, rest)) = library.split_once("\nclass Date {\n") else { return library };
    let Some((class, after)) = rest.split_once("\n}\n") else { return library.clone() };
    let mut found = false;
    let mut lines = Vec::new();
    for l in class.lines() {
        // `  m(a: T, b?: T): T { ... }`
        let parts = l.strip_prefix("  ").and_then(|l| l.split_once('(')).filter(|(n, _)| !matches!(*n, "constructor" | "valueOf" | "toString" | "toJSON") && stored.names.contains(*n));
        let Some((name, (params, _))) = parts.and_then(|(n, l)| Some((n, l.split_once(')')?))) else {
            lines.push(l.to_string());
            continue;
        };
        found = true;
        let given = params.split(", ").filter(|p| !p.is_empty()).map(|p| p.split([':', '?']).next().unwrap_or_default()).collect::<Vec<_>>().join(", ");
        let returns = l.split_once("): ").and_then(|(_, l)| l.split_once(" {")).map_or("any", |l| l.0);
        lines.push(format!("  {name}({params}): {returns} {{ const f: any = __tableGet(this.__more, \"{name}\"); if (f === undefined) return this.{name}$own({given}); __giveThis(f, this); return f({given}); }}"));
        lines.push(l.replacen(name, &format!("{name}$own"), 1));
    }
    if !found {
        return library;
    }
    // The library knows the time as the first field.
    let class = lines.join("\n").replacen("  __time: number;\n", "  __time: number;\n  declare __more?: Record<string, unknown>;\n", 1);
    format!("{before}\nclass Date {{\n{class}\n}}\n{after}")
}

#[derive(Clone, Default)]
struct Class {
    parent: Option<String>,
    methods: HashSet<String>,
}

/// `x.m` with a name that is not computed.
fn named(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
    match e {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => Some((super::strip(obj), &p.sym)),
        _ => None,
    }
}

fn target(a: &ast::AssignExpr) -> Option<(&ast::Expr, &str)> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) if a.op == ast::AssignOp::Assign => Some((super::strip(obj), &p.sym)),
        _ => None,
    }
}

/// `this.m.bind(this)`, which is the method again.
fn binds(e: &ast::Expr, name: &str) -> bool {
    let ast::Expr::Call(c) = e else { return false };
    let ast::Callee::Expr(f) = &c.callee else { return false };
    named(f).filter(|f| f.1 == "bind").and_then(|f| named(f.0)).is_some_and(|f| f.1 == name && matches!(f.0, ast::Expr::This(_)))
}

/// What the program has.
#[derive(Default)]
struct Found {
    /// Whether some `this.m = this.m.bind(this)` is there.
    binds: bool,
    classes: HashMap<String, Class>,
    /// The classes of which a variable holds an instance.
    held: HashMap<String, HashSet<String>>,
    /// The names that are stored in `this` of a class, or in a variable.
    in_this: HashSet<(String, String)>,
    in_variable: HashSet<(String, String)>,
    /// The keys of objects, and strings.
    texts: HashSet<String>,
    /// How many arguments a method with a name gets at most.
    given: HashMap<String, usize>,
    /// Methods that get a list of arguments, or are read without a call.
    any: HashSet<String>,
    arguments: bool,
    /// The class that `this` is an instance of.
    this: Option<String>,
}

impl Visit for Found {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let methods = c.class.body.iter().filter_map(|m| match m {
            ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method => super::objects::prop_name(&m.key),
            _ => None,
        });
        let parent = match c.class.super_class.as_deref() {
            Some(ast::Expr::Ident(p)) => Some(p.sym.to_string()),
            _ => None,
        };
        let name = c.ident.sym.to_string();
        self.classes.insert(name.clone(), Class { parent, methods: methods.collect() });
        if super::base::is_bridge(&name) {
            // It looks for other methods itself.
            return;
        }
        let before = self.this.take();
        for m in &c.class.body {
            // Functions get no `this` of a class; those that do set it.
            let body: Option<&dyn Fn(&mut Self)> = match m {
                ast::ClassMember::Constructor(k) => Some(&|v| k.visit_children_with(v)),
                ast::ClassMember::Method(m) if !m.is_static => Some(&|v| m.function.visit_children_with(v)),
                _ => None,
            };
            match body {
                Some(walk) => {
                    self.this = Some(name.clone());
                    walk(self);
                    self.this = None;
                }
                None => m.visit_with(self),
            }
        }
        self.this = before;
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let before = self.this.take();
        f.visit_children_with(self);
        self.this = before;
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::New(n))) = (&d.name, d.init.as_deref()) {
            if let ast::Expr::Ident(c) = &*n.callee {
                self.held.entry(i.id.sym.to_string()).or_default().insert(c.sym.to_string());
            }
        }
        // `var self = this;`
        if let (ast::Pat::Ident(i), Some(ast::Expr::This(_)), Some(c)) = (&d.name, d.init.as_deref().map(super::strip), &self.this) {
            self.held.entry(i.id.sym.to_string()).or_default().insert(c.clone());
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        self.binds |= target(a).is_some_and(|t| binds(&a.right, t.1));
        if let Some((x, name)) = target(a).filter(|t| !binds(&a.right, t.1)) {
            match (x, &self.this) {
                (ast::Expr::This(_), Some(c)) => drop(self.in_this.insert((c.clone(), name.to_string()))),
                (ast::Expr::Ident(i), _) => drop(self.in_variable.insert((i.sym.to_string(), name.to_string()))),
                _ => {}
            }
        }
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let ast::Callee::Expr(f) = &c.callee else { return c.visit_children_with(self) };
        if super::base::on() && matches!(&**f, ast::Expr::Ident(i) if i.sym.starts_with("__super") || &*i.sym == "__member") {
            // The names of methods there are none that the program has as texts.
            return c.args.iter().filter(|a| !a.expr.is_lit()).for_each(|a| a.visit_with(self));
        }
        let Some((x, name)) = named(f) else { return c.visit_children_with(self) };
        if c.args.iter().any(|a| a.spread.is_some()) {
            self.any.insert(name.to_string());
        }
        let most = self.given.entry(name.to_string()).or_default();
        *most = c.args.len().max(*most);
        x.visit_with(self);
        c.args.visit_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let ast::MemberProp::Ident(p) = &m.prop {
            self.any.insert(p.sym.to_string());
        }
        m.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) => drop(self.texts.insert(i.sym.to_string())),
            ast::Prop::KeyValue(kv) => self.texts.extend(super::objects::prop_name(&kv.key)),
            ast::Prop::Method(m) => self.texts.extend(super::objects::prop_name(&m.key)),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.texts.insert(s.value.to_string_lossy().into_owned());
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.arguments |= &*i.sym == "arguments";
    }
    /// `x.m = function (...a) { ... }` can count them, too.
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.arguments |= f.function.params.iter().any(|p| p.pat.is_rest());
        f.visit_children_with(self);
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.arguments |= a.params.iter().any(|p| p.is_rest());
        a.visit_children_with(self);
    }
}

impl Found {
    /// `class` and the classes that it extends.
    fn line(&self, class: &str) -> Vec<String> {
        let (mut out, mut at) = (Vec::new(), Some(class.to_string()));
        while let Some(c) = at.filter(|c| !out.contains(c)) {
            at = self.classes.get(&c).and_then(|k| k.parent.clone());
            out.push(c);
        }
        out
    }

    /// The first class above that has method `name`: there it is declared.
    fn first(&self, class: &str, name: &str) -> Option<String> {
        self.line(class).into_iter().rfind(|c| self.classes.get(c).is_some_and(|k| k.methods.contains(name)))
    }
}

/// The methods to change, each with the class that declares it.
struct Change {
    found: Found,
    methods: HashSet<(String, String)>,
    names: HashSet<String>,
    /// Whether it stores in prototypes while it runs.
    protos: bool,
    /// Whether the files have functions of the common base (`base.rs`).
    open: bool,
    /// The methods that it stores there again (`patched.rs`).
    patched: HashSet<String>,
    /// What the program declares.
    declared: HashSet<String>,
    /// Where methods are stored by name in something that can be an instance.
    by_name: HashSet<u32>,
    class: Option<String>,
    /// The next place, after all source, for what is made here.
    places: std::cell::Cell<u32>,
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

fn member(x: ast::Expr, name: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) })
}

impl Change {
    fn changed(&self, class: &str, name: &str) -> bool {
        self.names.contains(name) && self.found.first(class, name).is_some_and(|c| self.methods.contains(&(c, name.to_string())))
    }

    /// What the program stored as `C.prototype.name` while it runs, or in a
    /// class above whose method is not hidden.
    fn stored_in(&self, class: &str, name: &str, span: Span, of: Option<ast::Expr>) -> ast::Expr {
        let mut line = Vec::new();
        for k in self.found.line(class) {
            let last = self.found.classes.get(&k).is_some_and(|k| k.methods.contains(name));
            line.push(k);
            if last {
                break;
            }
        }
        let mut args = vec![super::records::text(&line.join(","), span), super::records::text(name, span)];
        args.extend(of);
        call("__protoGot", args, span)
    }

    /// The names of the classes that have method `name`: `,A,B,`.
    fn declaring(&self, name: &str, span: Span) -> ast::Expr {
        let mut all: Vec<&str> = self.found.classes.iter().filter(|(_, c)| c.methods.contains(name)).map(|(n, _)| &**n).collect();
        all.sort_unstable();
        super::records::text(&format!(",{},", all.join(",")), span)
    }

    /// Method `name` that looks in the table of the instance first.
    ///
    /// One that overrides a method of `Map`, `Set` or `Error` (`builtin`) has the same
    /// parameters.
    fn finds(&self, name: &str, m: &ast::ClassMethod, builtin: bool) -> ast::ClassMember {
        let span = m.span;
        let plain = (builtin || !self.found.arguments && !self.found.any.contains(name)) && m.function.params.iter().all(|p| matches!(p.pat, ast::Pat::Ident(_)));
        let count = m.function.params.len().max(self.found.given.get(name).copied().filter(|_| !builtin).unwrap_or(0));
        // The inference knows variables and functions by where they are.
        let first = self.places.get();
        self.places.set(first - (count as u32 + 3));
        let place = |n: usize| Span::new(BytePos(first - n as u32), BytePos(first - n as u32));
        let id = |i: usize| ast::Ident::new_no_ctxt(format!("%a{i}").into(), place(i + 2));
        let (params, args): (Vec<ast::Pat>, Vec<ast::ExprOrSpread>) = if plain {
            (0..count).map(|i| (ast::Pat::Ident(id(i).into()), ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Ident(id(i))) })).unzip()
        } else {
            let all = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(id(0).into())), type_ann: None });
            (vec![all], vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(id(0))) }])
        };
        let this = || ast::Expr::This(ast::ThisExpr { span });
        let calls = |f: ast::Expr, args: Vec<ast::ExprOrSpread>| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
        let text = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.into(), raw: None }));
        let found = call("__tableUnder", vec![member(this(), super::grown::MORE, span), text, self.declaring(name, span)], span);
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ast::Ident::new_no_ctxt("%f".into(), place(1)).into()), init: Some(Box::new(found)), definite: false };
        let d = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() };
        let mut given = vec![ast::ExprOrSpread { spread: None, expr: Box::new(this()) }];
        given.extend(args.iter().cloned());
        let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(ident("%f", span)), right: Box::new(ident("undefined", span)) });
        let value = ast::Expr::Cond(ast::CondExpr {
            span,
            test: Box::new(test),
            cons: Box::new(calls(member(this(), &format!("{name}{OWN}"), span), args)),
            alt: Box::new(calls(member(ident("%f", span), "call", span), given)),
        });
        let stmts = vec![ast::Stmt::Decl(ast::Decl::Var(Box::new(d))), ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) })];
        let params = params.into_iter().map(|pat| ast::Param { span, decorators: Vec::new(), pat }).collect();
        let function = ast::Function { params, span: place(0), body: Some(ast::FunctionBody { span, stmts, ..Default::default() }), ..Default::default() };
        ast::ClassMember::Method(ast::ClassMethod { function: Box::new(function), ..m.clone() })
    }
}

impl VisitMut for Change {
    /// `function $$m$go(...a) { return this.go(...a); }`, what `x[k]` gives for
    /// a method, calls that of the class: an instance can store what it gave.
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        let name = f.ident.sym.strip_prefix(super::modules::METHOD).map(str::to_string);
        let name = name.filter(|n| self.names.contains(n));
        let last = f.function.body.as_mut().and_then(|b| b.stmts.last_mut());
        if let (Some(name), Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. }))) = (name, last) {
            let ast::Expr::Call(plain) = &**e else { return };
            let (span, own) = (plain.span, member(ast::Expr::This(ast::ThisExpr { span: plain.span }), &format!("{name}{OWN}"), plain.span));
            let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(own.clone()), right: Box::new(ident("undefined", span)) }));
            let alt = Box::new(ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(Box::new(own)), ..plain.clone() }));
            **e = ast::Expr::Cond(ast::CondExpr { span, test, cons: e.clone(), alt });
            return;
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        if super::base::is_bridge(&c.ident.sym) {
            // Its methods look in the table themselves. `m$own` is for Node's.
            let name = |m: &ast::ClassMember| if let ast::ClassMember::Method(m) = m { super::objects::prop_name(&m.key) } else { None };
            for m in c.class.body.iter_mut().filter(|m| name(m).is_some_and(|n| n.ends_with("$own"))) {
                m.visit_mut_with(&mut Supers(&self.names));
            }
            return;
        }
        let before = self.class.replace(c.ident.sym.to_string());
        c.class.visit_mut_children_with(self);
        self.class = before;
        let class = c.ident.sym.to_string();
        // The one that looks is where the method was, which is the order of
        // `Object.keys(A.prototype)`.
        let mut own = Vec::new();
        for member in &mut c.class.body {
            let ast::ClassMember::Method(m) = member else { continue };
            let Some(name) = super::objects::prop_name(&m.key).filter(|n| !m.is_static && m.kind == ast::MethodKind::Method && self.changed(&class, n)) else { continue };
            let mut looks = None;
            if self.found.first(&class, &name).as_ref() == Some(&class) {
                let builtin = matches!(c.class.super_class.as_deref(), Some(ast::Expr::Ident(p)) if matches!(&*p.sym, "Map" | "Set")) && matches!(&*name, "get" | "set" | "add" | "has" | "delete" | "clear" | "keys" | "values" | "entries" | "forEach" | "@iterator");
                // `Error` has a `toString()` too.
                let of_error = name == "toString" && self.found.line(&class).last().is_some_and(|c| c.ends_with("Error") && !self.found.classes.contains_key(c));
                looks = Some(self.finds(&name, m, builtin || of_error));
            }
            m.key = ast::PropName::Ident(ast::IdentName::new(format!("{name}{OWN}").into(), m.span));
            if let Some(looks) = looks {
                own.push(std::mem::replace(member, looks));
            }
        }
        c.class.body.extend(own);
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        // `super.m(x)` of a method that the program replaces as it runs.
        let found = match (&c.callee, &self.class) {
            (ast::Callee::Expr(f), Some(class)) => match &**f {
                ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(p), .. }) if self.patched.contains(&*p.sym) && self.changed(class, &p.sym) => {
                    let above = self.found.classes.get(class).and_then(|c| c.parent.clone());
                    above.map(|a| self.stored_in(&a, &p.sym, c.span, None))
                }
                _ => None,
            },
            _ => None,
        };
        c.visit_mut_children_with(self);
        if let Some(found) = found {
            let span = c.span;
            let args = ast::Expr::Array(ast::ArrayLit { span, elems: c.args.iter().cloned().map(Some).collect() });
            // The older one, as a function that takes a list.
            let list = ast::Ident::new_no_ctxt("%l".into(), Span::new(span.lo + BytePos(1), span.lo + BytePos(1)));
            let given = ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(list.clone())) };
            let older = ast::Expr::Call(ast::CallExpr { args: vec![given], ..c.clone() });
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(older)));
            let older = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(list.into())], body, ..Default::default() });
            *c = match call("__superNow", vec![found, older, ast::Expr::This(ast::ThisExpr { span }), args], span) {
                ast::Expr::Call(c) => c,
                _ => unreachable!("it is a call"),
            };
        }
    }
    fn visit_mut_super_prop_expr(&mut self, s: &mut ast::SuperPropExpr) {
        s.visit_mut_children_with(self);
        if let (ast::SuperProp::Ident(p), Some(class)) = (&mut s.prop, &self.class) {
            if self.changed(class, &p.sym) {
                p.sym = format!("{}{OWN}", p.sym).into();
            }
        }
    }
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(f) => match &mut **f {
                ast::Expr::Member(m) => m.visit_mut_children_with(self),
                f => f.visit_mut_with(self),
            },
            c => c.visit_mut_children_with(self),
        }
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        // `this.m = this.m.bind(this)`: calls still go to the method, and a
        // field has the function for where it is a value.
        let changed = |name: &str| self.class.as_ref().is_some_and(|c| self.changed(c, name));
        let kept = target(a).is_some_and(|t| matches!(t.0, ast::Expr::This(_)) && binds(&a.right, t.1) && !changed(t.1) && self.class.as_ref().is_some_and(|c| self.found.first(c, t.1).is_some()));
        let stores = match target(a) {
            Some((ast::Expr::This(_), name)) if !kept => self.class.as_ref().is_some_and(|c| self.changed(c, name)),
            Some((ast::Expr::Ident(i), name)) if self.found.held.get(&*i.sym).is_some_and(|all| all.iter().any(|c| self.changed(c, name))) => true,
            Some(_) if !kept => matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if self.by_name.contains(&m.span.lo.0)),
            _ => false,
        };
        if stores {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left {
                if let ast::MemberProp::Ident(p) = &m.prop {
                    let expr = Box::new(ast::Expr::Lit(ast::Lit::Str(ast::Str { span: p.span, value: p.sym.clone().into(), raw: None })));
                    m.prop = ast::MemberProp::Computed(ast::ComputedPropName { span: p.span, expr });
                }
            }
        }
        if !kept {
            return a.visit_mut_children_with(self);
        }
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })) = &mut a.left {
            p.sym = format!("{}{}", p.sym, super::heirs::STORED).into();
        }
    }
    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        match &mut *u.arg {
            ast::Expr::Member(m) => m.visit_mut_children_with(self),
            x => x.visit_mut_with(self),
        }
    }
    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        match &mut *u.arg {
            ast::Expr::Member(m) if u.op == ast::UnaryOp::Delete => m.visit_mut_children_with(self),
            x => x.visit_mut_with(self),
        }
    }
    fn visit_mut_opt_call(&mut self, c: &mut ast::OptCall) {
        match &mut *c.callee {
            ast::Expr::Member(m) => m.visit_mut_children_with(self),
            x => x.visit_mut_with(self),
        }
        c.args.visit_mut_with(self);
    }
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => m.visit_mut_children_with(self),
            t => t.visit_mut_children_with(self),
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        // Read without a call: what the object has now, or the method of the
        // class. It is not `m`, which would find the one that replaces it.
        let ast::Expr::Member(m) = e else { return };
        let Some((x, name)) = named(&ast::Expr::Member(m.clone())).filter(|f| self.names.contains(f.1)).map(|(x, n)| (x.clone(), n.to_string())) else { return };
        let span = m.span;
        // `console.log`
        if matches!(&x, ast::Expr::Ident(i) if super::globals::ALIASED.contains(&&*i.sym) && !self.declared.contains(&*i.sym)) {
            return;
        }
        let own = format!("{name}{OWN}");
        let or = |a: ast::Expr, b: ast::Expr| ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: Box::new(a), right: Box::new(b) });
        if matches!(&x, ast::Expr::Member(p) if matches!(&p.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) {
            if matches!(named(&x), Some((ast::Expr::Ident(c), _)) if self.changed(&c.sym, &name)) {
                // What the program stored there since comes first.
                let stored = named(&x).and_then(|(c, _)| c.as_ident()).filter(|_| self.protos).map(|c| self.stored_in(&c.sym, &name, span, None));
                *e = member(x, &own, span);
                if let Some(stored) = stored {
                    *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(or(stored, e.clone())) });
                }
            }
            return;
        }
        let now = |x: ast::Expr| {
            let text = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.as_str().into(), raw: None }));
            let found = call("__methodNow", vec![x.clone(), text, self.declaring(&name, span)], span);
            let plain = or(or(found, member(x.clone(), &own, span)), member(x.clone(), &name, span));
            if !self.open {
                return plain;
            }
            let over = |f: &str| call(f, vec![x.clone(), super::records::text(&name, span)], span);
            ast::Expr::Cond(ast::CondExpr { span, test: Box::new(over("__above")), cons: Box::new(over("__overRead")), alt: Box::new(plain) })
        };
        let value = if matches!(x, ast::Expr::Ident(_) | ast::Expr::This(_)) {
            now(x)
        } else {
            // Once, in a variable: `(x => ...)(e)`.
            let id = ast::Ident::new_no_ctxt("x$now".into(), span);
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(now(ast::Expr::Ident(id.clone())))));
            let f = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(id.into())], body, ..Default::default() });
            let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(f) });
            ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![ast::ExprOrSpread { spread: None, expr: Box::new(x) }], ..Default::default() })
        };
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(value) });
    }
}

/// The classes of Node's modules that are emitters, with their methods that
/// the program replaces in some instance.
#[derive(Default)]
pub(super) struct OfNode {
    classes: HashMap<String, Class>,
    methods: HashSet<(String, String)>,
    /// The parameters of those methods.
    params: HashMap<(String, String), Vec<ast::Param>>,
    /// What the methods of all of Node's classes take.
    pub(super) shapes: super::rest_overrides::Shapes,
}

impl OfNode {
    /// The name of the class of `node:events`.
    pub(super) fn emitter(&self) -> Option<&str> {
        self.shapes.iter().find(|(_, c)| c.0.contains_key("prependOnceListener")).map(|(n, _)| &**n)
    }

    /// The name of `Stream` of `node:stream`, whose constructor only calls
    /// that of the emitter.
    pub(super) fn stream(&self) -> Option<&str> {
        let emitter = self.emitter()?;
        self.shapes.iter().find(|(n, c)| c.1.as_deref() == Some(emitter) && c.0.len() == 1 && c.0.contains_key("pipe") && n.starts_with("Stream")).map(|(n, _)| &**n)
    }
}

/// The names that are stored in any object, and whether some are computed.
#[derive(Default)]
struct Stored {
    names: HashSet<String>,
    computed: bool,
}

impl Visit for Stored {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        if !super::base::is_bridge(&c.ident.sym) {
            c.visit_children_with(self);
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let Some((x, name)) = target(a) {
            if !matches!(named(x), Some((_, "prototype"))) {
                self.names.insert(name.to_string());
            }
        }
        self.computed |= matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if m.prop.is_computed());
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.computed |= super::is_member(&c.callee, "Object", "assign") || super::is_member(&c.callee, "Object", "defineProperty");
        c.visit_children_with(self);
    }
}

/// Such a method in TypeScript, which looks in the table of the instance
/// first.
fn looks(m: &ast::ClassMethod, name: &str) -> ast::ClassMember {
    let span = m.span;
    let mut m = m.clone();
    let f = &mut *m.function;
    (f.is_async, f.is_generator) = (false, false);
    if let Some(body) = &mut f.body {
        let args: Vec<ast::ExprOrSpread> = f.params.iter().filter_map(|p| {
            let mut pat = &p.pat;
            let mut spread = None;
            if let ast::Pat::Rest(r) = pat {
                (pat, spread) = (&r.arg, Some(span));
            }
            if let ast::Pat::Assign(a) = pat {
                pat = &a.left;
            }
            pat.as_ident().map(|i| ast::ExprOrSpread { spread, expr: Box::new(ident(&i.id.sym, span)) })
        }).collect();
        let this = || ast::Expr::This(ast::ThisExpr { span });
        let calls = |f: ast::Expr, args: Vec<ast::ExprOrSpread>| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
        let stmt = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
        let gives = f.return_type.as_ref().is_some_and(|t| !matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsVoidKeyword));
        let ends = |e: ast::Expr| if gives { vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(e)) })] } else { vec![stmt(e), ast::Stmt::Return(ast::ReturnStmt { span, arg: None })] };
        let text = super::records::text(name, span);
        let any = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
        // `e.once = function () { ... }` may give nothing instead of `e`.
        if let Some(t) = f.return_type.as_mut().filter(|t| t.type_ann.is_ts_this_type()) {
            t.type_ann = any.clone();
        }
        let id = ast::BindingIdent { id: ast::Ident::new_no_ctxt("%f".into(), span), type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: any })) };
        let init = Some(Box::new(call("__tableGet", vec![member(this(), super::grown::MORE, span), text], span)));
        let d = ast::VarDeclarator { span, name: ast::Pat::Ident(id), init, definite: false };
        let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(ident("%f", span)), right: Box::new(ident("undefined", span)) }));
        let own = ast::BlockStmt { span, stmts: ends(calls(member(this(), &format!("{name}{OWN}"), span), args.clone())), ..Default::default() };
        body.stmts = vec![
            ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))),
            ast::Stmt::If(ast::IfStmt { span, test, cons: Box::new(ast::Stmt::Block(own)), alt: None }),
            stmt(call("__giveThis", vec![ident("%f", span), this()], span)),
        ];
        // One that is to give a boolean may give nothing: `t.push = (x) => { ... }`.
        let boolean = f.return_type.as_ref().is_some_and(|t| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsBooleanKeyword));
        let mut given = calls(ident("%f", span), args);
        for _ in 0..if boolean { 2 } else { 0 } {
            given = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(given) });
        }
        body.stmts.extend(ends(given));
    }
    ast::ClassMember::Method(m)
}

/// `super.m` in a class whose `m` got another name.
struct Supers<'n>(&'n HashSet<String>);

impl VisitMut for Supers<'_> {
    fn visit_mut_super_prop_expr(&mut self, s: &mut ast::SuperPropExpr) {
        s.visit_mut_children_with(self);
        if let ast::SuperProp::Ident(p) = &mut s.prop {
            if self.0.contains(&*p.sym) {
                p.sym = format!("{}{OWN}", p.sym).into();
            }
        }
    }
}

/// Changes those classes, which are in TypeScript.
pub(super) fn of_node(body: &mut [ast::ModuleItem], scripts: &[Vec<ast::Stmt>]) -> OfNode {
    fn class(i: &mut ast::ModuleItem) -> Option<&mut ast::ClassDecl> {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i { Some(c) } else { None }
    }
    super::rest_overrides::plain(body, scripts);
    let mut found = Found::default();
    let mut roots = HashSet::new();
    for c in body.iter_mut().filter_map(class) {
        c.visit_with(&mut found);
        let table = |m: &ast::ClassMember| matches!(m, ast::ClassMember::ClassProp(p) if matches!(&p.key, ast::PropName::Ident(k) if &*k.sym == super::grown::MORE));
        if c.class.body.iter().any(table) {
            roots.insert(c.ident.sym.to_string());
        }
    }
    let shapes = super::rest_overrides::shapes(body);
    if roots.is_empty() {
        return OfNode { shapes, ..Default::default() };
    }
    let all: HashSet<String> = found.classes.keys().filter(|c| found.line(c).iter().any(|c| roots.contains(c))).cloned().collect();
    let mut stored = Stored::default();
    let mut said = Found::default();
    for s in scripts {
        s.visit_with(&mut stored);
        s.visit_with(&mut said);
    }
    if stored.computed {
        stored.names.extend(said.texts);
    }
    let mut out = OfNode { shapes, ..Default::default() };
    for c in &all {
        for name in found.classes[c].methods.intersection(&stored.names) {
            out.methods.extend(found.first(c, name).map(|c| (c, name.clone())));
        }
    }
    let names: HashSet<String> = out.methods.iter().map(|m| m.1.clone()).collect();
    for c in body.iter_mut().filter_map(class).filter(|c| all.contains(&*c.ident.sym)) {
        let mut more = Vec::new();
        for m in &mut c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = super::objects::prop_name(&m.key).filter(|n| !m.is_static && m.kind == ast::MethodKind::Method && names.contains(n)) else { continue };
            if out.methods.contains(&(c.ident.sym.to_string(), name.clone())) {
                more.push(looks(m, &name));
                out.params.insert((c.ident.sym.to_string(), name.clone()), m.function.params.clone());
            }
            m.key = ast::PropName::Ident(ast::IdentName::new(format!("{name}{OWN}").into(), m.span));
        }
        c.class.body.extend(more);
        c.class.visit_mut_with(&mut Supers(&names));
    }
    out.classes = found.classes.into_iter().filter(|(c, _)| all.contains(c)).collect();
    out
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], of_node: &OfNode) {
    let mut found = Found::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.classes.extend(of_node.classes.iter().map(|(n, c)| (n.clone(), c.clone())));
    let mut stored: HashSet<(String, String)> = found.in_this.clone();
    for (x, name) in &found.in_variable {
        stored.extend(found.held.get(x).into_iter().flatten().map(|c| (c.clone(), name.clone())));
    }
    for c in super::grown::grown(files, &HashSet::new()).all {
        for above in found.line(&c) {
            let Some(k) = found.classes.get(&above) else { continue };
            stored.extend(k.methods.intersection(&found.texts).map(|m| (c.clone(), m.clone())));
        }
    }
    // An instance that gets there some other way: `put(new A(), "m")`.
    let mut by_name = HashSet::new();
    if !found.classes.is_empty() {
        let (puts, listed) = super::reach::puts(files);
        for (c, name, at) in puts {
            match name {
                Some(name) => {
                    if found.first(&c, &name).is_some() {
                        by_name.insert(at);
                        stored.insert((c, name));
                    }
                }
                None => {
                    for above in found.line(&c) {
                        let Some(k) = found.classes.get(&above) else { continue };
                        // `for (const k of Object.getOwnPropertyNames(proto)) o[k] = f;`
                        let may = |m: &&String| found.texts.contains(*m) || listed.contains(&above);
                        stored.extend(k.methods.iter().filter(may).map(|m| (c.clone(), m.clone())));
                    }
                }
            }
        }
    }
    // Those that Node's classes declare are changed already.
    let mut methods: HashSet<_> = stored.into_iter().filter_map(|(c, m)| Some((found.first(&c, &m)?, m))).filter(|(c, _)| !of_node.classes.contains_key(c)).collect();
    methods.extend(of_node.methods.iter().cloned());
    if methods.is_empty() && !found.binds {
        return;
    }
    let names = methods.iter().map(|m| m.1.clone()).collect();
    let mut change = Change { protos: super::grown::protos(files), open: super::base::on() && super::open_functions::marked(files), patched: super::patched::names(files), found, methods, names, by_name, declared: super::undeclared::declared(files), class: None, places: std::cell::Cell::new(u32::MAX - 100) };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut change));
    // What overrides one of Node's takes the same types: its calls are in a
    // method that is not seen here.
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        for m in &mut c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = super::objects::prop_name(&m.key).and_then(|n| n.strip_suffix(OWN).map(str::to_string)) else { continue };
            let Some(first) = change.found.first(&c.ident.sym, &name) else { continue };
            for (own, of) in m.function.params.iter_mut().zip(of_node.params.get(&(first, name)).into_iter().flatten()) {
                if let (ast::Pat::Ident(own), ast::Pat::Ident(of)) = (&mut own.pat, &of.pat) {
                    if own.type_ann.is_none() {
                        own.type_ann = of.type_ann.clone();
                        own.id.optional |= of.id.optional;
                    }
                }
            }
        }
    }
}
