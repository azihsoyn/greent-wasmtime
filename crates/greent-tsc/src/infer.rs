//! Files of JavaScript: what each variable, parameter, field and result can
//! hold, from all the values that the file stores there.
//!
//! The file is walked again and again, joining what flows into each `Slot`,
//! until nothing changes. A function whose calls are not all known (it is
//! given to a library, or stored in an object) has parameters that hold
//! anything. A store or a call through a value that can be anything counts
//! for the fields and methods of that name in every class.
//!
//! An object literal is a class of its own, a shape, which has no methods.
//! Shapes that meet somewhere are one if they have the same properties in
//! the same order. One that is used as a dictionary (it gets or loses
//! properties, or is read by a key that is computed) is an object of `any`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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

/// What every object has.
pub(super) const OF_ALL: [&str; 12] = [
    "__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__", "__proto__", "constructor", "hasOwnProperty", "isPrototypeOf",
    "propertyIsEnumerable", "toLocaleString", "toString", "valueOf",
];

/// How many shapes an object in one place can have.
const MOST_SHAPES: usize = 8;

/// Before the number in the name of an object literal's type.
pub(super) const SHAPE: &str = "%o";

/// The values that can be somewhere.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Set {
    /// Classes of instances that it can also be, if it can be anything.
    pub(super) lost: BTreeSet<usize>,
    pub(super) bits: u8,
    /// An instance of this class or of one that extends it.
    pub(super) class: Option<usize>,
    /// If that is a shape, the others that it can be.
    pub(super) more: BTreeSet<usize>,
    /// Functions, by where they start.
    pub(super) fns: BTreeSet<u32>,
    /// Where the arrays are made. What their elements can be is in
    /// `Slot::Element`; arrays that meet somewhere have the same.
    pub(super) arrays: BTreeSet<u32>,
}

impl Set {
    /// Whether it is nothing but arrays, or not there.
    fn only_arrays(&self) -> bool {
        self.bits & !(NULL | UNDEF) == ARR && self.class.is_none() && self.fns.is_empty()
    }

    /// Whether it is nothing but numbers, which are no names of a function's own.
    fn only_numbers(&self) -> bool {
        self.bits == NUM && self.class.is_none() && self.fns.is_empty()
    }

    fn classes(&self) -> impl Iterator<Item = usize> + '_ {
        self.class.into_iter().chain(self.more.iter().copied())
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
    /// The variable or the pattern, unless it is a rest parameter.
    var: Option<u32>,
    pattern: bool,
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
    /// Whether it is so only because it extends an error of the language.
    of_error: bool,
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
    /// The properties of an object literal, in order.
    keys: Option<Vec<String>>,
}

/// The classes that have something with one name, in order. There can be more
/// in `fields` than still have it.
#[derive(Clone, Default)]
struct Named {
    fields: BTreeSet<usize>,
    methods: Vec<usize>,
    getters: Vec<usize>,
    setters: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Infer {
    /// What `classes` and `slots` have, by name.
    named: HashMap<String, Named>,
    /// Whether the name of a method of a class can be computed.
    pub(super) by_name: bool,
    /// Whether the program has BigInts, which are of any type here.
    bigints: bool,
    /// Whether such a method can be one of an array, a string or a number.
    pub(super) on_values: bool,
    slots: HashMap<Slot, Set>,
    /// The classes with a table for other properties (`grown.rs`).
    tables: HashSet<String>,
    /// Classes in whose instances names are stored that are not known here.
    pub(super) stored_by_name: HashSet<String>,
    /// Fields that are only stored from outside, with their classes.
    pub(super) onto: Vec<(String, String)>,
    /// How many loose classes there were when a property of this name, which
    /// no class has, was last stored in all of them.
    stored_in: HashMap<String, usize>,
    /// The names that are read from values of which nothing is known, and
    /// what is stored in such: `settle` looks at all classes that have them.
    read_anywhere: BTreeSet<String>,
    /// Whether any class can be made by who is not known, and any method be
    /// called.
    all_made: bool,
    all_called: bool,
    stored_anywhere: BTreeMap<String, Set>,
    /// The loose shapes that are no dictionaries, when there were so many
    /// loose classes and dictionaries.
    plain_shapes: ((usize, usize), BTreeSet<usize>),
    /// The classes that `classes` extend.
    parents: Vec<Option<usize>>,
    /// Names that no class has and that are stored in what can be anything.
    pub(super) unowned: BTreeSet<String>,
    /// Whether anything stores a property in what can be a function.
    pub(super) in_functions: bool,
    params: HashMap<u32, Vec<Param>>,
    classes: Vec<Class>,
    class_at: HashMap<u32, usize>,
    class_named: HashMap<String, usize>,
    /// The library's typed arrays, which are classes without members here.
    typed: HashMap<String, usize>,
    scopes: Vec<HashMap<String, Declared>>,
    escaped: BTreeSet<u32>,
    /// Arrays and classes whose values can be anywhere.
    loose_arrays: BTreeSet<u32>,
    loose_classes: BTreeSet<usize>,
    /// What is stored in arrays of which nothing is known, so that any of the
    /// loose ones can have it, and whether anything is stored in any field.
    put_anywhere: Set,
    writes_all: bool,
    /// Object literals by where they start, what shape each is one with, and
    /// those that are dictionaries.
    shape_at: HashMap<u32, usize>,
    one_with: HashMap<usize, usize>,
    dictionaries: BTreeSet<usize>,
    /// Object literals with spreads, whose properties are not known yet.
    undecided: BTreeSet<usize>,
    /// Those whose literals have methods, or functions that the language
    /// calls: they are objects with only the properties that are written.
    odd: HashSet<usize>,
    /// Those of them that are odd only because they have functions, with the
    /// names that are written in them, and those in which something else is
    /// stored: they are dictionaries after all.
    with_functions: HashMap<usize, HashSet<String>>,
    growing: HashSet<usize>,
    /// Those of them that are elements of lists, or prototypes.
    listed: HashSet<usize>,
    /// What `growing` has for what is stored in this walk.
    grown_with: HashSet<(usize, String)>,
    /// Object literals that are given to functions of the library, whose
    /// parameters say what they are.
    given: HashSet<u32>,
    this: Vec<Option<usize>>,
    /// The function each `return` is in, and whether its result is what is
    /// returned (not a promise or a generator).
    within: Vec<(u32, bool)>,
    changed: bool,
    /// Whether files of TypeScript can use what is in these.
    open: bool,
}

/// Infers from the statements of all files of JavaScript, whose top-level
/// names differ. `outside` are the names that files of TypeScript use, if
/// the program has any: what they do with values is not looked at.
/// `grown` are classes with a table that `grown.rs` does not find itself.
pub(super) fn infer(files: &[Vec<ast::Stmt>], outside: Option<&HashSet<String>>, bare: &HashSet<u32>, grown: &HashSet<String>, onto: &[(String, String)]) -> Infer {
    let mut i = Infer { open: outside.is_some(), tables: super::grown::grown(files, grown).all, bigints: super::bigint::named(files), ..Infer::default() };
    files.iter().for_each(|f| f.visit_with(&mut Collect(&mut i)));
    // `Object.create(null)`: only a dictionary can tell that it has no
    // prototype.
    for c in bare.iter().filter_map(|at| i.shape_at.get(at).copied()).collect::<Vec<_>>() {
        i.dictionary(c);
    }
    for c in 0..i.classes.len() {
        let Some(p) = i.classes[c].parent.clone() else { continue };
        let foreign = !i.class_named.contains_key(&p);
        i.classes[c].of_error = foreign && !i.classes[c].foreign && super::error_fields::ERRORS.contains(&&*p);
        i.classes[c].foreign |= foreign;
    }
    for (class, x) in onto {
        if let Some(&c) = i.class_named.get(class) {
            i.classes[c].fields.insert(x.clone());
            // It is not there until something outside of the class stores it.
            i.slots.entry(Slot::Field(c, x.clone())).or_default().bits |= UNDEF;
        }
    }
    // Nor are those of an instance that `Object.create` made.
    for class in super::untyped::created(files) {
        let mut at = i.class_named.get(&class).copied();
        for _ in 0..=i.classes.len() {
            let Some(c) = at else { break };
            for x in i.classes[c].fields.clone() {
                i.slots.entry(Slot::Field(c, x)).or_default().bits |= UNDEF;
            }
            at = i.classes[c].parent.as_ref().and_then(|p| i.class_named.get(p)).copied();
        }
    }
    for name in super::typed::names().filter(|n| !i.class_named.contains_key(*n)).collect::<Vec<_>>() {
        i.typed.insert(name.into(), i.classes.len());
        i.classes.push(Class { name: name.into(), foreign: true, ..Class::default() });
    }
    i.index();
    // The library calls these.
    if !super::primitives::defined(files).is_empty() {
        for name in ["valueOf", "toString", super::primitives::TO_PRIMITIVE] {
            let fns = i.classes.iter().filter_map(|c| c.methods.get(name)).copied().collect();
            i.escape(&Set { fns, ..Set::default() });
        }
    }
    loop {
        i.changed = false;
        i.scopes.push(HashMap::new());
        i.this.push(None);
        for f in files {
            i.declare_vars(f);
            i.declare(f.iter());
        }
        files.iter().for_each(|f| f.visit_with(&mut i));
        for n in outside.into_iter().flatten() {
            if let Some(&k) = i.class_named.get(n) {
                i.class_value(k);
            } else if let Some(d) = i.scopes[0].get(n) {
                let s = i.var(d.at);
                i.escape(&s);
            }
        }
        i.this.pop();
        i.scopes.pop();
        i.settle();
        if !i.changed {
            // Nothing is known to come into these.
            let undecided = std::mem::take(&mut i.undecided);
            if undecided.is_empty() {
                return i;
            }
            i.dictionaries.extend(undecided);
        }
    }
}

impl Infer {
    fn index(&mut self) {
        self.parents = self.classes.iter().map(|c| self.class_named.get(c.parent.as_ref()?).copied()).collect();
        let mut named: HashMap<String, Named> = HashMap::new();
        for (k, c) in self.classes.iter().enumerate() {
            for x in &c.fields {
                named.entry(x.clone()).or_default().fields.insert(k);
            }
            c.methods.keys().for_each(|x| named.entry(x.clone()).or_default().methods.push(k));
            c.getters.keys().for_each(|x| named.entry(x.clone()).or_default().getters.push(k));
            c.setters.keys().for_each(|x| named.entry(x.clone()).or_default().setters.push(k));
        }
        for s in self.slots.keys() {
            if let Slot::Field(k, x) = s {
                named.entry(x.clone()).or_default().fields.insert(*k);
            }
        }
        self.named = named;
    }

