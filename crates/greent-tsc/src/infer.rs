//! Files of JavaScript: what each variable, parameter, field and result can
//! hold, from all the values that the file stores there.
//!
//! The file is walked again and again, joining what flows into each `Slot`,
//! until nothing changes. A function whose calls are not all known (it is
//! given to a library, or stored in an object) has parameters that hold
//! anything. A store or a call through a value that can be anything counts
//! for the fields and methods of that name in every class.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

pub(super) const NUM: u8 = 1;
pub(super) const STR: u8 = 2;
pub(super) const BOOL: u8 = 4;
pub(super) const UNDEF: u8 = 8;
pub(super) const NULL: u8 = 16;
/// An array that a literal, `new Array` or `map` makes (`Set::arrays`).
pub(super) const ARR: u8 = 32;
pub(super) const ANY: u8 = 64;

/// The values that can be somewhere.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Set {
    pub(super) bits: u8,
    /// An instance of this class or of one that extends it.
    pub(super) class: Option<usize>,
    /// Functions, by where they start.
    fns: BTreeSet<u32>,
    /// Where the arrays are made. What their elements can be is in
    /// `Slot::Element`; arrays that meet somewhere have the same.
    arrays: BTreeSet<u32>,
}

impl Set {
    /// Whether it is nothing but arrays, or not there.
    fn only_arrays(&self) -> bool {
        self.bits & !(NULL | UNDEF) == ARR && self.class.is_none() && self.fns.is_empty()
    }

    pub(super) fn holds_functions(&self) -> bool {
        !self.fns.is_empty()
    }
}

fn just(bits: u8) -> Set {
    Set { bits, ..Set::default() }
}

/// Where values are kept. Functions, variables and parameters go by where
/// they start in the source.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Slot {
    Var(u32),
    Return(u32),
    Field(usize, String),
    Element(u32),
}

#[derive(Clone)]
struct Param {
    /// The variable, unless it is a pattern or a rest parameter.
    var: Option<u32>,
    default: bool,
}

#[derive(Clone, Copy)]
struct Declared {
    at: u32,
    /// The nesting of functions, and whether it is a `var`, which can be read
    /// before it is set.
    depth: usize,
    var: bool,
}

#[derive(Default)]
struct Class {
    name: String,
    parent: Option<String>,
    /// Whether it extends something that is not a class of the file.
    foreign: bool,
    methods: HashMap<String, u32>,
    getters: HashMap<String, u32>,
    setters: HashMap<String, u32>,
    statics: HashMap<String, u32>,
    constructor: Option<u32>,
    fields: HashSet<String>,
    /// The fields that are set before anything can read them.
    set: HashSet<String>,
    /// Whether nothing can read `this` before the constructor is done.
    clean: bool,
}

#[derive(Default)]
pub(super) struct Infer {
    slots: HashMap<Slot, Set>,
    params: HashMap<u32, Vec<Param>>,
    classes: Vec<Class>,
    class_at: HashMap<u32, usize>,
    class_named: HashMap<String, usize>,
    scopes: Vec<HashMap<String, Declared>>,
    escaped: BTreeSet<u32>,
    /// Arrays and classes whose values can be anywhere.
    loose_arrays: BTreeSet<u32>,
    loose_classes: BTreeSet<usize>,
    this: Vec<Option<usize>>,
    /// The function each `return` is in, and whether its result is what is
    /// returned (not a promise or a generator).
    within: Vec<(u32, bool)>,
    changed: bool,
    /// Whether other files can use what is in this one.
    open: bool,
}

pub(super) fn infer(module: &ast::Module) -> Infer {
    let mut i = Infer::default();
    for item in &module.body {
        if let ast::ModuleItem::ModuleDecl(d) = item {
            i.open |= !matches!(d, ast::ModuleDecl::Import(d) if d.src.value.to_string_lossy().starts_with("node:"));
        }
    }
    module.visit_with(&mut Collect(&mut i));
    for c in 0..i.classes.len() {
        let Some(p) = i.classes[c].parent.clone() else { continue };
        i.classes[c].foreign |= !i.class_named.contains_key(&p);
    }
    loop {
        i.changed = false;
        i.scopes.push(HashMap::new());
        i.this.push(None);
        let stmts: Vec<&ast::Stmt> = module.body.iter().filter_map(|m| if let ast::ModuleItem::Stmt(s) = m { Some(s) } else { None }).collect();
        i.declare_vars(&module.body);
        i.declare(stmts.into_iter());
        for m in &module.body {
            match m {
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(d)) => i.declare_one(&d.decl),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(d)) => {
                    for s in &d.specifiers {
                        i.declare_name(s.local(), false);
                        i.join(Slot::Var(s.local().span.lo.0), &just(ANY));
                    }
                }
                _ => {}
            }
        }
        module.body.visit_with(&mut i);
        i.this.pop();
        i.scopes.pop();
        i.settle();
        if !i.changed {
            return i;
        }
    }
}

impl Infer {
    /// What a variable or parameter that starts at `at` holds.
    pub(super) fn var(&self, at: u32) -> Set {
        self.slots.get(&Slot::Var(at)).cloned().unwrap_or_default()
    }

    pub(super) fn result(&self, function: u32) -> Set {
        self.slots.get(&Slot::Return(function)).cloned().unwrap_or_default()
    }

    pub(super) fn field(&self, class: u32, name: &str) -> Set {
        let Some(&c) = self.class_at.get(&class) else { return just(ANY) };
        self.slots.get(&Slot::Field(c, name.into())).cloned().unwrap_or_default()
    }

    /// What the elements of the arrays made at `at` can be, or `None` if no
    /// array is made there. Those in which one of themselves can be hold
    /// anything, as their type would have no end.
    pub(super) fn elements(&self, at: u32) -> Option<Set> {
        let s = self.slots.get(&Slot::Element(at))?;
        let (mut seen, mut todo) = (BTreeSet::new(), s.arrays.iter().copied().collect::<Vec<_>>());
        while let Some(a) = todo.pop() {
            if a == at {
                return Some(just(ANY));
            }
            if seen.insert(a) {
                todo.extend(self.slots.get(&Slot::Element(a)).iter().flat_map(|s| &s.arrays));
            }
        }
        Some(s.clone())
    }

    /// The elements of the arrays that `s` is, if it is nothing else.
    pub(super) fn elements_of(&self, s: &Set) -> Option<Set> {
        if s.only_arrays() { self.elements(*s.arrays.first()?) } else { None }
    }

    pub(super) fn class_name(&self, c: usize) -> &str {
        &self.classes[c].name
    }

    /// The parameters and the result of the only function that `s` holds, if
    /// its parameters are plain names.
    pub(super) fn function(&self, s: &Set) -> Option<(Vec<Set>, Set)> {
        let f = *s.fns.first()?;
        if s.fns.len() != 1 || s.bits != 0 || s.class.is_some() {
            return None;
        }
        let params = self.params.get(&f)?;
        let of = |p: &Param| if p.default { None } else { p.var.map(|v| self.var(v)) };
        Some((params.iter().map(of).collect::<Option<_>>()?, self.result(f)))
    }

    /// Whether functions that are not known can call `f`.
    pub(super) fn escapes(&self, f: u32) -> bool {
        self.escaped.contains(&f)
    }

    fn parent(&self, c: usize) -> Option<usize> {
        self.class_named.get(self.classes[c].parent.as_ref()?).copied()
    }

    /// `c` and the classes it extends.
    fn line(&self, c: usize) -> Vec<usize> {
        let mut line = vec![c];
        while let Some(p) = self.parent(*line.last().expect("it starts with one")) {
            if line.contains(&p) {
                break;
            }
            line.push(p);
        }
        line
    }

