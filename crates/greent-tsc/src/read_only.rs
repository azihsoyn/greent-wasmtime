//! `function show(xs: unknown[])` called with a `number[]`. The arrays differ
//! in how they hold their elements, so the function gets a copy. That is only
//! right if nothing can tell the two apart: the function reads the array, and
//! neither changes it nor keeps it.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{Compiler, Func, Ty, R};

/// The methods that give nothing of the array itself.
const READS: [&str; 26] = [
    "at", "concat", "every", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap", "forEach", "includes", "indexOf", "join",
    "lastIndexOf", "map", "reduce", "reduceRight", "slice", "some", "toReversed", "toSorted", "toSpliced", "toString", "with", "toLocaleString",
];

/// The same for a `Map` or a `Set`.
const LOOKS: [&str; 6] = ["entries", "forEach", "get", "has", "keys", "values"];

/// In `Spec::changing`: a function of the library that keeps an `unknown`.
/// The program has these only as functions that the library gives it.
const LIBRARY: &str = "%library";

/// Before the type of a function that changes or keeps an array that it takes,
/// or gives one that is not new.
const KEEPS: &str = "%keeps ";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Array,
    Record,
    Map,
    Set,
}

/// Whether the variable `name` is used in another way.
struct Uses<'n> {
    name: &'n str,
    kind: Kind,
    /// The parameters that are arrays.
    arrays: Vec<String>,
    /// The functions that get it, each with the number of the parameter, and
    /// whether nothing takes what the call gives.
    given: Vec<(String, usize, bool)>,
    /// Constants that are the same: `const o = r as object`.
    also: Vec<String>,
    /// Whether the function may give it back, as nothing takes that.
    returned: bool,
    /// Functions of the function that are gone when it returns.
    inside: HashSet<String>,
    others: bool,
}

/// `Object.entries(o)`, an array of its own.
fn listed(e: &ast::Expr) -> bool {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) = super::strip(e) else { return false };
    matches!(&**f, ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })
        if matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Object") && matches!(&*p.sym, "keys" | "values" | "entries"))
}

/// `check = (a) => { .. }`, which a function in a function has become: its
/// name, whether it is async or a generator, and the function.
fn function_set(a: &ast::AssignExpr) -> Option<(&str, bool, &ast::Expr)> {
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left else { return None };
    let later = match &*a.right {
        ast::Expr::Arrow(f) => f.is_async || f.is_generator,
        ast::Expr::Fn(f) => f.function.is_async || f.function.is_generator,
        _ => return None,
    };
    (a.op == ast::AssignOp::Assign).then_some((&*i.id.sym, later, &*a.right))
}

/// The functions that a function declares and only calls, or gives to a method
/// of a list that calls them at once: `keys.forEach(check)`.
struct Inside {
    names: HashSet<String>,
    /// Those that are used in another way.
    kept: HashSet<String>,
    /// Whether this is in a function that can be called later.
    later: bool,
}

impl Inside {
    fn of(body: &ast::FunctionBody) -> HashSet<String> {
        #[derive(Default)]
        struct Declared(HashSet<String>);
        impl Visit for Declared {
            fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
                if !f.function.is_async && !f.function.is_generator {
                    self.0.insert(f.ident.sym.to_string());
                }
                f.visit_children_with(self);
            }
            fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
                let plain = match d.init.as_deref() {
                    Some(ast::Expr::Arrow(f)) => !f.is_async && !f.is_generator,
                    Some(ast::Expr::Fn(f)) => !f.function.is_async && !f.function.is_generator,
                    _ => false,
                };
                if let (ast::Pat::Ident(b), true) = (&d.name, plain) {
                    self.0.insert(b.id.sym.to_string());
                }
                d.visit_children_with(self);
            }
            fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
                if let Some((name, false, _)) = function_set(a) {
                    self.0.insert(name.to_string());
                }
                a.visit_children_with(self);
            }
        }
        let mut declared = Declared::default();
        body.visit_with(&mut declared);
        let mut names = declared.0;
        while !names.is_empty() {
            let mut inside = Inside { names: names.clone(), kept: HashSet::new(), later: false };
            body.visit_with(&mut inside);
            if inside.kept.is_empty() {
                break;
            }
            names.retain(|n| !inside.kept.contains(n));
        }
        names
    }

    fn called(&mut self, i: &ast::Ident) {
        if self.later {
            self.visit_ident(i);
        }
    }
}

impl Visit for Inside {
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.names.contains(&*i.sym) {
            self.kept.insert(i.sym.to_string());
        }
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        let before = self.later;
        self.later |= !self.names.contains(&*f.ident.sym);
        f.function.visit_children_with(self);
        self.later = before;
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        match (&d.name, d.init.as_deref()) {
            (ast::Pat::Ident(b), Some(ast::Expr::Arrow(f))) if self.names.contains(&*b.id.sym) => f.visit_children_with(self),
            (ast::Pat::Ident(b), Some(ast::Expr::Fn(f))) if self.names.contains(&*b.id.sym) => f.function.visit_children_with(self),
            (ast::Pat::Ident(b), None) if self.names.contains(&*b.id.sym) => {}
            _ => d.visit_children_with(self),
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match function_set(a).filter(|(n, later, _)| !later && !self.later && self.names.contains(*n)) {
            Some((_, _, ast::Expr::Arrow(f))) => f.visit_children_with(self),
            Some((_, _, ast::Expr::Fn(f))) => f.function.visit_children_with(self),
            _ => a.visit_children_with(self),
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let before = std::mem::replace(&mut self.later, true);
        f.visit_children_with(self);
        self.later = before;
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        let before = std::mem::replace(&mut self.later, true);
        f.visit_children_with(self);
        self.later = before;
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let ast::Callee::Expr(f) = &c.callee else { return c.visit_children_with(self) };
        match &**f {
            ast::Expr::Ident(i) if super::fixed_stores::asks(&i.sym) => {}
            ast::Expr::Ident(i) => {
                self.called(i);
                c.args.visit_with(self);
            }
            ast::Expr::Member(m) if listed(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if READS.contains(&&*p.sym)) => {
                m.obj.visit_with(self);
                for a in &c.args {
                    match super::strip(&a.expr) {
                        ast::Expr::Ident(i) => self.called(i),
                        ast::Expr::Arrow(f) if !f.is_async => f.visit_children_with(self),
                        _ => a.visit_with(self),
                    }
                }
            }
            _ => c.visit_children_with(self),
        }
    }
}

impl Uses<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if i.sym == *self.name)
    }
}