    /// The methods with this name of all classes.
    fn methods_named(&self, x: &str) -> Vec<u32> {
        self.named.get(x).into_iter().flat_map(|n| &n.methods).filter_map(|k| self.classes[*k].methods.get(x)).copied().collect()
    }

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
        &self.classes[self.one(c)].name
    }

    /// The names of the shapes, and what each property can hold.
    pub(super) fn shapes(&self) -> Vec<(u32, &str, Vec<(&str, Set)>)> {
        let of = |(at, c): (&u32, &usize)| {
            let k = &self.classes[*c];
            let is = self.one(*c) == *c && !self.dictionaries.contains(c);
            let hold = |x: &String| self.slots.get(&Slot::Field(*c, x.clone())).cloned().unwrap_or_default();
            is.then(|| (*at, &*k.name, k.keys.iter().flatten().map(|x| (&**x, hold(x))).collect()))
        };
        let mut all: Vec<_> = self.shape_at.iter().filter_map(of).collect();
        all.sort_by_key(|s| s.0);
        all
    }

    /// The name of the shape of the object literal at `at`, unless it is a
    /// dictionary.
    pub(super) fn shape(&self, at: u32) -> Option<&str> {
        let c = self.one(*self.shape_at.get(&at)?);
        (!self.given.contains(&at) && !self.dictionaries.contains(&c)).then(|| &*self.classes[c].name)
    }

    /// Whether the object literal at `at` makes a dictionary.
    pub(super) fn makes_dictionary(&self, at: u32) -> bool {
        !self.given.contains(&at) && self.shape_at.get(&at).is_some_and(|c| self.is_dictionary(*c) && (!self.odd.contains(c) || self.growing.contains(c)))
    }

    /// Where the object literals with functions start that are dictionaries
    /// because the program stores something else in them.
    pub(super) fn growing(&self) -> HashSet<u32> {
        self.shape_at.iter().filter(|(at, c)| self.growing.contains(c) && self.makes_dictionary(**at)).map(|(at, _)| *at).collect()
    }

    /// Whether all literals that are one with `c` make dictionaries.
    pub(super) fn all_dictionaries(&self, c: usize) -> bool {
        let one = self.one(c);
        self.shape_at.iter().filter(|(_, c)| self.one(**c) == one).all(|(at, _)| self.makes_dictionary(*at))
    }

    /// The arguments of `name(...)`, `name.member(...)` or `new name(...)`,
    /// where the program declares no such name.
    fn give(&mut self, name: &str, member: &str, args: &[ast::ExprOrSpread]) {
        // These take values of any type.
        const ANY_VALUE: [&str; 15] =
            ["__giveProto", "__member", "Map", "Set", "WeakMap", "WeakSet", "WeakRef", "Promise", "Object", "JSON", "console", "structuredClone", "Reflect", "Array", "Proxy"];
        if ANY_VALUE.contains(&name) && (name, member) != ("Array", "from") {
            return;
        }
        let mut literals = Literals(Vec::new());
        args.iter().for_each(|a| literals.expr(&a.expr));
        self.given.extend(literals.0);
    }

    pub(super) fn is_dictionary(&self, c: usize) -> bool {
        self.dictionaries.contains(&self.one(c))
    }

    /// The shape that stands for all that `c` is one with; other classes are
    /// themselves.
    fn one(&self, mut c: usize) -> usize {
        while let Some(o) = self.one_with.get(&c) {
            c = *o;
        }
        c
    }

    fn is_shape(&self, c: usize) -> bool {
        self.classes[c].keys.is_some()
    }

    /// Any code can have an object of class `c`.
    fn loosen(&mut self, c: usize) {
        let c = self.one(c);
        self.changed |= self.loose_classes.insert(c);
        if self.open && self.is_shape(c) {
            self.dictionary(c);
        }
    }

    fn dictionary(&mut self, c: usize) {
        let c = self.one(c);
        self.changed |= self.dictionaries.insert(c);
    }

    /// Whether what is stored in any value can be stored in a `c`.
    fn reached(&self, c: usize, of: &Set) -> bool {
        !self.is_shape(c) || self.one(c) == c && (self.loose_classes.contains(&c) || of.classes().any(|o| self.one(o) == c))
    }

    /// Makes one of the shapes that have the same properties. A dictionary
    /// makes dictionaries of all that it meets. Gives what is left.
    fn meet(&mut self, shapes: BTreeSet<usize>) -> BTreeSet<usize> {
        let shapes: BTreeSet<usize> = shapes.into_iter().map(|c| self.one(c)).collect();
        let dictionary = shapes.iter().any(|c| self.dictionaries.contains(c));
        let mut left: BTreeSet<usize> = BTreeSet::new();
        for from in shapes {
            let Some(to) = left.iter().copied().find(|c| dictionary || self.classes[*c].keys == self.classes[from].keys) else {
                left.insert(from);
                continue;
            };
            self.one_with.insert(from, to);
            if self.loose_classes.contains(&from) {
                self.loose_classes.insert(to);
            }
            if dictionary {
                self.dictionaries.extend([from, to]);
            }
            self.changed = true;
        }
        left
    }

    /// The parameters and the result of the only function that `s` holds, if
    /// its parameters are plain names.
    pub(super) fn function(&self, s: &Set) -> Option<(Vec<Set>, Set)> {
        let f = *s.fns.first()?;
        if s.fns.len() != 1 || s.bits != 0 || s.class.is_some() {
            return None;
        }
        let params = self.params.get(&f)?;
        let of = |p: &Param| if p.default || p.pattern { None } else { p.var.map(|v| self.var(v)) };
        Some((params.iter().map(of).collect::<Option<_>>()?, self.result(f)))
    }

    /// Whether functions that are not known can call `f`.
    pub(super) fn escapes(&self, f: u32) -> bool {
        self.escaped.contains(&f)
    }

    fn parent(&self, c: usize) -> Option<usize> {
        self.parents[c]
    }