    fn union(&self, to: &mut Set, from: &Set) {
        to.bits |= from.bits;
        to.fns.extend(&from.fns);
        to.arrays.extend(&from.arrays);
        to.class = match (to.class, from.class) {
            (Some(a), Some(b)) if a != b => {
                let other = self.line(b);
                let common = self.line(a).into_iter().find(|c| other.contains(c));
                if common.is_none() {
                    to.bits |= ANY;
                }
                common
            }
            (a, b) => a.or(b),
        };
        if to.bits & ANY != 0 {
            to.class = None;
        }
    }

    fn join(&mut self, slot: Slot, s: &Set) {
        let mut now = self.slots.get(&slot).cloned().unwrap_or_default();
        let before = now.clone();
        self.union(&mut now, s);
        if now != before {
            self.changed = true;
            self.slots.insert(slot, now);
        }
    }

    /// Whoever calls these functions is not known.
    fn escape(&mut self, s: &Set) {
        for f in &s.fns {
            self.changed |= self.escaped.insert(*f);
        }
        for a in &s.arrays {
            self.changed |= self.loose_arrays.insert(*a);
        }
        if let Some(c) = s.class {
            self.changed |= self.loose_classes.insert(c);
        }
    }

    /// An array made at `at` with these elements.
    fn made(&mut self, at: u32, elements: &Set) -> Set {
        let elements = self.kept(elements);
        self.join(Slot::Element(at), &elements);
        if !self.slots.contains_key(&Slot::Element(at)) {
            self.slots.insert(Slot::Element(at), Set::default());
        }
        Set { bits: ARR, arrays: [at].into(), ..Set::default() }
    }

    /// What a field or an element holds when `v` is stored in it: functions
    /// there can be called through any value.
    fn kept(&mut self, v: &Set) -> Set {
        if v.fns.is_empty() {
            return v.clone();
        }
        self.escape(v);
        just(ANY)
    }

    /// Stores `v` in the arrays that `of` can be.
    fn put(&mut self, of: &Set, v: &Set) {
        let v = self.kept(v);
        let mut into = of.arrays.clone();
        if of.bits & ANY != 0 {
            into.extend(&self.loose_arrays);
            self.escape(&v);
        }
        for a in into {
            self.join(Slot::Element(a), &v);
        }
    }

    /// An element that is read from an `of`, which may not be there.
    fn element(&mut self, of: &Set) -> Set {
        if *of == Set::default() {
            return Set::default();
        }
        if !of.only_arrays() {
            self.escape(of);
            return just(ANY);
        }
        let mut out = just(UNDEF);
        for a in &of.arrays {
            let e = self.slots.get(&Slot::Element(*a)).cloned().unwrap_or_default();
            self.union(&mut out, &e);
        }
        out
    }

    /// What holds after a walk: what escaping functions take and give, and
    /// that methods with the same name take and give the same.
    fn settle(&mut self) {
        for f in self.escaped.clone() {
            for p in self.params.get(&f).cloned().unwrap_or_default() {
                p.var.into_iter().for_each(|v| self.join(Slot::Var(v), &just(ANY)));
            }
            let r = self.result(f);
            self.escape(&r);
        }
        // What is in an array or object that can be anywhere can be, too.
        for a in self.loose_arrays.clone() {
            if self.open {
                self.join(Slot::Element(a), &just(ANY));
            }
            let e = self.slots.get(&Slot::Element(a)).cloned().unwrap_or_default();
            self.escape(&e);
        }
        for (slot, s) in self.slots.clone() {
            if let Slot::Field(c, _) = slot {
                if self.loose_classes.iter().any(|l| self.line(*l).contains(&c) || self.line(c).contains(l)) {
                    self.escape(&s);
                }
            }
            let mut arrays = s.arrays.iter();
            if let Some(first) = arrays.next() {
                arrays.for_each(|a| self.same(Slot::Element(*first), Slot::Element(*a)));
            }
        }
        for c in 0..self.classes.len() {
            for p in self.line(c).into_iter().skip(1) {
                let both = |a: &HashMap<String, u32>, b: &HashMap<String, u32>| a.iter().filter_map(|(n, f)| Some((*f, *b.get(n)?))).collect::<Vec<_>>();
                let (c, p) = (&self.classes[c], &self.classes[p]);
                let mut pairs = both(&c.methods, &p.methods);
                pairs.extend(both(&c.getters, &p.getters));
                pairs.extend(both(&c.setters, &p.setters));
                for (f, g) in pairs {
                    self.same(Slot::Return(f), Slot::Return(g));
                    let (a, b) = (self.params.get(&f).cloned().unwrap_or_default(), self.params.get(&g).cloned().unwrap_or_default());
                    for i in 0..a.len().max(b.len()) {
                        let var = |p: &[Param]| p.get(i).and_then(|p| p.var);
                        match (var(&a), var(&b)) {
                            (Some(x), Some(y)) => self.same(Slot::Var(x), Slot::Var(y)),
                            (x, y) => x.or(y).into_iter().for_each(|v| self.join(Slot::Var(v), &just(ANY))),
                        }
                    }
                }
            }
        }
    }

    fn same(&mut self, a: Slot, b: Slot) {
        for (from, to) in [(a.clone(), b.clone()), (b, a)] {
            let s = self.slots.get(&from).cloned().unwrap_or_default();
            self.join(to, &s);
        }
    }

    // Names.

    fn declare_name(&mut self, i: &ast::Ident, var: bool) {
        let d = Declared { at: i.span.lo.0, depth: self.within.len(), var };
        let scope = self.scopes.last_mut().expect("there is a scope");
        // `var x` twice is one variable, as is a parameter and a `var`.
        if let (true, Some(old)) = (var, scope.get(&*i.sym).copied()) {
            self.same(Slot::Var(old.at), Slot::Var(d.at));
            return;
        }
        scope.insert(i.sym.to_string(), d);
    }

    fn declare_pattern(&mut self, p: &ast::Pat, var: bool) {
        let mut names = Names::default();
        p.visit_with(&mut names);
        for i in names.0 {
            self.declare_name(&i, var);
        }
    }

    fn declare_one(&mut self, d: &ast::Decl) {
        match d {
            ast::Decl::Fn(f) => {
                self.declare_name(&f.ident, false);
                let set = Set { fns: [f.function.span.lo.0].into(), ..Set::default() };
                self.join(Slot::Var(f.ident.span.lo.0), &set);
            }
            ast::Decl::Class(c) => self.declare_name(&c.ident, false),
            ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Var => v.decls.iter().for_each(|d| self.declare_pattern(&d.name, false)),
            _ => {}
        }
    }