impl Visit for Uses<'_> {
    // `keyof typeof o`
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.others |= i.sym == *self.name;
    }

    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        // `r === null`.
        let none = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Null(_))) || matches!(super::strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined");
        let equal = matches!(b.op, ast::BinaryOp::EqEq | ast::BinaryOp::NotEq | ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq);
        if equal && (self.is(&b.left) && none(&b.right) || none(&b.left) && self.is(&b.right)) {
            return;
        }
        b.left.visit_with(self);
        if !(self.kind == Kind::Record && b.op == ast::BinaryOp::In && self.is(&b.right)) {
            b.right.visit_with(self);
        }
    }

    // `check(r);`, which may give `r` back.
    fn visit_expr_stmt(&mut self, s: &ast::ExprStmt) {
        let before = self.given.len();
        s.visit_children_with(self);
        if let (ast::Expr::Call(c), [one]) = (super::strip(&s.expr), &mut self.given[before..]) {
            one.2 = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(f) if *f.sym == *one.0));
        }
    }

    fn visit_return_stmt(&mut self, s: &ast::ReturnStmt) {
        if !(self.returned && s.arg.as_deref().is_some_and(|e| self.is(super::desugar::uncast(e)))) {
            s.visit_children_with(self);
        }
    }

    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            match (&d.name, d.init.as_deref()) {
                (ast::Pat::Ident(b), Some(e)) if v.kind == ast::VarDeclKind::Const && self.is(super::desugar::uncast(e)) => self.also.push(b.id.sym.to_string()),
                // The other name itself.
                (ast::Pat::Ident(b), Some(e)) if v.kind == ast::VarDeclKind::Const && b.id.sym == *self.name => e.visit_with(self),
                _ => d.visit_with(self),
            }
        }
    }

    fn visit_spread_element(&mut self, s: &ast::SpreadElement) {
        if !(self.kind == Kind::Record && self.is(&s.expr)) {
            s.visit_children_with(self);
        }
    }

    // `const [a, b] = xs;`
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        let apart = matches!((&d.name, self.kind), (ast::Pat::Array(_), Kind::Array) | (ast::Pat::Object(_), Kind::Record));
        d.name.visit_with(self);
        match (&d.name, d.init.as_deref()) {
            (ast::Pat::Ident(b), Some(ast::Expr::Arrow(f))) if self.inside.contains(&*b.id.sym) => return f.visit_children_with(self),
            (ast::Pat::Ident(b), Some(ast::Expr::Fn(f))) if self.inside.contains(&*b.id.sym) => return f.function.visit_children_with(self),
            _ => {}
        }
        if !(apart && d.init.as_deref().is_some_and(|e| self.is(e))) {
            d.init.visit_with(self);
        }
    }

    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        f.left.visit_with(self);
        if !(self.kind == Kind::Record && self.is(&f.right)) {
            f.right.visit_with(self);
        }
        f.body.visit_with(self);
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            // `sum(xs)`: what that function does with it is looked at too.
            if let ast::Expr::Ident(f) = &**f {
                // `Object.prototype.toString.call(x)`
                if matches!(&*f.sym, "__tag" | "__prototypeOf") && matches!(&c.args[..], [a] if self.is(&a.expr)) || super::fixed_stores::asks(&f.sym) {
                    return;
                }
                if *f.sym != *self.name && c.args.iter().all(|a| a.spread.is_none()) {
                    for (i, a) in c.args.iter().enumerate() {
                        // `([a, b]) => ...`: its elements are taken out.
                        if self.is(&a.expr) && self.kind == Kind::Array && &*f.sym == "__firsts" {
                        } else if self.is(&a.expr) {
                            self.given.push((f.sym.to_string(), i, false));
                        } else {
                            a.visit_with(self);
                        }
                    }
                    return;
                }
            }
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f {
                let of = |name: &str| matches!(&**obj, ast::Expr::Ident(o) if *o.sym == *name);
                // What it is, which asks for nothing in it.
                let asks = of("Array") && &*p.sym == "isArray" || of("Object") && &*p.sym == "getPrototypeOf" || of("ArrayBuffer") && &*p.sym == "isView"
                    || &*p.sym == "call" && matches!(&**obj, ast::Expr::Member(t) if matches!(&t.prop, ast::MemberProp::Ident(p) if &*p.sym == "toString"));
                // `Object.prototype.hasOwnProperty.call(r, k)`
                let owns = &*p.sym == "call" && matches!(&**obj, ast::Expr::Member(t) if matches!(&t.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "hasOwnProperty" | "propertyIsEnumerable")));
                if let ([o, k], true) = (&c.args[..], owns) {
                    if self.is(&o.expr) {
                        return k.visit_with(self);
                    }
                }
                if asks && c.args.len() == 1 && self.is(&c.args[0].expr) {
                    return;
                }
                let looks = match self.kind {
                    Kind::Array => false,
                    Kind::Record => {
                        of("Object") && matches!(&*p.sym, "keys" | "values" | "entries" | "hasOwn") || of("JSON") && &*p.sym == "stringify" || of("console")
                    }
                    Kind::Map | Kind::Set => of("console"),
                };
                if looks {
                    c.args.iter().filter(|a| !self.is(&a.expr)).cloned().collect::<Vec<_>>().visit_with(self);
                    return;
                }
                if matches!(self.kind, Kind::Map | Kind::Set) && self.is(obj) && LOOKS.contains(&&*p.sym) {
                    let gets = |a: &ast::ExprOrSpread| match super::strip(&a.expr) {
                        ast::Expr::Arrow(f) => f.params.len() > 2 || f.params.iter().any(|p| matches!(p, ast::Pat::Rest(_))),
                        ast::Expr::Fn(_) => true,
                        _ => false,
                    };
                    if &*p.sym != "forEach" || !c.args.iter().any(gets) {
                        c.args.visit_with(self);
                        return;
                    }
                }
            }
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f {
                // A callback with three parameters gets the array, that of
                // `reduce` with four.
                let most = if matches!(&*p.sym, "reduce" | "reduceRight") { 3 } else { 2 };
                let gets = |a: &ast::ExprOrSpread| match super::strip(&a.expr) {
                    ast::Expr::Arrow(f) => f.params.len() > most || f.params.iter().any(|p| matches!(p, ast::Pat::Rest(_))),
                    ast::Expr::Fn(_) => true,
                    _ => false,
                };
                if listed(obj) && READS.contains(&&*p.sym) {
                    obj.visit_with(self);
                    for a in &c.args {
                        match super::strip(&a.expr) {
                            ast::Expr::Arrow(f) if !f.is_async => f.visit_children_with(self),
                            _ => a.visit_with(self),
                        }
                    }
                    return;
                }
                let array = matches!(super::strip(obj), ast::Expr::Ident(i) if self.arrays.iter().any(|a| *a == *i.sym));
                if self.kind == Kind::Array && array && READS.contains(&&*p.sym) && !(self.is(obj) && c.args.iter().any(gets)) {
                    // These call it before they return.
                    if !self.is(obj) {
                        obj.visit_with(self);
                    }
                    for a in &c.args {
                        match super::strip(&a.expr) {
                            ast::Expr::Arrow(f) if !f.is_async => f.visit_children_with(self),
                            _ => a.visit_with(self),
                        }
                    }
                    return;
                }
                if self.kind == Kind::Array && self.is(obj) && READS.contains(&&*p.sym) && !c.args.iter().any(gets) {
                    c.args.visit_with(self);
                    return;
                }
            }
        }
        c.visit_children_with(self);
    }

    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match &m.prop {
            ast::MemberProp::Ident(p) if self.is(&m.obj) && self.kind == Kind::Array && &*p.sym == "length" => {}
            ast::MemberProp::Ident(p) if self.is(&m.obj) && matches!(self.kind, Kind::Map | Kind::Set) && &*p.sym == "size" => {}
            ast::MemberProp::Ident(_) if self.is(&m.obj) && self.kind == Kind::Record => {}
            ast::MemberProp::Computed(k) if self.is(&m.obj) => k.visit_with(self),
            _ => m.visit_children_with(self),
        }
    }

    // `xs[0] = 1`, `xs.length--` and `delete xs[0]` change it.
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match function_set(a).filter(|(n, ..)| self.inside.contains(*n)) {
            Some((_, _, ast::Expr::Arrow(f))) => return f.visit_children_with(self),
            Some((_, _, ast::Expr::Fn(f))) => return f.function.visit_children_with(self),
            _ => {}
        }
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.others |= self.is(&m.obj);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.others |= matches!(super::strip(&u.arg), ast::Expr::Member(m) if self.is(&m.obj));
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::TypeOf && self.is(&u.arg) {
            return;
        }
        self.others |= u.op == ast::UnaryOp::Delete && matches!(super::strip(&u.arg), ast::Expr::Member(m) if self.is(&m.obj));
        u.visit_children_with(self);
    }

    fn visit_expr_or_spread(&mut self, a: &ast::ExprOrSpread) {
        if a.spread.is_none() || !self.is(&a.expr) || self.kind == Kind::Record {
            a.visit_children_with(self);
        }
    }

    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        f.left.visit_with(self);
        if !self.is(&f.right) {
            f.right.visit_with(self);
        }
        f.body.visit_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if self.inside.contains(&*f.ident.sym) {
            f.function.visit_children_with(self);
        } else {
            f.function.visit_with(self);
        }
    }
    // One that is kept could see a later change of the array.
    fn visit_function(&mut self, f: &ast::Function) {
        self.others |= mentions(f, self.name);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.others |= mentions(c, self.name);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.others |= mentions(f, self.name);
    }
}