    /// `c` and the classes it extends.
    fn line(&self, c: usize) -> Vec<usize> {
        let mut line = vec![self.one(c)];
        while let Some(p) = self.parent(*line.last().expect("it starts with one")) {
            if line.contains(&p) {
                break;
            }
            line.push(p);
        }
        line
    }

    fn union(&mut self, to: &mut Set, from: &Set) {
        to.bits |= from.bits;
        to.fns.extend(&from.fns);
        to.arrays.extend(&from.arrays);
        to.lost.extend(&from.lost);
        let all: BTreeSet<usize> = to.classes().chain(from.classes()).collect();
        let shapes = all.iter().filter(|c| self.is_shape(**c)).count();
        to.class = match (to.class, from.class) {
            _ if shapes > 0 => {
                to.more = BTreeSet::new();
                if shapes < all.len() {
                    to.bits |= ANY;
                    None
                } else {
                    let mut left = self.meet(all.clone());
                    if left.len() > MOST_SHAPES {
                        to.bits |= ANY;
                    }
                    let first = left.pop_first();
                    to.more = left;
                    first
                }
            }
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
            (to.class, to.more) = (None, BTreeSet::new());
            for c in all {
                if self.is_shape(c) {
                    self.loosen(c);
                } else {
                    to.lost.insert(c);
                }
            }
        }
    }

    fn has_field(&mut self, c: usize, x: &str) {
        match self.named.get_mut(x) {
            Some(n) => {
                n.fields.insert(c);
            }
            None => {
                self.named.insert(x.into(), Named { fields: [c].into(), ..Named::default() });
            }
        }
    }

    /// Whether `union` would change neither `now` nor what is known of the
    /// classes in the two. It may say no where that is so.
    fn holds(&self, now: &Set, s: &Set) -> bool {
        if s.bits & !now.bits != 0 || !s.fns.is_subset(&now.fns) || !s.arrays.is_subset(&now.arrays) || !s.lost.is_subset(&now.lost) {
            return false;
        }
        if now.bits & ANY != 0 {
            let loose = |c: usize| self.loose_classes.contains(&c) && (!self.open || self.dictionaries.contains(&c));
            return now.class.is_none() && now.more.is_empty() && s.classes().all(|c| if self.is_shape(c) { loose(self.one(c)) } else { now.lost.contains(&c) });
        }
        // A dictionary makes one of all of them (`meet`).
        let apart = now.more.is_empty() || !now.classes().any(|c| self.dictionaries.contains(&c));
        apart && now.classes().all(|c| self.one(c) == c) && s.classes().all(|c| now.class == Some(c) || now.more.contains(&c))
    }