    fn declare<'a>(&mut self, stmts: impl Iterator<Item = &'a ast::Stmt>) {
        for s in stmts {
            if let ast::Stmt::Decl(d) = s {
                self.declare_one(d);
            }
        }
    }

    fn declare_vars(&mut self, of: &impl VisitWith<Vars>) {
        let mut vars = Vars::default();
        of.visit_with(&mut vars);
        for (p, may_not_run) in &vars.found {
            self.declare_pattern(p, true);
            let mut names = Names::default();
            p.visit_with(&mut names);
            for i in names.0.iter().filter(|_| *may_not_run) {
                self.store_name(i, &just(UNDEF));
            }
        }
    }

    fn lookup(&self, name: &str) -> Option<Declared> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).copied()
    }

    fn class_of(&self, e: &ast::Expr) -> Option<usize> {
        let ast::Expr::Ident(i) = bare(e) else { return None };
        self.class_at.get(&self.lookup(&i.sym)?.at).copied()
    }

    // Functions.

    /// Walks a function; `params` are its parameters.
    fn function_body(&mut self, key: u32, params: &[&ast::Pat], plain: bool, walk: impl FnOnce(&mut Self)) {
        self.scopes.push(HashMap::new());
        self.within.push((key, plain));
        let mut all = Vec::new();
        for p in params {
            self.declare_pattern(p, false);
            let (p, default) = match p {
                ast::Pat::Assign(a) => {
                    let v = self.eval(&a.right);
                    if let ast::Pat::Ident(i) = &*a.left {
                        self.join(Slot::Var(i.id.span.lo.0), &v);
                    } else {
                        self.escape(&v);
                    }
                    (&*a.left, true)
                }
                p => (*p, false),
            };
            let var = if let ast::Pat::Ident(i) = p { Some(i.id.span.lo.0) } else { None };
            if var.is_none() {
                self.bind_any(p);
            }
            all.push(Param { var, default });
        }
        self.params.insert(key, all);
        if !plain {
            self.join(Slot::Return(key), &just(ANY));
        }
        walk(self);
        self.within.pop();
        self.scopes.pop();
    }

    fn block_body(&mut self, key: u32, stmts: &Vec<ast::Stmt>) {
        self.declare_vars(stmts);
        self.declare(stmts.iter());
        stmts.visit_with(self);
        if !stmts.last().is_some_and(leaves) {
            self.join(Slot::Return(key), &just(UNDEF));
        }
    }

    fn function_value(&mut self, f: &ast::Function, this: Option<usize>) -> u32 {
        let key = f.span.lo.0;
        let params: Vec<&ast::Pat> = f.params.iter().map(|p| &p.pat).collect();
        self.this.push(this);
        self.function_body(key, &params, !f.is_async && !f.is_generator, |i| {
            if let Some(b) = &f.body {
                i.block_body(key, &b.stmts);
            }
        });
        self.this.pop();
        key
    }

    /// All names of a pattern can hold anything.
    fn bind_any(&mut self, p: &ast::Pat) {
        let mut names = Names::default();
        p.visit_with(&mut names);
        for i in names.0 {
            if let Some(d) = self.lookup(&i.sym) {
                self.join(Slot::Var(d.at), &just(ANY));
            }
        }
        // The defaults and computed keys in it.
        p.visit_children_with(self);
    }

    /// Joins the arguments of a call to the parameters of `f`.
    fn pass(&mut self, f: u32, args: &[Set], spread: bool) {
        let Some(params) = self.params.get(&f).cloned() else {
            self.changed = true;
            return;
        };
        for (i, p) in params.iter().enumerate() {
            let arg = if spread { Some(just(ANY)) } else { args.get(i).cloned() };
            match (p.var, arg) {
                (Some(v), Some(a)) => self.join(Slot::Var(v), &a),
                (Some(v), None) if !p.default => self.join(Slot::Var(v), &just(UNDEF)),
                (None, Some(a)) => self.escape(&a),
                _ => {}
            }
        }
        args.iter().skip(params.len()).for_each(|a| self.escape(a));
        if spread {
            args.iter().for_each(|a| self.escape(a));
        }
    }

    fn arguments(&mut self, args: &[ast::ExprOrSpread]) -> (Vec<Set>, bool) {
        let sets = args.iter().map(|a| self.eval(&a.expr)).collect();
        (sets, args.iter().any(|a| a.spread.is_some()))
    }

    fn call_set(&mut self, f: &Set, (args, spread): (Vec<Set>, bool)) -> Set {
        let mut out = Set::default();
        for k in &f.fns {
            self.pass(*k, &args, spread);
            let r = self.result(*k);
            self.union(&mut out, &r);
        }
        if f.bits != 0 || f.class.is_some() {
            args.iter().for_each(|a| self.escape(a));
            out.bits |= ANY;
        }
        out
    }

    // Members.

    /// The class whose field `x` of an instance of `c` is.
    fn owner(&self, c: usize, x: &str) -> Option<usize> {
        self.line(c).into_iter().rev().find(|c| self.classes[*c].fields.contains(x))
    }

    /// Everything that a method `name`, called on a `c`, can be.
    fn methods(&self, c: usize, name: &str) -> Vec<u32> {
        let mut found: Vec<u32> = self.line(c).iter().find_map(|k| self.classes[*k].methods.get(name)).copied().into_iter().collect();
        for k in 0..self.classes.len() {
            if k != c && self.line(k).contains(&c) {
                found.extend(self.classes[k].methods.get(name));
            }
        }
        found
    }

    /// `x` of a value that is read. Reading a method lets it escape.
    fn read(&mut self, of: &Set, x: &str) -> Set {
        if let (Some(c), 0) = (of.class, of.bits & !(NULL | UNDEF)) {
            if !self.line(c).iter().any(|k| self.classes[*k].foreign) {
                if let Some(o) = self.owner(c, x) {
                    return self.slots.get(&Slot::Field(o, x.into())).cloned().unwrap_or_default();
                }
                let getters: Vec<u32> = (0..self.classes.len())
                    .filter(|k| self.line(*k).contains(&c) || self.line(c).contains(k))
                    .filter_map(|k| self.classes[k].getters.get(x).copied())
                    .collect();
                if !getters.is_empty() {
                    let mut out = Set::default();
                    for g in getters {
                        let r = self.result(g);
                        self.union(&mut out, &r);
                    }
                    return out;
                }
            }
        }
        if x == "length" && of.class.is_none() && of.fns.is_empty() && of.bits != 0 && of.bits & !(STR | ARR | NULL | UNDEF) == 0 {
            return just(NUM);
        }
        for c in 0..self.classes.len() {
            if let Some(s) = self.slots.get(&Slot::Field(c, x.into())).cloned() {
                self.escape(&s);
            }
        }
        let methods: BTreeSet<u32> = self.classes.iter().filter_map(|c| c.methods.get(x)).copied().collect();
        self.escape(&Set { fns: methods, ..Set::default() });
        if *of == Set::default() {
            return Set::default();
        }
        // What is read can hold on to it.
        self.escape(of);
        just(ANY)
    }

    fn write(&mut self, of: &Set, x: &str, v: &Set) {
        let v = self.kept(v);
        if let (Some(c), 0) = (of.class, of.bits & !(NULL | UNDEF)) {
            if let Some(o) = self.owner(c, x) {
                return self.join(Slot::Field(o, x.into()), &v);
            }
        }
        if *of == Set::default() {
            return;
        }
        self.escape(&v);
        for c in 0..self.classes.len() {
            if self.classes[c].fields.contains(x) {
                if let Some(o) = self.owner(c, x) {
                    self.join(Slot::Field(o, x.into()), &v);
                }
            }
            if let Some(f) = self.classes[c].setters.get(x).copied() {
                self.pass(f, &[v.clone()], false);
            }
        }
    }

    /// Anything can be stored in any field.
    fn write_all(&mut self) {
        for a in self.loose_arrays.clone() {
            self.join(Slot::Element(a), &just(ANY));
        }
        for c in 0..self.classes.len() {
            for x in self.classes[c].fields.clone() {
                self.join(Slot::Field(c, x), &just(ANY));
            }
            for f in self.classes[c].setters.values().copied().collect::<Vec<_>>() {
                self.changed |= self.escaped.insert(f);
            }
        }
    }

    /// A class that is used as a value: who makes instances is not known.
    fn class_value(&mut self, c: usize) {
        let k = &self.classes[c];
        let fns = k.constructor.iter().chain(k.statics.values()).copied().collect();
        self.escape(&Set { fns, ..Set::default() });
    }

    fn method_call(&mut self, m: &ast::MemberExpr, c: &[ast::ExprOrSpread]) -> Set {
        if let ast::MemberProp::Computed(k) = &m.prop {
            let of = self.eval(&m.obj);
            self.eval(&k.expr);
            if of.class.is_some() || of.bits & ANY != 0 {
                let all = self.classes.iter().flat_map(|c| c.methods.values()).copied().collect();
                self.escape(&Set { fns: all, ..Set::default() });
            }
            let args = self.arguments(c);
            return self.call_set(&just(ANY), args);
        }
        let ast::MemberProp::Ident(p) = &m.prop else {
            self.eval(&m.obj);
            let args = self.arguments(c);
            return self.call_set(&just(ANY), args);
        };
        let name = &*p.sym;
        // `Math.f(x)`, and static methods.
        if let ast::Expr::Ident(i) = bare(&m.obj) {
            if self.lookup(&i.sym).is_none() {
                let args = self.arguments(c);
                if &*i.sym == "console" {
                    // Prints them, and keeps none.
                    return just(UNDEF);
                }
                args.0.iter().for_each(|a| self.escape(a));
                return match (&*i.sym, name) {
                    ("Math", _) | ("Date" | "performance", "now") | ("Number", "parseInt" | "parseFloat") => just(NUM),
                    ("Number", "isInteger" | "isNaN" | "isFinite" | "isSafeInteger") | ("Array", "isArray") => just(BOOL),
                    ("String", "fromCharCode" | "fromCodePoint") => just(STR),
                    ("Object" | "Reflect", "assign" | "defineProperty" | "defineProperties" | "set" | "setPrototypeOf") => {
                        self.write_all();
                        just(ANY)
                    }
                    _ => just(ANY),
                };
            }
            if let Some(k) = self.class_of(&m.obj) {
                let args = self.arguments(c);
                if let Some(f) = self.line(k).iter().find_map(|k| self.classes[*k].statics.get(name)).copied() {
                    return self.call_set(&Set { fns: [f].into(), ..Set::default() }, args);
                }
                return self.call_set(&just(ANY), args);
            }
        }
        let of = self.eval(&m.obj);
        let args = self.arguments(c);
        if of == Set::default() {
            return Set::default();
        }
        if of.only_arrays() {
            if let Some(out) = self.array_call(&of, name, m, c, &args) {
                return out;
            }
        }
        if of.bits & (ARR | ANY) != 0 {
            let from = match name {
                "push" | "unshift" | "fill" => 0,
                "splice" => 2,
                _ => args.0.len(),
            };
            if args.1 {
                self.put(&of, &just(ANY));
            }
            for a in args.0.iter().skip(from) {
                self.put(&of, a);
            }
        }
        self.escape(&of);
        if let (Some(k), 0) = (of.class, of.bits & !(NULL | UNDEF)) {
            let found = self.methods(k, name);
            if !found.is_empty() && self.owner(k, name).is_none() {
                return self.call_set(&Set { fns: found.into_iter().collect(), ..Set::default() }, args);
            }
        }
        args.0.iter().for_each(|a| self.escape(a));
        if of.class.is_some() || of.bits & ANY != 0 {
            let all: Vec<u32> = self.classes.iter().filter_map(|c| c.methods.get(name)).copied().collect();
            for f in all {
                self.pass(f, &args.0, args.1);
                let r = self.result(f);
                self.escape(&r);
            }
            return just(ANY);
        }
        match (of.bits, name) {
            (STR, "charCodeAt" | "indexOf" | "lastIndexOf" | "search" | "localeCompare") => just(NUM),
            (STR, "includes" | "startsWith" | "endsWith") => just(BOOL),
            (STR, "slice" | "substring" | "substr" | "charAt" | "trim" | "trimStart" | "trimEnd" | "toUpperCase" | "toLowerCase" | "repeat" | "padStart" | "padEnd" | "replace" | "replaceAll" | "concat" | "toString") => just(STR),
            (NUM, "toString" | "toFixed" | "toPrecision" | "toExponential") => just(STR),
            _ => just(ANY),
        }
    }

    /// A method of what is nothing but arrays; `None` if it is not one of
    /// these, with these arguments.
    fn array_call(&mut self, of: &Set, name: &str, m: &ast::MemberExpr, c: &[ast::ExprOrSpread], args: &(Vec<Set>, bool)) -> Option<Set> {
        let (sets, spread) = (&args.0, args.1);
        if spread && !matches!(name, "push" | "unshift") {
            return None;
        }
        // Calls the function that the first argument is, if it is known.
        let calls = |i: &mut Self, given: &[Set]| -> Option<Set> {
            let f = sets.first()?;
            (!f.fns.is_empty() && f.bits == 0 && f.class.is_none()).then(|| i.call_set(f, (given.to_vec(), false)))
        };
        let element = self.element(of);
        let each = [element.clone(), just(NUM), of.clone()];
        Some(match name {
            "push" | "unshift" => {
                for (s, a) in sets.iter().zip(c) {
                    let v = if a.spread.is_some() { self.element(s) } else { s.clone() };
                    self.put(of, &v);
                }
                just(NUM)
            }
            "fill" => {
                self.put(of, sets.first()?);
                of.clone()
            }
            "pop" | "shift" => element,
            "at" => {
                sets.first()?;
                element
            }
            "slice" | "reverse" => of.clone(),
            "indexOf" | "lastIndexOf" => {
                sets.iter().for_each(|a| self.escape(a));
                just(NUM)
            }
            "includes" => {
                sets.iter().for_each(|a| self.escape(a));
                just(BOOL)
            }
            "join" => {
                self.escape(&element);
                just(STR)
            }
            "forEach" => {
                calls(self, &each)?;
                just(UNDEF)
            }
            "some" | "every" => {
                calls(self, &each)?;
                just(BOOL)
            }
            "findIndex" => {
                calls(self, &each)?;
                just(NUM)
            }
            "find" => {
                calls(self, &each)?;
                element
            }
            "filter" => {
                calls(self, &each)?;
                of.clone()
            }
            "sort" => {
                if !sets.is_empty() {
                    calls(self, &[element.clone(), element])?;
                }
                of.clone()
            }
            "map" if sets.len() == 1 => {
                let r = calls(self, &each)?;
                self.made(map_at(m), &r)
            }
            _ => return None,
        })
    }

    fn call(&mut self, callee: &ast::Callee, c: &[ast::ExprOrSpread]) -> Set {
        let f = match callee {
            ast::Callee::Expr(f) => bare(f),
            ast::Callee::Super(_) => {
                let args = self.arguments(c);
                match self.this.last().copied().flatten().and_then(|k| self.parent(k)) {
                    Some(p) => self.construct(p, args),
                    None => args.0.iter().for_each(|a| self.escape(a)),
                }
                return just(UNDEF);
            }
            ast::Callee::Import(_) => {
                let args = self.arguments(c);
                return self.call_set(&just(ANY), args);
            }
        };
        match f {
            ast::Expr::Member(m) => return self.method_call(m, c),
            // `x?.f(…)`
            ast::Expr::OptChain(o) if matches!(&*o.base, ast::OptChainBase::Member(_)) => {
                let ast::OptChainBase::Member(m) = &*o.base else { unreachable!("just checked") };
                let mut out = self.method_call(m, c);
                out.bits |= UNDEF;
                return out;
            }
            ast::Expr::SuperProp(s) => {
                let args = self.arguments(c);
                if let (ast::SuperProp::Ident(p), Some(k)) = (&s.prop, self.this.last().copied().flatten().and_then(|k| self.parent(k))) {
                    if let Some(f) = self.line(k).iter().find_map(|k| self.classes[*k].methods.get(&*p.sym)).copied() {
                        return self.call_set(&Set { fns: [f].into(), ..Set::default() }, args);
                    }
                }
                return self.call_set(&just(ANY), args);
            }
            ast::Expr::Ident(i) if self.lookup(&i.sym).is_none() => {
                let args = self.arguments(c);
                args.0.iter().for_each(|a| self.escape(a));
                return just(match &*i.sym {
                    "Number" | "parseInt" | "parseFloat" => NUM,
                    "String" => STR,
                    "Boolean" | "isNaN" | "isFinite" => BOOL,
                    _ => ANY,
                });
            }
            _ => {}
        }
        let f = self.eval(f);
        let args = self.arguments(c);
        self.call_set(&f, args)
    }

    /// Runs the constructor of `c`.
    fn construct(&mut self, c: usize, args: (Vec<Set>, bool)) {
        match self.line(c).iter().find_map(|k| self.classes[*k].constructor) {
            Some(f) => self.pass(f, &args.0, args.1),
            None => args.0.iter().for_each(|a| self.escape(a)),
        }
    }

    fn plus(&self, l: &Set, r: &Set) -> Set {
        let only = |s: &Set, bits: u8| s.bits & !bits == 0 && s.class.is_none() && s.fns.is_empty();
        if *l == Set::default() || *r == Set::default() {
            return Set::default();
        }
        if (only(l, STR) && l.bits != 0) || (only(r, STR) && r.bits != 0) {
            return just(STR);
        }
        let numbers = NUM | BOOL | UNDEF | NULL;
        just(if only(l, numbers) && only(r, numbers) { NUM } else { ANY })
    }

    fn store_target(&mut self, t: &ast::AssignTarget, v: &Set) {
        match t {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.store_name(&i.id, v),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.store_member(m, v),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Paren(p)) => match bare(&p.expr) {
                ast::Expr::Ident(i) => self.store_name(i, v),
                ast::Expr::Member(m) => self.store_member(m, v),
                e => {
                    self.eval(e);
                    self.escape(v);
                    self.write_all();
                }
            },
            t => {
                t.visit_children_with(self);
                self.escape(v);
                self.write_all();
            }
        }
    }

    fn store_name(&mut self, i: &ast::Ident, v: &Set) {
        match self.lookup(&i.sym) {
            Some(d) => self.join(Slot::Var(d.at), v),
            None => self.escape(v),
        }
    }

    fn store_member(&mut self, m: &ast::MemberExpr, v: &Set) {
        let of = self.eval_object(&m.obj);
        match &m.prop {
            ast::MemberProp::Ident(p) => self.write(&of, &p.sym, v),
            ast::MemberProp::PrivateName(p) => self.write(&of, &format!("#{}", p.name), v),
            ast::MemberProp::Computed(k) => {
                let key = self.eval(&k.expr);
                let number = key.class.is_none() && key.fns.is_empty() && key.bits & !(NUM | UNDEF) == 0;
                self.put(&of, &if number { v.clone() } else { just(ANY) });
                if !of.only_arrays() {
                    self.escape(v);
                }
                // A name that is computed can be any field's.
                if (of.class.is_some() || of.bits & ANY != 0) && (key.bits & !NUM != 0 || key.class.is_some()) {
                    self.write_all();
                }
            }
        }
    }

    /// The object of a member: a class there is no value of its own.
    fn eval_object(&mut self, e: &ast::Expr) -> Set {
        if self.class_of(e).is_some() {
            return just(UNDEF);
        }
        self.eval(e)
    }

    /// A value stored in a pattern.
    fn store_pattern(&mut self, p: &ast::Pat, from: Option<&ast::Expr>) {
        match (p, from.map(bare)) {
            (ast::Pat::Array(p), Some(ast::Expr::Array(a))) if a.elems.iter().flatten().all(|e| e.spread.is_none()) && !p.elems.iter().flatten().any(|p| matches!(p, ast::Pat::Rest(_))) => {
                for (i, p) in p.elems.iter().enumerate() {
                    let e = a.elems.get(i).and_then(|e| e.as_ref());
                    match p {
                        Some(p) => self.store_pattern(p, e.map(|e| &*e.expr)),
                        None => e.iter().for_each(|e| drop(self.eval(&e.expr))),
                    }
                }
                for e in a.elems.iter().skip(p.elems.len()).flatten() {
                    self.eval(&e.expr);
                }
            }
            (ast::Pat::Ident(i), from) => {
                let v = from.map_or(just(UNDEF), |e| self.eval(e));
                self.store_name(&i.id, &v);
            }
            (ast::Pat::Expr(e), Some(from)) => {
                let v = self.eval(from);
                match bare(e) {
                    ast::Expr::Ident(i) => self.store_name(i, &v),
                    ast::Expr::Member(m) => self.store_member(m, &v),
                    e => drop(self.eval(e)),
                }
            }
            (p, from) => {
                if let Some(e) = from {
                    let v = self.eval(e);
                    self.escape(&v);
                }
                self.bind_any(p);
                let mut stores = Stores(Vec::new());
                p.visit_with(&mut stores);
                for m in stores.0 {
                    self.store_member(&m, &just(ANY));
                }
            }
        }
    }

    pub(super) fn eval(&mut self, e: &ast::Expr) -> Set {
        use ast::BinaryOp as B;
        match e {
            ast::Expr::Paren(p) => self.eval(&p.expr),
            ast::Expr::Lit(l) => just(match l {
                ast::Lit::Num(_) => NUM,
                ast::Lit::Str(_) => STR,
                ast::Lit::Bool(_) => BOOL,
                ast::Lit::Null(_) => NULL,
                _ => ANY,
            }),
            ast::Expr::Tpl(t) => {
                t.exprs.iter().for_each(|e| drop(self.eval(e)));
                just(STR)
            }
            ast::Expr::This(_) => match self.this.last().copied().flatten() {
                Some(c) => Set { class: Some(c), ..Set::default() },
                None => just(ANY),
            },
            ast::Expr::Ident(i) => {
                let Some(d) = self.lookup(&i.sym) else {
                    return just(match &*i.sym {
                        "undefined" => UNDEF,
                        "NaN" | "Infinity" => NUM,
                        _ => ANY,
                    });
                };
                if let Some(c) = self.class_at.get(&d.at).copied() {
                    self.class_value(c);
                    return just(ANY);
                }
                if d.var && i.span.lo.0 < d.at && d.depth == self.within.len() {
                    self.join(Slot::Var(d.at), &just(UNDEF));
                }
                self.var(d.at)
            }
            ast::Expr::Array(a) => {
                let mut all = Set::default();
                for e in &a.elems {
                    let v = match e {
                        None => just(UNDEF),
                        Some(e) => {
                            let v = self.eval(&e.expr);
                            if e.spread.is_some() { self.element(&v) } else { self.kept(&v) }
                        }
                    };
                    self.union(&mut all, &v);
                }
                self.made(a.span.lo.0, &all)
            }
            ast::Expr::Unary(u) => {
                let v = self.eval(&u.arg);
                if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, bare(&u.arg)) {
                    self.store_member(m, &just(UNDEF));
                }
                match u.op {
                    ast::UnaryOp::Minus | ast::UnaryOp::Plus | ast::UnaryOp::Tilde => just(NUM),
                    ast::UnaryOp::Bang | ast::UnaryOp::Delete => just(BOOL),
                    ast::UnaryOp::TypeOf => just(STR),
                    ast::UnaryOp::Void => {
                        self.escape(&v);
                        just(UNDEF)
                    }
                }
            }
            ast::Expr::Update(u) => {
                match bare(&u.arg) {
                    ast::Expr::Ident(i) => self.store_name(i, &just(NUM)),
                    ast::Expr::Member(m) => self.store_member(m, &just(NUM)),
                    e => drop(self.eval(e)),
                }
                just(NUM)
            }
            ast::Expr::Bin(b) => {
                let class = b.op == B::InstanceOf && self.class_of(&b.right).is_some();
                let l = self.eval(&b.left);
                let r = if class { Set::default() } else { self.eval(&b.right) };
                match b.op {
                    B::Add => self.plus(&l, &r),
                    B::Sub | B::Mul | B::Div | B::Mod | B::Exp | B::BitAnd | B::BitOr | B::BitXor | B::LShift | B::RShift | B::ZeroFillRShift => just(NUM),
                    B::LogicalAnd | B::LogicalOr | B::NullishCoalescing => {
                        let mut out = l;
                        // An object, a function or an array is never false.
                        if b.op != B::LogicalAnd {
                            out.bits &= !(NULL | UNDEF);
                        } else if out.bits & (ANY | NUM | STR | BOOL) == 0 {
                            out = just(out.bits & (NULL | UNDEF));
                        }
                        self.union(&mut out, &r);
                        out
                    }
                    _ => just(BOOL),
                }
            }
            ast::Expr::Assign(a) => self.assign(a),
            ast::Expr::Cond(c) => {
                self.eval(&c.test);
                let mut out = self.eval(&c.cons);
                let r = self.eval(&c.alt);
                self.union(&mut out, &r);
                out
            }
            ast::Expr::Seq(s) => s.exprs.iter().map(|e| self.eval(e)).last().unwrap_or_default(),
            ast::Expr::Arrow(f) => {
                let key = f.span.lo.0;
                let params: Vec<&ast::Pat> = f.params.iter().collect();
                self.function_body(key, &params, !f.is_async, |i| match &*f.body {
                    ast::ArrowFunctionBody::FunctionBody(b) => i.block_body(key, &b.stmts),
                    ast::ArrowFunctionBody::Expr(e) => {
                        let v = i.eval(e);
                        if f.is_async {
                            i.escape(&v);
                        }
                        i.join(Slot::Return(key), &v);
                    }
                });
                Set { fns: [key].into(), ..Set::default() }
            }
            ast::Expr::Fn(f) => {
                self.scopes.push(HashMap::new());
                let key = f.function.span.lo.0;
                let set = Set { fns: [key].into(), ..Set::default() };
                if let Some(i) = &f.ident {
                    self.declare_name(i, false);
                    self.join(Slot::Var(i.span.lo.0), &set);
                }
                self.function_value(&f.function, None);
                self.scopes.pop();
                set
            }
            ast::Expr::Call(c) => self.call(&c.callee, &c.args),
            ast::Expr::New(n) => {
                let class = self.class_of(&n.callee);
                let array = matches!(bare(&n.callee), ast::Expr::Ident(i) if &*i.sym == "Array" && self.lookup("Array").is_none());
                if class.is_none() {
                    self.eval(&n.callee);
                }
                let args = self.arguments(n.args.as_deref().unwrap_or(&[]));
                if array {
                    // One number is the length.
                    let mut all = Set::default();
                    if args.1 || args.0.len() != 1 || args.0[0].bits & !NUM != 0 || args.0[0].class.is_some() {
                        args.0.iter().for_each(|a| self.escape(a));
                        all = just(ANY);
                    }
                    return self.made(n.span.lo.0, &all);
                }
                if let Some(c) = class {
                    self.construct(c, args);
                    return Set { class: Some(c), ..Set::default() };
                }
                args.0.iter().for_each(|a| self.escape(a));
                just(ANY)
            }
            ast::Expr::Member(m) => {
                if let (Some(c), ast::MemberProp::Ident(p)) = (self.class_of(&m.obj), &m.prop) {
                    let f = self.line(c).iter().find_map(|k| self.classes[*k].statics.get(&*p.sym)).copied();
                    self.escape(&Set { fns: f.into_iter().collect(), ..Set::default() });
                    return just(ANY);
                }
                let of = self.eval(&m.obj);
                match &m.prop {
                    ast::MemberProp::Ident(p) => self.read(&of, &p.sym),
                    ast::MemberProp::PrivateName(p) => self.read(&of, &format!("#{}", p.name)),
                    ast::MemberProp::Computed(k) => {
                        let key = self.eval(&k.expr);
                        if of == Set::default() {
                            // Not known yet.
                            return of;
                        }
                        if of.only_arrays() && key.class.is_none() && key.fns.is_empty() && key.bits & !(NUM | UNDEF) == 0 {
                            return self.element(&of);
                        }
                        self.escape(&of);
                        if key.bits & !NUM != 0 && (of.class.is_some() || of.bits & ANY != 0) {
                            let all = self.classes.iter().flat_map(|c| c.methods.values()).copied().collect();
                            self.escape(&Set { fns: all, ..Set::default() });
                        }
                        just(ANY)
                    }
                }
            }
            ast::Expr::OptChain(o) => {
                let mut out = match &*o.base {
                    ast::OptChainBase::Member(m) => self.eval(&ast::Expr::Member(m.clone())),
                    ast::OptChainBase::Call(c) => self.call(&ast::Callee::Expr(c.callee.clone()), &c.args),
                };
                out.bits |= UNDEF;
                out
            }
            ast::Expr::Yield(y) => {
                if let Some(e) = &y.arg {
                    let v = self.eval(e);
                    self.escape(&v);
                }
                just(ANY)
            }
            e => {
                e.visit_children_with(self);
                just(ANY)
            }
        }
    }

    fn assign(&mut self, a: &ast::AssignExpr) -> Set {
        use ast::AssignOp as A;
        if let (A::Assign, ast::AssignTarget::Pat(p)) = (a.op, &a.left) {
            self.store_pattern(&p.clone().into(), Some(&a.right));
            return just(ANY);
        }
        let r = self.eval(&a.right);
        let mut v = match a.op {
            A::Assign => r,
            A::AddAssign | A::AndAssign | A::OrAssign | A::NullishAssign => {
                let old = match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.eval(&ast::Expr::Ident(i.id.clone())),
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.eval(&ast::Expr::Member(m.clone())),
                    _ => just(ANY),
                };
                if a.op == A::AddAssign {
                    self.plus(&old, &r)
                } else {
                    let mut old = old;
                    self.union(&mut old, &r);
                    old
                }
            }
            _ => just(NUM),
        };
        self.store_target(&a.left, &v);
        if !v.fns.is_empty() && !matches!(a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(_))) {
            v = just(ANY);
        }
        v
    }

    fn class(&mut self, c: Option<usize>, k: &ast::Class) {
        if let Some(e) = &k.super_class {
            // The parent makes no instances of its own by this.
            if self.class_of(e).is_none() {
                self.eval(e);
            }
        }
        for m in &k.body {
            match m {
                ast::ClassMember::Constructor(f) => {
                    let key = f.span.lo.0;
                    let params: Vec<&ast::Pat> = f.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&p.pat) } else { None }).collect();
                    self.this.push(c);
                    self.function_body(key, &params, true, |i| {
                        if let Some(b) = &f.body {
                            i.block_body(key, &b.stmts);
                        }
                    });
                    self.this.pop();
                    if c.is_none() {
                        self.changed |= self.escaped.insert(key);
                    }
                }
                ast::ClassMember::Method(m) => self.method(c, &m.key, &m.function, m.is_static),
                ast::ClassMember::PrivateMethod(m) => {
                    let f = self.function_value(&m.function, if m.is_static { None } else { c });
                    self.changed |= self.escaped.insert(f);
                }
                ast::ClassMember::ClassProp(p) => {
                    if let ast::PropName::Computed(k) = &p.key {
                        self.eval(&k.expr);
                    }
                    self.property(c, member_name(&p.key), p.value.as_deref(), p.is_static);
                }
                ast::ClassMember::PrivateProp(p) => self.property(c, Some(format!("#{}", p.key.name)), p.value.as_deref(), p.is_static),
                ast::ClassMember::StaticBlock(b) => {
                    self.this.push(None);
                    b.body.visit_with(self);
                    self.this.pop();
                }
                _ => {}
            }
        }
    }

    fn property(&mut self, c: Option<usize>, name: Option<String>, value: Option<&ast::Expr>, fixed: bool) {
        self.this.push(if fixed { None } else { c });
        let v = value.map_or(just(UNDEF), |e| self.eval(e));
        self.this.pop();
        match (c, name) {
            (Some(c), Some(x)) if !fixed => self.write(&Set { class: Some(c), ..Set::default() }, &x, &v),
            _ => self.escape(&v),
        }
    }

    fn method(&mut self, c: Option<usize>, key: &ast::PropName, f: &ast::Function, fixed: bool) {
        if let ast::PropName::Computed(k) = key {
            self.eval(&k.expr);
        }
        let k = self.function_value(f, if fixed { None } else { c });
        // Names that the language itself calls.
        let known = member_name(key).is_some_and(|n| !matches!(n.as_str(), "next" | "return" | "throw" | "then" | "toJSON"));
        if c.is_none() || !known {
            self.changed |= self.escaped.insert(k);
        }
    }
}