fn mentions<'n, T: VisitWith<Named<'n>>>(what: &T, name: &'n str) -> bool {
    let mut named = Named { name, found: false };
    what.visit_children_with(&mut named);
    named.found
}

struct Named<'n> {
    name: &'n str,
    found: bool,
}

impl Visit for Named<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= i.sym == *self.name;
    }
}

/// The names whose arrays a program may change, or that it gives another name.
#[derive(Default)]
struct Changed(HashSet<String>);

impl Changed {
    fn add(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = super::strip(e) {
            self.0.insert(i.sym.to_string());
        }
    }
}

impl Visit for Changed {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f {
                if !READS.contains(&&*p.sym) {
                    self.add(obj);
                }
            }
        }
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.add(&m.obj),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => _ = self.0.insert(i.id.sym.to_string()),
            _ => {}
        }
        self.add(&a.right);
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(m) = super::strip(&u.arg) {
            self.add(&m.obj);
        }
        u.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.init.iter().for_each(|e| self.add(e));
        d.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) => _ = self.0.insert(i.sym.to_string()),
            ast::Prop::KeyValue(kv) => self.add(&kv.value),
            _ => {}
        }
        p.visit_children_with(self);
    }
}

/// The functions that each name stands for, wherever in the program it is
/// declared; `None` if it is also the name of something else.
pub(super) type ByName = HashMap<String, Option<Vec<ast::Function>>>;