    fn join(&mut self, slot: Slot, s: &Set) {
        if self.slots.get(&slot).is_some_and(|now| self.holds(now, s)) {
            return;
        }
        let mut now = self.slots.get(&slot).cloned().unwrap_or_default();
        let before = now.clone();
        self.union(&mut now, s);
        if now != before {
            self.changed = true;
            if let Slot::Field(c, x) = &slot {
                self.has_field(*c, x);
            }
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
        for c in s.classes() {
            self.loosen(c);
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
        for a in of.arrays.clone() {
            self.join(Slot::Element(a), &v);
        }
        if of.bits & ANY != 0 {
            self.escape(&v);
            // `settle` stores it.
            if !self.holds(&self.put_anywhere, &v) {
                let mut now = self.put_anywhere.clone();
                self.union(&mut now, &v);
                self.changed |= now != self.put_anywhere;
                self.put_anywhere = now;
            }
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
        self.grown_with.clear();
        if self.put_anywhere != Set::default() {
            let v = self.put_anywhere.clone();
            for a in self.loose_arrays.clone() {
                self.join(Slot::Element(a), &v);
            }
        }
        if self.writes_all {
            self.store_in_all();
        }
        self.read_and_store_anywhere();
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
        // The loose classes and those above them, while there are as many.
        let (mut loose, mut above) = (usize::MAX, BTreeSet::new());
        for (slot, s) in self.slots.clone() {
            if let Slot::Field(c, x) = slot {
                if loose != self.loose_classes.len() {
                    loose = self.loose_classes.len();
                    above = self.loose_classes.iter().flat_map(|l| self.line(*l)).collect();
                }
                let one = self.one(c);
                if one != c {
                    self.same(Slot::Field(c, x.clone()), Slot::Field(one, x));
                }
                if self.dictionaries.contains(&one) {
                    self.escape(&s);
                } else if above.contains(&c) || self.line(c).iter().any(|c| self.loose_classes.contains(c)) {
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
        if let (Some(x), Some(y)) = (self.slots.get(&a), self.slots.get(&b)) {
            if self.holds(x, y) && self.holds(y, x) {
                return;
            }
        }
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
        vars.finish();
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

    /// The typed array that `e` names.
    fn typed_class(&self, e: &ast::Expr) -> Option<Set> {
        let ast::Expr::Ident(i) = bare(e) else { return None };
        if self.lookup(&i.sym).is_some() {
            return None;
        }
        self.typed.get(&*i.sym).map(|c| Set { class: Some(*c), ..Set::default() })
    }

    /// Whether `of` is a typed array, or not there.
    pub(super) fn is_typed(&self, of: &Set) -> bool {
        of.bits & !(NULL | UNDEF) == 0 && of.fns.is_empty() && of.more.is_empty() && of.class.is_some_and(|c| self.typed.get(&self.classes[c].name) == Some(&c))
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
                        self.join(Slot::Var(a.left.span().lo.0), &v);
                    }
                    (&*a.left, true)
                }
                p => (*p, false),
            };
            let (var, pattern) = match p {
                ast::Pat::Ident(i) => (Some(i.id.span.lo.0), false),
                ast::Pat::Object(_) | ast::Pat::Array(_) => {
                    let at = p.span().lo.0;
                    let v = self.var(at);
                    self.bind(p, &v);
                    (Some(at), true)
                }
                p => {
                    self.bind_any(p);
                    (None, false)
                }
            };
            all.push(Param { var, pattern, default });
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

    /// `v` goes into a pattern: what each name in it gets.
    fn bind(&mut self, p: &ast::Pat, v: &Set) {
        match p {
            ast::Pat::Ident(i) => self.store_name(&i.id, v),
            ast::Pat::Assign(a) => {
                let v = self.or_default(v, &a.right);
                self.bind(&a.left, &v);
            }
            ast::Pat::Expr(e) => match bare(e) {
                ast::Expr::Ident(i) => self.store_name(i, v),
                ast::Expr::Member(m) => self.store_member(m, v),
                e => {
                    self.eval(e);
                    self.escape(v);
                    self.write_all();
                }
            },
            ast::Pat::Object(o) => {
                self.join(Slot::Var(o.span.lo.0), v);
                for p in &o.props {
                    match p {
                        ast::ObjectPatProp::KeyValue(kv) => {
                            let v = match super::objects::prop_name(&kv.key) {
                                Some(x) => self.read(v, &x),
                                None => {
                                    if let ast::PropName::Computed(k) = &kv.key {
                                        self.eval(&k.expr);
                                    }
                                    self.escape(v);
                                    self.keyed(v);
                                    just(ANY)
                                }
                            };
                            self.bind(&kv.value, &v);
                        }
                        ast::ObjectPatProp::Assign(a) => {
                            let mut v = self.read(v, &a.key.sym);
                            if let Some(e) = &a.value {
                                v = self.or_default(&v, e);
                            }
                            self.store_name(&a.key.id, &v);
                        }
                        ast::ObjectPatProp::Rest(r) => {
                            self.escape(v);
                            self.bind(&r.arg, &just(ANY));
                        }
                    }
                }
            }
            ast::Pat::Array(a) => {
                self.join(Slot::Var(a.span.lo.0), v);
                let each = self.element(v);
                for p in a.elems.iter().flatten() {
                    match p {
                        ast::Pat::Rest(r) => {
                            self.escape(v);
                            self.bind(&r.arg, &just(ANY));
                        }
                        p => self.bind(p, &each),
                    }
                }
            }
            p => {
                self.escape(v);
                self.bind_any(p);
            }
        }
    }

    /// `v`, or what `e` is where that is undefined.
    fn or_default(&mut self, v: &Set, e: &ast::Expr) -> Set {
        let (mut v, d) = (v.clone(), self.eval(e));
        v.bits &= !UNDEF;
        self.union(&mut v, &d);
        v
    }

    /// The properties of the objects that `v` is, if it is nothing else.
    pub(super) fn fields_of(&self, v: &Set) -> Option<&HashSet<String>> {
        let c = v.class.filter(|c| v.more.is_empty() && v.bits == 0 && v.fns.is_empty() && self.is_shape(*c) && !self.is_dictionary(*c))?;
        Some(&self.classes[self.one(c)].fields)
    }

    /// Whether pattern `p` can take a `v` apart by its type: it asks only
    /// for what is there. With `declares`, its names hold nothing else.
    pub(super) fn fits(&self, p: &ast::Pat, v: &Set, declares: bool) -> bool {
        let same = |i: &ast::Ident, v: &Set| {
            let mut is = self.var(at(i));
            let mut v = v.clone();
            for s in [&mut is, &mut v] {
                s.class = s.class.map(|c| self.one(c));
                s.more = s.more.iter().map(|c| self.one(*c)).collect();
            }
            !declares || is == v
        };
        match p {
            ast::Pat::Ident(i) => same(&i.id, v),
            ast::Pat::Expr(_) => !declares,
            ast::Pat::Object(o) => {
                let Some(c) = v.class.filter(|c| v.more.is_empty() && self.is_shape(*c) && !self.is_dictionary(*c)) else { return false };
                let field = |x: &str| self.classes[self.one(c)].fields.contains(x).then(|| self.slots.get(&Slot::Field(self.one(c), x.into())).cloned().unwrap_or_default());
                v.bits & !(NULL | UNDEF) == 0
                    && o.props.iter().all(|p| match p {
                        ast::ObjectPatProp::KeyValue(kv) => super::objects::prop_name(&kv.key).and_then(|x| field(&x)).is_some_and(|f| self.fits(&kv.value, &f, declares)),
                        ast::ObjectPatProp::Assign(a) => field(&a.key.sym).is_some_and(|f| (a.value.is_none() || f.bits & (UNDEF | ANY) == 0) && same(&a.key.id, &f)),
                        ast::ObjectPatProp::Rest(_) => false,
                    })
            }
            ast::Pat::Array(a) => {
                let Some(mut each) = self.elements_of(v) else { return false };
                each.bits |= UNDEF;
                a.elems.iter().flatten().all(|p| self.fits(p, &each, declares))
            }
            _ => false,
        }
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
        for k in self.named.get(name).into_iter().flat_map(|n| &n.methods).copied() {
            if k != c && self.line(k).contains(&c) {
                found.extend(self.classes[k].methods.get(name));
            }
        }
        found
    }

    /// `x` of a value that is read. Reading a method lets it escape.
    fn read(&mut self, of: &Set, x: &str) -> Set {
        if self.only_dictionary(of) {
            return just(ANY);
        }
        if !of.more.is_empty() && of.bits & !(NULL | UNDEF) == 0 && !OF_ALL.contains(&x) {
            let mut out = Set::default();
            for class in of.classes().map(Some).collect::<Vec<_>>() {
                let v = self.read(&Set { class, ..Set::default() }, x);
                self.union(&mut out, &v);
            }
            return out;
        }
        if let (Some(c), 0) = (of.class.filter(|c| self.is_shape(*c)), of.bits & !(NULL | UNDEF)) {
            if self.owner(c, x).is_none() && !OF_ALL.contains(&x) {
                return just(UNDEF);
            }
        }
        if let (Some(c), 0) = (of.class, of.bits & !(NULL | UNDEF)) {
            if !self.line(c).iter().any(|k| self.classes[*k].foreign) {
                if let Some(o) = self.owner(c, x) {
                    return self.slots.get(&Slot::Field(o, x.into())).cloned().unwrap_or_default();
                }
                let getters: Vec<u32> = (self.named.get(x).into_iter().flat_map(|n| &n.getters).copied())
                    .filter(|k| self.line(*k).contains(&c) || self.line(c).contains(k))
                    .filter_map(|k| self.classes[k].getters.get(x).copied())
                    .collect();
                if !getters.is_empty() {
                    let mut out = Set::default();
                    if self.tables.contains(&self.classes[c].name) && !self.line(c).iter().any(|k| self.classes[*k].getters.contains_key(x)) {
                        // It can also be in the table.
                        out = just(ANY);
                    }
                    for g in getters {
                        let r = self.result(g);
                        self.union(&mut out, &r);
                    }
                    return out;
                }
            }
        }
        if self.is_typed(of) && matches!(x, "length" | "byteLength" | "byteOffset") {
            return just(NUM);
        }
        if x == "length" && of.class.is_none() && of.fns.is_empty() && of.bits != 0 && of.bits & !(STR | ARR | NULL | UNDEF) == 0 {
            return just(NUM);
        }
        if !self.read_anywhere.contains(x) {
            self.read_anywhere.insert(x.to_string());
            self.changed = true;
            let methods: BTreeSet<u32> = self.methods_named(x).into_iter().collect();
            self.escape(&Set { fns: methods, ..Set::default() });
        }
        for c in of.classes().map(|c| self.one(c)).collect::<Vec<_>>() {
            if let Some(s) = self.slots.get(&Slot::Field(c, x.into())).cloned() {
                self.escape(&s);
            }
        }
        if *of == Set::default() {
            return Set::default();
        }
        // What is read can hold on to it.
        self.escape(of);
        just(ANY)
    }

    fn write(&mut self, of: &Set, x: &str, v: &Set) {
        let v = self.kept(v);
        // What any value is can be a function, too.
        self.in_functions |= (!of.fns.is_empty() || of.bits & ANY != 0) && !super::function_props::OF_ALL.contains(&x);
        if !self.with_functions.is_empty() {
            for one in of.classes().filter(|c| self.is_shape(*c)).map(|c| self.one(c)).collect::<Vec<_>>() {
                if self.grown_with.insert((one, x.to_string())) {
                    let more: Vec<usize> = self.with_functions.iter().filter(|(c, names)| self.one(**c) == one && !names.contains(x)).map(|c| *c.0).collect();
                    self.growing.extend(more);
                }
            }
        }
        if self.only_dictionary(of) {
            return self.escape(&v);
        }
        if let (Some(c), 0, true) = (of.class, of.bits & !(NULL | UNDEF), of.more.is_empty()) {
            if let Some(o) = self.owner(c, x) {
                return self.join(Slot::Field(o, x.into()), &v);
            }
        }
        if *of == Set::default() {
            return;
        }
        let named = self.named.get(x).cloned().unwrap_or_default();
        // Of the literals with functions, elements of lists are what programs go
        // through to mark them.
        if of.bits & ANY != 0 && !self.listed.is_empty() && self.grown_with.insert((usize::MAX, x.to_string())) {
            let more: Vec<usize> = self.listed.iter().filter(|c| !self.with_functions[*c].contains(x)).copied().collect();
            for c in more {
                self.dictionary(c);
                self.growing.insert(c);
            }
        }
        let mut all: BTreeSet<usize> = of.classes().chain(of.lost.iter().copied()).collect();
        if of.bits & ANY != 0 && !OF_ALL.contains(&x) && !named.fields.iter().any(|k| self.classes[*k].fields.contains(x)) && named.setters.is_empty() {
            // No class has it, so any whose instances can be anywhere gets it.
            if self.stored_in.get(x) != Some(&self.loose_classes.len()) {
                self.stored_in.insert(x.to_string(), self.loose_classes.len());
                all.extend(&self.loose_classes);
                self.unowned.insert(x.to_string());
            }
        }
        for c in all {
            if self.is_shape(c) {
                continue;
            }
            let line = self.line(c);
            let known = |k: &usize| {
                let k = &self.classes[*k];
                k.foreign && !(k.of_error && !super::untyped::OF_ERRORS.contains(&x)) || k.fields.contains(x) || k.methods.contains_key(x) || k.getters.contains_key(x) || k.setters.contains_key(x) || self.tables.contains(&k.name)
            };
            let below = named.fields.iter().any(|&k| self.classes[k].fields.contains(x) && self.line(k).contains(&c));
            if !below && !line.iter().any(known) {
                let new = (self.classes[c].name.clone(), x.to_string());
                if !self.onto.contains(&new) {
                    self.onto.push(new);
                }
            }
        }
        self.escape(&v);
        // Those with the name, and the shapes that become dictionaries.
        if !self.stored_anywhere.get(x).is_some_and(|now| self.holds(now, &v)) {
            let mut now = self.stored_anywhere.get(x).cloned().unwrap_or_default();
            self.union(&mut now, &v);
            if self.stored_anywhere.get(x) != Some(&now) {
                self.changed = true;
                self.stored_anywhere.insert(x.to_string(), now);
            }
        }
        let size = (self.loose_classes.len(), self.dictionaries.len());
        if self.plain_shapes.0 != size {
            self.plain_shapes = (size, self.loose_classes.difference(&self.dictionaries).copied().filter(|c| self.is_shape(*c)).collect());
        }
        let mut all: BTreeSet<usize> = self.plain_shapes.1.iter().copied().filter(|c| !self.classes[*c].fields.contains(x)).collect();
        all.extend(of.classes().map(|c| self.one(c)));
        for c in all {
            self.store(c, of, x, &v);
        }
    }

    /// Stores `v` in the `x` of a `c`, if an `of` can be one.
    fn store(&mut self, c: usize, of: &Set, x: &str, v: &Set) {
        if !self.reached(c, of) {
            return;
        }
        if self.is_shape(c) && !self.classes[c].fields.contains(x) {
            self.dictionary(c);
        }
        if self.classes[c].fields.contains(x) {
            if let Some(o) = self.owner(c, x) {
                self.join(Slot::Field(o, x.into()), v);
            }
        }
        if let Some(f) = self.classes[c].setters.get(x).copied() {
            self.pass(f, &[v.clone()], false);
        }
    }

    /// What `read` and `write` do with values of which nothing is known.
    fn read_and_store_anywhere(&mut self) {
        for x in self.read_anywhere.clone() {
            for c in self.named.get(&x).map(|n| n.fields.clone()).unwrap_or_default() {
                if let Some(s) = self.slots.get(&Slot::Field(c, x.clone())).cloned().filter(|_| self.reached(c, &Set::default())) {
                    self.escape(&s);
                }
            }
        }
        for (x, v) in self.stored_anywhere.clone() {
            let named = self.named.get(&x).cloned().unwrap_or_default();
            let all: BTreeSet<usize> = named.fields.into_iter().chain(named.setters).collect();
            for c in all {
                self.store(c, &Set::default(), &x, &v);
            }
        }
    }

    /// Adds `new` to the fields that `all` has, but none that a class has from
    /// another one.
    pub(super) fn add_onto(&self, all: &mut Vec<(String, String)>, new: Vec<(String, String)>) {
        for n in new {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        let known: HashSet<(String, String)> = all.iter().cloned().collect();
        all.retain(|(c, x)| {
            let Some(&c) = self.class_named.get(c) else { return true };
            !self.line(c).into_iter().any(|p| p != c && known.contains(&(self.classes[p].name.clone(), x.clone())))
        });
    }

    /// Whether it is nothing but objects that are dictionaries, or not there.
    fn only_dictionary(&self, of: &Set) -> bool {
        of.bits & !(NULL | UNDEF) == 0 && of.fns.is_empty() && of.class.is_some() && of.classes().all(|c| self.is_dictionary(c))
    }

    /// `of[key]`, where the key is not a number, is read or stored. Gives
    /// whether that is all there is to it.
    fn keyed(&mut self, of: &Set) -> bool {
        for c in of.classes().filter(|c| self.is_shape(*c)).collect::<Vec<_>>() {
            self.dictionary(c);
        }
        self.only_dictionary(of)
    }

    /// `of[key]`, which is called or has a key that is built from strings if
    /// `text`.
    fn named(&mut self, of: &Set, key: &Set, text: bool) {
        let class = of.classes().any(|c| !self.is_shape(c));
        self.by_name |= key.bits & !(NUM | UNDEF) != 0 && (class || text && of.bits & ANY != 0);
    }

    /// Anything can be stored in any field.
    fn write_all(&mut self) {
        self.changed |= !std::mem::replace(&mut self.writes_all, true);
    }

    fn store_in_all(&mut self) {
        for a in self.loose_arrays.clone() {
            self.join(Slot::Element(a), &just(ANY));
        }
        for c in 0..self.classes.len() {
            if self.is_shape(c) {
                if self.reached(c, &Set::default()) {
                    self.dictionary(c);
                }
                continue;
            }
            // `o["#x"]` is not `o.#x`.
            let shape = self.classes[c].name.starts_with(SHAPE);
            for x in self.classes[c].fields.iter().filter(|x| shape || !x.starts_with('#')).cloned().collect::<Vec<_>>() {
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

    /// Any method of any class can be called.
    fn call_all(&mut self) {
        if !std::mem::replace(&mut self.all_called, true) {
            let all = self.classes.iter().flat_map(|c| c.methods.values()).copied().collect();
            self.escape(&Set { fns: all, ..Set::default() });
        }
    }

    fn method_call(&mut self, m: &ast::MemberExpr, c: &[ast::ExprOrSpread]) -> Set {
        if let ast::MemberProp::Computed(k) = &m.prop {
            let of = self.eval(&m.obj);
            let key = self.eval(&k.expr);
            self.named(&of, &key, true);
            if key.bits & !(NUM | UNDEF) != 0 {
                self.on_values = true;
                // The method can store the arguments in an array.
                self.escape(&of);
                for a in c {
                    let v = if a.spread.is_some() { just(ANY) } else { self.eval(&a.expr) };
                    self.put(&of, &v);
                }
            }
            if of.class.is_some() || of.bits & ANY != 0 {
                self.call_all();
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
                if let ("Object", "freeze" | "seal" | "preventExtensions", [x]) = (&*i.sym, name, c) {
                    if x.spread.is_none() {
                        // Gives what it takes, and keeps nothing.
                        return args.0[0].clone();
                    }
                }
                if let ("Object", "create", [x]) = (&*i.sym, name, c) {
                    // An instance, without its constructor.
                    if let ast::Expr::Member(m) = bare(&x.expr) {
                        let of = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype").then(|| self.class_of(&m.obj)).flatten();
                        if of.is_some() {
                            return Set { class: of, ..Set::default() };
                        }
                    }
                }
                if let ("Object", "isFrozen" | "isSealed" | "isExtensible") = (&*i.sym, name) {
                    return just(BOOL);
                }
                self.give(&i.sym, name, c);
                if &*i.sym == "console" {
                    // Prints them, and keeps none.
                    return just(UNDEF);
                }
                args.0.iter().for_each(|a| self.escape(a));
                if let ("Reflect", "set" | "deleteProperty" | "defineProperty", Some(to)) = (&*i.sym, name, args.0.first()) {
                    self.keyed(to);
                    self.write_all();
                    return just(BOOL);
                }
                if let ("Object", "assign" | "defineProperty" | "defineProperties", Some(to)) = (&*i.sym, name, args.0.first()) {
                    // A function can be among those of any type.
                    self.in_functions |= !to.fns.is_empty() || name == "assign" && to.bits & ANY != 0;
                    if name == "assign" {
                        self.named_from_outside(to);
                    }
                    if self.keyed(to) {
                        return to.clone();
                    }
                }
                if let (Some(of), "from" | "of" | "alloc" | "allocUnsafe" | "concat") = (self.typed_class(&m.obj), name) {
                    return of;
                }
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
                "splice" | "toSpliced" => 2,
                "with" => 1,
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
        if self.is_typed(&of) {
            return match name {
                "slice" | "subarray" | "map" | "filter" | "fill" | "reverse" | "sort" | "copyWithin" | "toSorted" | "toReversed" | "with" => Set { bits: 0, ..of },
                "indexOf" | "lastIndexOf" | "findIndex" => just(NUM),
                "join" | "toString" => just(STR),
                "includes" | "some" | "every" => just(BOOL),
                _ => just(ANY),
            };
        }
        if of.class.is_some_and(|c| self.is_shape(c)) && of.bits & !(NULL | UNDEF) == 0 {
            // Functions that are stored there are called by anyone.
            return just(ANY);
        }
        if of.class.is_some() || of.bits & ANY != 0 {
            for f in self.methods_named(name) {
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
            "reduce" | "reduceRight" if matches!(sets.len(), 1 | 2) => {
                // What the function gives comes back in.
                let mut acc = sets.get(1).cloned().unwrap_or_else(|| element.clone());
                for f in sets[0].fns.clone() {
                    let r = self.result(f);
                    self.union(&mut acc, &r);
                }
                let r = calls(self, &[acc.clone(), element, just(NUM), of.clone()])?;
                self.union(&mut acc, &r);
                acc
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
            ast::Expr::Ident(i) if &*i.sym == "__onLike" => {
                let of = self.eval(&c[1].expr);
                if of.only_arrays() {
                    let ast::Expr::Lit(ast::Lit::Str(method)) = &*c[0].expr else { return just(ANY) };
                    let on = on_like(&method.value.to_string_lossy(), &ast::CallExpr { args: c.to_vec(), ..Default::default() });
                    return self.call(&on.callee, &on.args);
                }
                let args = self.arguments(c);
                args.0.iter().for_each(|a| self.escape(a));
                self.keyed(&of);
                self.write_all();
                return just(ANY);
            }
            ast::Expr::Ident(i) if self.lookup(&i.sym).is_none() => {
                let args = self.arguments(c);
                self.give(&i.sym, "", c);
                // `f.prototype = p` of what a variable holds.
                self.in_functions |= &*i.sym == "__giveProtoTo";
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

    /// What `-` and the like give: numbers, unless a side can be a BigInt.
    fn number(&self, l: &Set, r: &Set) -> Set {
        just(if self.bigints && (l.bits | r.bits) & ANY != 0 { ANY } else { NUM })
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
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::SuperProp(s)) => {
                let parent = self.this.last().copied().flatten().and_then(|k| self.parent(k));
                if let (ast::SuperProp::Ident(p), Some(k)) = (&s.prop, parent) {
                    if let Some(f) = self.line(k).iter().find_map(|k| self.classes[*k].setters.get(&*p.sym)).copied() {
                        self.pass(f, &[v.clone()], false);
                    }
                }
            }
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
                if let Some(x) = shape_key(&k.expr).filter(|_| of.class.is_some_and(|c| self.is_shape(c))) {
                    return self.write(&of, &x, v);
                }
                let key = self.eval(&k.expr);
                self.in_functions |= !of.fns.is_empty() || of.bits & ANY != 0 && !key.only_numbers();
                if self.keyed(&of) {
                    return self.escape(v);
                }
                let number = key.class.is_none() && key.fns.is_empty() && key.bits & !(NUM | UNDEF) == 0;
                self.put(&of, &if number { v.clone() } else { just(ANY) });
                if !of.only_arrays() {
                    self.escape(v);
                }
                if number && self.is_typed(&of) {
                    return;
                }
                // A name that is computed can be any field's.
                if (of.class.is_some() || of.bits & ANY != 0) && (key.bits & !NUM != 0 || key.class.is_some()) {
                    self.write_all();
                    self.named_from_outside(&of);
                }
            }
        }
    }

    /// Any name can be stored in the instances that `of` holds.
    fn named_from_outside(&mut self, of: &Set) {
        for c in of.classes().filter(|c| !self.is_shape(*c) && !self.typed.values().any(|t| t == c)).chain(of.lost.iter().copied()).collect::<Vec<_>>() {
            let name = &self.classes[c].name;
            if !self.tables.contains(name) {
                self.stored_by_name.insert(name.clone());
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
                let v = from.map_or(just(UNDEF), |e| self.eval(e));
                self.bind(p, &v);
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
            ast::Expr::Object(o) if self.shape_at.contains_key(&o.span.lo.0) => {
                let c = self.shape_at[&o.span.lo.0];
                if o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Spread(_))) && own_keys(o).is_some() {
                    return self.spread(c, o);
                }
                let known = o.props.len() == self.classes[c].fields.len();
                if !known {
                    o.visit_children_with(self);
                }
                for p in o.props.iter().filter(|_| known) {
                    let ast::PropOrSpread::Prop(p) = p else { continue };
                    let (x, v) = match &**p {
                        ast::Prop::Shorthand(i) => (i.sym.to_string(), self.eval(&ast::Expr::Ident(i.clone()))),
                        ast::Prop::KeyValue(kv) => (super::objects::prop_name(&kv.key).unwrap_or_default(), self.eval(&kv.value)),
                        _ => continue,
                    };
                    let v = self.kept(&v);
                    let one = self.one(c);
                    self.join(Slot::Field(one, x), &v);
                }
                Set { class: Some(self.one(c)), ..Set::default() }
            }
            ast::Expr::Unary(u) => {
                let v = self.eval(&u.arg);
                if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, bare(&u.arg)) {
                    self.store_member(m, &just(UNDEF));
                    let of = self.eval_object(&m.obj);
                    for c in 0..self.classes.len() {
                        if self.is_shape(c) && self.reached(c, &of) && (of.class.is_some() || of.bits & ANY != 0) {
                            self.dictionary(c);
                        }
                    }
                }
                match u.op {
                    ast::UnaryOp::Minus | ast::UnaryOp::Tilde => self.number(&v, &v),
                    ast::UnaryOp::Plus => just(NUM),
                    ast::UnaryOp::Bang | ast::UnaryOp::Delete => just(BOOL),
                    ast::UnaryOp::TypeOf => just(STR),
                    ast::UnaryOp::Void => {
                        self.escape(&v);
                        just(UNDEF)
                    }
                }
            }
            ast::Expr::Update(u) => {
                let old = if self.bigints { self.eval(&u.arg) } else { Set::default() };
                let new = self.number(&old, &old);
                match bare(&u.arg) {
                    ast::Expr::Ident(i) => self.store_name(i, &new),
                    ast::Expr::Member(m) => self.store_member(m, &new),
                    e => drop(self.eval(e)),
                }
                new
            }
            ast::Expr::Bin(b) => {
                let class = b.op == B::InstanceOf && self.class_of(&b.right).is_some();
                let l = self.eval(&b.left);
                let r = if class { Set::default() } else { self.eval(&b.right) };
                match b.op {
                    B::Add => self.plus(&l, &r),
                    B::Sub | B::Mul | B::Div | B::Mod | B::Exp | B::BitAnd | B::BitOr | B::BitXor | B::LShift | B::RShift | B::ZeroFillRShift => self.number(&l, &r),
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
            ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == super::method_objects::BOUND)) => {
                let v = self.eval(&c.args[0].expr);
                self.escape(&v);
                just(ANY)
            }
            ast::Expr::Call(c) => {
                let v = self.call(&c.callee, &c.args);
                if let Some(at) = texts_at(c).filter(|_| v.bits & ANY != 0) {
                    // Anyone may store something else in it.
                    let made = self.made(at, &just(STR));
                    self.escape(&made);
                }
                v
            }
            ast::Expr::New(n) => {
                let class = self.class_of(&n.callee);
                let array = matches!(bare(&n.callee), ast::Expr::Ident(i) if &*i.sym == "Array" && self.lookup("Array").is_none());
                if class.is_none() {
                    self.eval(&n.callee);
                    if let ast::Expr::Ident(i) = bare(&n.callee) {
                        if self.lookup(&i.sym).is_none() {
                            self.give(&i.sym, "", n.args.as_deref().unwrap_or(&[]));
                        }
                    }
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
                if matches!(bare(&n.callee), ast::Expr::Ident(i) if &*i.sym == "Proxy") {
                    // The traps use keys that are not known.
                    if let Some(target) = args.0.first() {
                        self.keyed(target);
                    }
                }
                args.0.iter().for_each(|a| self.escape(a));
                self.typed_class(&n.callee).unwrap_or(just(ANY))
            }
            ast::Expr::Member(m) => self.member(m),
            ast::Expr::OptChain(o) => {
                let mut out = match &*o.base {
                    ast::OptChainBase::Member(m) => self.member(m),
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

    fn member(&mut self, m: &ast::MemberExpr) -> Set {
        if let (Some(c), ast::MemberProp::Ident(p)) = (self.class_of(&m.obj), &m.prop) {
            let f = self.line(c).iter().find_map(|k| self.classes[*k].statics.get(&*p.sym)).copied();
            self.escape(&Set { fns: f.into_iter().collect(), ..Set::default() });
            return just(ANY);
        }
        let of = self.eval(&m.obj);
        if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor") {
            if !std::mem::replace(&mut self.all_made, true) {
                (0..self.classes.len()).for_each(|c| self.class_value(c));
            }
            return just(ANY);
        }
        match &m.prop {
            ast::MemberProp::Ident(p) => self.read(&of, &p.sym),
            ast::MemberProp::PrivateName(p) => self.read(&of, &format!("#{}", p.name)),
            ast::MemberProp::Computed(k) => {
                if let Some(x) = shape_key(&k.expr).filter(|_| of.class.is_some_and(|c| self.is_shape(c))) {
                    return self.read(&of, &x);
                }
                let key = self.eval(&k.expr);
                let number = key.class.is_none() && key.fns.is_empty() && key.bits & !(NUM | UNDEF) == 0;
                if number && of.class.is_none() && of.fns.is_empty() && of.bits & STR != 0 && of.bits & !(STR | NULL | UNDEF) == 0 {
                    return just(STR | UNDEF);
                }
                if self.keyed(&of) {
                    return just(ANY);
                }
                if of == Set::default() {
                    // Not known yet.
                    return of;
                }
                if of.only_arrays() && number {
                    return self.element(&of);
                }
                if self.is_typed(&of) && number {
                    let big = of.class.is_some_and(|c| super::big_typed::NAMES.contains(&&*self.classes[c].name));
                    return just(if big { ANY } else { NUM | UNDEF });
                }
                self.escape(&of);
                self.named(&of, &key, text(&k.expr));
                if key.bits & !NUM != 0 && (of.class.is_some() || of.bits & ANY != 0) {
                    self.call_all();
                }
                just(ANY)
            }
        }
    }

    /// `{ ...a, x: 1 }`, an object of shape `c`: it has a type if what is
    /// spread has a shape.
    fn spread(&mut self, c: usize, o: &ast::ObjectLit) -> Set {
        let mut fields: Vec<(String, Set)> = Vec::new();
        let (mut known, mut shapes) = (true, true);
        let mut add = |x: String, v: Set| match fields.iter_mut().find(|f| f.0 == x) {
            Some(f) => f.1 = v,
            None => fields.push((x, v)),
        };
        for p in &o.props {
            match p {
                ast::PropOrSpread::Spread(s) => {
                    let v = self.eval(&s.expr);
                    if v == Set::default() {
                        known = false;
                    } else if let Some(of) = v.class.filter(|c| self.fields_of(&v).is_some() && self.is_shape(*c)) {
                        let of = self.one(of);
                        for x in self.classes[of].keys.clone().into_iter().flatten() {
                            let v = self.slots.get(&Slot::Field(of, x.clone())).cloned().unwrap_or_default();
                            add(x, v);
                        }
                    } else {
                        shapes = false;
                        self.escape(&v);
                    }
                }
                ast::PropOrSpread::Prop(p) => {
                    let (Some(x), v) = (own_key(p), self.prop_value(p)) else { continue };
                    let v = self.kept(&v);
                    add(x, v);
                }
            }
        }
        let keys: Vec<String> = fields.iter().map(|f| f.0.clone()).collect();
        if shapes && known && self.undecided.remove(&c) {
            self.changed = true;
            keys.iter().for_each(|x| self.has_field(c, x));
            self.classes[c].fields = keys.iter().cloned().collect();
            self.classes[c].keys = Some(keys.clone());
        }
        if !shapes || (known && self.classes[c].keys.as_ref() != Some(&keys)) || keys.len() > 64 {
            self.undecided.remove(&c);
            self.dictionary(c);
        }
        if self.undecided.contains(&c) {
            return Set::default();
        }
        let one = self.one(c);
        if self.is_dictionary(one) {
            fields.iter().for_each(|f| self.escape(&f.1));
        } else {
            fields.into_iter().for_each(|(x, v)| self.join(Slot::Field(one, x), &v));
        }
        Set { class: Some(one), ..Set::default() }
    }

    fn prop_value(&mut self, p: &ast::Prop) -> Set {
        match p {
            ast::Prop::Shorthand(i) => self.eval(&ast::Expr::Ident(i.clone())),
            ast::Prop::KeyValue(kv) => self.eval(&kv.value),
            p => {
                p.visit_with(self);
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
            _ => {
                let old = match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if self.bigints => self.eval(&ast::Expr::Ident(i.id.clone())),
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if self.bigints => self.eval(&ast::Expr::Member(m.clone())),
                    _ => Set::default(),
                };
                self.number(&old, &r)
            }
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
        if !v.only_arrays() {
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
                        p => self.bind(p, each),
                    }
                }
            }
            ast::ForHead::Pat(p) => self.bind(p, each),
            ast::ForHead::UsingDecl(u) => u.decls.iter().for_each(|d| {
                self.declare_pattern(&d.name, false);
                self.bind_any(&d.name);
            }),
        }
    }
}

/// `__onLike("push", x, a)` as `x.push(a)`.
pub(super) fn on_like(method: &str, c: &ast::CallExpr) -> ast::CallExpr {
    let prop = ast::MemberProp::Ident(ast::IdentName::new(method.into(), c.span));
    let callee = ast::Expr::Member(ast::MemberExpr { span: c.span, obj: c.args[1].expr.clone(), prop });
    ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(callee)), args: c.args[2..].to_vec(), ..Default::default() }
}

fn bare(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => bare(&p.expr),
        e => e,
    }
}

/// Where the object literals in an argument start.
struct Literals(Vec<u32>);

impl Literals {
    fn expr(&mut self, e: &ast::Expr) {
        match bare(e) {
            ast::Expr::Object(o) => {
                self.0.push(o.span.lo.0);
                for p in &o.props {
                    if let ast::PropOrSpread::Prop(p) = p {
                        if let ast::Prop::KeyValue(kv) = &**p {
                            self.expr(&kv.value);
                        }
                    }
                }
            }
            ast::Expr::Array(a) => a.elems.iter().flatten().for_each(|e| self.expr(&e.expr)),
            _ => {}
        }
    }
}

/// The name in `x["name"]`.
fn shape_key(e: &ast::Expr) -> Option<String> {
    let ast::Expr::Lit(ast::Lit::Str(s)) = bare(e) else { return None };
    Some(s.value.to_string_lossy().into_owned())
}

/// Whether `e` puts strings together.
fn text(e: &ast::Expr) -> bool {
    match bare(e) {
        ast::Expr::Tpl(_) | ast::Expr::Lit(ast::Lit::Str(_)) => true,
        ast::Expr::Bin(b) => b.op == ast::BinaryOp::Add && (text(&b.left) || text(&b.right)),
        _ => false,
    }
}

/// Whether the language looks for property `x`, which is `p`, itself.
fn special(x: &str, p: &ast::Prop) -> bool {
    let calls = matches!(p, ast::Prop::KeyValue(kv) if matches!(bare(&kv.value), ast::Expr::Arrow(_)));
    OF_ALL.contains(&x) || x == "toJSON" || (calls && matches!(x, "then" | "next" | "return" | "throw"))
}

/// Whether an object literal has no methods, no functions with a `this`, and
/// nothing that the language calls.
fn only_values(o: &ast::ObjectLit) -> bool {
    o.props.iter().all(|p| match p {
        ast::PropOrSpread::Spread(_) => true,
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::Shorthand(_) => true,
            ast::Prop::KeyValue(kv) => {
                let symbol = matches!(&kv.key, ast::PropName::Computed(c) if matches!(&*c.expr, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "Symbol")));
                !symbol && !member_name(&kv.key).is_some_and(|x| special(&x, p)) && !matches!(bare(&kv.value), ast::Expr::Fn(_))
            }
            _ => false,
        },
    })
}

/// The names in an object literal that has functions with a `this`, but no
/// accessors, no symbols and nothing that the language calls.
fn with_functions(o: &ast::ObjectLit) -> Option<HashSet<String>> {
    o.props.iter().map(|p| {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let x = match &**p {
            ast::Prop::Shorthand(i) => i.sym.to_string(),
            ast::Prop::KeyValue(kv) => super::objects::prop_name(&kv.key)?,
            ast::Prop::Method(m) => super::objects::prop_name(&m.key)?,
            _ => return None,
        };
        let called = OF_ALL.contains(&&*x) || matches!(&*x, "toJSON" | "then" | "next" | "return" | "throw");
        (!called).then_some(x)
    }).collect()
}

/// The name of a property whose object can have a type.
fn own_key(p: &ast::Prop) -> Option<String> {
    let x = match p {
        ast::Prop::Shorthand(i) => i.sym.to_string(),
        ast::Prop::KeyValue(kv) if !matches!(bare(&kv.value), ast::Expr::Fn(_)) => super::objects::prop_name(&kv.key)?,
        _ => return None,
    };
    // Numbers come first.
    (x != "length" && !special(&x, p) && !x.starts_with(|c: char| c.is_ascii_digit())).then_some(x)
}

/// The properties that are written in an object literal whose objects can
/// have a type; those of others are kept in a dictionary.
fn own_keys(o: &ast::ObjectLit) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { continue };
        let x = own_key(p)?;
        if keys.contains(&x) {
            return None;
        }
        keys.push(x);
    }
    (keys.len() <= 64).then_some(keys)
}

/// Whether there is a `break`, whatever it ends.
struct Breaks(bool);

impl Visit for Breaks {
    fn visit_break_stmt(&mut self, _: &ast::BreakStmt) {
        self.0 = true;
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Whether nothing runs after `s`.
fn leaves(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Return(_) | ast::Stmt::Throw(_) => true,
        ast::Stmt::Block(b) => b.stmts.last().is_some_and(leaves),
        ast::Stmt::If(i) => leaves(&i.cons) && i.alt.as_deref().is_some_and(leaves),
        ast::Stmt::Switch(s) => {
            let mut breaks = Breaks(false);
            s.cases.visit_with(&mut breaks);
            !breaks.0 && s.cases.iter().any(|c| c.test.is_none()) && s.cases.last().is_some_and(|c| c.cons.last().is_some_and(leaves))
        }
        ast::Stmt::Try(t) => {
            let ends = |b: &ast::BlockStmt| b.stmts.last().is_some_and(leaves);
            t.finalizer.as_ref().is_some_and(ends) || (ends(&t.block) && t.handler.as_ref().is_none_or(|h| ends(&h.body)))
        }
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

/// The patterns of `var` in a function, but not in functions inside, and
/// whether each is in a statement that may not run, or used before it.
#[derive(Default)]
pub(super) struct Vars {
    pub(super) found: Vec<(ast::Pat, bool)>,
    depth: usize,
    used: Mentions,
    /// The names in functions so far. A call may run them.
    inside: HashSet<String>,
    /// Which of these a loop declares, `for (var i = 0; ...)`, and the names in
    /// the functions that are declared outside of loops: these see it, too.
    heads: Vec<usize>,
    declared: HashSet<String>,
    loops: usize,
}

impl Vars {
    pub(super) fn finish(&mut self) {
        for &i in &self.heads {
            let mut names = Names::default();
            self.found[i].0.visit_with(&mut names);
            self.found[i].1 |= names.0.iter().any(|n| self.declared.contains(&*n.sym));
        }
    }
}

/// The names in functions, and whether anything is called outside of them.
#[derive(Default)]
struct Inside {
    names: HashSet<String>,
    calls: bool,
    depth: usize,
}

impl Inside {
    fn within(&mut self, n: &impl VisitWith<Self>) {
        self.depth += 1;
        n.visit_children_with(self);
        self.depth -= 1;
    }
}

impl Visit for Inside {
    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.depth > 0 && !self.names.contains(&*i.sym) {
            self.names.insert(i.sym.to_string());
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.within(f);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.within(f);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.within(c);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.calls |= self.depth == 0;
        c.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.calls |= self.depth == 0;
        n.visit_children_with(self);
    }
    fn visit_tagged_tpl(&mut self, t: &ast::TaggedTpl) {
        self.calls |= self.depth == 0;
        t.visit_children_with(self);
    }
}

/// The names in expressions, but not in functions inside.
#[derive(Default)]
struct Mentions(HashSet<String>);

impl Visit for Mentions {
    fn visit_ident(&mut self, i: &ast::Ident) {
        if !self.0.contains(&*i.sym) {
            self.0.insert(i.sym.to_string());
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            d.init.visit_with(self);
            if v.kind == ast::VarDeclKind::Var {
                let mut names = Names::default();
                d.name.visit_with(&mut names);
                let used = names.0.iter().any(|i| self.used.0.contains(&*i.sym));
                self.found.push((d.name.clone(), self.depth > 1 || used));
            }
        }
    }
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        self.depth += 1;
        s.visit_children_with(self);
        self.depth -= 1;
    }
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        let from = self.found.len();
        f.init.visit_with(self);
        self.heads.extend(from..self.found.len());
        self.loops += 1;
        f.test.visit_with(self);
        f.update.visit_with(self);
        f.body.visit_with(self);
        self.loops -= 1;
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        let mut inside = Inside::default();
        inside.within(&*f.function);
        if self.loops == 0 {
            self.declared.extend(inside.names.iter().cloned());
        }
        self.inside.extend(inside.names);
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
    fn visit_expr(&mut self, e: &ast::Expr) {
        e.visit_with(&mut self.used);
        let mut inside = Inside::default();
        e.visit_with(&mut inside);
        self.inside.extend(inside.names);
        if inside.calls {
            self.used.0.extend(self.inside.drain());
        }
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let mut inside = Inside::default();
        inside.within(f);
        self.inside.extend(inside.names);
    }
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Finds the classes, with their members.
struct Collect<'a>(&'a mut Infer);

impl Collect<'_> {
    fn element(&mut self, e: &ast::Expr) {
        if let ast::Expr::Object(o) = bare(e) {
            let id = self.0.shape_at.get(&o.span.lo.0).copied();
            self.0.listed.extend(id.filter(|id| self.0.with_functions.contains_key(id)));
        }
    }
}

impl Visit for Collect<'_> {
    fn visit_array_lit(&mut self, a: &ast::ArrayLit) {
        a.visit_children_with(self);
        a.elems.iter().flatten().for_each(|e| self.element(&e.expr));
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        let push = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "push" | "unshift"))));
        // So can prototypes that `open_functions.rs` gives.
        if push || matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__giveProto")) {
            c.args.iter().for_each(|a| self.element(&a.expr));
        }
    }
    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        o.visit_children_with(self);
        let (i, at) = (&mut *self.0, o.span.lo.0);
        let id = i.classes.len();
        let mut keys = own_keys(o);
        if keys.is_none() {
            i.dictionaries.insert(id);
        } else if o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Spread(_))) {
            i.undecided.insert(id);
            keys = None;
        }
        if !only_values(o) {
            i.odd.insert(id);
            if let Some(names) = with_functions(o) {
                i.with_functions.insert(id, names);
            }
        }
        let keys = keys.unwrap_or_default();
        i.shape_at.insert(at, id);
        i.classes.push(Class { name: format!("{SHAPE}{at}"), fields: keys.iter().cloned().collect(), keys: Some(keys), ..Class::default() });
    }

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
                        let mut first = First { set: std::mem::take(&mut k.set), clean: true, ended: false };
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
                ast::ClassMember::PrivateMethod(m) if !m.is_static => {
                    m.function.body.iter().for_each(|b| b.visit_with(&mut stored));
                    let to = match m.kind {
                        ast::MethodKind::Method => continue,
                        ast::MethodKind::Getter => &mut k.getters,
                        ast::MethodKind::Setter => &mut k.setters,
                    };
                    to.insert(format!("#{}", m.key.name), m.function.span.lo.0);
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
    /// Whether the constructor may be over.
    ended: bool,
}