impl Visit for Infer {
    fn visit_expr(&mut self, e: &ast::Expr) {
        let v = self.eval(e);
        self.escape(&v);
    }

    fn visit_expr_stmt(&mut self, s: &ast::ExprStmt) {
        self.eval(&s.expr);
    }

    fn visit_function(&mut self, f: &ast::Function) {
        // A method of an object literal.
        let k = self.function_value(f, None);
        self.changed |= self.escaped.insert(k);
    }

    fn visit_getter_prop(&mut self, g: &ast::GetterProp) {
        self.visit_function(&g.function);
    }

    fn visit_setter_prop(&mut self, s: &ast::SetterProp) {
        self.visit_function(&s.function);
    }

    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            return self.visit_expr(&ast::Expr::Ident(i.clone()));
        }
        p.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function_value(&f.function, None);
    }

    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.class(self.class_at.get(&c.ident.span.lo.0).copied(), &c.class);
    }

    fn visit_class(&mut self, c: &ast::Class) {
        self.class(None, c);
    }

    fn visit_export_decl(&mut self, e: &ast::ExportDecl) {
        e.visit_children_with(self);
        match &e.decl {
            ast::Decl::Fn(f) => self.escape(&Set { fns: [f.function.span.lo.0].into(), ..Set::default() }),
            ast::Decl::Class(c) => {
                if let Some(k) = self.class_at.get(&c.ident.span.lo.0).copied() {
                    self.class_value(k);
                }
            }
            ast::Decl::Var(v) => {
                let mut names = Names::default();
                v.visit_with(&mut names);
                for i in names.0 {
                    let s = self.var(i.span.lo.0);
                    self.escape(&s);
                }
            }
            _ => {}
        }
    }

    fn visit_export_named_specifier(&mut self, s: &ast::ExportNamedSpecifier) {
        if let ast::ModuleExportName::Ident(i) = &s.orig {
            if self.lookup(&i.sym).is_some() {
                self.visit_expr(&ast::Expr::Ident(i.clone()));
            }
        }
    }

    fn visit_export_default_decl(&mut self, d: &ast::ExportDefaultDecl) {
        match &d.decl {
            ast::DefaultDecl::Fn(f) => {
                let k = self.function_value(&f.function, None);
                self.changed |= self.escaped.insert(k);
            }
            ast::DefaultDecl::Class(c) => self.class(None, &c.class),
            _ => {}
        }
    }

    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        self.scopes.push(HashMap::new());
        self.declare(b.stmts.iter());
        b.stmts.visit_with(self);
        self.scopes.pop();
    }

    fn visit_switch_stmt(&mut self, s: &ast::SwitchStmt) {
        self.eval(&s.discriminant);
        self.scopes.push(HashMap::new());
        self.declare(s.cases.iter().flat_map(|c| c.cons.iter()));
        for c in &s.cases {
            c.test.iter().for_each(|t| drop(self.eval(t)));
            c.cons.visit_with(self);
        }
        self.scopes.pop();
    }

    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        self.scopes.push(HashMap::new());
        match &f.init {
            Some(ast::VarDeclOrExpr::VarDecl(v)) => {
                self.declare_one(&ast::Decl::Var(v.clone()));
                v.visit_with(self);
            }
            Some(ast::VarDeclOrExpr::Expr(e)) => drop(self.eval(e)),
            None => {}
        }
        f.test.iter().chain(f.update.iter()).for_each(|e| drop(self.eval(e)));
        f.body.visit_with(self);
        self.scopes.pop();
    }

    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        self.eval(&f.right);
        self.scopes.push(HashMap::new());
        self.loop_head(&f.left, &just(STR));
        f.body.visit_with(self);
        self.scopes.pop();
    }

    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        let v = self.eval(&f.right);
        let each = if v.only_arrays() || v == Set::default() { self.element(&v) } else { just(ANY) };
        if !v.only_arrays() || !matches!(&f.left, ast::ForHead::VarDecl(v) if matches!(v.decls[0].name, ast::Pat::Ident(_))) {
            self.escape(&v);
        }
        self.scopes.push(HashMap::new());
        self.loop_head(&f.left, &each);
        f.body.visit_with(self);
        self.scopes.pop();
    }

    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        self.scopes.push(HashMap::new());
        if let Some(p) = &c.param {
            self.declare_pattern(p, false);
            self.bind_any(p);
        }
        c.body.visit_with(self);
        self.scopes.pop();
    }

    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        let v = r.arg.as_ref().map_or(just(UNDEF), |e| self.eval(e));
        match self.within.last().copied() {
            Some((f, plain)) => {
                if !plain {
                    self.escape(&v);
                }
                self.join(Slot::Return(f), &v);
            }
            None => self.escape(&v),
        }
    }

    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            match (&d.name, &d.init) {
                (ast::Pat::Ident(i), None) if v.kind == ast::VarDeclKind::Var => {
                    // It keeps what it has, which is nothing at first.
                    self.store_name(&i.id, &just(UNDEF));
                }
                (p, init) => self.store_pattern(p, init.as_deref()),
            }
        }
    }
}