#[derive(Default)]
struct Functions(ByName);

impl Functions {
    fn put(&mut self, name: &str, f: Option<ast::Function>) {
        let all = self.0.entry(name.to_string()).or_insert_with(|| Some(Vec::new()));
        match (all.as_mut(), f) {
            (Some(all), Some(f)) => all.push(f),
            _ => *all = None,
        }
    }
}

impl Visit for Functions {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.put(&f.ident.sym, Some((*f.function).clone()));
        f.function.visit_with(self);
    }
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            let made = match (&d.name, d.init.as_deref().map(super::strip), v.kind) {
                (ast::Pat::Ident(_), Some(ast::Expr::Arrow(a)), ast::VarDeclKind::Const) => Some(function(a)),
                (ast::Pat::Ident(_), Some(ast::Expr::Fn(f)), ast::VarDeclKind::Const) => Some((*f.function).clone()),
                _ => None,
            };
            match (&d.name, made) {
                (ast::Pat::Ident(i), made @ Some(_)) => self.put(&i.id.sym, made),
                (name, _) => name.visit_with(self),
            }
            d.init.visit_with(self);
        }
    }
    // A parameter, or what a pattern takes apart.
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.put(&i.id.sym, None);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.put(&p.key.id.sym, None);
        p.value.visit_with(self);
    }
}

/// The function `(p) => e`, for looking at what it does.
pub(super) fn function(a: &ast::ArrowExpr) -> ast::Function {
    let span = a.span;
    let body = match &*a.body {
        ast::ArrowFunctionBody::FunctionBody(b) => b.clone(),
        ast::ArrowFunctionBody::Expr(e) => ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(e.clone()) })], ..Default::default() },
    };
    let params = a.params.iter().map(|pat| ast::Param { span, decorators: Vec::new(), pat: pat.clone() }).collect();
    ast::Function { span, params, body: Some(body), is_async: a.is_async, ..Default::default() }
}

pub(super) fn functions(m: &ast::Module, library: &dyn Fn(Span) -> bool) -> ByName {
    let mut f = Functions::default();
    m.body.iter().filter(|i| !library(i.span())).for_each(|i| i.visit_with(&mut f));
    f.0
}

/// Where a call gets a variable whose array nothing changes.
struct Steady<'c>(&'c Changed, HashSet<u32>);

impl Visit for Steady<'_> {
    fn visit_expr_or_spread(&mut self, a: &ast::ExprOrSpread) {
        if let ast::Expr::Ident(i) = super::strip(&a.expr) {
            if !self.0.0.contains(&*i.sym) {
                self.1.insert(i.span.lo.0);
            }
        }
        a.visit_children_with(self);
    }
}

/// The arguments that are such variables.
pub(super) fn steady(m: &ast::Module, library: &dyn Fn(Span) -> bool) -> HashSet<u32> {
    let own: Vec<&ast::ModuleItem> = m.body.iter().filter(|i| !library(i.span())).collect();
    let mut changed = Changed::default();
    own.iter().for_each(|i| i.visit_with(&mut changed));
    let mut s = Steady(&changed, HashSet::new());
    own.iter().for_each(|i| i.visit_with(&mut s));
    s.1
}