impl First {
    fn stmt(&mut self, s: &ast::Stmt) {
        if !self.clean {
            return;
        }
        match s {
            ast::Stmt::Expr(e) => self.expr(&e.expr),
            s => {
                self.check(s);
                self.ended |= super::makers::ends(s);
            }
        }
    }

    fn expr(&mut self, e: &ast::Expr) {
        match bare(e) {
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => {
                self.expr(&a.right);
                match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if self.clean => match (&*m.obj, &m.prop) {
                        (ast::Expr::This(_), ast::MemberProp::Ident(_)) if self.ended => {}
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

/// Where a call is that gives a new array of strings: `s.split(",")`.
pub(super) fn texts_at(c: &ast::CallExpr) -> Option<u32> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(m) = &**f else { return None };
    let ast::MemberProp::Ident(p) = &m.prop else { return None };
    let on_object = matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "Object");
    let fits = match &*p.sym {
        "split" | "match" | "slice" | "filter" => !on_object,
        "map" => matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Ident(i) if &*i.sym == "String")),
        "keys" | "getOwnPropertyNames" => on_object,
        _ => false,
    };
    fits.then(|| map_at(m))
}

/// Where `f` starts, as `Infer` names functions.
pub(super) fn at(f: &impl Spanned) -> u32 {
    f.span().lo.0
}