impl Infer {
    fn loop_head(&mut self, h: &ast::ForHead, each: &Set) {
        match h {
            ast::ForHead::VarDecl(v) => {
                self.declare_one(&ast::Decl::Var(v.clone()));
                for d in &v.decls {
                    match &d.name {
                        ast::Pat::Ident(i) => self.store_name(&i.id, each),
                        p => self.bind_any(p),
                    }
                }
            }
            ast::ForHead::Pat(p) => match &**p {
                ast::Pat::Ident(i) => self.store_name(&i.id, each),
                p => {
                    self.bind_any(p);
                    self.write_all();
                }
            },
            ast::ForHead::UsingDecl(u) => u.decls.iter().for_each(|d| {
                self.declare_pattern(&d.name, false);
                self.bind_any(&d.name);
            }),
        }
    }
}

fn bare(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => bare(&p.expr),
        e => e,
    }
}

/// Whether nothing runs after `s`.
fn leaves(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Return(_) | ast::Stmt::Throw(_) => true,
        ast::Stmt::Block(b) => b.stmts.last().is_some_and(leaves),
        ast::Stmt::If(i) => leaves(&i.cons) && i.alt.as_deref().is_some_and(leaves),
        _ => false,
    }
}

pub(super) fn member_name(k: &ast::PropName) -> Option<String> {
    match k {
        ast::PropName::Ident(i) => Some(i.sym.to_string()),
        ast::PropName::Str(s) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The names that a pattern declares or sets.
#[derive(Default)]
pub(super) struct Names(pub(super) Vec<ast::Ident>);

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.push(i.id.clone());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.push(p.key.id.clone());
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        // `[a] = ...` holds `a` as an expression in some places.
        if let ast::Expr::Ident(i) = e {
            self.0.push(i.clone());
        }
    }
    fn visit_assign_pat(&mut self, p: &ast::AssignPat) {
        p.left.visit_with(self);
    }
    fn visit_prop_name(&mut self, _: &ast::PropName) {}
}