impl Compiler<'_> {
    /// Makes the array on the stack, the value of `e`, one with wider elements
    /// if a `want` needs that, and `e` has just made it: nothing else has it.
    /// With `cast`, those of `Object.entries` can be any others.
    pub(super) fn fresh_as(&mut self, func: &mut Func, e: &ast::Expr, cast: bool, want: Ty, got: Ty) -> R<Ty> {
        use super::fresh_lists::MAKES;
        let ast::Expr::Call(c) = super::strip(e) else { return Ok(got) };
        let ast::Callee::Expr(f) = &c.callee else { return Ok(got) };
        // `find(test, nodes)`, which gives an `any[]` of its own.
        if let (ast::Expr::Ident(i), Ty::Arr(g), Ty::Arr(k), false) = (super::strip(f), got, self.non_nullish(want), self.in_javascript || func.name.starts_with("__")) {
            // `invert(xs) as bigint[]` of a `(bigint | undefined)[]`
            let fewer = cast && matches!(self.elem(g), Ty::Union(_)) && self.elem(k) == self.non_nullish(self.elem(g)) && self.elem(k) != self.elem(g);
            let known = (self.is_unknown(self.elem(g)) || fewer) && !self.is_unknown(self.elem(k)) && func.binding(&i.sym).is_none();
            if known && super::fresh_lists::call_gives_new([&self.generics, &self.decls], &i.sym) {
                let to = self.non_nullish(want);
                let unknown = self.unknown();
                self.coerce(func, c.span, unknown, got)?;
                self.take(func, to);
                return Ok(to);
            }
        }
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(f) else { return Ok(got) };
        // `Object.fromEntries(m)` as a `Record<string, any>`
        if matches!(super::strip(obj), ast::Expr::Ident(i) if &*i.sym == "Object") && &*p.sym == "fromEntries" && !func.name.starts_with("__") {
            let to = self.non_nullish(want);
            if self.record_value(to).is_some() && self.record_value(got).is_some() && !self.assignable(want, got) && self.copies_items((to, got)) {
                self.copy_as(func, c.span, (to, got))?;
                return Ok(to);
            }
        }
        // `Object.entries(o)`
        let listed = matches!(super::strip(obj), ast::Expr::Ident(i) if &*i.sym == "Object") && matches!(&*p.sym, "entries" | "values" | "keys");
        // `Array.from({ length: 3 }, (_, i) => ({ i }))` as an `unknown[]`
        let from = matches!(super::strip(obj), ast::Expr::Ident(i) if &*i.sym == "Array") && matches!(&*p.sym, "from" | "of");
        if self.in_javascript || func.name.starts_with("__") || !MAKES.contains(&&*p.sym) && !listed && !from {
            return Ok(got);
        }
        let all = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
        let lists: Vec<Ty> = all.into_iter().filter(|t| matches!(t, Ty::Arr(_))).collect();
        let &[to @ Ty::Arr(k)] = &lists[..] else { return Ok(got) };
        // `[string, unknown][]` as `[unknown, unknown][]`
        let pairs = match (self.elem(k), got) {
            (Ty::Obj(w), Ty::Arr(g)) => match self.elem(g) {
                Ty::Obj(g) if w != g && self.is_tuple(w) && self.is_tuple(g) => {
                    let (w, g) = (&self.classes[w].fields, &self.classes[g].fields);
                    w.len() == g.len() && w.iter().zip(g).all(|(w, g)| self.assignable(w.1, g.1))
                }
                _ => false,
            },
            _ => false,
        };
        // `plugins.filter(Boolean) as Plugin[]` of a `(Plugin | false)[]`
        let fewer = cast && matches!(got, Ty::Arr(g) if matches!(self.elem(g), Ty::Union(_)) && !self.is_unknown(self.elem(g)) && self.elem(g) != self.elem(k) && self.assignable(self.elem(g), self.elem(k)));
        if !(self.copies_items((to, got)) || pairs || fewer || cast && listed) || !listed && !from && !matches!(self.type_aside(func, obj), Ok(Ty::Arr(_))) {
            return Ok(got);
        }
        self.same_items(to, got);
        self.library_call_as(func, c.span, "__array_filterAs", got, Vec::new(), self.elem(k))?;
        Ok(to)
    }

    /// Copies the array on the stack, a `got`, for parameter `i` of function
    /// `name` if that is an array of a wider type that is only read.
    pub(super) fn wide_copy_of(&mut self, func: &mut Func, span: Span, (name, i): (&str, usize), types: (Ty, Ty)) -> R<bool> {
        if !self.copies_items(types) {
            return Ok(false);
        }
        let all: Vec<&ast::Function> = self.decls.get(name).copied().into_iter().collect();
        self.copy_items(func, span, &all, i, types)
    }

    /// The same for the function that the variable `name` holds.
    pub(super) fn wide_copy_in(&mut self, func: &mut Func, span: Span, (name, i): (&str, usize), types: (Ty, Ty)) -> R<bool> {
        if !self.copies_items(types) {
            return Ok(false);
        }
        let named = self.named_functions;
        let Some(Some(all)) = named.get(name) else { return Ok(false) };
        // Another function of that name, which takes a number.
        let number = |f: &&ast::Function| f.params.get(i).and_then(|p| super::ctors::annotation(&p.pat)).is_some_and(|t| matches!(t, ast::TsType::TsKeywordType(k) if !matches!(k.kind, ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword | ast::TsKeywordTypeKind::TsObjectKeyword)));
        let all: Vec<&ast::Function> = all.iter().filter(|f| !number(f) && f.params.len() > i).collect();
        self.copy_items(func, span, &all, i, types)
    }

    /// The same for the method that `key` names, `A.m`: also those of the
    /// classes that extend `A` only read it.
    pub(super) fn wide_copy_for(&mut self, func: &mut Func, span: Span, (key, i): (&str, usize), types: (Ty, Ty)) -> R<bool> {
        if !self.copies_items(types) {
            return Ok(false);
        }
        let Some((class, name)) = key.rsplit_once('.') else { return Ok(false) };
        let Some(&root) = self.class_ids.get(class) else { return Ok(false) };
        if name == "constructor" {
            let made = self.classes[root].decl.body.iter().find_map(|m| if let ast::ClassMember::Constructor(c) = m { Some(c) } else { None });
            let Some(c) = made.filter(|c| c.body.is_some()) else { return Ok(false) };
            let params = c.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(p.clone()) } else { None }).collect();
            let f = ast::Function { span: c.span, params, body: c.body.clone(), ..Default::default() };
            return self.copy_items(func, span, &[&f], i, types);
        }
        let all: Vec<&ast::Function> = (0..self.classes.len()).filter(|k| self.subclass(*k, root)).filter_map(|k| self.method_decl(k, name)).filter(|f| f.body.is_some()).collect();
        self.copy_items(func, span, &all, i, types)
    }

    /// Whether these are arrays, records, maps or sets of which one can hold
    /// the items of the other, or a record and an object with such fields.
    pub(super) fn copies_items(&self, (want, got): (Ty, Ty)) -> bool {
        if want == got || self.in_javascript {
            return false;
        }
        if let Some(to) = self.record_value(want) {
            let of = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
            return match (self.record_value(got), got) {
                // Each value of a `Record<string, any>` is checked.
                (Some(from), _) => self.assignable(to, from) || self.is_unknown(from),
                (None, Ty::Obj(c)) => {
                    self.classes[c].object.is_some()
                        && !self.is_tuple(c)
                        && self.classes[c].fields.iter().all(|(n, t)| !n.contains(['.', '#', '%', '@']) && self.assignable(to, of(*t)))
                }
                _ => false,
            };
        }
        if let Some((_, to, from)) = self.collections(want, got) {
            return to.iter().zip(&from).all(|(t, f)| self.assignable(*t, *f));
        }
        // `f(bytes)`, where `f` takes an `ArrayLike<number>`.
        if matches!(want, Ty::Arr(to) if self.elem(to) == Ty::Num) && self.is_typed(got) {
            return true;
        }
        // `f(pair)`, where `f` takes a `readonly string[]`.
        if let (Ty::Arr(to), Ty::Obj(c)) = (want, got) {
            return self.is_tuple(c) && self.named(c).next().is_some() && self.classes[c].fields.iter().all(|f| self.assignable(self.elem(to), f.1));
        }
        let (Ty::Arr(to), Ty::Arr(from)) = (want, got) else { return false };
        let (to, from) = (self.elem(to), self.elem(from));
        // `Target<number>[]` for a `Target<any>[]`.
        // Its items become copies, unless they fit as they are.
        let instances = self.copied_instance(to, from);
        if instances && !self.assignable(want, got) && self.assignable(to, from) {
            return true;
        }
        // `{ q: number; z: string }[]` for a `{ q: number }[]`: the copy has
        // the same objects.
        if matches!((to, from), (Ty::Obj(_), Ty::Obj(_))) && self.assignable(to, from) {
            return true;
        }
        // `(Square | Circle)[]` for a `Shape[]`.
        if let (Ty::Obj(b), Ty::Union(f)) = (to, from) {
            let under = |t: &Ty| matches!(t, Ty::Obj(c) if self.classes[*c].object.is_none() && self.subclass(*c, b));
            if self.classes[b].object.is_none() && self.members(f).iter().all(under) {
                return true;
            }
        }
        self.is_unknown(to) || self.is_unknown(from) || matches!(to, Ty::Union(u) if match from {
            Ty::Union(f) => self.members(f).iter().all(|m| self.members(u).contains(m) || matches!(m, Ty::Obj(_)) && self.members(u).iter().any(|w| matches!(w, Ty::Obj(_)) && self.assignable(*w, *m))),
            Ty::Obj(_) => self.members(u).iter().any(|m| *m == from || matches!(m, Ty::Obj(_)) && self.assignable(*m, from)),
            _ => self.members(u).contains(&from),
        })
    }

    /// The type arguments of two that are both a `Map` or both a `Set`.
    fn collections(&self, want: Ty, got: Ty) -> Option<(Kind, Vec<Ty>, Vec<Ty>)> {
        let (Ty::Obj(w), Ty::Obj(g)) = (want, got) else { return None };
        let (Some((a, to)), Some((b, from))) = (&self.classes[w].generic, &self.classes[g].generic) else { return None };
        let kind = match a.as_str() {
            "Map" => Kind::Map,
            "Set" => Kind::Set,
            _ => return None,
        };
        (a == b).then(|| (kind, to.clone(), from.clone()))
    }

    /// The copy of an array, a map or the like holds the same objects where they fit as they are,
    /// which the read of one as an `unknown` has to know.
    fn same_items(&self, want: Ty, got: Ty) {
        let pairs = match (want, got) {
            (Ty::Arr(to), Ty::Arr(from)) => vec![(self.elem(to), self.elem(from))],
            _ => match (self.collections(want, got), self.record_value(want), self.record_value(got)) {
                (Some((_, to, from)), ..) => to.into_iter().zip(from).collect(),
                (None, Some(to), Some(from)) => vec![(to, from)],
                _ => Vec::new(),
            },
        };
        let pairs = pairs.into_iter().flat_map(|(to, from)| match from {
            Ty::Union(u) if !self.is_unknown(from) => self.members(u).into_iter().map(|m| (to, m)).collect(),
            _ => vec![(to, from)],
        });
        for (to, from) in pairs.collect::<Vec<_>>() {
            // `R[]` as a `(string | Q)[]`
            let to = match to {
                Ty::Union(u) if !self.is_unknown(to) => self.members(u).into_iter().find(|m| matches!(m, Ty::Obj(_)) && self.assignable(*m, from)).unwrap_or(to),
                _ => to,
            };
            if matches!((to, from), (Ty::Obj(_), Ty::Obj(_))) && self.assignable(to, from) {
                self.flow(to, from);
            }
        }
    }

    /// How a value of this type is used if it is only read.
    fn kind_of(&self, want: Ty, collections: Option<Kind>) -> Kind {
        match (collections, want) {
            (Some(kind), _) => kind,
            (None, Ty::Arr(_)) => Kind::Array,
            _ => Kind::Record,
        }
    }

    /// Whether `f` only reads its parameter `i`, and so do the functions that
    /// it gives it to; `seen` are those that are being looked at.
    fn only_reads(&self, f: &ast::Function, i: usize, kind: Kind, returned: bool, seen: &mut HashSet<(String, usize, bool)>) -> bool {
        let Some(p) = f.params.get(i).map(|p| &p.pat) else {
            // It does not take it.
            return !matches!(f.params.last().map(|p| &p.pat), Some(ast::Pat::Rest(_)));
        };
        let (Some(body), false, false) = (&f.body, f.is_async, f.is_generator) else { return false };
        let p = match p {
            ast::Pat::Ident(p) => p,
            // `([a, b = 1]: T[]) => ...` takes the elements out.
            ast::Pat::Array(_) => return kind == Kind::Array,
            ast::Pat::Object(_) => return kind == Kind::Record,
            _ => return false,
        };
        let array = |p: &ast::Param| match &p.pat {
            ast::Pat::Ident(p) if matches!(super::strip_ts(&p.type_ann.as_ref()?.type_ann), ast::TsType::TsArrayType(_) | ast::TsType::TsTypeOperator(_)) => Some(p.id.sym.to_string()),
            _ => None,
        };
        let arrays: Vec<String> = f.params.iter().filter_map(array).collect();
        let named = self.named_functions;
        let mut names = vec![p.id.sym.to_string()];
        let mut next = 0;
        while next < names.len() {
            let name = names[next].clone();
            next += 1;
            let mut uses = Uses { name: &name, kind, arrays: arrays.clone(), given: Vec::new(), also: Vec::new(), returned, inside: Inside::of(body), others: false };
            body.visit_with(&mut uses);
            f.params.iter().enumerate().filter(|(k, _)| *k != i).for_each(|(_, p)| p.visit_with(&mut uses));
            // The other name may be one that something else has, too.
            if uses.others || uses.also.iter().any(|n| names.contains(n)) {
                return false;
            }
            let only = uses.given.into_iter().all(|(name, i, dropped)| {
                let Some(Some(all)) = named.get(&name) else { return false };
                // The overloads of a function only say its types.
                let some = all.iter().any(|f| f.body.is_some());
                !seen.insert((name, i, dropped)) || all.iter().filter(|f| !some || f.body.is_some()).all(|f| self.only_reads(f, i, kind, dropped, seen))
            });
            if !only {
                return false;
            }
            names.extend(uses.also);
        }
        true
    }

    /// What `Spec::changing` calls a parameter of type `ty`.
    fn changing_name(&self, ty: Ty) -> String {
        self.tn(if self.is_unknown(ty) { self.unknown() } else { self.non_nullish(ty) })
    }

    /// The types of the parameters of `f`, a function that is a value, that
    /// are records or arrays which `f` may change or keep.
    pub(super) fn note_changes(&mut self, f: &ast::Function, types: &[Ty]) {
        // One that the compiler made around another: that is looked at itself.
        if f.span.is_dummy() || self.making_method {
            return;
        }
        for (i, ty) in types.iter().enumerate() {
            // A `(r: any) => void` also goes where it gets a record
            // (`note_adapted`).
            let any = self.is_unknown(*ty);
            let own = self.non_nullish(*ty);
            let kinds: &[Kind] = match own {
                _ if any => &[Kind::Record, Kind::Array],
                // `(x: string | Record<string, unknown>) => void`
                Ty::Union(u) if self.members(u).iter().any(|m| matches!(m, Ty::Arr(_) | Ty::Any) || self.record_value(*m).is_some()) => &[Kind::Record, Kind::Array],
                Ty::Arr(_) => &[Kind::Array],
                _ if self.record_value(own).is_some() => &[Kind::Record],
                _ => continue,
            };
            if !kinds.iter().all(|k| self.only_reads(f, i, *k, false, &mut HashSet::new())) {
                let library = any && (self.at)(f.span).starts_with("library.ts:");
                self.spec.changing.insert(if library { LIBRARY.into() } else { self.changing_name(*ty) });
            }
        }
    }

    /// A function of type `g` is also one of type `w`: what it may change or
    /// keep as the one, it may as the other.
    pub(super) fn note_adapted(&mut self, w: usize, g: usize) {
        if self.in_javascript || self.spec.changing.is_empty() {
            return;
        }
        if !self.plain_function(g) {
            let name = format!("{KEEPS}{}", self.tn(Ty::Fn(w)));
            self.spec.changing.insert(name);
        }
        let (want, got) = (self.sig_of(w), self.sig_of(g));
        for (to, from) in want.params.iter().zip(&got.params) {
            if self.spec.changing.contains(&self.changing_name(*from)) || self.is_unknown(*from) && self.spec.changing.contains(LIBRARY) {
                self.spec.changing.insert(self.changing_name(*to));
            }
        }
    }

    /// Function `f` is a value of function type `ty`. If it changes or keeps
    /// one of the arrays that it takes, or gives one that something else may
    /// have too, it cannot do with copies (`plain_function`).
    pub(super) fn note_value(&mut self, f: &ast::Function, ty: usize) {
        // One that the compiler made around another: that is looked at itself.
        if f.span.is_dummy() || self.making_method {
            return;
        }
        let sig = self.sig_of(ty);
        let array = |t: Ty| matches!(self.non_nullish(t), Ty::Arr(_));
        let own = sig.this as usize;
        let params: Vec<usize> = (own..sig.params.len()).filter(|&i| array(sig.params[i])).map(|i| i - own).collect();
        let ret = array(sig.ret);
        if (ret || !params.is_empty()) && !self.in_javascript && !self.can_copy(f, &params, ret) {
            let name = format!("{KEEPS}{}", self.tn(Ty::Fn(ty)));
            self.spec.changing.insert(name);
        }
    }

    /// Whether each function of type `ty` that is a value can do with copies of
    /// the arrays that it takes and gives.
    pub(super) fn plain_function(&self, ty: usize) -> bool {
        !self.spec.changing.contains(&format!("{KEEPS}{}", self.tn(Ty::Fn(ty))))
    }

    /// A function of type `f` comes out of an `unknown`: it can be any one of
    /// the program, also one that changes or keeps its parameter.
    pub(super) fn note_taken(&mut self, f: usize) {
        if self.in_javascript || self.spec.changing.iter().all(|n| n == LIBRARY || n.starts_with(KEEPS)) {
            return;
        }
        for t in self.sig_of(f).params.clone() {
            let t = self.non_nullish(t);
            if matches!(t, Ty::Arr(_)) || self.record_value(t).is_some() {
                self.spec.changing.insert(self.tn(t));
            }
        }
    }

    /// The object or the array on the stack as the record or the wider array
    /// that a function value takes, if no such function of the program changes
    /// or keeps one.
    pub(super) fn wide_copy_value(&mut self, func: &mut Func, span: Span, (want, got): (Ty, Ty)) -> R<bool> {
        if func.name.starts_with("__") || !self.copies_items((want, got)) {
            return Ok(false);
        }
        let array = matches!((want, got), (Ty::Arr(_), Ty::Arr(_) | Ty::Obj(_))) && !self.assignable(want, got);
        if !array && (self.record_value(want).is_none() || self.record_value(got).is_some()) {
            return Ok(false);
        }
        if self.spec.changing.contains(&self.tn(want)) {
            return Ok(false);
        }
        if array {
            self.copy_as(func, span, (want, got))?;
        } else {
            self.cast(func, span, want, got)?;
        }
        Ok(true)
    }

    /// Whether a call of `f` can take a copy of the arrays at `params`, and if
    /// `ret`, give a copy of the one it returns: it only reads them, and it
    /// returns one that it has just made.
    pub(super) fn can_copy(&self, f: &ast::Function, params: &[usize], ret: bool) -> bool {
        params.iter().all(|i| self.only_reads(f, *i, Kind::Array, false, &mut HashSet::new())) && (!ret || super::fresh_lists::gives_new([&self.generics, &self.decls], f))
    }

    fn copy_items(&mut self, func: &mut Func, span: Span, all: &[&ast::Function], i: usize, (want, got): (Ty, Ty)) -> R<bool> {
        let kind = self.kind_of(want, self.collections(want, got).map(|c| c.0));
        let reads = |f: &&ast::Function| {
            // `deps: readonly Target<any>[]` may keep one that never changes.
            let readonly = |t: &ast::TsType| match t {
                ast::TsType::TsTypeOperator(o) => o.op == ast::TsTypeOperatorOp::ReadOnly,
                ast::TsType::TsTypeRef(r) => r.type_name.as_ident().is_some_and(|i| &*i.sym == "ReadonlyArray"),
                _ => false,
            };
            let steady = kind == Kind::Array && self.steady.contains(&span.lo.0) && f.body.is_some() && !f.is_async && !f.is_generator;
            let of = f.params.get(i).and_then(|p| p.pat.as_ident()).and_then(|p| p.type_ann.as_ref());
            steady && of.is_some_and(|t| readonly(&t.type_ann)) || f.params.len() > i && self.only_reads(f, i, kind, false, &mut HashSet::new())
        };
        if all.is_empty() || !all.iter().all(reads) {
            return Ok(false);
        }
        self.copy_as(func, span, (want, got))?;
        Ok(true)
    }

    /// Makes what is on the stack, a `got`, a new `want` with the same items.
    fn copy_as(&mut self, func: &mut Func, span: Span, (want, got): (Ty, Ty)) -> R<()> {
        let collections = self.collections(want, got);
        let kind = self.kind_of(want, collections.as_ref().map(|c| c.0));
        self.same_items(want, got);
        let Ty::Arr(to) = want else {
            self.with_value(func, span, got, |this, func, x| {
                if let Some((_, mut args, from)) = collections {
                    args.extend(from);
                    let name = if kind == Kind::Map { "__mapAs" } else { "__setAs" };
                    return this.library_of(func, span, name, vec![x], &args);
                }
                if let (Some(to), Some(from)) = (this.record_value(want), this.record_value(got)) {
                    return this.library_of(func, span, "__recordAs", vec![x], &[to, from]);
                }
                // `x === null ? null : { ...x }`
                let null = || Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
                let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(x.clone()), right: null() };
                let spread = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(x) });
                let copy = ast::ObjectLit { span, props: vec![spread] };
                let copy = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(ast::Expr::Bin(test)), cons: null(), alt: Box::new(ast::Expr::Object(copy)) });
                this.expr_hint(func, &copy, Some(want))
            })?;
            return Ok(());
        };
        if self.is_typed(got) {
            self.with_value(func, span, got, |this, func, x| {
                let all = ast::ExprOrSpread { spread: Some(span), expr: Box::new(x) };
                let made = this.expr_hint(func, &ast::Expr::Array(ast::ArrayLit { span, elems: vec![Some(all)] }), Some(want))?;
                this.coerce(func, span, want, made)?;
                Ok(want)
            })?;
            return Ok(());
        }
        if let Ty::Obj(c) = got {
            func.scopes.push(Default::default());
            self.bind_local(func, "%tuple", got);
            let items = self.tuple_items("%tuple", c, span);
            let made = self.expr_hint(func, &items, Some(want));
            func.scopes.pop();
            return self.coerce(func, span, want, made?);
        }
        self.library_call_as(func, span, "__array_filterAs", got, Vec::new(), self.elem(to))?;
        Ok(())
    }
}