/// The members that a pattern sets.
struct Stores(Vec<ast::MemberExpr>);

impl Visit for Stores {
    fn visit_pat(&mut self, p: &ast::Pat) {
        match p {
            ast::Pat::Expr(e) => {
                if let ast::Expr::Member(m) = bare(e) {
                    self.0.push(m.clone());
                }
            }
            p => p.visit_children_with(self),
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

/// The patterns of `var` in a function, but not in functions inside, and
/// whether each is in a statement that may not run.
#[derive(Default)]
pub(super) struct Vars {
    pub(super) found: Vec<(ast::Pat, bool)>,
    depth: usize,
}

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            self.found.extend(v.decls.iter().map(|d| (d.name.clone(), self.depth > 1)));
        }
    }
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        self.depth += 1;
        s.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        self.depth += 1;
        f.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        self.depth += 1;
        f.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Finds the classes, with their members.
struct Collect<'a>(&'a mut Infer);

impl Visit for Collect<'_> {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        c.visit_children_with(self);
        let mut k = Class { name: c.ident.sym.to_string(), clean: true, ..Class::default() };
        if let Some(e) = &c.class.super_class {
            match bare(e) {
                ast::Expr::Ident(i) => k.parent = Some(i.sym.to_string()),
                _ => k.foreign = true,
            }
        }
        let mut stored = super::untyped::Stored::default();
        for m in &c.class.body {
            match m {
                ast::ClassMember::Constructor(f) => {
                    k.constructor = Some(f.span.lo.0);
                    if let Some(b) = &f.body {
                        b.visit_with(&mut stored);
                        let mut first = First { set: std::mem::take(&mut k.set), clean: true };
                        b.stmts.iter().for_each(|s| first.stmt(s));
                        (k.set, k.clean) = (first.set, first.clean);
                    }
                }
                ast::ClassMember::Method(m) => {
                    m.function.body.iter().filter(|_| !m.is_static).for_each(|b| b.visit_with(&mut stored));
                    let Some(name) = member_name(&m.key) else { continue };
                    let to = match (m.is_static, m.kind) {
                        (true, _) => &mut k.statics,
                        (_, ast::MethodKind::Method) => &mut k.methods,
                        (_, ast::MethodKind::Getter) => &mut k.getters,
                        (_, ast::MethodKind::Setter) => &mut k.setters,
                    };
                    to.insert(name, m.function.span.lo.0);
                }
                ast::ClassMember::ClassProp(p) if !p.is_static => {
                    let Some(name) = member_name(&p.key) else { continue };
                    k.set.insert(name.clone());
                    k.fields.insert(name);
                }
                ast::ClassMember::PrivateProp(p) if !p.is_static => {
                    let name = format!("#{}", p.key.name);
                    k.set.insert(name.clone());
                    k.fields.insert(name);
                }
                _ => {}
            }
        }
        k.fields.extend(stored.0.into_iter().filter(|x| !k.setters.contains_key(x) && !k.getters.contains_key(x)));
        let id = self.0.classes.len();
        let i = &mut *self.0;
        // With a constructor that lets others see `this`, a field can be read
        // before it is set. The parent's runs first.
        for x in &k.fields {
            if i.open {
                i.slots.insert(Slot::Field(id, x.clone()), just(ANY));
            } else if !k.set.contains(x) || !(k.parent.as_ref().is_none_or(|p| i.class_named.get(p).is_some_and(|p| i.classes[*p].clean))) {
                i.slots.insert(Slot::Field(id, x.clone()), just(UNDEF));
            }
        }
        k.clean &= k.parent.as_ref().is_none_or(|p| i.class_named.get(p).is_some_and(|p| i.classes[*p].clean));
        // Two classes with one name are not told apart.
        k.foreign |= i.class_named.contains_key(&k.name);
        if k.foreign {
            for x in &k.fields {
                i.slots.insert(Slot::Field(id, x.clone()), just(ANY));
            }
        }
        i.class_named.insert(k.name.clone(), id);
        i.class_at.insert(c.ident.span.lo.0, id);
        i.classes.push(k);
    }
}

/// The fields that a constructor sets before anything can read them.
struct First {
    set: HashSet<String>,
    clean: bool,
}

impl First {
    fn stmt(&mut self, s: &ast::Stmt) {
        if !self.clean {
            return;
        }
        match s {
            ast::Stmt::Expr(e) => self.expr(&e.expr),
            s => self.check(s),
        }
    }

    fn expr(&mut self, e: &ast::Expr) {
        match bare(e) {
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
                self.expr(&a.right);
                match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if self.clean => match (&*m.obj, &m.prop) {
                        (ast::Expr::This(_), ast::MemberProp::Ident(p)) => drop(self.set.insert(p.sym.to_string())),
                        _ => self.check(m),
                    },
                    t => self.check(t),
                }
            }
            ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)) => c.args.iter().for_each(|a| self.expr(&a.expr)),
            e => self.check(e),
        }
    }

    /// `this` can only be used to read fields that are set.
    fn check(&mut self, of: &impl VisitWith<Leaks>) {
        let mut leaks = Leaks { set: std::mem::take(&mut self.set), found: false };
        of.visit_with(&mut leaks);
        self.set = leaks.set;
        self.clean &= !leaks.found;
    }
}

struct Leaks {
    set: HashSet<String>,
    found: bool,
}

impl Visit for Leaks {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.found = true;
    }

    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match (&*m.obj, &m.prop) {
            (ast::Expr::This(_), ast::MemberProp::Ident(p)) if self.set.contains(&*p.sym) => {}
            _ => m.visit_children_with(self),
        }
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        // A field that may or may not be set here is not known to be set,
        // but storing it reads nothing.
        if let (ast::AssignOp::Assign, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m))) = (a.op, &a.left) {
            if let (ast::Expr::This(_), ast::MemberProp::Ident(_)) = (&*m.obj, &m.prop) {
                return a.right.visit_with(self);
            }
        }
        a.visit_children_with(self);
    }
}

/// Where the array that `x.map` gives is made.
pub(super) fn map_at(m: &ast::MemberExpr) -> u32 {
    m.prop.span().lo.0
}

/// Where `f` starts, as `Infer` names functions.
pub(super) fn at(f: &impl Spanned) -> u32 {
    f.span().lo.0
}
