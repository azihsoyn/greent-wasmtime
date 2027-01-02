//! Compiles typed TypeScript ahead of time to WebAssembly.
//!
//! This first step covers `number` and `boolean`: top-level functions with
//! annotated parameters and return types, top-level variables, `if`, loops,
//! arithmetic, comparisons and bitwise operators, `console.log` and
//! `performance.now()`. `number` is an f64. Anything else is an error that
//! names the construct, so a program either compiles whole or runs on QuickJS.
//!
//! Classes are WasmGC structs whose first field is the class's index. A
//! method call goes straight to the method when only one class can define it
//! for the receiver's type, and otherwise through a function that picks the
//! method by that index. `T | null` and `T[]` are supported for classes and
//! arrays; using null traps. `T[]` is a WasmGC array, or, if the program uses
//! `push` or `pop` on that type, a struct of a backing array and a length.
//! Reading past the end and popping an empty array trap.
//!
//! A `string` is a UTF-16 rope: `+` copies results of up to 16 code units
//! and otherwise makes a node, flattened in place when its code units are
//! first needed. Strings have `length`, `charCodeAt`, `===` and `+=`; adding
//! only string literals makes one literal at compile time.
//!
//! A function without side effects also gets an integer version, where a
//! `number` that only ever holds integers is an i32. When an integer result
//! would overflow or be -0, the integer version throws, and the caller runs
//! the f64 version from the start instead; without side effects, running it
//! again gives the same answer.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use swc_common::{SourceMap, Span, Spanned, sync::Lrc};
use swc_ecma_ast as ast;

mod array_likes;
mod aliases;
mod units;
mod arms;
mod asked;
mod asked_patterns;
mod certain;
mod assigns;
mod auto_or;
mod base;
mod bases;
mod big_kernels;
mod bigint;
mod bits;
mod bundles;
mod browser;
mod by_name;
mod around_types;
mod call_forms;
mod constants;
mod constructor_types;
mod captures;
mod reflect;
mod class_values;
mod classes;
mod closed;
mod closures;
mod commonjs;
mod compared;
mod compiled;
mod counters;
mod cycles;
mod ctors;
mod described;
mod desugar;
mod error_classes;
mod exports;
mod factories;
mod accessors;
mod keys;
mod kept_classes;
mod kinds;
mod known;
mod last_uses;
mod late_accessors;
mod emitters;
mod empties;
mod lazy;
mod lenient;
mod makers;
mod packages;
mod error_fields;
mod exceptions;
mod field_types;
mod frozen_classes;
mod filled;
mod file_arguments;
mod file_returns;
mod flow;
mod fresh_lists;
mod function_props;
mod generic_members;
mod generic_props;
mod generics;
mod global_this;
mod node_forms;
mod rest_overrides;
mod global_classes;
mod given_prototypes;
mod globals;
mod grown;
mod grown_literals;
mod grown_results;
mod own_iterators;
mod wrappers;
mod own_methods;
mod pairs;
mod peeks;
mod guards;
mod heirs;
mod builtin_protos;
mod early;
mod fixed_stores;
mod shown;
mod tdz;
mod inherited;
mod create_require;
mod held;
mod hoist;
mod library;
mod lists;
mod made_lists;
mod merged;
mod method_objects;
mod method_slots;
mod mixins;
mod long_lists;
mod modules;
mod more_given;
mod named_literals;
mod names;
mod namespaces;
mod again;
mod given_back;
mod named_makers;
mod natives;
mod peg;
mod given;
mod env_classes;
mod extras;
mod assigned_values;
mod given_globals;
mod idle;
mod optional_binds;
mod given_args;
mod overrides;
mod same_methods;
mod sources;
mod same_types;
mod js_statics;
mod made_statics;
mod nested;
mod nested_any;
mod never_fields;
mod narrow;
mod numstr;
mod objects;
mod applied;
mod apply_lists;
mod arguments;
mod decided;
mod growing;
mod quoted;
mod reach;
mod read_only;
mod overloads;
mod patched;
mod private;
mod declared_classes;
mod published;
mod quick;
mod queries;
mod patterns;
mod pow10;
mod records;
mod resume;
mod primitives;
mod promises;
mod proto_values;
mod proto_helpers;
mod protos;
mod prototypes;
mod retyped;
mod returns;
mod setters;
mod static_this;
mod static_values;
mod spread_this;
mod strings;
mod slots;
mod added_files;
mod symbols;
mod system;
mod reads;
mod type_maps;
mod takes;
mod threads;
mod templates;
mod this;
mod this_args;
mod begun;
mod big_typed;
mod twice;
mod typed;
mod typed_proxies;
mod uncurried;
mod undeclared;
mod usings;
mod defaults;
mod deletes;
mod dynamic;
mod dynamic_imports;
mod unicode;
mod unions;
mod import_meta;
mod import_types;
mod infer;
mod init_calls;
mod int_uses;
mod js_enums;
mod json;
mod set_protos;
mod instances;
mod instantiated;
mod intl;
mod opt;
mod phantom;
mod linked;
mod own_name;
mod own_statics;
mod replaced_statics;
mod generator_methods;
mod requires;
mod gaps;
mod one_name;
mod open_functions;
mod own_names;
mod error_options;
mod known_keys;
mod taken_out;
mod untyped;
mod untyped_params;
mod values;
mod views;

use classes::Place;
use generics::TyKey;
pub use modules::Load;
use strings::{Counter, LoopReads};

/// Before the name of a constant in `Spec::guesses` that holds a group of a
/// match.
const GROUP: &str = "%group ";
const RUNTIME: &str = include_str!("runtime.wat");
/// Where string literals start in memory (after the runtime's own data).
const STRING_BASE: u32 = 8224;
/// The runtime's memory is one page; strings must fit in it.
const STRING_LIMIT: u32 = 65536;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    /// A `number` known to hold an integer, as an i32; only in integer versions.
    Int,
    Num,
    /// A number or `undefined`, as an f64 (`opt.rs`).
    Opt,
    Bool,
    Void,
    /// The type of `null`, which every class and array type takes.
    Null,
    /// The type of `undefined` (`values.rs`).
    Undef,
    /// An instance of a class (an index into `Compiler::classes`), or null.
    Obj(usize),
    /// An array (an index into `Compiler::arrays`, its element type), or null.
    Arr(usize),
    /// A string (`strings.rs`); never null.
    Str,
    /// A function (an index into `Compiler::fn_types`, its signature;
    /// `closures.rs`).
    Fn(usize),
    /// A union of two or more of the above (an index into
    /// `Compiler::unions`, its members; `unions.rs`).
    Union(usize),
    /// In `unknown`: any object, array or function (`views.rs`).
    Any,
    /// A string literal (an index into `Compiler::texts`): only what a type
    /// parameter `K extends keyof T` stands for, which `ty` gives as `Str`.
    Lit(usize),
}

impl Ty {
    fn numeric(self) -> bool {
        matches!(self, Ty::Int | Ty::Num)
    }

    fn is_ref(self) -> bool {
        matches!(self, Ty::Null | Ty::Undef | Ty::Obj(_) | Ty::Arr(_) | Ty::Str | Ty::Fn(_) | Ty::Union(_) | Ty::Any)
    }
}

/// A class: a WasmGC struct whose first field is the class's index, for
/// calls of methods that subclasses override.
struct Class<'m> {
    /// In the WebAssembly text. An instance of a generic class has a number
    /// in it (`Box__c0`).
    name: String,
    /// As TypeScript writes it: `Box<number>`.
    shown: String,
    /// The generic class and the type arguments this is an instance of, and
    /// what its type parameters stand for (`generics.rs`).
    generic: Option<(String, Vec<Ty>)>,
    env: HashMap<String, Ty>,
    decl: &'m ast::Class,
    /// An object type (`objects.rs`): `decl` is then empty, and there are no
    /// methods.
    object: Option<objects::Object<'m>>,
    /// Fields whose types are made of literals, and those.
    literals: HashMap<String, Vec<String>>,
    /// Fields of types such as `number | "auto"`, and the strings (`auto_or.rs`).
    strings: HashMap<String, Vec<String>>,
    /// The types of fields that a parent has with a wider one, as in `s?: T`
    /// there and `s: T` here.
    narrower: HashMap<String, Ty>,
    parent: Option<usize>,
    /// Inherited fields first; field `i` is struct field `i + 1`.
    fields: Vec<(String, Ty)>,
    /// Inherited too: a method's signature and the class that defines it.
    methods: HashMap<String, (Sig, usize)>,
    /// Methods with type parameters: the class that first declares each, and
    /// the one that defines it here. Their instances are in `methods`.
    generic_methods: HashMap<String, (usize, usize)>,
    /// The constructor's parameters (inherited when there is no constructor).
    ctor: Vec<Ty>,
    ctor_rest: bool,
}

#[derive(Clone, PartialEq)]
struct Sig {
    params: Vec<Ty>,
    ret: Ty,
    /// Whether the last parameter, an array, takes the rest of the arguments.
    rest: bool,
    /// Whether `ret` is not known yet: the source does not give it
    /// (`returns.rs`).
    infer: bool,
    /// Whether the first parameter is `this`: `(this: T, x: X) => R`.
    this: bool,
    /// `T` of `(x: unknown) => x is T`, if the program asks for it with
    /// `infer` (`Guards::asked`).
    tells: Option<Ty>,
}

/// The WebAssembly text for `source`. What it imports is read from files
/// next to `filename`.
pub fn compile_to_wat(filename: &str, source: &str) -> Result<String, String> {
    compile_to_wat_with(filename, source, &|path| std::fs::read_to_string(path).ok())
}

/// As `compile_to_wat`, with `load` reading what it imports.
pub fn compile_to_wat_with(filename: &str, source: &str, load: Load) -> Result<String, String> {
    by_name::without_methods(false);
    STOPS.take();
    let e = match compile_in_turn(filename, source, load) {
        // Not every method can be a value yet: without the look-up of methods
        // by names that are only known as the program runs.
        Err(e) if by_name::without_methods(true) => e,
        out => return out,
    };
    let out = compile_in_turn(filename, source, load);
    by_name::without_methods(false);
    out.map_err(|_| e)
}

/// The ways of compiling, one after the other until one works.
fn compile_in_turn(filename: &str, source: &str, load: Load) -> Result<String, String> {
    let cm: Lrc<SourceMap> = Default::default();
    cycles::everywhere(false);
    let joined = modules::join(&cm, filename, source.into(), load)?;
    let doubts = Cell::new(false);
    let (any, recursive) = (Cell::new(false), cycles::everywhere(false));
    let e = match compile_module(&cm, &joined.module, &joined.needs, (0, &any, &doubts)) {
        // It compiles, but a `Box<number>` would trap where a `Box<unknown>`
        // is taken from an `any`.
        Ok(out) if doubts.get() => Ok(out),
        Ok(out) => return Ok(out),
        Err(e) => Err(joined.own_names(e)),
    };
    let any_or_recursive = any.get() || recursive;
    // Types that TypeScript takes as one can differ here. The second time some
    // of them are `any` (`or_any`) and `unknown` (`cycles.rs`).
    cycles::everywhere(true);
    let joined = modules::join(&cm, filename, source.into(), load);
    cycles::everywhere(false);
    let Ok(joined) = joined else { return e };
    let again = |how: u8| compile_module(&cm, &joined.module, &joined.needs, (how, &any, &doubts));
    // The third time also the arrays that are made of a `Json` (`array`), and
    // the last time a generic class is one class, whatever it is of (`erased`).
    if e.is_ok() {
        return again(generics::ERASED).or(e);
    }
    let first = if any_or_recursive { again(1) } else { Err(String::new()) };
    if first.is_ok() && doubts.get() {
        return again(generics::ERASED).or(first);
    }
    first.or_else(|_| if recursive { again(2) } else { Err(String::new()) }).or_else(|_| again(generics::ERASED)).or(e)
}

fn compile_module(cm: &SourceMap, module: &ast::Module, needs: &modules::Needs, any_classes: (u8, &Cell<bool>, &Cell<bool>)) -> R<String> {
    let at = |span: Span| modules::position(cm, span);
    // Compile until the guesses about integers and side effects hold; they
    // only ever narrow, so this ends.
    let mut spec = Spec::default();
    let mut relearn = false;
    let mut stopping = 0;
    let no_class = ast::Class::default();
    let mut nowhere = undeclared::names(module);
    nowhere.extend(needs.undeclared.iter().cloned());
    let null_names = begun::nulls(module);
    let keys = keys::of(module);
    let members = generic_members::functions(module);
    let guards = std::rc::Rc::new(guards::Guards::of(module));
    let stored_names = aliases::stored(module, &|s| at(s).starts_with("library.ts:"));
    let named_functions = read_only::functions(module, &|s| at(s).starts_with("library.ts:"));
    // What the program says is the same each time.
    let patterns = std::rc::Rc::new(patterns::Literals::of(module, |s| at(s).starts_with("library.ts:")));
    let steady = std::rc::Rc::new(read_only::steady(module, &|s| at(s).starts_with("library.ts:")));
    let last_casts = std::rc::Rc::new(last_uses::last_casts(module));
    let queried = std::rc::Rc::new(queries::queried(module));
    let empties = std::rc::Rc::new(empties::types(module));
    let stored_fields = std::rc::Rc::new(instances::stored(module, &|s| at(s).starts_with("library.ts:")));
    let assigned_inside = {
        let mut inside = narrow::AssignedInside::default();
        swc_ecma_visit::VisitWith::visit_with(module, &mut inside);
        std::rc::Rc::new(inside.vars)
    };
    loop {
        any_classes.2.set(false);
        let mut c = Compiler {
            at: &at,
            fns: HashMap::new(),
            globals: HashMap::new(),
            strings: Vec::new(),
            spec: spec.clone(),
            classes: Vec::new(),
            class_ids: HashMap::new(),
            bare: BTreeSet::new(),
            bound: HashMap::new(),
            method_objects: HashMap::new(),
            making_method: false,
            asked: None,
            null_tells: false,
            made_rows: false,
            flow_sources: std::cell::OnceCell::new(),
            known_unknown: RefCell::new(None),
            refusals: BTreeSet::new(),
            arrays: RefCell::new(vec![Ty::Int, Ty::Int, Ty::Int, Ty::Num]),
            texts: RefCell::default(),
            stores: Cell::new(false),
            overloads: HashMap::new(),
            patterns: patterns.clone(),
            dispatch: BTreeSet::new(),
            lits: Vec::new(),
            lit_ids: HashMap::new(),
            long_lists: &needs.long_lists,
            str_fns: BTreeSet::new(),
            fn_types: RefCell::new(Vec::new()),
            boxes: RefCell::new(Vec::new()),
            closure_types: Vec::new(),
            lifted: Vec::new(),
            fn_table: Vec::new(),
            own_this: Vec::new(),
            respread: BTreeMap::new(),
            given: BTreeSet::new(),
            unions: RefCell::new(Vec::new()),
            generics: HashMap::new(),
            decls: HashMap::new(),
            instances: Vec::new(),
            type_env: RefCell::new(Vec::new()),
            literal_env: RefCell::new(Vec::new()),
            hint_params_only: false,
            generic_classes: HashMap::new(),
            class_instances: HashMap::new(),
            new_instances: RefCell::new(Vec::new()),
            with_null: HashSet::new(),
            null_goes: RefCell::new(Vec::new()),
            char_reads: Cell::default(),
            shape_strings: RefCell::default(),
            mixed_strings: RefCell::default(),
            left_out: RefCell::default(),
            above: RefCell::default(),
            promise_casts: RefCell::default(),
            alias_args: RefCell::default(),
            begun_aliases: RefCell::default(),
            itself: RefCell::default(),
            wide_maps: RefCell::default(),
            partial: Default::default(),
            defaults: Default::default(),
            any_records: Default::default(),
            any_instances: Default::default(),
            record_vars: RefCell::default(),
            any_templates: RefCell::default(),
            booleans: RefCell::default(),
            nullable: RefCell::default(),
            new_merged: RefCell::new(Vec::new()),
            evolving: HashMap::new(),
            filled: filled::Filled::default(),
            split: HashSet::new(),
            unsure: Vec::new(),
            one_of: 0,
            postponed: None,
            skipped: 0,
            missed: 0,
            unfinished: Default::default(),
            closure_gives: HashMap::new(),
            unlearned: Cell::new(false),
            too_deep: RefCell::default(),
            deepest: false,
            stops: Vec::new(),
            probing: 0,
            stopping,
            new_methods: RefCell::new(Vec::new()),
            consts: HashMap::new(),
            constants: HashSet::new(),
            guards: guards.clone(),
            assigned_inside: assigned_inside.clone(),
            top_groups: Vec::new(),
            steady: steady.clone(),
            last_casts: last_casts.clone(),
            inferred: None,
            queried: queried.clone(),
            empties: empties.clone(),
            stored_fields: stored_fields.clone(),
            no_class: &no_class,
            generic_objects: HashMap::new(),
            members: &members,
            named_functions: &named_functions,
            stored_names: &stored_names,
            aliases: HashMap::new(),
            conforming: RefCell::new(Vec::new()),
            new_flows: RefCell::new(BTreeSet::new()),
            accesses: RefCell::new(BTreeSet::new()),
            adapters: RefCell::new(BTreeSet::new()),
            adapters_in: RefCell::new(BTreeSet::new()),
            adapting: Cell::new(false),
            library: BTreeSet::new(),
            hashes: false,
            views: false,
            near_names: RefCell::new(HashMap::from([("prototype".to_string(), 1)])),
            kinds: RefCell::new(HashMap::new()),
            copies: false,
            quick_json: false,
            primitives: false,
            in_javascript: false,
            javascript: {
                let mut files = needs.javascript.clone();
                files.sort_by_key(|f| f.lo);
                files
            },
            own: needs.own.clone(),
            bare_literals: &needs.bare,
            functions: needs.functions.0.clone(),
            fn_lengths: needs.functions.1.clone(),
            called: &needs.functions.2,
            fn_names: HashMap::new(),
            sources: &needs.sources,
            fn_sources: HashMap::new(),
            dynamic: Default::default(),
            loose: false,
            workers: 0,
            wanted: RefCell::new(BTreeSet::new()),
            untyped_fields: Vec::new(),
            any_classes,
            relearn,
            top_vars: HashMap::new(),
            split_values: HashMap::new(),
            used_early: RefCell::new(BTreeSet::new()),
            asked_methods: RefCell::new(BTreeSet::new()),
            late_error: None,
            heir: Cell::new(None),
            asked_returns: RefCell::default(),
            absent: RefCell::new(HashSet::new()),
            nowhere: &nowhere,
            null_names: &null_names,
            begun: RefCell::default(),
            beginning: false,
            moving: false,
            keys: &keys,
            unsigned: HashSet::new(),
            takes: RefCell::new(Vec::new()),
            reads: RefCell::new(Vec::new()),
            inferring: Vec::new(),
            circular: HashSet::new(),
            new_guesses: HashSet::new(),
        };
        let out = c.module(module, &needs.unused(&spec.library));
        let out = c.postponed.take().map_or(out, Err);
        let out = c.find_types(out);
        // With statements that did not compile, it goes on as after an error.
        let stops = std::mem::take(&mut c.stops);
        let (stopped, out) = match (stops.first(), out) {
            (Some(e), Ok(text)) => (Some(text), Err(e.clone())),
            (_, out) => (None, out),
        };
        spec.numbers = c.spec.numbers.clone();
        let mut too_deep = c.too_deep.take();
        generics::with_users(module, &mut too_deep, &|s| at(s).starts_with("library.ts:"));
        if !too_deep.is_subset(&spec.shallow) {
            let shallow = spec.shallow.union(&too_deep).cloned().collect();
            spec = Spec { copies: spec.copies, shallow, any_records: spec.any_records, any_instances: spec.any_instances, ..Spec::default() };
            continue;
        }
        // Another function of the library may need classes that were left out.
        let called = c.library.iter().chain(c.instances.iter().map(|i| &i.0)).filter(|n| n.starts_with("__") && !n.starts_with("__uncaught"));
        c.spec.library.extend(called.cloned());
        c.spec.library.extend(c.wanted.take());
        // Or the library names a class of its own that was left out: also
        // `AbortSignal`, in the options of `addEventListener`.
        if let Err(e) = &out {
            let name = e.to_string().split_once('`').and_then(|(_, m)| m.strip_suffix("` is not a type").map(str::to_string));
            c.spec.library.extend(name.filter(|n| (n.starts_with("__") || e.to_string().starts_with("library.ts:")) && !n.contains('%')));
        }
        if out.is_err() && c.spec.library != spec.library {
            spec.library = c.spec.library;
            // In TypeScript, types can have come out as others without these.
            if needs.only_javascript || c.missed > 0 {
                spec.class_instances.extend(c.new_instances.take());
                spec.method_instances.extend(c.new_methods.take());
            }
            continue;
        }
        c.spec.mixed_strings.extend(c.mixed_strings.take());
        c.spec.left_out.extend(c.left_out.take());
        c.spec.begun.extend(c.begun.take());
        let casts: Vec<TyKey> = c.promise_casts.take().into_iter().map(|t| c.ty_key(t)).collect();
        c.spec.promise_casts.extend(casts);
        let booleans: Vec<(TyKey, bool)> = c.booleans.take().into_iter().map(|(t, can)| (c.ty_key(t), can)).collect();
        // Where nothing is only `false`, the others do not matter.
        if booleans.iter().chain(&c.spec.booleans).any(|b| !b.1) {
            c.spec.booleans.extend(booleans);
        }
        c.spec.no_char |= c.char_reads.get() == (true, true);
        if c.spec.holes || c.spec.blanks {
            c.spec.nullable.extend(c.nullable.take());
        }
        for (shape, to) in c.null_goes.take() {
            c.spec.guesses.entry(shape).or_insert(to);
        }
        // With a new instance, the next compile may find more.
        let settled = c.new_instances.borrow().is_empty() && c.new_methods.borrow().is_empty();
        if settled && c.spec.guesses == spec.guesses {
            for name in std::mem::take(&mut c.unsure) {
                let key = c.ty_key(c.unknown());
                c.spec.guesses.insert(name, key);
            }
            let key = c.ty_key(Ty::Num);
            c.spec.guesses.extend(c.filled.never_filled().into_iter().map(|name| (name, key.clone())));
        }
        if c.filled.changed() {
            // Types of variables that were found with a list of elements that
            // were not known yet: they are looked for again.
            for name in std::mem::take(&mut c.spec.early) {
                c.spec.guesses.remove(&name);
            }
        }
        spec.early = c.spec.early.clone();
        spec.pushed = c.spec.pushed.clone();
        let resumed = |k: &str| k.starts_with(resume::GUESS) || k.contains(" again ");
        if c.filled.changed() {
            c.spec.guesses.retain(|k, _| !resumed(k));
        } else if c.filled.missing() {
            // What this compile learned of these may be wrong, but what the
            // ones before it did is not. Without that, the classes that were
            // missing would never be added below.
            c.spec.guesses.retain(|k, _| !resumed(k));
            c.spec.guesses.extend(spec.guesses.iter().filter(|(k, _)| resumed(k)).map(|(k, t)| (k.clone(), t.clone())));
        }
        if c.spec.guesses != spec.guesses {
            // These only grow (`learn`), so this ends.
            relearn = c.spec.guesses.iter().any(|(k, t)| k.starts_with(resume::GUESS) && spec.guesses.get(k) != Some(t));
            // Return types may have been found with the old ones.
            spec.guesses = c.spec.guesses;
            spec.returns.clear();
            continue;
        }
        c.spec.flows.extend(c.new_flows.take());
        // Classes are declared before anything is compiled, so a new instance
        // of a generic class starts over. An error may only be its absence.
        let (new, new_methods) = (c.new_instances.take(), c.new_methods.take());
        if !new.is_empty() || !new_methods.is_empty() {
            // Its class may be one of the library that was left out.
            spec.library = c.spec.library;
            spec.class_instances.extend(new);
            spec.method_instances.extend(new_methods);
            continue;
        }
        if out.is_err() && c.spec.widened != spec.widened {
            spec.widened = c.spec.widened;
            continue;
        }
        // The error may be that the type of an object is not there yet.
        if out.is_err() && c.spec.made != spec.made {
            spec.made = c.spec.made;
            continue;
        }
        // Or that a `Partial<Record<string, V>>` takes no `undefined` yet.
        if out.is_err() && !spec.partial_records && c.partial.iter().all(|p| p.get()) {
            spec.partial_records = true;
            continue;
        }
        // Or what a function of JavaScript gives.
        if out.is_err() && !spec.defaults && c.defaults.get() {
            spec.defaults = true;
            continue;
        }
        // Or that a list is a `Record<string, any>` as well.
        if out.is_err() && !spec.any_records && c.any_records.get() {
            spec = Spec { copies: spec.copies, shallow: spec.shallow, any_records: true, defaults: spec.defaults, any_instances: spec.any_instances, ..Spec::default() };
            continue;
        }
        // Or that an `Item<any>[]` is an `Item<string>[]`.
        let any_instances: BTreeSet<String> = c.any_instances.take().union(&spec.any_instances).cloned().collect();
        if out.is_err() && any_instances != spec.any_instances {
            spec = Spec { copies: spec.copies, shallow: spec.shallow, any_records: spec.any_records, any_instances, ..Spec::default() };
            continue;
        }
        // Or that an object is a record in another place.
        c.spec.wide_maps.extend(c.wide_maps.take());
        if out.is_err() && c.spec.wide_maps != spec.wide_maps {
            spec.wide_maps = c.spec.wide_maps;
            continue;
        }
        c.spec.wide_maps = spec.wide_maps.clone();
        // Or that a variable with an object literal goes where a record is
        // expected.
        if out.is_err() {
            let count = |s: &Spec| s.record_vars.values().map(|t| t.len()).sum::<usize>();
            let before = count(&spec);
            for (name, t) in c.record_vars.take() {
                spec.record_vars.entry(name).or_default().extend(t);
            }
            if count(&spec) != before {
                continue;
            }
        }
        // Or that `false` was taken for a boolean.
        if out.is_err() && c.spec.booleans != spec.booleans {
            spec.booleans = c.spec.booleans;
            continue;
        }
        // The error may be that `undefined` was taken for a value.
        if out.is_err() && c.spec.begun != spec.begun {
            spec.begun = c.spec.begun;
            // `added_through` gives fields to types.
            spec.more_fields = c.spec.more_fields;
            spec.num_fields = c.spec.num_fields;
            continue;
        }
        // Or that `[new Square(), new Circle()]` goes where a `Shape[]` is
        // expected.
        c.spec.above.extend(c.above.take());
        if out.is_err() && c.spec.above != spec.above {
            spec.above = c.spec.above;
            continue;
        }
        c.spec.above = spec.above.clone();
        if out.is_err() && c.spec.left_out != spec.left_out {
            spec.left_out = c.spec.left_out;
            continue;
        }
        // The error may be that two object types with the same fields are two.
        let known = spec.merged.len();
        if out.is_err() {
            for (from, to) in c.new_merged.take() {
                // Several can say something of one type.
                let mut end = &to;
                while let Some(next) = spec.merged.get(end) {
                    end = next;
                }
                if *end != from {
                    let end = end.clone();
                    spec.merged.entry(from).or_insert(end);
                }
            }
        }
        if spec.merged.len() != known {
            continue;
        }
        // Or that an object of another type is taken as it is where an
        // `unknown` becomes a `T`: then it is copied.
        if out.is_err() && !spec.copies && c.spec.flows.contains(&objects::shared()) {
            spec = Spec { copies: true, shallow: spec.shallow.clone(), any_records: spec.any_records, any_instances: spec.any_instances.clone(), ..Spec::default() };
            continue;
        }
        // Nothing more is learned: now statements may end the program, those
        // of functions whose types are looked for last.
        if out.is_err() && lenient::on() && (stopped.is_none() || c.spec == spec) && stopping < 2 {
            stopping += 1;
            continue;
        }
        let out = stopped.map_or(out, Ok)?;
        if c.spec == spec {
            STOPS.set(stops.into_iter().collect::<BTreeSet<_>>().into_iter().collect());
            return c.finish(out);
        }
        spec = c.spec;
    }
}

/// What one compile learned that the next must use. Each set only grows.
#[derive(Clone, Default, PartialEq)]
struct Spec {
    /// Functions with side effects: they get no integer version.
    impure: HashSet<String>,
    /// Pure functions whose integer version would have no integer in it.
    no_int: HashSet<String>,
    /// Locals (function, wasm name) and parameters that are f64 in
    /// the integer version too.
    num_locals: HashSet<(String, String)>,
    num_params: HashSet<(String, usize)>,
    /// Functions whose integer version returns an f64.
    num_returns: HashSet<String>,
    /// `number` fields (declaring class, name) stored as f64: some store
    /// puts a value in them that is not an int32 by construction.
    num_fields: HashSet<(String, String)>,
    /// Variables (function, wasm name) assigned after their declaration;
    /// what a test proves about the others holds until the scope ends.
    assigned: HashSet<(String, String)>,
    /// Those of them that are assigned after a closure captured them. What
    /// was known of the others at the closure holds in it.
    assigned_later: HashSet<(String, String)>,
    /// Fields of object types (by name) that are `number | "auto"` in one
    /// place and `number | string` in another.
    mixed_strings: HashSet<(String, String)>,
    /// Fields of object types (by name) that some object does not have:
    /// `undefined` in one of the others is one that is there.
    left_out: HashSet<(String, String)>,
    /// The variables whose types were found while the elements of some list
    /// were not known.
    early: BTreeSet<String>,
    /// The type of an object literal that is put into a list, by the guess of
    /// that and the place of the literal.
    pushed: HashMap<(String, u32), generics::TyKey>,
    /// Unions of classes, and the class above them whose array an array
    /// literal of them is.
    above: HashMap<generics::TyKey, generics::TyKey>,
    /// The types, and their fields, of which some object starts without the
    /// field: `{} as T` (`begun.rs`).
    begun: HashSet<(String, String)>,
    /// Array types (as TypeScript writes them) that `push` or `pop` is used
    /// on: a struct of a backing array and a length. Others are plain arrays.
    grow: HashSet<String>,
    /// Fields that object types (by name) do not have, but that are stored in
    /// their objects through a type that has them.
    more_fields: BTreeMap<String, BTreeMap<String, generics::TyKey>>,
    /// Object types (by name) of which an object may have been given more
    /// properties than the type names (`extras.rs`).
    extras: BTreeSet<String>,
    /// Loops of TypeScript, by the function and the place of the body, with
    /// the variables that do not have the type at the end of a pass that they
    /// were narrowed to before the loop.
    widened: HashSet<(String, u32, String)>,
    /// Array types that `[]` is used for in TypeScript. An element that is
    /// stored in one of them can be one more than it has, so those grow.
    empty: HashSet<String>,
    /// The instances of generic classes: the class and its type arguments,
    /// which only name instances before it.
    class_instances: Vec<(String, Vec<TyKey>)>,
    /// The instances of generic methods: the class that first declares the
    /// method, its name and its type arguments.
    method_instances: Vec<(String, String, Vec<TyKey>)>,
    /// Classes whose instances go where an object type is expected (from,
    /// to), and the object types that literals make (`objects.rs`).
    flows: BTreeSet<(String, String)>,
    /// The record types of which some function that is a value may change one
    /// that it gets, or keep it.
    changing: BTreeSet<String>,
    /// `u as Point` of an `unknown` copies an object of another type.
    copies: bool,
    /// The generic classes and functions of which type arguments that are too
    /// deep are `unknown` (`Compiler::not_too_deep`).
    shallow: BTreeSet<String>,
    made: BTreeSet<String>,
    /// Object types that are taken as another one (`merged.rs`).
    merged: BTreeMap<String, String>,
    /// The fields of object types in the order in which literals write them,
    /// which is the order that a program sees (`Compiler::written`).
    orders: BTreeMap<String, Vec<String>>,
    /// The names in the literals of an object type, each list of names once.
    literal_orders: BTreeMap<String, Vec<Vec<String>>>,
    /// Whether objects are keys of a Map or Set, so each needs a hash.
    identity: bool,
    /// Whether TypeScript code stores in arrays at any index: elements before
    /// it can be missing (`Compiler::element_store`).
    holes: bool,
    /// Whether something makes holes in arrays (`gaps.rs`).
    gaps: bool,
    /// Whether it makes arrays of objects by their length, or deletes elements:
    /// what is not there is `undefined`.
    blanks: bool,
    /// Whether a `string` can be a character past the end of another one, which
    /// the program tests for: `peek() { return s[i]; }` and `peek() ===
    /// undefined`. It is an empty string of its own, `$no_char`.
    no_char: bool,
    /// Whether TypeScript code says that `null` is a string, as in
    /// `null as unknown as string`: tests ask then whether one is.
    null_strings: bool,
    /// Whether `null_strings` is only for strings that are missing: a group of a
    /// match that took no part, or `words[i]` past the end. Such a `null` is
    /// `undefined`, unless `null_casts`.
    lost_strings: bool,
    /// The same for `undefined as string | number`: `typeof` asks for it.
    lost_unions: bool,
    null_casts: bool,
    /// The `T`s for which some `Promise<A>` becomes a `Promise<T>` where a
    /// value only changes its type (`Compiler::promise_as`).
    promise_casts: HashSet<TyKey>,
    /// Where a `{ [K in S]: V }` is, of which `S` is any string somewhere: in a
    /// class, which does not know the literals of its type parameters. It is a
    /// record everywhere then (`type_maps.rs`).
    wide_maps: HashSet<u32>,
    /// Whether a `Partial<Record<string, V>>` is a record of `V | undefined`,
    /// for programs that store an `undefined` in one.
    partial_records: bool,
    /// Whether what a function of JavaScript gives for `x === undefined ? f() :
    /// x` is taken to be of the type of `x`, and checked.
    defaults: bool,
    /// Whether a `Record<string, any>` is an `any` (the last way only), as it
    /// can be a list.
    any_records: bool,
    /// Generic object types of which there is one instance, for `any` (the
    /// last way only).
    any_instances: BTreeSet<String>,
    /// The variables without a type whose object literals are records or have
    /// a named type, by their names and the types that they have themselves.
    record_vars: HashMap<String, BTreeSet<(String, TyKey)>>,
    /// The unions that the program writes with `false` and no other boolean,
    /// as in `Plugin | false`, and those with a boolean that can be `true`
    /// (`Compiler::only_false`).
    booleans: HashSet<(TyKey, bool)>,
    /// The object types that are cast to one with the same fields, such as the
    /// `Partial<User>` of `out as User`, with that type: their literals are
    /// `User`s that begin without some fields. `None` if there are more.
    made_as: BTreeMap<String, Option<TyKey>>,
    /// With `holes`, the object, array and function types that the program
    /// joins with `null`, which have the same `Ty` without it.
    nullable: BTreeSet<String>,
    /// Whether arrays have a number of their own too: they are keys of a
    /// `Map` or in a `Set`, or `structuredClone` is used.
    array_ids: bool,
    /// The same for functions.
    fn_ids: bool,
    /// Whether there are more functions than one array can be made with.
    many_functions: bool,
    /// The types of the objects that are frozen (`fixed_stores.rs`).
    fixed: BTreeSet<String>,
    /// The numbers of the instances of generic functions.
    numbers: generics::Numbers,
    /// The return types that the source does not give, by function.
    returns: BTreeMap<String, generics::TyKey>,
    /// The types that are found from the values stored, by name and type
    /// arguments (`Compiler::learn`).
    guesses: BTreeMap<String, generics::TyKey>,
    /// The library's functions that are called.
    library: BTreeSet<String>,
}

/// What a test proved about an integer variable: its value is in lo..=hi.
type Bound = (String, i64, i64);
const I32: (i64, i64) = (i32::MIN as i64, i32::MAX as i64);

thread_local! {
    /// The errors of the statements that the last compile replaced.
    static STOPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// As `compile_with`, but a statement of JavaScript that does not compile ends
/// the program when it gets there. Gives the errors of these, too.
pub fn compile_leniently(filename: &str, source: &str, load: Load) -> Result<(Vec<u8>, Vec<String>), String> {
    compile_with(filename, source, load).map(|wasm| (wasm, Vec::new())).or_else(|_| {
        let out = lenient::with(|| compile_with(filename, source, load));
        // What stops this one is the reason. The other error may be only that of
        // a statement.
        out.map(|wasm| (wasm, STOPS.take()))
    })
}

/// The WebAssembly binary for `source`.
pub fn compile(filename: &str, source: &str) -> Result<Vec<u8>, String> {
    compile_with(filename, source, &|path| std::fs::read_to_string(path).ok())
}

/// As `compile`, with `load` reading what it imports.
pub fn compile_with(filename: &str, source: &str, load: Load) -> Result<Vec<u8>, String> {
    let text = compile_to_wat_with(filename, source, load)?;
    let wasm = wat::parse_str(&text).map_err(|e| format!("{filename}: the generated module is invalid: {e}"))?;
    // Threads share what they pass to each other.
    let features = wasmparser::WasmFeatures::default() | wasmparser::WasmFeatures::THREADS | wasmparser::WasmFeatures::SHARED_EVERYTHING_THREADS;
    wasmparser::Validator::new_with_features(features)
        .validate_all(&wasm)
        .map_err(|e| format!("{filename}: the generated module is invalid: {e}"))?;
    Ok(wasm)
}

struct Compiler<'a> {
    at: &'a dyn Fn(Span) -> String,
    classes: Vec<Class<'a>>,
    class_ids: HashMap<String, usize>,
    /// The classes with instances that no constructor made (`reflect.rs`).
    /// Methods that are read through an optional member of an interface, and
    /// the type of the closures (`bound_method`).
    bound: HashMap<(usize, String), (Ty, usize)>,
    /// The types of the methods that are values (`method_objects.rs`), and
    /// how many functions there were once they were made.
    method_objects: HashMap<(usize, String), (Ty, usize)>,
    /// Whether one of these is being made.
    making_method: bool,
    /// The variable that was just found to have its value (`tdz.rs`).
    asked: Option<String>,
    /// Whether a `() => null` says what a type parameter is (`infer_args`).
    null_tells: bool,
    /// Whether the array that is cast is one that a `map` has just made.
    made_rows: bool,
    /// The classes of `Spec::flows` by where they go, which stay as they are
    /// while a program is compiled once.
    flow_sources: std::cell::OnceCell<std::collections::HashMap<String, Vec<String>>>,
    /// What `in_unknown` has found, with how many types there were.
    known_unknown: RefCell<Option<((usize, usize, usize), std::rc::Rc<BTreeSet<usize>>)>>,
    /// The functions of `refused`.
    refusals: BTreeSet<String>,
    bare: BTreeSet<usize>,
    /// Element types of the array types in use; `Ty::Arr(i)` is `$A<i>`.
    arrays: RefCell<Vec<Ty>>,
    /// The strings that `Ty::Lit` stands for.
    texts: RefCell<Vec<String>>,
    /// The signatures of overloaded functions.
    overloads: HashMap<String, Vec<&'a ast::Function>>,
    /// The variables that hold a literal pattern.
    patterns: std::rc::Rc<patterns::Literals>,
    /// Whether the first of them, those of typed arrays, are used.
    stores: Cell<bool>,
    /// (class, method) calls that need `$d_<class>_<method>`, which picks
    /// the method by the instance's class.
    dispatch: BTreeSet<(usize, String)>,
    /// Top-level `const`s whose value is known when compiling.
    consts: HashMap<String, f64>,
    /// Names that functions assign, for top-level variables (`narrow.rs`).
    /// The constants at the top that hold a group of a match (`patterns.rs`).
    top_groups: Vec<String>,
    /// Arguments that are arrays which never change (`read_only.rs`).
    steady: std::rc::Rc<HashSet<u32>>,
    /// Casts of objects that nothing uses afterwards (`last_uses.rs`).
    last_casts: std::rc::Rc<HashSet<u32>>,
    /// The type parameters of the function whose type arguments are found.
    inferred: Option<Box<ast::TsTypeParamDecl>>,
    /// The variables that a `typeof x` in a type names.
    queried: std::rc::Rc<HashSet<String>>,
    /// The types of array and object literals where an `unknown` is wanted (`empties.rs`).
    empties: std::rc::Rc<HashMap<u32, Box<ast::TsType>>>,
    /// The fields that the program stores into (`instances.rs`).
    stored_fields: std::rc::Rc<HashSet<String>>,
    /// The constants at the top of the program that are declared so far.
    constants: HashSet<String>,
    guards: std::rc::Rc<guards::Guards>,
    assigned_inside: std::rc::Rc<HashSet<String>>,
    fns: HashMap<String, Sig>,
    globals: HashMap<String, Ty>,
    strings: Vec<u8>,
    /// String values' literals, as UTF-16 (`strings.rs`).
    lits: Vec<Vec<u16>>,
    /// Where each is in `lits`.
    lit_ids: HashMap<Vec<u16>, usize>,
    long_lists: &'a long_lists::Lists,
    /// The string runtime's functions that are emitted only when used.
    str_fns: BTreeSet<&'static str>,
    /// Function types' signatures, and the types of the cells of captured
    /// variables (`closures.rs`).
    fn_types: RefCell<Vec<Sig>>,
    boxes: RefCell<Vec<Ty>>,
    /// Each closure's struct type, the functions they add, and the names of
    /// the functions that closures call by number.
    closure_types: Vec<String>,
    lifted: Vec<String>,
    fn_table: Vec<String>,
    /// The methods of object literals that use `this`, and the types that
    /// objects are spread from and into (`spread_this.rs`).
    own_this: Vec<spread_this::Method>,
    respread: BTreeMap<(usize, usize), (Span, BTreeSet<String>)>,
    /// The numbers of those that pass on to a function of another type,
    /// which they capture (`give_function`).
    given: BTreeSet<usize>,
    /// The names and lengths of functions by where they are, and of those in
    /// `fn_table`.
    functions: HashMap<u32, (String, usize)>,
    /// By the names of declared functions.
    fn_lengths: HashMap<String, usize>,
    /// What each call calls, for errors.
    called: &'a HashMap<(u32, u32), String>,
    fn_names: HashMap<String, (String, usize)>,
    /// See `sources.rs`; and of the functions that are values.
    sources: &'a HashMap<u32, String>,
    fn_sources: HashMap<String, String>,
    /// Each union type's members (`unions.rs`).
    unions: RefCell<Vec<Vec<Ty>>>,
    /// Generic functions, the instances asked for (name and type
    /// arguments), and the type parameters in scope (`generics.rs`).
    generics: HashMap<String, &'a ast::Function>,
    /// Every top-level function's declaration, for parameter defaults.
    decls: HashMap<String, &'a ast::Function>,
    instances: Vec<(String, Vec<Ty>)>,
    type_env: RefCell<Vec<HashMap<String, Ty>>>,
    /// The literals that type parameters stand for, each with the number of
    /// `type_env`s that it belongs to (`type_maps.rs`).
    literal_env: RefCell<Vec<(usize, HashMap<String, Vec<String>>)>>,
    /// While a closure argument is compiled to infer type arguments: its
    /// hint gives the parameters only.
    hint_params_only: bool,
    /// Generic classes' declarations, their instances (`Spec::class_instances`)
    /// as classes, and the instances asked for that are not among them.
    generic_classes: HashMap<String, &'a ast::Class>,
    class_instances: HashMap<(String, Vec<TyKey>), usize>,
    new_instances: RefCell<Vec<(String, Vec<TyKey>)>>,
    /// The types of object literals with a field that is only `null`, and
    /// the types that values of them turned out to go to (`null_fits`).
    with_null: HashSet<usize>,
    null_goes: RefCell<Vec<(String, TyKey)>>,
    /// For `Spec::no_char`: whether TypeScript code reads `s[i]` without a
    /// test, and whether it tests a `string` for `undefined`.
    char_reads: Cell<(bool, bool)>,
    /// The strings of the fields of object types, as `Class::strings`, and
    /// what to add to `Spec::mixed_strings`.
    shape_strings: RefCell<HashMap<(usize, String), Vec<String>>>,
    mixed_strings: RefCell<HashSet<(String, String)>>,
    left_out: RefCell<HashSet<(String, String)>>,
    /// What to add to `Spec::above`.
    above: RefCell<HashMap<generics::TyKey, generics::TyKey>>,
    /// See `Spec::promise_casts`.
    promise_casts: RefCell<Vec<Ty>>,
    /// The type arguments that made each type of a generic alias; `None` if
    /// others made the same type.
    alias_args: RefCell<HashMap<String, Vec<(Ty, Option<Vec<Ty>>)>>>,
    /// The generic aliases whose types are being made, with the types and
    /// literals that their parameters stand for.
    begun_aliases: RefCell<Vec<(String, Vec<Ty>, HashMap<String, Vec<String>>)>>,
    /// What such an alias is in itself: its argument, if that was tried and
    /// asked for (`Compiler::alias`).
    itself: RefCell<Vec<(usize, bool)>>,
    /// See `Spec::wide_maps`.
    wide_maps: RefCell<HashSet<u32>>,
    /// Whether there is a `Partial` of a record, and whether some value did not
    /// fit only since it can be `undefined`.
    partial: [std::cell::Cell<bool>; 2],
    /// Whether there is such a default (`Spec::defaults`).
    defaults: std::cell::Cell<bool>,
    /// Whether a list goes where a `Record<string, any>` is expected.
    any_records: std::cell::Cell<bool>,
    /// See `Spec::any_instances`.
    any_instances: RefCell<BTreeSet<String>>,
    /// The conditional types that are looked at for a string of any text
    /// (`type_maps.rs`).
    any_templates: RefCell<HashSet<u32>>,
    /// See `Spec::record_vars`.
    record_vars: RefCell<HashMap<String, BTreeSet<(String, TyKey)>>>,
    /// See `Spec::booleans`.
    booleans: RefCell<Vec<(Ty, bool)>>,
    /// For `Spec::nullable`.
    nullable: RefCell<BTreeSet<String>>,
    /// Object types that have to be one, for `Spec::merged`.
    new_merged: RefCell<Vec<(String, String)>>,
    /// The variables of TypeScript that have neither a type nor a value, by
    /// function (or "") and key, with the name of the guess of their type.
    evolving: HashMap<(String, String), String>,
    filled: filled::Filled,
    /// The guesses of those that were `const`: one value says what they are.
    split: HashSet<String>,
    /// The guesses of them that were asked for and that nothing is known of.
    unsure: Vec<String>,
    /// How many `each_member`s are being compiled now.
    one_of: usize,
    /// The first error after one of them was met: the next compile, which
    /// knows more, may not have it.
    postponed: Option<String>,
    /// How many statements had errors that were postponed.
    skipped: usize,
    /// How many statements of JavaScript were left out because instances of
    /// generic classes are new, or after such a one.
    missed: usize,
    /// The types and the string literals that the compile ended with, which
    /// `finish` puts around its functions.
    unfinished: (String, Vec<u8>),
    /// What the closures of JavaScript return, by their places and the types
    /// of what they use.
    closure_gives: HashMap<String, Ty>,
    /// Whether a type that is learned elsewhere (`captures.rs`) was asked for
    /// before it was known. Errors are put off then, too.
    unlearned: Cell<bool>,
    /// Those of which this compile has instances with type arguments that only
    /// a type which grows without end has.
    too_deep: RefCell<BTreeSet<String>>,
    /// Whether an instance of one of `Spec::shallow` is compiled whose type
    /// arguments are as deep as they may be, or were deeper.
    deepest: bool,
    new_methods: RefCell<Vec<(String, String, Vec<TyKey>)>>,
    /// The declaration that object types have as classes, those with type
    /// parameters, and the type aliases that are not object types.
    no_class: &'a ast::Class,
    generic_objects: HashMap<String, objects::ObjectDecl<'a>>,
    /// The generic methods of object types (`generic_members.rs`).
    members: &'a generic_members::Functions,
    named_functions: &'a read_only::ByName,
    /// The names of the properties that the program assigns.
    stored_names: &'a HashSet<String>,
    aliases: HashMap<String, &'a ast::TsTypeAliasDecl>,
    /// The pairs being compared by `conforms`, what goes into `Spec::flows`,
    /// and the functions for open types' fields that are needed.
    conforming: RefCell<Vec<(usize, usize)>>,
    new_flows: RefCell<BTreeSet<(String, String)>>,
    accesses: RefCell<BTreeSet<objects::Access>>,
    /// The function types to turn into others (to, from), and the library's
    /// functions that are called.
    adapters: RefCell<BTreeSet<(usize, usize)>>,
    /// Those for a function that is one of several things (`$adapt_in_`).
    adapters_in: RefCell<BTreeSet<(usize, usize)>>,
    /// Whether the functions of `takes` are made, so that adapters can ask for
    /// no more of them.
    adapting: Cell<bool>,
    library: BTreeSet<String>,
    /// Whether `__hash` is used (`Compiler::hash`).
    hashes: bool,
    /// Whether anything asks what an `unknown` is.
    views: bool,
    /// The numbers of names (`near`).
    near_names: RefCell<HashMap<String, usize>>,
    /// The names of the literals of JavaScript, which have numbers too.
    kinds: RefCell<HashMap<String, usize>>,
    /// Whether `structuredClone` is used.
    copies: bool,
    /// Whether `$j_start` is called (`json.rs`).
    quick_json: bool,
    /// Whether `$v_primitive` or `$v_tag` is called.
    primitives: bool,
    /// Where the files of JavaScript are, and whether what is being compiled
    /// is in one.
    javascript: Vec<Span>,
    /// `Needs::own`.
    own: HashMap<String, String>,
    /// `Needs::bare`
    bare_literals: &'a HashSet<u32>,
    in_javascript: bool,
    dynamic: dynamic::Dynamic,
    /// Whether a literal of an `any` can get other properties later.
    loose: bool,
    /// How many files `new Worker` starts.
    workers: usize,
    /// The library's classes that types stand for (`records.rs`).
    wanted: RefCell<BTreeSet<String>>,
    /// Fields without a type, whose initializers are to be compiled to find
    /// it, and their classes.
    untyped_fields: Vec<(usize, String, &'a ast::Expr)>,
    /// Whether a `Box<any>` is an `any` (1), and `Json[]` always an `unknown[]`
    /// (2); and whether there is a `Box<any>` (`or_any`).
    /// The last: whether a cast can meet an instance that it does not know
    /// (`other_instances`).
    any_classes: (u8, &'a Cell<bool>, &'a Cell<bool>),
    /// Whether the last compile learned what an async function gives.
    relearn: bool,
    /// The top-level variables, and those that a closure used before they
    /// were declared.
    top_vars: HashMap<String, &'a ast::VarDeclarator>,
    split_values: HashMap<String, &'a ast::Expr>,
    used_early: RefCell<BTreeSet<String>>,
    /// Methods without a return type that a type names, as `C["get"]`, before
    /// it is known: a class, and the name in its `methods`.
    asked_methods: RefCell<BTreeSet<(usize, String)>>,
    /// What a class lacked, if `find_types` can find it.
    late_error: Option<String>,
    /// The errors of the statements that end the program (`lenient.rs`), and
    /// how many expressions around are compiled only for their type.
    stops: Vec<String>,
    probing: usize,
    /// 0 while errors may be ones that the next compile does not have, 1 if
    /// statements end the program, and 2 if they do where types are looked
    /// for, too.
    stopping: u8,
    /// What `this` is in the interface that the next `object_members` reads,
    /// for one that extends it.
    heir: Cell<Option<Ty>>,
    /// Functions of which a type names what they return, and which do not say.
    asked_returns: RefCell<BTreeSet<String>>,
    /// The names that code asks for with `typeof` and that are not there.
    absent: RefCell<HashSet<String>>,
    /// The names that are read and that nothing declares (`undeclared.rs`).
    nowhere: &'a HashSet<String>,
    /// The properties that can be `null` (`begun.rs`).
    null_names: &'a HashSet<String>,
    /// For `Spec::begun`.
    begun: RefCell<HashSet<(String, String)>>,
    /// Whether the literal compiled now is that of `{} as T`.
    beginning: bool,
    /// The fields of an object are copied: what is not there stays so
    /// (`begun.rs`, `given`).
    moving: bool,
    keys: &'a keys::Keys,
    /// The library's functions whose types were left out.
    unsigned: HashSet<String>,
    /// The types that an `unknown` is turned into (`takes.rs`).
    takes: RefCell<Vec<Ty>>,
    /// The types that are read from JSON (`reads.rs`).
    reads: RefCell<Vec<Ty>>,
    /// The functions whose return type is being found.
    inferring: Vec<String>,
    /// Those of them that call themselves.
    circular: HashSet<String>,
    /// The guesses that this compile was the first to make.
    new_guesses: HashSet<String>,
    spec: Spec,
}

/// Which version of a function is being compiled.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A function with side effects, or `_start`: calls pure functions
    /// through their wrappers.
    Plain,
    /// The f64 version of a pure function.
    Fallback,
    /// The integer version of a pure function.
    Int,
}

#[derive(Clone, Copy)]
enum Slot {
    Local,
    Param(usize),
    /// A local holding the cell (of type `$B{n}`) of a captured variable.
    Boxed(usize),
}

/// What a `br` can target.
#[derive(PartialEq)]
enum Label {
    Break,
    Continue,
    /// The same for a statement with a label, by its number (`flow.rs`).
    BreakTo(usize),
    ContinueTo(usize),
    /// The end of a `try` or `catch` that has a `finally`.
    Finally,
    Other,
}

/// How `x++` marks its 1 for `arith`.
const OLD: &str = "%old";

struct Func {
    /// The expression that may give an `Opt` (`opt::id`).
    opt: usize,
    /// Which read of an element is the object of a member or a method: it
    /// traps where nothing is there, as this would.
    receiver: usize,
    name: String,
    kind: Kind,
    /// The class of `this`, in methods and constructors.
    this: Option<usize>,
    /// In a constructor: whether the fields' initializers have run (they
    /// run first, or right after `super(...)`).
    inits_done: bool,
    ret: Ty,
    /// The name its parameters are recorded under in `Spec::num_params`, if
    /// not its own: a method's that of the class that first declares it.
    params_key: Option<String>,
    locals: Vec<(String, Ty)>,
    /// How many variables of each name it has declared so far.
    same_names: HashMap<String, usize>,
    scopes: Vec<HashMap<String, (String, Ty, Slot)>>,
    labels: Vec<Label>,
    /// The program's labels around here with their numbers, how many there
    /// have been, and the one of the loop about to be compiled.
    names: Vec<(String, usize)>,
    label_ids: usize,
    /// Where `arith` left what `x` of the last `x++` was, as a number.
    old: Option<String>,
    loop_label: Option<usize>,
    /// The `finally`s that `Label::Finally`s lead to (`exceptions.rs`).
    finally: Vec<exceptions::Finally>,
    bounds: Vec<Bound>,
    /// The loops being compiled, innermost last (`strings.rs`).
    loops: Vec<LoopReads>,
    /// Whether nothing runs after the last statement, as a test that the
    /// types decide leaves (`decided.rs`).
    dead: bool,
    /// The cells that closures made so far have.
    captures: HashSet<String>,
    /// The counter of the `for` loop about to be compiled (`counters.rs`).
    counter: Option<counters::IntCounter>,
    /// Locals whose types `Ty` has no name for: `(name, wasm type)`.
    raw_locals: Vec<(String, String)>,
    /// How many `charCodeAt`s in loops have been compiled.
    string_reads: usize,
    /// The names that closures in the body use: its variables of these
    /// names live in cells.
    captured: HashSet<String>,
    /// Those of them that never get another value: closures copy these.
    fixed: HashSet<String>,
    /// While a closure's body is compiled only to learn its return type:
    /// the type of its first `return`, once seen.
    infer_ret: Option<Option<Ty>>,
    /// The locals that hold the code unit of a character (`units.rs`), and
    /// where such variables are declared.
    units: HashSet<String>,
    unit_decls: HashSet<swc_common::BytePos>,
    /// Whether that is only from `return []`, which says no type of elements.
    empty_ret: bool,
    /// Whether all that it returned so far are object literals, and whether
    /// some of them have more fields than others.
    literal_ret: (bool, bool),
    /// The unions narrowed here (`narrow.rs`), whether the next read gives
    /// the union all the same, and the variables that closures assign.
    narrow: narrow::State,
    /// The object literal whose method is being compiled, and its local.
    literal_this: Option<(usize, String)>,
    /// The type expected of the `||`, `&&` or `??` about to be compiled.
    hint: Option<Ty>,
    /// The next method call is one of `a.pop()!`.
    non_null: bool,
    /// The variable with the object whose field the next function is read
    /// from, its `this`.
    this_given: Option<(String, Ty)>,
    raw: bool,
    /// What the next read of a key or an element gives if it is not there
    /// (`records.rs`), and the variables that are tested for that.
    missing: records::Missing,
    /// After a read with `Missing::Flag`: code for whether it was there.
    present: Option<String>,
    /// `missing` for the arms of the `c ? a[i] : b[i]` that comes next.
    arms_missing: records::Missing,
    /// The call that is compiled, and the type that is expected of it.
    expected: Option<(Span, Ty)>,
    /// In a closure that can suspend (`resume.rs`).
    resume: Option<resume::Resume>,
    tested: records::Tested,
    /// The variables that can be `undefined`, though TypeScript does not
    /// say so: a `return` gives it on, and other reads miss it.
    perhaps: HashSet<String>,
    /// The parameters whose types say that they are never `null` (`decided.rs`).
    never_null: HashSet<String>,
    /// How many literals one with spreads may still become (`wide_spread`).
    copies: usize,
    /// The constants (by their keys) that are never `true`: of
    /// `const m = ok && re.exec(s)`, only `false` is left of `ok`.
    never_true: HashSet<String>,
    /// What the right sides of `&&` and `||`, by their places, assign, as it
    /// is after them (`Compiler::note_right`).
    rights: HashMap<(u32, u32), narrow::State>,
    /// Variables that can hold `undefined` only because they were read past
    /// the end of an array: TypeScript takes them for elements.
    past_end: HashSet<String>,
    /// The variable whose function the next `call_closure` calls.
    callee: Option<String>,
    /// The loops around, from the outermost (`narrow.rs`).
    kept_loops: Vec<narrow::KeptLoop>,
    /// `i` and `xs` of the `for` loops around with the test `i < xs.length`.
    each_of: Vec<Option<records::Each>>,
    /// The only strings that parameters and what is captured (by name), and
    /// constants (by key), can have, as `Class::strings`.
    param_strings: HashMap<String, Vec<String>>,
    /// Where each `switch` starts that never reaches its end.
    ended: HashSet<swc_common::BytePos>,
    /// See `linked.rs`.
    links: Vec<linked::Link>,
    /// The constants that hold tests of variables.
    held: Vec<held::Held>,
    /// See `phantom.rs`.
    phantoms: HashMap<String, phantom::Phantom>,
    strings: HashMap<String, Vec<String>>,
    assigned_inside: HashSet<String>,
    code: String,
}

impl Func {
    /// The name its locals are recorded under in `Spec::num_locals`. A
    /// function that was taken for a pure one at first has other parameters.
    fn locals_key(&self) -> String {
        if self.kind == Kind::Plain { format!("{}!", self.name) } else { self.name.clone() }
    }

    fn new(name: &str, kind: Kind, ret: Ty) -> Func {
        Func {
            name: name.to_string(),
            kind,
            this: None,
            inits_done: false,
            ret,
            params_key: None,
            locals: Vec::new(),
            same_names: HashMap::new(),
            scopes: vec![HashMap::new()],
            labels: Vec::new(),
            names: Vec::new(),
            label_ids: 0,
            old: None,
            loop_label: None,
            finally: Vec::new(),
            bounds: Vec::new(),
            counter: None,
            loops: Vec::new(),
            dead: false,
            captures: HashSet::new(),
            raw_locals: Vec::new(),
            string_reads: 0,
            captured: HashSet::new(),
            fixed: HashSet::new(),
            infer_ret: None,
            units: HashSet::new(),
            unit_decls: HashSet::new(),
            empty_ret: false,
            literal_ret: (true, false),
            narrow: Vec::new(),
            literal_this: None,
            hint: None,
            non_null: false,
            this_given: None,
            raw: false,
            opt: 0,
            receiver: 0,
            missing: Default::default(),
            present: None,
            arms_missing: records::Missing::Trap,
            expected: None,
            resume: None,
            tested: Default::default(),
            perhaps: HashSet::new(),
            never_null: HashSet::new(),
            copies: MOST_COPIES,
            never_true: HashSet::new(),
            rights: HashMap::new(),
            past_end: HashSet::new(),
            callee: None,
            kept_loops: Vec::new(),
            each_of: Vec::new(),
            param_strings: HashMap::new(),
            ended: HashSet::new(),
            phantoms: HashMap::new(),
            links: Vec::new(),
            held: Vec::new(),
            strings: HashMap::new(),
            assigned_inside: HashSet::new(),
            code: String::new(),
        }
    }

    fn emit(&mut self, s: &str) {
        self.code.push_str(s);
        self.code.push('\n');
    }

    /// The wasm name of the next variable `name`. What is learned of it goes by
    /// this, so it does not change with the other variables that there are.
    fn next_name(&self, name: &str) -> String {
        format!("$v{}_{name}", self.same_names.get(name).copied().unwrap_or(0))
    }

    /// Counts a variable called `name`.
    fn count_name(&mut self, name: &str) -> usize {
        let n = self.same_names.entry(name.to_string()).or_default();
        *n += 1;
        *n - 1
    }

    fn declare(&mut self, name: &str, ty: Ty) -> String {
        let wasm = self.next_name(name);
        self.count_name(name);
        self.locals.push((wasm.clone(), ty));
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), (wasm.clone(), ty, Slot::Local));
        wasm
    }

    /// A local for the compiler's own use, outside every scope.
    fn temp(&mut self, ty: Ty) -> String {
        let wasm = format!("$tmp{}", self.locals.len());
        self.locals.push((wasm.clone(), ty));
        wasm
    }

    /// A variable held in a local itself (not in a cell).
    fn local(&self, name: &str) -> Option<(String, Ty, Slot)> {
        self.binding(name).filter(|(_, _, slot)| !matches!(slot, Slot::Boxed(_)))
    }

    /// Whether a variable of this name lives in a cell.
    fn in_cell(&self, name: &str) -> bool {
        self.captured.contains(name) && !self.fixed.contains(name)
    }

    fn binding(&self, name: &str) -> Option<(String, Ty, Slot)> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    fn br_depth(&self, kind: Label) -> Option<usize> {
        self.labels.iter().rev().position(|l| *l == kind)
    }
}

enum Var {
    Local(String, Slot),
    Global(String),
}

type R<T> = Result<T, String>;

/// The name of the guess of the type of `let x;` at `span`.
fn evolving_name(func: &str, span: Span) -> String {
    format!("let {func} {}", span.lo.0)
}

/// Whether a `got`, stored where the guess is an int32, can be another number.
fn leaves_int(want: Ty, got: Ty) -> bool {
    want == Ty::Int && !matches!(got, Ty::Int | Ty::Void)
}

impl<'a> Compiler<'a> {
    fn err<T>(&self, span: Span, msg: impl std::fmt::Display) -> R<T> {
        Err(format!("{}: {msg}", (self.at)(span)))
    }

    /// `unused`: the library's classes and types to leave out.
    fn module(&mut self, module: &'a ast::Module, unused: &HashSet<String>) -> R<String> {
        let mut stmts = Vec::new();
        for item in &module.body {
            match item {
                ast::ModuleItem::Stmt(s) => {
                    let name = match s {
                        ast::Stmt::Decl(ast::Decl::Class(c)) => &c.ident,
                        ast::Stmt::Decl(ast::Decl::TsInterface(i)) => &i.id,
                        ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) => &t.id,
                        // The library's own state (`__loop`).
                        ast::Stmt::Decl(ast::Decl::Var(v)) if matches!(&v.decls[..], [d] if matches!(&d.name, ast::Pat::Ident(n) if n.id.sym.starts_with("__"))) => {
                            let ast::Pat::Ident(n) = &v.decls[0].name else { unreachable!() };
                            &n.id
                        }
                        ast::Stmt::Decl(ast::Decl::Fn(f)) if f.function.body.is_none() => {
                            self.overloads.entry(f.ident.sym.to_string()).or_default().push(&f.function);
                            continue;
                        }
                        _ => {
                            stmts.push(s);
                            continue;
                        }
                    };
                    if !unused.contains(&*name.sym) {
                        stmts.push(s);
                    }
                }
                ast::ModuleItem::ModuleDecl(d) => {
                    unreachable!("{d:?}: joined into statements (`modules.rs`)");
                }
            }
        }
        for s in &stmts {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                self.decls.insert(f.ident.sym.to_string(), &f.function);
            }
        }
        // Before the classes, which can name `typeof x`.
        for s in &stmts {
            // The value of a `const` that `own_name.rs` split.
            if let ast::Stmt::Expr(ast::ExprStmt { span, expr }) = s {
                if let (true, ast::Expr::Assign(a)) = (span.is_dummy(), &**expr) {
                    if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(n)) = &a.left {
                        self.split_values.insert(n.id.sym.to_string(), &a.right);
                    }
                }
            }
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                for d in &v.decls {
                    if let ast::Pat::Ident(n) = &d.name {
                        self.top_vars.insert(n.id.sym.to_string(), d);
                    }
                }
            }
        }
        match self.declare_classes(&stmts) {
            // `f!: typeof x`: as for functions below.
            Err(e) if self.asks_early() => _ = self.late_error.get_or_insert(e),
            r => r?,
        }
        // Signatures first, so calls may come before the declaration.
        let mut later = self.late_error.take();
        let mut new = None;
        for s in &stmts {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                if f.function.type_params.is_some() {
                    if self.generics.insert(f.ident.sym.to_string(), &f.function).is_some() {
                        return self.err(f.ident.span, format!("`{}` is declared twice", f.ident.sym));
                    }
                    continue;
                }
                let sig = match self.signature(&f.function) {
                    // Types of the library that it names were left out.
                    Err(_) if f.ident.sym.starts_with("__") && !self.spec.library.contains(&*f.ident.sym) => {
                        self.unsigned.insert(f.ident.sym.to_string());
                        continue;
                    }
                    // `typeof x` of a variable that calls one of the others:
                    // `find_types` needs these.
                    Err(e) if self.asks_early() => {
                        later.get_or_insert(e);
                        continue;
                    }
                    Err(e) => {
                        Self::is_new(e, &mut new)?;
                        continue;
                    }
                    Ok(sig) => sig,
                };
                if self.fns.insert(f.ident.sym.to_string(), sig).is_some() {
                    return self.err(f.ident.span, format!("`{}` is declared twice", f.ident.sym));
                }
            }
        }
        if let Some(e) = new {
            return Err(e);
        }
        self.infer_early();
        self.answer_methods();
        if let Some(e) = later {
            return Err(e);
        }
        // Top-level variables are globals; their types come from annotations
        // or from compiling the initializer, in order.
        let top: Vec<ast::Stmt> = stmts
            .iter()
            .filter(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_) | ast::Decl::TsInterface(_) | ast::Decl::TsTypeAlias(_))))
            .map(|s| (*s).clone())
            .collect();
        // Those of the program, then those of each file for a `Worker`.
        let worker = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Ident(i) if i.sym.starts_with(modules::WORKER)));
        let mut parts = top.split(worker);
        self.workers = top.iter().filter(|s| worker(s)).count();
        let mut starts = Vec::new();
        self.top_groups = self.spec.guesses.keys().filter_map(|k| k.strip_prefix(GROUP)).map(String::from).collect();
        self.top_groups.sort();
        let mut start = Func::new("_start", Kind::Plain, Ty::Void);
        self.begin_body(&mut start, parts.next().expect("the program's"));
        let mut globals = String::new();
        for s in &stmts {
            match s {
                s if worker(s) => {
                    starts.push(std::mem::replace(&mut start, Func::new("_start", Kind::Plain, Ty::Void)));
                    self.begin_body(&mut start, parts.next().expect("one for each"));
                }
                ast::Stmt::Decl(ast::Decl::Fn(_) | ast::Decl::Class(_) | ast::Decl::TsInterface(_) | ast::Decl::TsTypeAlias(_)) => {}
                ast::Stmt::Decl(ast::Decl::Var(v)) => {
                    for d in &v.decls {
                        let (name, ann) = self.binding(&d.name)?;
                        if self.globals.contains_key(&name) || self.fns.contains_key(&name) {
                            return self.err(d.span, format!("`{name}` is declared twice"));
                        }
                        let ann = ann.or_else(|| self.record_var(&mut start, &name, d)).or_else(|| self.filled_type(&start, d)).or_else(|| self.null_type(&start, &name, d, v.kind));
                        let ty = match &d.init {
                            Some(init) => {
                                let mut missing = start.tested.missing(&name);
                                let group = missing == records::Missing::Trap && ann.is_none() && v.kind == ast::VarDeclKind::Const && self.is_group(&mut start, init)?;
                                if group {
                                    missing = records::Missing::Undefined;
                                }
                                // A function can call itself by its name.
                                // So can one that is given to another function.
                                let shown = match ann {
                                    None if !self.in_javascript && calls_later(init, &name) => desugar::shown_itself(init),
                                    _ => None,
                                };
                                let ann = match shown {
                                    Some(t) => Some(self.ty(&t)?),
                                    None => ann,
                                };
                                if let Some(t) = ann.filter(|_| calls_later(init, &name)) {
                                    self.globals.insert(name.clone(), t);
                                }
                                let got = self.init(&mut start, init, ann, missing)?;
                                let ty = ann.unwrap_or(got);
                                if !self.assigned_inside.contains(&name) {
                                    self.narrow_stored(&mut start, format!("$g_{name}"), ty, got);
                                }
                                if group {
                                    // Read as in a function, where it is
                                    // missed only by what needs a string.
                                    start.narrow_to(vec![(format!("$g_{name}"), Ty::Str)]);
                                    start.perhaps.insert(name.clone());
                                    self.top_groups.push(name.clone());
                                }
                                if v.kind == ast::VarDeclKind::Const {
                                    self.note_never_true(&mut start, format!("$g_{name}"), got, init);
                                }
                                self.enter(d.span);
                                self.coerce(&mut start, init.span(), ty, got)?;
                                ty
                            }
                            None => {
                                if ann.is_none() && !self.in_javascript {
                                    self.evolving.insert((String::new(), format!("$g_{name}")), evolving_name(&start.name, d.span));
                                }
                                let ann = ann.or_else(|| self.evolving_type(&start, &name, d));
                                self.default_value(&mut start, d.span, ann, None)?
                            }
                        };
                        if ty.nullish() || ty == Ty::Void {
                            if d.definite && !self.in_javascript && self.split_values.contains_key(&name) {
                                // `const f = memo((n: number): number => f(n - 1))`:
                                // `find_types` looks at what is stored.
                                self.used_early.borrow_mut().insert(name.clone());
                            }
                            return self.err(d.span, format!("`{name}` needs a type"));
                        }
                        if self.named_guess(&name).is_some_and(|t| t != ty) {
                            // What it gives may have been found too early:
                            // `const f = async () => ...`.
                            let again = (1..=4).map(|n| format!("{name} again {n}")).find(|k| !self.spec.guesses.contains_key(k));
                            if let Some(again) = again {
                                let key = self.ty_key(if ty == Ty::Int { Ty::Num } else { ty });
                                self.spec.guesses.insert(again, key.clone());
                                self.spec.guesses.insert(name.clone(), key);
                            }
                            return self.err(d.span, format!("`{name}` is used before it is declared, and needs a type"));
                        }
                        let _ = writeln!(
                            globals,
                            "(global $g_{name} (mut {}) ({}))",
                            self.wt(ty),
                            self.zero(ty)
                        );
                        if v.kind == ast::VarDeclKind::Const && ty.numeric() {
                            if let Some(value) =
                                d.init.as_deref().and_then(|e| self.const_value(&start, e))
                            {
                                self.consts.insert(name.clone(), value);
                            }
                        }
                        start.emit(&format!("global.set $g_{name}"));
                        self.globals.insert(name.clone(), ty);
                        self.note_filled(&start, &name, d, true);
                        if v.kind == ast::VarDeclKind::Const {
                            self.constants.insert(name.clone());
                        }
                        self.note_held(&mut start, &name, v.kind, d);
                        if self.is_null_var(&start, d, v.kind) {
                            self.evolving.insert((String::new(), format!("$g_{name}")), evolving_name(&start.name, d.span));
                        }
                    }
                }
                s => self.stmt(&mut start, s)?,
            }
        }
        starts.push(start);
        let mut start = starts.remove(0);
        if self.globals.contains_key(promises::LOOP) {
            self.effect(&mut start, &promises::run(Span::default()))?;
        }
        let thread = if self.starts_threads() {
            let vars: Vec<&'a ast::VarDecl> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Var(v)) = s { Some(&**v) } else { None }).collect();
            Some(self.thread_main(&vars)?)
        } else {
            None
        };
        let mut out = Text::again();
        out.push_str(RUNTIME);
        out.push_str("(tag $int_overflow)\n(tag $exc (param eqref))\n");
        out.push_str(&globals);
        for (k, func) in starts.iter().enumerate() {
            out.push_str(&self.render("", &format!("worker_{k}"), &[], func));
        }
        for id in 0..self.classes.len() {
            self.type_env.borrow_mut().push(self.classes[id].env.clone());
            let code = self.class_funcs(id);
            self.type_env.borrow_mut().pop();
            out.push_str(&code?);
        }
        for s in &stmts {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                if f.function.type_params.is_none() && !f.ident.sym.starts_with("__") {
                    self.infer_fn(&f.ident.sym, &f.function)?;
                    out.push_str(&self.compile_fn(&f.ident.sym, &f.function)?);
                }
            }
        }
        let mut instances = 0;
        self.promise_instances()?;
        self.compile_instances(&mut out, &mut instances)?;
        // The library's functions that are called, and those they call.
        let mut done = BTreeSet::new();
        let (mut taken, mut read) = (0, 0);
        let mut uncaught = None;
        // Up to where `out` was searched for a `throw`.
        let mut searched = 0;
        loop {
            while taken < self.takes.borrow().len() {
                out.push_str(&self.take_func(taken)?);
                self.compile_instances(&mut out, &mut instances)?;
                taken += 1;
            }
            if read < self.reads.borrow().len() {
                out.push_str(&self.read_func(read)?);
                self.compile_instances(&mut out, &mut instances)?;
                read += 1;
                continue;
            }
            let Some(name) = (if self.library.len() == done.len() { None } else { self.library.difference(&done).next().cloned() }) else {
                // What nothing catches is printed.
                const THROW: &str = "throw $exc";
                searched = searched.min(out.len());
                while !out.is_char_boundary(searched) {
                    searched -= 1;
                }
                let throws = uncaught.is_none() && (out[searched..].contains(THROW) || start.code.contains(THROW));
                searched = out.len().saturating_sub(THROW.len());
                if throws {
                    // A program without the class cannot throw an `Error`.
                    let name = if self.class_ids.contains_key("Error") { "__uncaught" } else { "__uncaughtValue" };
                    self.signed(Span::default(), name)?;
                    self.library.insert(name.into());
                    uncaught = Some(name);
                    continue;
                }
                if self.dynamic_step(&mut out)? {
                    self.compile_instances(&mut out, &mut instances)?;
                    continue;
                }
                // Fields that are read through another type, as those of a
                // `Handler<string>` as a `Handler<any>`, can need adapters,
                // and these can need more of what is above.
                if !self.in_javascript && !self.accesses.borrow().is_empty() {
                    let sizes = |this: &Self| (this.library.len(), this.lifted.len(), this.fn_types.borrow().len(), this.arrays.borrow().len(), this.classes.len());
                    let before = sizes(self);
                    self.access_funcs()?;
                    if taken < self.takes.borrow().len() || sizes(self) != before {
                        continue;
                    }
                }
                break;
            };
            let f = self.decls[&name];
            let state = self.compiling();
            match self.compile_fn(&name, f) {
                Ok(code) => out.push_str(&code),
                Err(e) => self.leave_out(e, state)?,
            }
            self.compile_instances(&mut out, &mut instances)?;
            done.insert(name);
        }
        start.emit("call $rt_flush");
        start.emit(system::end(&out));
        if let Some(func) = &thread {
            out.push_str(&self.render("", "thread_main", &[], func));
            out.push_str(&threads::start(uncaught));
        }
        self.adapting.set(true);
        if let Some(name) = uncaught {
            out.push_str(&self.render("", "main", &[], &start));
            out.push_str(&exceptions::start(name));
        } else {
            out.push_str(&self.render("(export \"_start\")", "_start", &[], &start));
        }
        for (c, m) in std::mem::take(&mut self.dispatch) {
            out.push_str(&self.dispatcher(c, &m));
        }
        out.push_str(&self.bare_funcs());
        out.push_str(&self.dynamic_funcs());
        out.push_str(&self.access_funcs()?);
        out.push_str(&self.adapter_funcs());
        out.push_str(&self.promise_funcs()?);
        out.push_str(&self.spread_this_funcs()?);
        out.push_str(&self.hash_funcs());
        out.push_str(&self.array_helpers());
        out.push_str(&self.view_funcs());
        out.push_str(&self.string_runtime());
        out.push_str(&self.closure_funcs());
        begun::add(&mut out);
        opt::add(&mut out);
        if out.contains("call $fn_is") {
            out.push_str(Self::FN_IS);
        }
        self.equal_functions(&mut out);
        if out.contains("call $fn_own") {
            out.push_str(&self.own_function());
        }
        // Types last: arrays are added as they are met.
        self.unfinished = (self.types(), self.strings.clone());
        Ok(out.give())
    }

    /// The whole text, with the functions `out` of the last compile.
    fn finish(&mut self, out: String) -> R<String> {
        let (mut types, strings) = std::mem::take(&mut self.unfinished);
        let mut out = strings::texts_as_any(out, self.lost_strings());
        if ["$undef", "$Und", "$given", "$hole"].iter().any(|n| out.contains(n) || types.contains(n)) {
            types.insert_str("(rec\n".len(), "(type $Und (sub final (struct)))\n");
            // Before the globals that start with it; imports come first.
            out.insert_str(RUNTIME.len(), "(global $undef (ref $Und) (struct.new $Und))\n");
        }
        if out.contains("$hole") {
            out.insert_str(RUNTIME.len(), gaps::GLOBAL);
        }
        if out.contains("$no_char") {
            out.insert_str(RUNTIME.len(), NO_CHAR);
        }
        if out.contains("$given") {
            out.insert_str(RUNTIME.len(), begun::GIVEN);
            out.push_str(begun::GIVEN_FUNC);
        }
        system::add(&mut out);
        if out.contains("call $greent_parallel") {
            out.insert_str(0, "(import \"greent\" \"available_parallelism\" (func $greent_parallel (result i32)))\n");
        }
        if out.contains("call $rt_sleep") {
            out.insert_str(0, promises::SLEEP_IMPORT);
            out.push_str(promises::SLEEP);
        }
        if self.threaded() {
            (types, out) = threads::share(&types, &out, self.spec.library.contains("__go"), ["__go", "__here"].iter().any(|f| self.spec.library.contains(*f)) && self.workers == 0);
        }
        let mut out = format!("(module\n{types}{out}");
        if STRING_BASE as usize + strings.len() > STRING_LIMIT as usize {
            return Err("the string literals do not fit in memory".into());
        }
        let _ = writeln!(out, "(data (i32.const {STRING_BASE}) \"{}\")", escape(&strings));
        out.push_str(")\n");
        if self.spec.null_strings {
            out = strings::with_nulls(out);
        }
        Ok(out)
    }

    /// After a compile that gave `out`: finds the types that it lacked, of
    /// fields and of variables that closures use before their declaration.
    /// The next compile has them.
    fn find_types(&mut self, out: R<String>) -> R<String> {
        let mut first = None;
        for (id, name, init) in std::mem::take(&mut self.untyped_fields) {
            let mut func = Func::new(".constructor", Kind::Plain, Ty::Void);
            (func.this, func.inits_done) = (Some(id), true);
            let env = self.classes[id].env.clone();
            self.type_env.borrow_mut().push(env);
            self.begin_body(&mut func, init);
            let skipped = self.skipped;
            let mut got = self.aside(&mut func, init);
            self.type_env.borrow_mut().pop();
            // It returns something, in a statement that had an error so far.
            let body = match strip(init) {
                ast::Expr::Arrow(f) => f.body.as_function_body(),
                ast::Expr::Fn(f) => f.function.body.as_ref(),
                _ => None,
            };
            if let (Ok((Ty::Fn(g), _)), true, Some(b)) = (&got, self.skipped > skipped, body) {
                if self.sig_of(*g).ret == Ty::Void && desugar::returns_value(&b.stmts) {
                    got = self.err(init.span(), "what this gives is not known yet");
                }
            }
            self.found_type(&name, init.span(), got, &mut first);
        }
        // `const User = s.object(...)`, where the type of `s` is not known
        // either: that comes first.
        let mut seen = BTreeSet::new();
        // Those that need another one are tried again when more are known: a
        // compile for each of them would take long.
        let (mut failed, mut more) = (Vec::new(), false);
        loop {
            let next = { let mut early = self.used_early.borrow_mut(); early.retain(|n| !seen.contains(n)); early.pop_first() };
            let name = match next {
                Some(name) => name,
                None if more && !failed.is_empty() => {
                    for n in std::mem::take(&mut failed) {
                        seen.remove(&n);
                        self.used_early.borrow_mut().insert(n);
                    }
                    more = false;
                    continue;
                }
                None => break,
            };
            seen.insert(name.clone());
            let d = self.top_vars[&name];
            let got = match (self.binding(&d.name), &d.init) {
                (Ok((_, Some(ty))), _) => Ok((ty, String::new())),
                // `let timer = null;`, which functions give a value.
                (Ok(_), _) if !self.in_javascript && filled::begins_null(d, ast::VarDeclKind::Let) => Ok((self.unknown(), String::new())),
                // `new Map([["a", 1]])` does not show its type arguments.
                (Ok(_), Some(init)) if desugar::shown_type(init).is_some_and(|t| !matches!(&**init, ast::Expr::New(n) if n.type_args.is_none()) || self.ty(&t).is_ok()) => {
                    let shown = desugar::shown_type(init).expect("just checked");
                    self.ty(&shown).map(|t| (t, String::new()))
                }
                (Ok(_), Some(init)) => {
                    let mut func = Func::new("_start", Kind::Plain, Ty::Void);
                    self.begin_body(&mut func, &**init);
                    if self.is_group(&mut func, init).unwrap_or(false) {
                        // Functions read it as a string (`begin_body`).
                        let key = self.ty_key(Ty::Str);
                        self.spec.guesses.insert(format!("{GROUP}{name}"), key);
                        Ok((self.union_of(vec![Ty::Str, Ty::Undef]), String::new()))
                    } else {
                        self.aside(&mut func, init)
                    }
                }
                (Ok(_), None) if d.definite && !self.in_javascript && self.split_values.contains_key(&name) => {
                    let guess = evolving_name("_start", d.span);
                    match self.spec.guesses.get(&guess).cloned() {
                        Some(key) => Ok((self.key_ty(&key), String::new())),
                        None => {
                            let value = self.split_values[&name];
                            let mut func = Func::new("_start", Kind::Plain, Ty::Void);
                            self.begin_body(&mut func, value);
                            // Its functions use it.
                            self.globals.insert(name.clone(), self.unknown());
                            let got = self.aside(&mut func, value);
                            self.globals.remove(&name);
                            if let Ok((ty, _)) = &got {
                                let key = self.ty_key(*ty);
                                if self.filled.unsure() {
                                    self.spec.early.insert(guess.clone());
                                }
                                self.spec.guesses.insert(guess, key);
                            }
                            got
                        }
                    }
                }
                (Ok(_), None) => self.err(d.span, format!("`{name}` needs a type")),
                (Err(e), _) => Err(e),
            };
            match &got {
                Ok((ty, _)) if !ty.nullish() && *ty != Ty::Void => more = true,
                _ => failed.push(name.clone()),
            }
            self.found_type(&name, d.span, got, &mut first);
        }
        for name in self.asked_returns.take() {
            let Some(f) = self.decls.get(&name).copied().filter(|_| self.fns.contains_key(&name)) else { continue };
            let got = self.infer_fn(&name, f).map(|()| (self.fns[&name].ret, String::new()));
            self.found_type(&format!("%returns {name}"), f.span, got, &mut first);
        }
        match first {
            Some(e) if out.is_ok() => Err(e),
            _ => out,
        }
    }

    fn found_type(&mut self, name: &str, span: Span, got: R<(Ty, String)>, first: &mut Option<String>) {
        let e = match got {
            Ok((ty, _)) if !ty.nullish() && ty != Ty::Void => {
                let key = self.ty_key(if ty == Ty::Int { Ty::Num } else { ty });
                if self.filled.unsure() && !self.spec.guesses.contains_key(name) {
                    self.spec.early.insert(name.to_string());
                }
                self.spec.guesses.insert(name.to_string(), key);
                return;
            }
            Ok(_) => self.err::<()>(span, "this needs a type").unwrap_err(),
            Err(e) => e,
        };
        first.get_or_insert(e);
    }

    /// What an earlier compile found with `found_type`.
    fn named_guess(&self, name: &str) -> Option<Ty> {
        let key = self.spec.guesses.get(name)?.clone();
        Some(self.key_ty(&key))
    }

    /// Asks for the types of the library's function `name` if they were left
    /// out: the next compile has them.
    fn signed(&self, span: Span, name: &str) -> R<()> {
        if !self.unsigned.contains(name) {
            return Ok(());
        }
        self.wanted.borrow_mut().insert(name.to_string());
        self.err(span, format!("the types of `{name}` are in the next compile"))
    }

    fn binding(&self, pat: &ast::Pat) -> R<(String, Option<Ty>)> {
        match pat {
            ast::Pat::Ident(b) => {
                let ann = match &b.type_ann {
                    Some(t) => Some(self.ty(&t.type_ann)?),
                    None => None,
                };
                // `(x: T)`, where `T` is `void`.
                let ann = if ann == Some(Ty::Void) && !self.in_javascript { Some(Ty::Undef) } else { ann };
                let ann = if b.id.optional { ann.map(|t| self.optional(t)) } else { ann };
                Ok((b.id.sym.to_string(), ann))
            }
            // A parameter's default is used where the call leaves it out.
            ast::Pat::Assign(a) => self.binding(&a.left),
            ast::Pat::Rest(r) => match (&*r.arg, &r.type_ann) {
                (ast::Pat::Ident(b), Some(t)) => match self.ty(&t.type_ann)? {
                    t @ Ty::Arr(_) => Ok((b.id.sym.to_string(), Some(t))),
                    t @ Ty::Obj(c) if self.is_tuple(c) => Ok((b.id.sym.to_string(), Some(t))),
                    t if self.erases() && self.is_unknown(t) => Ok((b.id.sym.to_string(), Some(self.array(t)))),
                    // `...rest: Drop<F>` of an `F` that is not known.
                    t if !self.in_javascript && (self.is_unknown(t) || t == Ty::Void) => Ok((b.id.sym.to_string(), Some(self.array(self.unknown())))),
                    _ => self.err(r.span, "a rest parameter must be an array"),
                },
                (ast::Pat::Ident(b), None) => Ok((b.id.sym.to_string(), None)),
                _ => self.err(r.span, "only plain names can be declared"),
            },
            p => self.err(p.span(), "only plain names can be declared"),
        }
    }

    fn signature(&self, f: &ast::Function) -> R<Sig> {
        if f.is_async || f.is_generator {
            return self.err(
                f.span,
                "async functions and generators are not supported yet",
            );
        }
        let mut params = Vec::new();
        for p in &f.params {
            // A default is compiled where the call is, so it may not name
            // anything a caller could shadow.
            if let ast::Pat::Assign(a) = &p.pat {
                #[derive(Default)]
                struct Names(Option<Span>);
                impl swc_ecma_visit::Visit for Names {
                    fn visit_ident(&mut self, i: &ast::Ident) {
                        self.0.get_or_insert(i.span);
                    }
                }
                let mut names = Names::default();
                swc_ecma_visit::VisitWith::visit_with(&*a.right, &mut names);
                if let Some(span) = names.0 {
                    return self.err(span, "a parameter default cannot use variables yet");
                }
            }
            match self.binding(&p.pat)? {
                (_, Some(ty)) if ty != Ty::Void => params.push(ty),
                _ => return self.err(p.span, "a parameter needs a `number` or `boolean` type"),
            }
        }
        let ret = match &f.return_type {
            Some(t) => self.ty(&t.type_ann)?,
            None => Ty::Void,
        };
        let rest = matches!(f.params.last(), Some(p) if matches!(p.pat, ast::Pat::Rest(_)));
        let this = f.params.first().is_some_and(|p| applied::is_this(&p.pat));
        let tells = match (&f.return_type, f.params.first()) {
            (Some(t), Some(p)) => self.tells_of(&t.type_ann, p.pat.as_ident().map(|b| &*b.id.sym))?,
            _ => None,
        };
        Ok(Sig { params, ret, rest, infer: f.return_type.is_none(), this, tells })
    }

    fn pure(&self, name: &str) -> bool {
        self.fns.contains_key(name) && !self.spec.impure.contains(name)
    }

    fn int_version(&self, name: &str) -> bool {
        self.pure(name) && !self.spec.no_int.contains(name)
    }

    fn int_param(&self, name: &str, i: usize, ty: Ty) -> Ty {
        if ty == Ty::Num && !self.spec.num_params.contains(&(name.to_string(), i)) { Ty::Int } else { ty }
    }

    /// The same for functions with side effects, which have one version.
    fn plain_param(&self, name: &str, i: usize, ty: Ty) -> Ty {
        if name.starts_with("__") || self.pure(name) { ty } else { self.int_param(name, i, ty) }
    }

    fn int_ret(&self, name: &str) -> Ty {
        let ret = self.fns[name].ret;
        if ret == Ty::Num && !self.spec.num_returns.contains(name) { Ty::Int } else { ret }
    }

    /// The type a new local gets: an integer only in an integer version, and
    /// only until a later compile learned it holds other numbers too.
    fn local_ty(&self, func: &Func, name: &str, ty: Ty) -> Ty {
        if ty == Ty::Int && func.kind != Kind::Int { Ty::Num } else { self.guess_ty(func, name, ty) }
    }

    /// The same in a function of any kind, for a variable whose assignments
    /// all go through `demote`.
    fn guess_ty(&self, func: &Func, name: &str, ty: Ty) -> Ty {
        let key = (func.locals_key(), func.next_name(name));
        if ty == Ty::Int && self.spec.num_locals.contains(&key) { Ty::Num } else { ty }
    }

    /// Records that a variable holds a non-integer, for the next compile.
    fn demote(&mut self, func: &Func, var: &Var) {
        match var {
            Var::Local(n, Slot::Local) => self.spec.num_locals.insert((func.locals_key(), n.clone())),
            Var::Local(_, Slot::Param(i)) => {
                let name = func.params_key.clone().unwrap_or_else(|| func.name.clone());
                self.spec.num_params.insert((name, *i))
            }
            Var::Local(_, Slot::Boxed(_)) | Var::Global(_) => false,
        };
    }

    fn impure(&mut self, func: &Func) {
        self.spec.impure.insert(func.name.clone());
    }

    /// What `leave_out` restores.
    fn compiling(&self) -> (usize, usize, bool, bool, bool, bool) {
        (self.type_env.borrow().len(), self.probing, self.in_javascript, self.beginning, self.moving, self.making_method)
    }

    /// After the error `e` in a function: if it is only that an instance of a
    /// generic class is new, the next compile has that. This one goes on, to
    /// find others.
    fn leave_out(&mut self, e: String, state: (usize, usize, bool, bool, bool, bool)) -> R<()> {
        if !e.contains(": a new instance of ") {
            return Err(e);
        }
        self.back_to(state);
        self.postponed.get_or_insert(e);
        self.skipped += 1;
        Ok(())
    }

    fn back_to(&mut self, state: (usize, usize, bool, bool, bool, bool)) {
        self.type_env.borrow_mut().truncate(state.0);
        (self.probing, self.in_javascript, self.beginning, self.moving, self.making_method) = (state.1, state.2, state.3, state.4, state.5);
    }

    /// A function's versions: f64 (or plain), integer, and the wrapper.
    fn compile_fn(&mut self, name: &str, f: &ast::Function) -> R<String> {
        let kind = if self.pure(name) { Kind::Fallback } else { Kind::Plain };
        let mut out = self.function(name, f, kind)?;
        if self.int_version(name) {
            let int = self.function(name, f, Kind::Int)?;
            if self.int_version(name) {
                out.push_str(&int);
                out.push_str(&self.wrapper(name));
            }
        }
        Ok(out)
    }

    fn function(&mut self, name: &str, f: &ast::Function, kind: Kind) -> R<String> {
        // After an error that was put off, a function may not be declared.
        let Some(sig) = self.fns.get(name) else { return self.err(f.span, format!("`{name}` is not known")) };
        let ret = if kind == Kind::Int { self.int_ret(name) } else { sig.ret };
        let mut func = Func::new(name, kind, ret);
        let mut params = Vec::new();
        for (i, p) in f.params.iter().enumerate() {
            let (pname, ty) = self.binding(&p.pat)?;
            let ty = if kind == Kind::Int { self.int_param(name, i, ty.unwrap()) } else { self.plain_param(name, i, ty.unwrap()) };
            let wasm = format!("$p_{pname}");
            func.scopes[0].insert(pname, (wasm.clone(), ty, Slot::Param(i)));
            if decided::never_null(f, &p.pat) {
                func.never_null.insert(wasm.clone());
            }
            self.note_param(&mut func, &p.pat);
            params.push((wasm, ty));
        }
        let Some(body) = &f.body else {
            return self.err(f.span, "a function needs a body");
        };
        let stmts = self.keyed_body(f, body);
        self.begin_body(&mut func, &*stmts);
        func.scopes.push(HashMap::new());
        for s in stmts.iter() {
            self.stmt(&mut func, s)?;
            if func.dead {
                break;
            }
        }
        self.fall_off(&mut func);
        if kind == Kind::Int {
            let any_int = ret == Ty::Int || params.iter().chain(&func.locals).any(|(_, t)| *t == Ty::Int);
            if !any_int {
                self.spec.no_int.insert(name.to_string());
            }
            return Ok(self.render("", &format!("i_{name}"), &params, &func));
        }
        Ok(self.render("", &format!("f_{name}"), &params, &func))
    }

    /// `$w_<name>` takes f64 arguments like `$f_<name>` and runs the integer
    /// version when every `number` argument is an integer and nothing
    /// overflows, the f64 version otherwise.
    fn wrapper(&self, name: &str) -> String {
        let sig = &self.fns[name];
        let ret = self.int_ret(name);
        let mut out = format!("(func $w_{name}");
        for (i, t) in sig.params.iter().enumerate() {
            let _ = write!(out, " (param $a{i} {})", self.wt(*t));
        }
        if sig.ret != Ty::Void {
            let _ = write!(out, " (result {})", self.wt(sig.ret));
        }
        out.push('\n');
        let ints: Vec<usize> =
            (0..sig.params.len()).filter(|&i| self.int_param(name, i, sig.params[i]) == Ty::Int).collect();
        for i in &ints {
            let _ = writeln!(out, "(local $c{i} i32)");
        }
        out.push_str("block $slow\n");
        for i in &ints {
            // Not an i32, or -0.
            let _ = writeln!(
                out,
                "local.get $a{i}\ni32.trunc_sat_f64_s\nlocal.tee $c{i}\nf64.convert_i32_s\nlocal.get $a{i}\nf64.ne\n\
                 local.get $a{i}\ni64.reinterpret_f64\ni64.const 0x8000000000000000\ni64.eq\ni32.or\nbr_if $slow"
            );
        }
        out.push_str("block $fail\n");
        match sig.ret {
            Ty::Void => out.push_str("try_table (catch $int_overflow $fail)\n"),
            r => {
                let _ = writeln!(
                    out,
                    "try_table (result {}) (catch $int_overflow $fail)",
                    self.wt(r)
                );
            }
        }
        for i in 0..sig.params.len() {
            let _ = writeln!(out, "local.get ${}{i}", if ints.contains(&i) { "c" } else { "a" });
        }
        let _ = writeln!(out, "call $i_{name}");
        if ret == Ty::Int {
            out.push_str("f64.convert_i32_s\n");
        }
        out.push_str("end\nreturn\nend\nend\n");
        for i in 0..sig.params.len() {
            let _ = writeln!(out, "local.get $a{i}");
        }
        let _ = writeln!(out, "call $f_{name}\n)");
        out
    }

    /// The type of `let x;` in TypeScript: `undefined` or one of the types
    /// that it is given, as far as earlier compiles found them.
    fn evolving_type(&mut self, func: &Func, name: &str, d: &ast::VarDeclarator) -> Option<Ty> {
        if self.in_javascript {
            return None;
        }
        // What a function in this one gives it is not looked at.
        if func.assigned_inside.contains(name) {
            return Some(self.unknown());
        }
        let guess = evolving_name(&func.name, d.span);
        if d.definite {
            self.split.insert(guess.clone());
        }
        match self.spec.guesses.get(&guess).cloned() {
            Some(key) => {
                let ty = self.key_ty(&key);
                // One that `own_name.rs` split is given its value at once.
                Some(if d.definite { ty } else { self.union_of(vec![Ty::Undef, ty]) })
            }
            None => {
                self.unsure.push(guess);
                Some(self.unknown())
            }
        }
    }

    fn is_null_var(&self, func: &Func, d: &ast::VarDeclarator, kind: ast::VarDeclKind) -> bool {
        !self.in_javascript && !func.name.starts_with("__") && filled::begins_null(d, kind)
    }

    /// The type of `let x = null;`: `null` or one of the types that it is
    /// given.
    fn null_type(&mut self, func: &Func, name: &str, d: &ast::VarDeclarator, kind: ast::VarDeclKind) -> Option<Ty> {
        if !self.is_null_var(func, d, kind) {
            return None;
        }
        self.evolving_type(func, name, d).map(|t| if self.is_unknown(t) { t } else { self.union_of(vec![Ty::Null, self.non_nullish_undefined(t)]) })
    }

    /// Whether the type of variable `target` is not known yet.
    fn evolves(&self, func: &Func, target: &ast::Expr) -> bool {
        let ast::Expr::Ident(i) = strip(target) else { return false };
        let Some((key, _)) = self.var_key(func, &i.sym) else { return false };
        let of = if func.binding(&i.sym).is_some() { func.name.clone() } else { String::new() };
        self.evolving.get(&(of, key)).is_some_and(|g| self.unsure.contains(g))
    }

    /// Whether variable `target` was a `const` without a type that is given
    /// its value here: nothing else says what the value should be.
    fn is_split(&self, func: &Func, target: &ast::Expr) -> bool {
        let ast::Expr::Ident(i) = strip(target) else { return false };
        let Some((key, _)) = self.var_key(func, &i.sym) else { return false };
        let of = if func.binding(&i.sym).is_some() { func.name.clone() } else { String::new() };
        self.evolving.get(&(of, key)).is_some_and(|g| self.split.contains(g))
    }

    /// Notes that such a variable is given a `got`.
    fn evolve(&mut self, func: &Func, target: &ast::Expr, got: Ty) {
        let ast::Expr::Ident(i) = strip(target) else { return };
        let Some((key, _)) = self.var_key(func, &i.sym) else { return };
        let of = if func.binding(&i.sym).is_some() { func.name.clone() } else { String::new() };
        let Some(guess) = self.evolving.get(&(of, key)).cloned() else { return };
        let got = match got {
            Ty::Int => Ty::Num,
            Ty::Void => Ty::Undef,
            t => t,
        };
        let known = self.spec.guesses.get(&guess).cloned().map(|k| self.key_ty(&k));
        // What an async function gives is known one compile later.
        let known = known.filter(|k| !(self.relearn && self.split.contains(&guess) && *k != got && matches!((k, got), (Ty::Fn(_), Ty::Fn(_)))));
        // It may be unknown only because the variable is.
        if self.unsure.contains(&guess) && self.is_unknown(got) || known.is_some_and(|k| self.assignable(self.union_of(vec![Ty::Undef, k]), got)) {
            return;
        }
        let ty = known.map_or(got, |k| self.union_of(vec![k, got]));
        let key = self.ty_key(ty);
        self.unsure.push(guess.clone());
        if self.filled.unsure() && self.split.contains(&guess) && !self.spec.guesses.contains_key(&guess) {
            self.spec.early.insert(guess.clone());
        }
        self.spec.guesses.insert(guess, key);
    }

    /// The value of `let x: T;`. `local` is its name if it is a local, which
    /// may be an integer.
    fn default_value(&self, func: &mut Func, span: Span, ann: Option<Ty>, local: Option<&str>) -> R<Ty> {
        match ann {
            Some(Ty::Num) if local.is_some_and(|name| self.local_ty(func, name, Ty::Int) == Ty::Int) => {
                func.emit("i32.const 0");
                Ok(Ty::Int)
            }
            Some(Ty::Num) => {
                func.emit("f64.const 0");
                Ok(Ty::Num)
            }
            Some(Ty::Bool) => {
                func.emit("i32.const 0");
                Ok(Ty::Bool)
            }
            Some(t @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))) => {
                func.emit("ref.null none");
                Ok(t)
            }
            Some(t) if t != Ty::Void => {
                // Read only after an assignment, unless it may be undefined.
                func.emit(self.zero(t));
                Ok(t)
            }
            _ => self.err(span, "a variable without a value needs a type"),
        }
    }

    fn check(&self, span: Span, want: Ty, got: Ty) -> R<()> {
        if self.assignable(want, got) {
            Ok(())
        } else {
            self.null_fits(want, got);
            if !self.in_javascript {
                if self.takes_undefined(got) && self.assignable(want, self.non_nullish_undefined(got)) {
                    self.partial[1].set(true);
                }
                self.merge(want, got);
                if self.erases() && matches!(got, Ty::Arr(_)) && self.record_value(want).is_some_and(|v| self.is_unknown(v)) {
                    self.any_records.set(true);
                }
                if let (Ty::Arr(w), Ty::Arr(g), true) = (want, got, self.erases()) {
                    if let (Ty::Obj(a), Ty::Obj(b)) = (self.elem(w), self.elem(g)) {
                        let instance = |c: usize| self.classes[c].generic.as_ref().filter(|_| self.classes[c].object.is_some());
                        if let (Some((a, to)), Some((b, from))) = (instance(a), instance(b)) {
                            let any = |t: &Ty| self.is_unknown(*t);
                            if a == b && !a.starts_with("__") && to.iter().zip(from).all(|(t, f)| t == f || any(t) || any(f)) {
                                self.any_instances.borrow_mut().insert(a.clone());
                            }
                        }
                    }
                }
                if let (Ty::Arr(w), Ty::Arr(g)) = (want, got) {
                    if let (Ty::Obj(b), Ty::Union(u)) = (self.elem(w), self.elem(g)) {
                        let under = |t: &Ty| matches!(t, Ty::Obj(c) if self.classes[*c].object.is_none() && self.subclass(*c, b));
                        if self.classes[b].object.is_none() && self.members(u).iter().all(under) {
                            self.above.borrow_mut().insert(self.ty_key(Ty::Union(u)), self.ty_key(Ty::Obj(b)));
                        }
                    }
                }
            }
            self.err(
                span,
                format!("expected {}, found {}", self.tn(want), self.tn(got)),
            )
        }
    }

    /// Whether union `got` can hold a function that needs another type to be
    /// one of union `want`.
    fn other_function(&self, want: Ty, got: Ty) -> bool {
        let (Ty::Union(w), Ty::Union(g)) = (want, got) else { return false };
        let want = self.members(w);
        !self.in_javascript && want.iter().any(|m| matches!(m, Ty::Fn(_))) && self.members(g).iter().any(|m| matches!(m, Ty::Fn(_)) && !want.contains(m))
    }

    /// Turns the record of type `got` on the stack into an object of class `c`
    /// with what it holds.
    fn fields_of_record(&self, func: &mut Func, span: Span, c: usize, got: Ty) -> R<()> {
        // What the record does not have, the object does not either.
        for (name, t) in self.named(c) {
            if self.takes_undefined(*t) && !func.name.starts_with("__") {
                self.left_out.borrow_mut().insert((self.classes[c].name.clone(), name.clone()));
            }
        }
        self.coerce(func, span, self.unknown(), got)?;
        self.take(func, Ty::Obj(c));
        Ok(())
    }

    /// Checks `got` against `want` and converts an integer to an f64. An f64
    /// where an integer is wanted happens only in a compile that has already
    /// recorded the variable as f64 for the next one, whose output is thrown away.
    fn coerce(&self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<()> {
        if self.is_unknown(got) && !self.is_unknown(want) && want != Ty::Void {
            self.take(func, want);
            if want == Ty::Int {
                func.emit("i32.trunc_sat_f64_s");
            }
            return Ok(());
        }
        // An `any` where an `object | null` is expected.
        if self.is_unknown(want) && self.is_unknown(got) && self.wt(want) == self.wt(got) {
            return Ok(());
        }
        if self.loose_arrays(func) && want != Ty::Void && got != Ty::Void && !self.assignable(want, got) {
            if self.is_unknown(want) && self.is_unknown(got) {
                // One of them is without `null` or `undefined`, after a test.
                return Ok(());
            }
            // JavaScript finds out as it runs.
            let unknown = self.unknown();
            self.coerce(func, span, unknown, got)?;
            return self.coerce(func, span, want, unknown);
        }
        if got == Ty::Void && !self.in_javascript && (want == Ty::Undef || self.takes_undefined(want)) {
            // `[f()]`, where `f` gives nothing.
            func.emit(self.undefined_of(want));
            return Ok(());
        }
        if let (Ty::Union(_), Ty::Str, false) = (want, got, self.in_javascript) {
            if self.takes_undefined(want) {
                if !self.is_unknown(want) {
                    self.char_reads.set((self.char_reads.get().0, true));
                }
                if self.spec.no_char && !func.name.starts_with("__") {
                    let t = func.temp(Ty::Str);
                    func.emit(&format!("local.tee {t}\nglobal.get $no_char\nref.eq\nif (result eqref)\nglobal.get $undef\nelse\nlocal.get {t}\nend"));
                    return Ok(());
                }
            }
        }
        // `{ limit?: number }` of a `Record<string, number>`.
        if let (Ty::Obj(c), Ty::Obj(_), false) = (want, got, self.in_javascript) {
            let fields = &self.classes[c].fields;
            if self.classes[c].object.is_some() && !fields.is_empty() && self.record_value(want).is_none()
                && self.record_value(got).is_some_and(|v| self.named(c).all(|f| self.takes_undefined(f.1) && (self.is_unknown(v) || self.assignable(f.1, v))))
            {
                return self.fields_of_record(func, span, c, got);
            }
        }
        // A `Stack<T>`, which extends `Array<T>`, as a `T[]`.
        if let (Ty::Arr(_), Ty::Obj(c), Some((i, items))) = (want, got, self.list_of(got)) {
            func.emit(&self.get_field(c, i));
            return self.coerce(func, span, want, items);
        }
        // The same for a `string | T[]`.
        if let (Ty::Union(u), Ty::Obj(c), Some((i, items)), false) = (want, got, self.list_of(got), self.is_unknown(want)) {
            let all = self.members(u);
            if all.contains(&items) && !all.iter().any(|t| matches!(t, Ty::Obj(_)) && self.assignable(*t, got)) {
                func.emit(&self.get_field(c, i));
                return self.coerce(func, span, want, items);
            }
        }
        match (want, got) {
            (Ty::Opt, Ty::Opt) | (Ty::Num, Ty::Opt) => return Ok(()),
            (Ty::Opt, Ty::Int) => {
                func.emit("f64.convert_i32_s");
                return Ok(());
            }
            (Ty::Opt, Ty::Num) => {
                Self::to_opt(func);
                return Ok(());
            }
            (Ty::Opt, Ty::Undef) => {
                func.emit("drop");
                func.emit(opt::UNDEFINED);
                return Ok(());
            }
            // One of numbers and `undefined`.
            (Ty::Opt, Ty::Union(_)) if self.assignable(want, got) => {
                func.emit("call $opt_take");
                return Ok(());
            }
            _ => {}
        }
        if self.is_begun_null(want, got) {
            // `n = n.next`, which can be `null`, of an object that began empty.
            let t = func.temp(got);
            func.emit(&format!("local.tee {t}\nref.test (ref $Und)\nif (result eqref)\nref.null none\nelse\nlocal.get {t}\nend"));
            self.take(func, want);
            return Ok(());
        }
        if !self.assignable(want, got) && self.flow_by_strings(want, got) {
            // Both are an `eqref`, or `got` becomes one as it is.
            return Ok(());
        }
        // `codec.write(w, v)` for each of the codecs that `codec` can be, a
        // `Codec<any>` in the source: `v` is what this one takes.
        if let (Ty::Union(u), true, false) = (got, self.one_of > 0, self.in_javascript || self.assignable(want, got)) {
            let all = self.members(u);
            let there = |t: Ty| all.contains(&if t == Ty::Int { Ty::Num } else { t });
            match want {
                Ty::Union(w) if self.members(w).into_iter().all(there) => return Ok(()),
                Ty::Opt if there(Ty::Num) && there(Ty::Undef) => {
                    func.emit("call $opt_take");
                    return Ok(());
                }
                t if there(t) => {
                    self.take(func, want);
                    return Ok(());
                }
                _ => {}
            }
        }
        if !self.in_javascript && !func.name.starts_with("__") && self.copied_functions(got, want) {
            self.coerce(func, span, self.unknown(), got)?;
            self.take(func, want);
            return Ok(());
        }
        if let Some(to) = self.fits_with_any(func, want, got) {
            // `const tail = { id: win.setTimeout(f) }` with a `win: any`.
            self.flow(to, got);
            return Ok(());
        }
        self.check(span, want, got)?;
        self.flow(want, got);
        if self.other_function(want, got) {
            self.take(func, want);
            return Ok(());
        }
        match (want, got) {
            (Ty::Fn(_), Ty::Fn(_) | Ty::Obj(_)) => func.code.push_str(&self.convert(got, want)),
            (Ty::Obj(_) | Ty::Union(_), Ty::Obj(_)) if self.promise_goes(want, got).is_some() => func.code.push_str(&self.convert(got, want)),
            (Ty::Union(u), Ty::Fn(_)) => {
                let to = self.members(u).into_iter().find(|m| *m == got);
                let to = to.or_else(|| self.members(u).into_iter().find(|m| *m != Ty::Null && self.assignable(*m, got)));
                func.code.push_str(&self.convert(got, to.unwrap_or(got)));
            }
            (Ty::Union(_), g) if !matches!(g, Ty::Union(_)) => self.to_union(func, g),
            (Ty::Obj(_), Ty::Union(_)) => func.code.push_str(&self.convert(got, want)),
            (Ty::Num, Ty::Int) => func.emit("f64.convert_i32_s"),
            (Ty::Int, Ty::Num) => func.emit("i32.trunc_sat_f64_s"),
            _ => {}
        }
        Ok(())
    }

    /// Compiles `e` aside, so code can go before it once its type is known.
    fn aside(&mut self, func: &mut Func, e: &ast::Expr) -> R<(Ty, String)> {
        let before = std::mem::take(&mut func.code);
        let ty = self.expr(func, e);
        let code = std::mem::replace(&mut func.code, before);
        Ok((ty?, code))
    }

    fn aside_hint(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<(Ty, String)> {
        let before = std::mem::take(&mut func.code);
        let (labels, finally, scopes) = (func.labels.len(), func.finally.len(), func.scopes.len());
        let (loops, bounds, each) = (func.loops.len(), func.bounds.len(), func.each_of.len());
        let left_out = self.left_out.borrow().clone();
        let ty = self.expr_hint(func, e, hint);
        if ty.is_err() {
            // What does not compile leaves no fields out.
            *self.left_out.borrow_mut() = left_out;
            // It stopped inside of these.
            func.labels.truncate(labels);
            func.finally.truncate(finally);
            func.scopes.truncate(scopes);
            func.loops.truncate(loops);
            func.bounds.truncate(bounds);
            func.each_of.truncate(each);
        }
        let code = std::mem::replace(&mut func.code, before);
        Ok((ty?, code))
    }

    /// A number literal: an i32 in an integer version when it is one.
    fn number(func: &mut Func, v: f64) -> Ty {
        if func.kind == Kind::Int && v.fract() == 0.0 && v >= i32::MIN as f64 && v <= i32::MAX as f64 && !(v == 0.0 && v.is_sign_negative()) {
            func.emit(&format!("i32.const {}", v as i32));
            Ty::Int
        } else {
            func.emit(&format!("f64.const {}", f64_text(v)));
            Ty::Num
        }
    }

    /// Integer `+`, `-` or `*` on the two i32s on the stack; throws when the
    /// result is not an i32 or is -0.
    fn int_op(func: &mut Func, op: &str) {
        func.emit(
            "local.set $tb\nlocal.tee $ta\ni64.extend_i32_s\nlocal.get $tb\ni64.extend_i32_s",
        );
        func.emit(op);
        func.emit("local.tee $t64\nlocal.get $t64\ni32.wrap_i64\ni64.extend_i32_s\ni64.ne");
        if op == "i64.mul" {
            // 0 times a negative number is -0.
            func.emit("local.get $t64\ni64.eqz\nlocal.get $ta\nlocal.get $tb\ni32.or\ni32.const 0\ni32.lt_s\ni32.and\ni32.or");
        }
        func.emit("if\nthrow $int_overflow\nend\nlocal.get $t64\ni32.wrap_i64");
    }

    /// Notes which kind of file `span` is in, and gives what it was before.
    fn enter(&mut self, span: Span) -> bool {
        let before = self.in_javascript;
        if !self.javascript.is_empty() && !span.is_dummy() {
            let span = modules::original(span);
            // The files are in order, and none is in another.
            let after = self.javascript.partition_point(|f| f.lo <= span.lo);
            self.in_javascript = after > 0 && self.javascript[after - 1].contains(span);
        }
        before
    }

    fn stmt(&mut self, func: &mut Func, s: &ast::Stmt) -> R<()> {
        let before = self.enter(s.span());
        let state = self.compiling();
        let scopes = func.scopes.len();
        let start = (func.code.len(), func.labels.len(), func.finally.len(), func.loops.len(), func.bounds.len(), func.each_of.len());
        func.dead = false;
        // What a read in the statement before was asked for ends there.
        func.missing = records::Missing::Trap;
        let stop = self.may_stop(func);
        let mut r = self.with_queried(func, |this, func| this.stmt_in(func, s));
        if let Some(stop) = stop {
            let dead = func.dead && matches!(s, ast::Stmt::Block(_) | ast::Stmt::If(_));
            func.dead = false;
            r = self.or_stop(func, s, stop, r);
            func.dead |= dead;
            self.in_javascript = before;
            return r;
        }
        func.dead &= matches!(s, ast::Stmt::Block(_) | ast::Stmt::If(_));
        // In JavaScript, others may need new instances of generic classes as
        // well. What comes after one that does can have any error.
        if let Err(e) = &r {
            if self.in_javascript && self.probing == 0 && (self.missed > 0 || e.contains(": a new instance of ")) {
                self.postponed.get_or_insert_with(|| e.clone());
                self.missed += 1;
                func.labels.truncate(start.1);
                func.finally.truncate(start.2);
                func.scopes.truncate(scopes);
                func.loops.truncate(start.3);
                func.bounds.truncate(start.4);
                func.each_of.truncate(start.5);
                self.back_to(state);
                func.dead = false;
                r = Ok(());
            }
        }
        // A function for types that nothing may ever have.
        if r.is_err() && !self.in_javascript && self.deepest {
            func.code.truncate(start.0);
            func.labels.truncate(start.1);
            func.finally.truncate(start.2);
            func.scopes.truncate(scopes);
            func.loops.truncate(start.3);
            func.bounds.truncate(start.4);
            func.each_of.truncate(start.5);
            let error = Box::new(ast::Expr::Call(ast::CallExpr {
                span: s.span(),
                callee: ast::Callee::Expr(Box::new(records::ident("__tooDeep", s.span()))),
                ..Default::default()
            }));
            r = self.throw(func, &ast::ThrowStmt { span: s.span(), arg: error });
            func.dead = true;
        }
        if let (Err(e), false, false) = (&r, self.unsure.is_empty() && !self.may_be_filled() && !self.unlearned.get(), self.in_javascript) {
            self.postponed.get_or_insert_with(|| e.clone());
            self.skipped += 1;
            // It stopped inside of these.
            func.labels.truncate(start.1);
            func.finally.truncate(start.2);
            func.scopes.truncate(scopes);
            func.loops.truncate(start.3);
            func.bounds.truncate(start.4);
            func.each_of.truncate(start.5);
            if self.may_be_filled() {
                self.fill_inside(func, s);
            }
            r = Ok(());
        }
        self.in_javascript = before;
        r
    }

    fn stmt_in(&mut self, func: &mut Func, s: &ast::Stmt) -> R<()> {
        use ast::Stmt as S;
        match s {
            S::Empty(_) => {}
            S::Block(b) => {
                func.scopes.push(HashMap::new());
                let bounds = func.bounds.len();
                self.stmts(func, &b.stmts)?;
                func.bounds.truncate(bounds);
                func.scopes.pop();
            }
            S::Decl(ast::Decl::Var(v)) => {
                for d in &v.decls {
                    let (name, ann) = self.binding(&d.name)?;
                    let var = v.kind == ast::VarDeclKind::Var;
                    if self.unit_decl(func, d, &name)? {
                        continue;
                    }
                    if var && self.var_declared(func, &name) {
                        if let Some(init) = &d.init {
                            self.assign_var(func, d.span, &name, (**init).clone())?;
                        }
                        continue;
                    }
                    let ann = ann.or_else(|| self.record_var(func, &name, d)).or_else(|| self.filled_type(func, d)).or_else(|| self.null_type(func, &name, d, v.kind));
                    let mut stored = Ty::Void;
                    let mut group = false;
                    let mut perhaps = None;
                    let ty = match &d.init {
                        Some(init) => {
                            // An int32 is kept as an i32 in functions of every kind.
                            let int = func.kind != Kind::Int && !var && !func.captured.contains(&name);
                            let got = if int && matches!(ann, None | Some(Ty::Num)) && self.is_int32(func, init) {
                                self.operand32(func, init)?;
                                Ty::Int
                            } else {
                                let mut missing = func.tested.missing(&name);
                                // A group that took no part is missed where it is used.
                                group = missing == records::Missing::Trap && ann.is_none() && self.is_group(func, init)?;
                                // `const x = xs[i]; return x;` for a `T | undefined`.
                                let given = missing == records::Missing::Trap
                                    && ann.is_none()
                                    && !group
                                    && !self.in_javascript
                                    && func.infer_ret.is_none()
                                    && !func.name.starts_with("__")
                                    && (func.tested.returned(&name) && self.takes_undefined(func.ret) || func.tested.early(&name))
                                    && matches!(strip(init), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(_), .. }));
                                func.perhaps.remove(&name);
                                if group || given {
                                    missing = records::Missing::Undefined;
                                }
                                let mut got = self.init(func, init, ann, missing)?;
                                func.past_end.remove(&name);
                                if missing == records::Missing::Undefined && ann.is_none() && !given && !self.in_javascript && !func.name.starts_with("__") && self.takes_undefined(got) {
                                    // Whether the elements themselves can be `undefined`.
                                    if matches!(self.type_aside(func, init), Ok(t) if !self.takes_undefined(t)) {
                                        func.past_end.insert(name.clone());
                                    }
                                }
                                // `const r = f();` in a generic function, where `f` gives nothing.
                                if got == Ty::Void && ann.is_none() && !self.in_javascript && matches!(strip(init), ast::Expr::Call(_)) {
                                    func.emit("global.get $undef");
                                    got = Ty::Undef;
                                }
                                if given && self.takes_undefined(got) {
                                    perhaps = Some(self.non_nullish_undefined(got)).filter(|t| *t != got);
                                    func.perhaps.insert(name.clone());
                                }
                                if group && !self.in_javascript && !func.name.starts_with("__") {
                                    func.perhaps.insert(name.clone());
                                }
                                got
                            };
                            stored = got;
                            // A part of a `[data?: undefined, delay?: number]` has one.
                            let part = !self.in_javascript && matches!(strip(init), ast::Expr::Member(_));
                            let bare = got.nullish() && ann.is_none();
                            if bare && !part && v.kind != ast::VarDeclKind::Const && !self.in_javascript {
                                return self.err(d.span, format!("`{name}` needs a type"));
                            }
                            // `typeof x === "object" ? x.mode : undefined` of an `x`
                            // that only is a number.
                            let mut ty = ann.unwrap_or(if bare && self.in_javascript { self.unknown() } else { got });
                            if ty.numeric() && got.numeric() {
                                ty = if int { self.guess_ty(func, &name, got) } else { self.local_ty(func, &name, got) };
                            }
                            self.coerce(func, init.span(), ty, got)?;
                            ty
                        }
                        None => {
                            let ann = ann.or_else(|| self.evolving_type(func, &name, d));
                            self.default_value(func, d.span, ann, Some(&name))?
                        }
                    };
                    if var {
                        self.bind_var(func, &name, ty, d.init.is_some());
                    } else {
                        self.bind_local(func, &name, ty);
                    }
                    if ann.is_none() && d.init.is_none() && !self.in_javascript || self.is_null_var(func, d, v.kind) {
                        if let Some((key, _)) = self.var_key(func, &name) {
                            self.evolving.insert((func.name.clone(), key), evolving_name(&func.name, d.span));
                        }
                    }
                    self.note_filled(func, &name, d, false);
                    self.note_variable(func, &name, d);
                    self.note_link(func, &name, v.kind, d);
                    self.note_held(func, &name, v.kind, d);
                    if d.init.is_some() {
                        let name = ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), d.span));
                        self.narrow_assigned(func, &name, stored);
                        if let (ast::VarDeclKind::Const, Some(init), Some((key, _))) = (v.kind, &d.init, self.var_key(func, name.as_ident().map_or("", |i| &i.sym))) {
                            self.note_never_true(func, key, stored, init);
                        }
                        if let Some(key) = group.then(|| self.var_key(func, name.as_ident().map_or("", |i| &i.sym))).flatten() {
                            func.narrow_to(vec![(key.0, Ty::Str)]);
                        }
                        if let Some(t) = perhaps {
                            if let Some(key) = self.var_key(func, name.as_ident().map_or("", |i| &i.sym)) {
                                func.narrow_to(vec![(key.0, t)]);
                            }
                        }
                    }
                }
            }
            S::Decl(ast::Decl::Class(c)) => return self.err(c.class.span, "a class in a function cannot use the function's variables yet"),
            S::Decl(d) => return self.err(d.span(), "only top-level functions are supported yet"),
            S::Return(r) if func.infer_ret.is_some() => {
                let ty = match &r.arg {
                    Some(e) => match self.expr(func, e)? {
                        Ty::Int => Ty::Num,
                        t => t,
                    },
                    None => Ty::Void,
                };
                let empty = !self.in_javascript && matches!(r.arg.as_deref().map(strip), Some(ast::Expr::Array(a)) if a.elems.is_empty());
                let before = std::mem::replace(&mut func.empty_ret, empty);
                func.literal_ret.0 &= !self.in_javascript && !func.name.starts_with("__") && r.arg.as_deref().is_some_and(|e| strip(e).is_object());
                let wider = match (func.literal_ret, func.infer_ret.flatten(), ty) {
                    ((true, same), Some(so_far), ty) => self.with_literal(r.span, so_far, ty, same)?,
                    _ => None,
                };
                func.literal_ret.1 |= wider.is_some();
                let all = match func.infer_ret.flatten() {
                    None => ty,
                    Some(_) if wider.is_some() => wider.expect("just checked"),
                    Some(t @ Ty::Arr(_)) if empty => {
                        func.empty_ret = before;
                        t
                    }
                    Some(Ty::Arr(_)) if before && matches!(ty, Ty::Arr(_)) => ty,
                    Some(t) if t == ty => t,
                    Some(Ty::Void) if ty != Ty::Void => self.optional(ty),
                    Some(t) if ty == Ty::Void => self.optional(t),
                    Some(t) => self.joined(t, ty),
                };
                func.infer_ret = Some(Some(all));
                func.emit("unreachable");
            }
            S::Return(r) => {
                match (&r.arg, func.ret) {
                    (None, Ty::Void) => {}
                    // `return f();`, where `f` gives nothing either.
                    (Some(e), Ty::Void) if matches!(strip(e), ast::Expr::Call(_)) => self.effect(func, e)?,
                    // `const r = f(); return r;` where `R` is void.
                    (Some(e), Ty::Void) if matches!(strip(e), ast::Expr::Ident(i) if !self.in_javascript || i.sym.starts_with('%')) => self.effect(func, e)?,
                    // `return void f();`, `return ok ? f() : g();`
                    (Some(e), Ty::Void) if !self.in_javascript && matches!(strip(e), ast::Expr::Unary(u) if u.op == ast::UnaryOp::Void) || matches!(self.type_aside(func, e), Ok(Ty::Void | Ty::Undef)) => self.effect(func, e)?,
                    // `each(([o]) => o.x = 3)`: what calls it takes nothing.
                    (Some(e), Ty::Void) if self.in_javascript => self.effect(func, e)?,
                    (None, ret) if self.takes_undefined(ret) => func.emit(self.undefined_of(ret)),
                    (Some(e), ret) if ret != Ty::Void => {
                        let perhaps = matches!(strip(e), ast::Expr::Ident(i) if self.is_perhaps(func, &i.sym)) && self.takes_undefined(ret);
                        let ty = if perhaps { self.expr_raw(func, e)?.0 } else if func.name.starts_with("__") { self.expr_hint(func, e, Some(ret))? } else { self.init(func, e, Some(ret), records::Missing::Trap)? };
                        if leaves_int(ret, ty) {
                            self.spec.num_returns.insert(func.name.clone());
                        }
                        if ty == Ty::Void && self.takes_undefined(ret) {
                            func.emit(self.undefined_of(ret));
                        } else {
                            self.coerce(func, e.span(), ret, ty)?;
                        }
                    }
                    _ => {
                        return self.err(
                            r.span,
                            format!("this function returns {}", self.tn(func.ret)),
                        );
                    }
                }
                Self::leave(func);
            }
            S::If(i) if (func.resume.is_none() || resume::suspends(s) == 0) && self.decided(func, &i.test).is_some() => {
                let arm = if self.decided(func, &i.test) == Some(true) { Some(&i.cons) } else { i.alt.as_ref() };
                if let Some(arm) = arm {
                    self.stmt(func, arm)?;
                    func.dead |= func.leaves(arm);
                }
            }
            S::If(i) => {
                let (yes, no) = (
                    self.facts(func, &i.test, false),
                    self.facts(func, &i.test, true),
                );
                if Self::suspending(func, s) {
                    self.cond_or_resume(func, &i.test, resume::suspends(&*i.cons))?;
                } else {
                    self.cond(func, &i.test)?;
                }
                let (narrow_yes, narrow_no) = (
                    self.narrowings(func, &i.test, false),
                    self.narrowings(func, &i.test, true),
                );
                func.emit("if");
                func.labels.push(Label::Other);
                let bounds = func.bounds.len();
                let before = func.narrow.clone();
                func.bounds.extend(yes);
                func.narrow_to(narrow_yes);
                // Each branch can call `super`.
                let before_cons = func.inits_done;
                self.stmt(func, &i.cons)?;
                let made = func.inits_done;
                if i.alt.is_some() || func.leaves(&i.cons) {
                    func.inits_done = before_cons;
                }
                func.bounds.truncate(bounds);
                let after_cons = std::mem::replace(&mut func.narrow, before);
                func.narrow_to(narrow_no);
                if let Some(alt) = &i.alt {
                    func.emit("else");
                    func.bounds.extend(no.clone());
                    self.stmt(func, alt)?;
                    func.bounds.truncate(bounds);
                }
                func.inits_done |= made && i.alt.is_some();
                if !func.leaves(&i.cons) {
                    func.narrow = match &i.alt {
                        Some(alt) if func.leaves(alt) => after_cons,
                        _ => self.merged(after_cons, std::mem::take(&mut func.narrow)),
                    };
                }
                func.labels.pop();
                func.emit("end");
                func.dead = false;
                if i.alt.is_none() && func.leaves(&i.cons) {
                    // The rest of the block runs only when the test failed.
                    func.bounds.extend(no);
                }
            }
            S::While(w) => self.lp(func, None, Some(&w.test), None, &w.body, None, &[])?,
            S::For(f) => {
                let each = records::each_of(f);
                // Not where the body moves on by itself, or changes the array's variable.
                let set = captures::assigned(&*f.body);
                let same = |e: &records::Each| !set.contains(&e.i) && !matches!(strip(&e.xs), ast::Expr::Ident(x) if set.contains(&*x.sym));
                func.each_of.push(each.filter(same));
                func.scopes.push(HashMap::new());
                // The cells of `let` variables that closures capture: each
                // pass has its own, which starts with the last one's value.
                let mut fresh = Vec::new();
                let guarded = Self::suspending(func, s);
                if guarded {
                    Self::guard(func);
                }
                let fits = if guarded { None } else { self.counter_start(func, f)? };
                match &f.init {
                    _ if fits.is_some() => {}
                    Some(ast::VarDeclOrExpr::VarDecl(v)) => {
                        self.stmt(func, &S::Decl(ast::Decl::Var(v.clone())))?;
                        if v.kind == ast::VarDeclKind::Let {
                            fresh = func.scopes.last().unwrap().values().filter_map(|(cell, _, slot)| match slot {
                                Slot::Boxed(b) => Some((cell.clone(), *b)),
                                _ => None,
                            }).collect();
                            fresh.sort();
                        }
                    }
                    Some(ast::VarDeclOrExpr::Expr(e)) => self.effect(func, e)?,
                    None => {}
                }
                let counter = self.string_counter(func, f);
                // What closures in the initializer captured is not the first pass's.
                renew_cells(func, &fresh);
                if guarded {
                    Self::unguard(func);
                }
                let int_counter = if guarded { None } else { self.int_counter(func, f)? };
                if let Some(fits) = &fits {
                    func.emit(&format!("local.get {fits}\nif"));
                    func.labels.push(Label::Other);
                }
                func.counter = int_counter;
                self.lp(func, None, f.test.as_deref(), f.update.as_deref(), &f.body, counter, &fresh)?;
                if fits.is_some() {
                    func.labels.pop();
                    func.emit("end");
                }
                func.each_of.pop();
                func.scopes.pop();
            }
            S::DoWhile(d) => self.lp(func, Some(&d.test), None, None, &d.body, None, &[])?,
            S::Break(b) => self.break_or_continue(func, b.span, b.label.as_ref(), true)?,
            S::Continue(c) => self.break_or_continue(func, c.span, c.label.as_ref(), false)?,
            S::Switch(s) => self.switch(func, s)?,
            S::ForOf(f) => self.for_of(func, f)?,
            S::Labeled(l) => self.labeled(func, l)?,
            S::Expr(e) => self.effect(func, &e.expr)?,
            S::Throw(t) => self.throw(func, t)?,
            S::Try(t) => self.try_stmt(func, t)?,
            s => return self.err(s.span(), "this statement is not supported yet"),
        }
        Ok(())
    }

    /// A loop: `test` before each pass (`while`, `for`) or `post_test` after
    /// it (`do`), then `update` after the body and after `continue`. The
    /// cells in `fresh` are replaced by copies before `update`.
    fn lp(
        &mut self,
        func: &mut Func,
        post_test: Option<&ast::Expr>,
        test: Option<&ast::Expr>,
        update: Option<&ast::Expr>,
        body: &ast::Stmt,
        counter: Option<Counter>,
        fresh: &[(String, usize)],
    ) -> R<()> {
        let int_counter = func.counter.take();
        // What the loop assigns is not known at the start of a pass, except
        // where each pass ends as it began.
        let place = body.span().lo.0;
        let entry = func.narrow.clone();
        for e in [post_test, test, update].into_iter().flatten() {
            self.forget_assigned(func, e);
        }
        self.forget_assigned(func, body);
        let (breaks, continues) = flow::jumps(body);
        let kept = self.keep_narrow(func, place, entry);
        let mut before = func.narrow.clone();
        let at = func.code.len();
        func.loops.push(LoopReads::new(at, func.raw_locals.len()));
        let named = func.loop_label.take();
        let suspending = Self::suspending(func, body);
        let counter = counter.filter(|_| !suspending);
        func.emit("block");
        func.labels.push(Label::Break);
        func.emit("loop");
        func.labels.push(Label::Other);
        if let Some(t) = test {
            if counter.is_some() {
                // A mark, until the body shows whether the length can be read once.
                let before = std::mem::take(&mut func.code);
                let done = self.cond(func, t);
                let code = std::mem::replace(&mut func.code, before);
                done?;
                func.emit(strings::TEST_MARK);
                func.loops.last_mut().expect("pushed above").test = Some(code);
            } else if suspending {
                self.cond_or_resume(func, t, resume::suspends(body))?;
            } else {
                self.cond(func, t)?;
            }
            func.emit("i32.eqz");
            func.emit("br_if 1");
            let (yes, no) = (self.narrowings(func, t, false), self.narrowings(func, t, true));
            func.narrow_to(yes);
            if !breaks {
                before.extend(no);
            }
        }
        let pass = func.narrow.clone();
        self.begin_continue(func, named);
        let body_at = func.code.len();
        self.kept_body(func, place, &kept, body)?;
        self.end_continue(func, named);
        if continues {
            self.check_kept(func, place, &kept);
            func.narrow = pass;
            self.forget_assigned(func, body);
            func.narrow_to(kept.clone());
        }
        // The counter holds only while the body assigns neither it nor the string.
        let counter = counter.filter(|c| {
            let body = &func.code[body_at..];
            !strings::assigns(body, &c.var) && !strings::assigns(body, &c.string)
        });
        renew_cells(func, fresh);
        match (update, &counter) {
            // 0 <= i < s.length <= MAX_LENGTH, so `i + 1` fits an i32.
            (Some(_), Some(c)) => func.emit(&format!("local.get {v}\ni32.const 1\ni32.add\nlocal.set {v}", v = c.var)),
            (Some(u), None) => match int_counter {
                Some(mut c) => {
                    c.safe &= !strings::assigns(&func.code[body_at..], &c.var);
                    self.count(func, u, &c)?;
                }
                None => self.effect(func, u)?,
            },
            (None, _) => {}
        }
        func.loops.last_mut().expect("pushed above").counter = counter;
        self.check_kept(func, place, &kept);
        match post_test {
            Some(t) => {
                self.cond(func, t)?;
                func.emit("br_if 0");
                if !breaks {
                    before = func.narrow.clone();
                    before.extend(self.narrowings(func, t, true));
                }
            }
            None => func.emit("br 0"),
        }
        func.labels.pop();
        func.emit("end");
        func.labels.pop();
        func.emit("end");
        let reads = func.loops.pop().expect("pushed above");
        self.spec.assigned_later.extend(reads.assigned_later().map(|n| (func.name.clone(), n.clone())));
        self.hoist_string_reads(func, reads);
        self.after_breaks(func, place, &mut before);
        func.narrow.clear();
        func.narrow_to(before);
        Ok(())
    }

    /// An expression evaluated for its effect.
    fn effect(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        let before = self.enter(e.span());
        let r = self.effect_in(func, e);
        self.in_javascript = before;
        r
    }

    fn effect_in(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        if self.suspend(func, e)? {
            return Ok(());
        }
        let e = desugar::never(e).unwrap_or(e);
        match e {
            ast::Expr::Assign(a) => self.assign(func, a, false).map(drop),
            ast::Expr::Update(u) => self.update(func, u, false).map(drop),
            ast::Expr::Call(c) if console_method(&c.callee).is_some() => {
                self.console_log(func, c)
            }
            ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)) => {
                self.super_call(func, c)
            }
            ast::Expr::Paren(p) => self.effect(func, &p.expr),
            ast::Expr::Seq(s) => s.exprs.iter().try_for_each(|e| self.effect(func, e)),
            ast::Expr::Bin(b)
                if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) =>
            {
                self.logical_effect(func, b)
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Void => self.effect(func, &u.arg),
            ast::Expr::Cond(c) if self.decided(func, &c.test).is_some() => {
                let yes = self.decided(func, &c.test) == Some(true);
                self.effect(func, if yes { &c.cons } else { &c.alt })
            }
            ast::Expr::Cond(c) => {
                self.cond(func, &c.test)?;
                let (yes, no) = (self.narrowings(func, &c.test, false), self.narrowings(func, &c.test, true));
                let before = func.narrow.clone();
                func.emit("if");
                func.narrow_to(yes);
                self.effect(func, &c.cons)?;
                let after_cons = std::mem::replace(&mut func.narrow, before);
                func.emit("else");
                func.narrow_to(no);
                self.effect(func, &c.alt)?;
                func.narrow = self.merged(after_cons, std::mem::take(&mut func.narrow));
                func.emit("end");
                Ok(())
            }
            e => {
                if self.expr(func, e)? != Ty::Void {
                    func.emit("drop");
                }
                if let ast::Expr::Call(c) = e {
                    self.asserted(func, c);
                }
                Ok(())
            }
        }
    }

    /// A condition as an i32: JS truthiness for numbers (not 0 and not NaN).
    fn cond(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        use ast::BinaryOp as B;
        if let Some(b) = self.decided(func, e) {
            func.emit(if b { "i32.const 1" } else { "i32.const 0" });
            return Ok(());
        }
        if let ast::Expr::Bin(b @ ast::BinExpr { op: B::LogicalAnd | B::LogicalOr, .. }) = strip(e) {
            // Conditions of any types, without making a value of them.
            self.cond(func, &b.left)?;
            func.emit("if (result i32)");
            let before = func.narrow.clone();
            func.narrow_to(self.narrowings(func, &b.left, b.op == B::LogicalOr));
            if b.op == B::LogicalOr {
                func.emit("i32.const 1\nelse");
            }
            self.cond(func, &b.right)?;
            self.note_right(func, &b.right);
            func.narrow = before;
            self.forget_assigned(func, &b.right);
            if b.op == B::LogicalAnd {
                func.emit("else\ni32.const 0");
            }
            func.emit("end");
            return Ok(());
        }
        if matches!(opt::sure(e), ast::Expr::Member(_)) {
            func.missing = records::Missing::False;
        }
        func.opt = opt::id(e);
        let ty = self.expr_raw(func, e)?.0;
        self.truthy(func, e.span(), ty)
    }

    /// The types that the object of `m` can have, if it is one of several
    /// arrays or typed arrays and `m` names an element.
    fn several_arrays(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<Vec<Ty>>> {
        if !matches!(m.prop, ast::MemberProp::Computed(_)) || func.name.starts_with("__") {
            return Ok(None);
        }
        let Ty::Union(u) = self.aside(func, &m.obj)?.0 else { return Ok(None) };
        let all = self.members(u);
        Ok(all.iter().all(|t| matches!(t, Ty::Arr(_)) || self.typed_kind(*t).is_some()).then_some(all))
    }

    /// The value of type `ty` on the stack as a condition.
    fn truthy(&mut self, func: &mut Func, span: Span, ty: Ty) -> R<()> {
        match ty {
            // A non-zero i32 is true.
            Ty::Bool | Ty::Int => {}
            Ty::Obj(c) if self.is_bigint(ty) => {
                let (at, _) = self.field(c, "__n").expect("it has one");
                let v = func.temp(ty);
                func.emit(&format!("local.tee {v}\nref.is_null\nif (result i32)\ni32.const 0\nelse\nlocal.get {v}\nstruct.get ${} {at}\nf64.const 0\nf64.ne\nend", self.cname(c)));
            }
            Ty::Null | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Any => func.emit("ref.is_null\ni32.eqz"),
            Ty::Union(_) => self.union_cond(func),
            // A string is true unless it is empty.
            Ty::Str if self.spec.null_strings && !func.name.starts_with("__") => {
                let t = func.temp(Ty::Str);
                func.emit(&format!("local.tee {t}\nref.is_null\nif (result i32)\ni32.const 0\nelse\nlocal.get {t}\nstruct.get $S 0\ni32.const 0\ni32.ne\nend"));
            }
            Ty::Str | Ty::Lit(_) => func.emit("struct.get $S 0\ni32.const 0\ni32.ne"),
            Ty::Num | Ty::Opt if Self::was_i32(func) => {}
            Ty::Num | Ty::Opt => {
                func.emit("f64.abs");
                func.emit("f64.const 0");
                func.emit("f64.gt");
            }
            Ty::Undef => func.emit("drop\ni32.const 0"),
            Ty::Void => return self.err(span, "a void value is not a condition"),
        }
        Ok(())
    }

    fn var(&self, func: &Func, span: Span, name: &str) -> R<(Var, Ty)> {
        if let Some((wasm, ty, slot)) = func.binding(name) {
            return Ok((Var::Local(wasm, slot), ty));
        }
        if let Some(&ty) = self.globals.get(name) {
            return Ok((Var::Global(format!("$g_{name}")), ty));
        }
        if self.top_vars.contains_key(name) {
            // It is declared further down.
            if let Some(ty) = self.named_guess(name) {
                return Ok((Var::Global(format!("$g_{name}")), ty));
            }
            self.used_early.borrow_mut().insert(name.to_string());
        }
        self.err(span, format!("`{name}` is not declared"))
    }

    fn get(func: &mut Func, v: &Var) {
        match v {
            Var::Local(n, Slot::Boxed(b)) => func.emit(&format!("local.get {n}\nstruct.get $B{b} 0")),
            Var::Local(n, _) => func.emit(&format!("local.get {n}")),
            Var::Global(n) => func.emit(&format!("global.get {n}")),
        }
    }

    /// Stores the value on the stack; with `keep`, leaves it there too.
    fn set(&mut self, func: &mut Func, v: &Var, keep: bool) {
        match v {
            Var::Global(_) => self.impure(func),
            Var::Local(n, _) => {
                self.spec.assigned.insert((func.name.clone(), n.clone()));
                if func.captures.contains(n) {
                    self.spec.assigned_later.insert((func.name.clone(), n.clone()));
                }
                func.loops.iter_mut().for_each(|l| l.sets.push(n.clone()));
            }
        }
        match (v, keep) {
            (Var::Local(n, Slot::Boxed(b)), keep) => self.set_boxed(func, n, *b, keep),
            (Var::Local(n, _), false) => func.emit(&format!("local.set {n}")),
            (Var::Local(n, _), true) => func.emit(&format!("local.tee {n}")),
            (Var::Global(n), false) => func.emit(&format!("global.set {n}")),
            (Var::Global(n), true) => {
                func.emit(&format!("global.set {n}"));
                func.emit(&format!("global.get {n}"));
            }
        }
    }

    /// `o.x = v`, or `o.x += v` with `op`, where `x` is a setter.
    pub(crate) fn set_accessor(&mut self, func: &mut Func, span: Span, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Option<Ty>> {
        let ast::MemberProp::Ident(p) = &m.prop else { return Ok(None) };
        let set = format!("set.{}", p.sym);
        if !(0..self.classes.len()).any(|c| self.has_accessor(c, &set)) {
            return Ok(None);
        }
        let ty = self.aside(func, &m.obj)?.0;
        if !matches!(ty, Ty::Obj(c) if self.has_accessor(c, &set)) {
            // It can be `undefined`, which JavaScript does not check.
            let sure = self.in_javascript && !matches!(strip(&m.obj), ast::Expr::TsNonNull(_)) && matches!(self.non_nullish(ty), Ty::Obj(c) if self.has_accessor(c, &set));
            if sure {
                let at = m.obj.span();
                if matches!(strip(&m.obj), ast::Expr::Ident(_) | ast::Expr::Member(_)) {
                    let none = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span: at })));
                    let test = Box::new(ast::Expr::Bin(ast::BinExpr { span: at, op: ast::BinaryOp::EqEq, left: m.obj.clone(), right: none }));
                    let undefined = || ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), at));
                    let cons = Box::new(this::call("__noThis", vec![records::text(&p.sym, at), undefined()], at));
                    if self.expr(func, &ast::Expr::Cond(ast::CondExpr { span: at, test, cons, alt: Box::new(undefined()) }))? != Ty::Void {
                        func.emit("drop");
                    }
                }
                let obj = Box::new(ast::Expr::TsNonNull(ast::TsNonNullExpr { span: at, expr: m.obj.clone() }));
                return self.set_accessor(func, span, &ast::MemberExpr { obj, ..m.clone() }, op, right, keep);
            }
            return Ok(None);
        }
        let ident = |n: &str| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span)));
        self.expr(func, &m.obj)?;
        func.scopes.push(HashMap::new());
        let mut value = right.clone();
        if let Some(op) = op {
            // `o` once, for the getter and the setter.
            self.bind_local(func, "%set", ty);
            if values::is_logical(op) {
                let target = ast::MemberExpr { obj: ident("%set"), ..m.clone() };
                let ty = self.logical_store(func, span, &target, op, right, keep)?;
                func.scopes.pop();
                return Ok(Some(ty));
            }
            self.expr(func, &ident("%set"))?;
            let left = Box::new(ast::Expr::Member(ast::MemberExpr { obj: ident("%set"), ..m.clone() }));
            value = ast::Expr::Bin(ast::BinExpr { span, op, left, right: Box::new(value) });
        }
        let mut gives = Ty::Void;
        if keep {
            gives = self.expr(func, &value)?;
            self.bind_local(func, "%value", gives);
            value = *ident("%value");
        }
        self.accessor(func, span, ty, &set, vec![ast::ExprOrSpread { spread: None, expr: Box::new(value) }])?;
        if keep {
            self.expr(func, &ident("%value"))?;
        }
        func.scopes.pop();
        Ok(Some(gives))
    }

    fn assign(&mut self, func: &mut Func, a: &ast::AssignExpr, keep: bool) -> R<Ty> {
        use ast::AssignOp as A;
        self.fill_by_store(func, a);
        match a.op {
            A::AndAssign => return self.logical_assign(func, a, ast::BinaryOp::LogicalAnd, keep),
            A::OrAssign => return self.logical_assign(func, a, ast::BinaryOp::LogicalOr, keep),
            A::NullishAssign => return self.logical_assign(func, a, ast::BinaryOp::NullishCoalescing, keep),
            _ => {}
        }
        if let Some(direct) = self.added_through(func, a)? {
            return self.assign(func, &direct, keep);
        }
        if let ast::Expr::Member(m) = assign_target(a) {
            if self.is_length(func, &m)? {
                return match a.op.to_update() {
                    None => self.set_length(func, &m, &a.right, keep),
                    Some(op) => self.assign_op(func, a.span, &ast::Expr::Member(m), op, &a.right, keep),
                };
            }
        }
        if let ast::Expr::Member(m) = assign_target(a) {
            if let Some(ty) = self.record_assign(func, &m, a.op.to_update(), &a.right, keep)? {
                self.stored_by_key(func, &m, a.op.to_update(), &a.right);
                return Ok(ty);
            }
            if let Some(ty) = self.set_accessor(func, a.span, &m, a.op.to_update(), &a.right, keep)? {
                self.stored_by_key(func, &m, a.op.to_update(), &a.right);
                return Ok(ty);
            }
            if let Some(ty) = self.any_assign(func, a.span, &m, a.op.to_update(), &a.right, keep)? {
                self.stored_by_key(func, &m, a.op.to_update(), &a.right);
                return Ok(ty);
            }
            if let Some(ty) = self.big_assign(func, a.span, &m, a.op.to_update(), &a.right, keep)? {
                return Ok(ty);
            }
            if a.op != A::ExpAssign {
                if let Some(ty) = self.typed_assign(func, a.span, &m, a.op.to_update(), &a.right, keep)? {
                    return Ok(ty);
                }
            }
        }
        // `out[i] = x` for an `Int32Array | Uint32Array`.
        if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), false) = (&a.left, self.in_javascript) {
            if let Some(all) = self.several_arrays(func, m)? {
                let of = self.expr(func, &m.obj)?;
                return self.each_member(func, a.span, of, all, |this, func, one, _| {
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() }));
                    this.assign(func, &ast::AssignExpr { left, ..a.clone() }, keep)
                });
            }
        }
        if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), A::Assign, false) = (&a.left, a.op, func.name.starts_with("__")) {
            if matches!(m.prop, ast::MemberProp::Computed(_)) {
                if let Ty::Arr(k) = self.aside(func, &m.obj)?.0 {
                    if k >= typed::STORES.len() && (self.grows(k) || self.spec.empty.contains(&self.tn(Ty::Arr(k)))) {
                        if let Some(ty) = self.element_store(func, k, m, None, &a.right, keep)? {
                            self.stored_by_key(func, m, None, &a.right);
                            return Ok(ty);
                        }
                    }
                }
            }
        }
        if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::SuperProp(s)), A::Assign, false) = (&a.left, a.op, keep) {
            return self.super_accessor(func, s, "set.", vec![ast::ExprOrSpread { spread: None, expr: a.right.clone() }]);
        }
        if let ast::Expr::Member(m) = assign_target(a) {
            // `promise.off = f`, for what the class does not have.
            if let (ast::MemberProp::Ident(p), true) = (&m.prop, self.loose_arrays(func)) {
                if matches!(self.type_aside(func, &m.obj), Ok(Ty::Obj(c)) if self.is_opaque(c) && self.field(c, &p.sym).is_none() && !self.has_accessor(c, &format!("set.{}", p.sym))) {
                    let type_ann = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: m.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                    let obj = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span: m.span, expr: m.obj.clone(), type_ann }));
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, ..m }));
                    return self.assign(func, &ast::AssignExpr { left, ..a.clone() }, keep);
                }
            }
            if let Some(classes) = self.union_target(func, &m)? {
                return match a.op.to_update() {
                    None => self.union_store(func, a, &m, &classes, keep),
                    Some(op) => self.assign_op(func, a.span, &ast::Expr::Member(m), op, &a.right, keep),
                };
            }
        }
        let before = func.code.len();
        let (place, ty) = match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => {
                let (v, t) = self.var(func, i.span, &i.sym)?;
                (Place::Var(v), t)
            }
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                self.place_member(func, m, a.op == A::Assign)?
            }
            t => {
                return self.err(
                    t.span(),
                    "only variables, fields and array elements can be assigned",
                );
            }
        };
        let op = match a.op {
            A::Assign => None,
            A::AddAssign => Some(ast::BinaryOp::Add),
            A::SubAssign => Some(ast::BinaryOp::Sub),
            A::MulAssign => Some(ast::BinaryOp::Mul),
            A::DivAssign => Some(ast::BinaryOp::Div),
            A::ModAssign => Some(ast::BinaryOp::Mod),
            A::BitAndAssign => Some(ast::BinaryOp::BitAnd),
            A::BitOrAssign => Some(ast::BinaryOp::BitOr),
            A::BitXorAssign => Some(ast::BinaryOp::BitXor),
            A::LShiftAssign => Some(ast::BinaryOp::LShift),
            A::RShiftAssign => Some(ast::BinaryOp::RShift),
            A::ZeroFillRShiftAssign => Some(ast::BinaryOp::ZeroFillRShift),
            // `x **= y`, as `x = x ** y`.
            A::ExpAssign => {
                func.code.truncate(before);
                return self.assign_op(func, a.span, &assign_target(a), ast::BinaryOp::Exp, &a.right, keep);
            }
            _ => return self.err(a.span, "this assignment operator is not supported yet"),
        };
        if let (Some(op), true) = (op, matches!(ty, Ty::Union(_)) || self.is_bigint(ty)) {
            func.code.truncate(before);
            return self.assign_op(func, a.span, &assign_target(a), op, &a.right, keep);
        }
        Self::place_prefix(func, &place);
        let got = match op {
            None if ty == Ty::Int && self.is_int32(func, &a.right) => {
                self.operand32(func, &a.right)?;
                Ty::Int
            }
            None => {
                // What a variable without a type is given says its type.
                let open = !self.in_javascript && !self.unsure.is_empty() && self.is_unknown(ty) && matches!(strip(&a.right), ast::Expr::Object(_));
                let function = !self.split.is_empty() && matches!(strip(&a.right), ast::Expr::Arrow(_) | ast::Expr::Fn(_));
                let hint = Some(ty).filter(|_| !(open && self.evolves(func, &assign_target(a)) || function && self.is_split(func, &assign_target(a))));
                self.init(func, &a.right, hint, records::Missing::Trap)?
            }
            Some(op) => {
                if !(ty == Ty::Str && op == ast::BinaryOp::Add) {
                    self.check(a.left.span(), Ty::Num, ty)?;
                }
                Self::place_get(func, &place);
                if bitwise(op) {
                    self.int32(func, a.left.span(), ty)?;
                    self.operand32(func, &a.right)?;
                    func.emit(bit_op(op));
                    if ty == Ty::Int && op != ast::BinaryOp::ZeroFillRShift { Ty::Int } else { self.from_int32(func, op == ast::BinaryOp::ZeroFillRShift) }
                } else {
                    self.arith(func, a.span, op, ty, None, &a.right)?
                }
            }
        };
        let number = if leaves_int(ty, got) { Ty::Num } else { got };
        match (ty, number, &place) {
            (Ty::Int, Ty::Num, Place::Var(v)) => self.demote(func, v),
            (Ty::Int, Ty::Num, Place::Field { class, idx, .. }) => self.demote_field(*class, *idx),
            _ => {}
        }
        self.evolve(func, &assign_target(a), got);
        self.coerce(func, a.right.span(), ty, got)?;
        self.place_set(func, &place, ty, keep);
        let known = self.cast_in_place(func, a, got);
        self.narrow_assigned(func, &assign_target(a), known);
        // `(m = new Map())` is a `Map`, though `m` can be undefined.
        if let (Ty::Union(_), Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_), true, false) = (ty, got, keep, self.in_javascript) {
            self.from_union(func, got);
            return Ok(got);
        }
        // `f(s = "a")`, where `s` is a `string | undefined`.
        match (ty, got) {
            (Ty::Union(_), Ty::Str | Ty::Bool | Ty::Num | Ty::Int) if keep && !self.in_javascript => {
                let got = if got == Ty::Int { Ty::Num } else { got };
                self.from_union(func, got);
                Ok(got)
            }
            (Ty::Opt, Ty::Num | Ty::Int) if !self.in_javascript => Ok(Ty::Num),
            // `return (known = JSON.parse(s));` with a `known?: boolean`: an
            // `any`, which is what the function gives.
            (Ty::Union(_), Ty::Union(_)) if ty != got && keep && !self.in_javascript && !func.name.starts_with("__") && self.is_unknown(got) && self.takes_undefined(ty) => {
                self.coerce(func, a.right.span(), got, ty)?;
                Ok(got)
            }
            // A union without the `undefined` of the variable's.
            (Ty::Union(_), Ty::Union(g)) if ty != got && keep && !self.in_javascript && !func.name.starts_with("__") && self.members(g).iter().all(|m| self.assignable(ty, *m)) => {
                self.from_union(func, got);
                Ok(got)
            }
            _ => Ok(ty),
        }
    }

    fn update(&mut self, func: &mut Func, u: &ast::UpdateExpr, keep: bool) -> R<Ty> {
        // The 1 in `x++`, of which `arith` keeps what `x` was.
        let one = |value: f64| ast::Expr::Lit(ast::Lit::Num(ast::Number { span: u.span, value, raw: (keep && !u.prefix).then(|| OLD.into()) }));
        // What `x` was, for what it is now on the stack.
        let was = |func: &mut Func| match (keep && !u.prefix, func.old.take()) {
            (true, Some(old)) => func.emit(&format!("drop\nlocal.get {old}")),
            // It was an integer.
            (true, None) => func.emit(if u.op == ast::UpdateOp::PlusPlus { "f64.const 1\nf64.sub" } else { "f64.const 1\nf64.add" }),
            _ => {}
        };
        func.old = None;
        if let (ast::Expr::Member(m), false) = (strip(&u.arg), self.in_javascript) {
            if let Some(all) = self.several_arrays(func, m)? {
                let of = self.expr(func, &m.obj)?;
                return self.each_member(func, u.span, of, all, |this, func, one, _| {
                    let arg = Box::new(ast::Expr::Member(ast::MemberExpr { obj: Box::new(one), ..m.clone() }));
                    this.update(func, &ast::UpdateExpr { arg, ..u.clone() }, keep)
                });
            }
        }
        if let ast::Expr::Ident(i) = strip(&u.arg) {
            // `xs[i]` is another one.
            self.forget_by(func, &i.sym);
        }
        if let Some((key, Ty::Union(_))) = self.path(func, &u.arg) {
            if func.narrowed(&key) == Some(Ty::Num) {
                let op = if u.op == ast::UpdateOp::PlusPlus { ast::BinaryOp::Add } else { ast::BinaryOp::Sub };
                let ty = self.assign_op(func, u.span, strip(&u.arg), op, &one(1.0), keep)?;
                if !keep || u.prefix {
                    return Ok(ty);
                }
                self.coerce(func, u.span, Ty::Num, ty)?;
                was(func);
                return Ok(Ty::Num);
            }
        }
        let of = match strip(&u.arg) {
            ast::Expr::Ident(i) => func.binding(&i.sym).map(|b| b.1).or(self.globals.get(&*i.sym).copied()),
            e => Some(self.aside(func, e)?.0),
        };
        if let Some(t) = of {
            if let Some(ty) = self.big_update(func, u, t, keep)? {
                return Ok(ty);
            }
        }
        let converts = |t: Ty| self.is_unknown(t) || self.loose_arrays(func) && matches!(t, Ty::Str | Ty::Bool | Ty::Null | Ty::Undef);
        if of.is_some_and(converts) {
            // `x -= -1`: `+=` could join strings.
            let by = if u.op == ast::UpdateOp::PlusPlus { -1.0 } else { 1.0 };
            let one = one(by);
            // The element of an array is found once.
            let element = match strip(&u.arg) {
                ast::Expr::Member(m) if self.loose_arrays(func) => self.any_assign(func, u.span, m, Some(ast::BinaryOp::Sub), &one, keep)?,
                _ => None,
            };
            let ty = match element {
                Some(ty) => ty,
                None => self.assign_op(func, u.span, strip(&u.arg), ast::BinaryOp::Sub, &one, keep)?,
            };
            if !keep {
                return Ok(ty);
            }
            let ty = self.to_number(func, u.span, ty)?;
            self.coerce(func, u.span, Ty::Num, ty)?;
            was(func);
            return Ok(Ty::Num);
        }
        if let ast::Expr::Member(m) = strip(&u.arg) {
            if let Some(ty) = self.record_update(func, m, u, keep)? {
                return Ok(ty);
            }
            if let Some(ty) = self.big_step(func, u, m, keep)? {
                return Ok(ty);
            }
            if let Some(ty) = self.typed_update(func, u, m, keep)? {
                return Ok(ty);
            }
            let (up, down) = (ast::BinaryOp::Add, ast::BinaryOp::Sub);
            let op = if u.op == ast::UpdateOp::PlusPlus { up } else { down };
            let one = one(1.0);
            let set = if self.is_length(func, m)? {
                let ty = self.assign_op(func, u.span, strip(&u.arg), op, &one, keep)?;
                if keep {
                    self.coerce(func, u.span, Ty::Num, ty)?;
                }
                Some(if keep { Ty::Num } else { ty })
            } else {
                self.set_accessor(func, u.span, m, Some(op), &one, keep)?
            };
            if let Some(ty) = set {
                was(func);
                return Ok(ty);
            }
            if self.union_target(func, m)?.is_some() {
                let ty = self.assign_op(func, u.span, strip(&u.arg), op, &one, keep)?;
                if !keep || u.prefix {
                    return Ok(ty);
                }
                self.coerce(func, u.span, Ty::Num, ty)?;
                was(func);
                return Ok(Ty::Num);
            }
        }
        let (place, ty) = self.place(func, &u.arg)?;
        self.check(u.arg.span(), Ty::Num, ty)?;
        Self::place_prefix(func, &place);
        Self::place_get(func, &place);
        let old = (keep && !u.prefix).then(|| func.temp(ty));
        if let Some(t) = &old {
            func.emit(&format!("local.tee {t}"));
        }
        if ty == Ty::Int && func.kind != Kind::Int {
            // `++` can leave int32; this compile's output is thrown away.
            match &place {
                Place::Field { class, idx, .. } => self.demote_field(*class, *idx),
                Place::Var(v) => self.demote(func, v),
                Place::Elem { .. } => {}
            }
        }
        match (ty, u.op) {
            (Ty::Int, ast::UpdateOp::PlusPlus) => {
                func.emit("i32.const 1");
                Self::int_op(func, "i64.add");
            }
            (Ty::Int, _) => {
                func.emit("i32.const 1");
                Self::int_op(func, "i64.sub");
            }
            (_, ast::UpdateOp::PlusPlus) => func.emit("f64.const 1\nf64.add"),
            _ => func.emit("f64.const 1\nf64.sub"),
        }
        if ty == Ty::Opt {
            Self::to_opt(func);
        }
        self.place_set(func, &place, ty, keep && u.prefix);
        if let Some(t) = old {
            func.emit(&format!("local.get {t}"));
        }
        Ok(if ty == Ty::Opt { Ty::Num } else { ty })
    }

    /// An integer variable that is never assigned after its declaration.
    fn fixed(&self, func: &Func, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Ident(i) = e else { return None };
        let (wasm, ty, _) = func.local(&i.sym)?;
        let assigned = self.spec.assigned.contains(&(func.name.clone(), wasm.clone()));
        (ty == Ty::Int && !assigned).then_some(wasm)
    }

    /// The bounds `test` proves when it is true (or, with `negate`, false).
    fn facts(&self, func: &Func, test: &ast::Expr, negate: bool) -> Vec<Bound> {
        use ast::BinaryOp as B;
        let ast::Expr::Bin(b) = strip(test) else {
            return Vec::new();
        };
        if b.op == B::LogicalAnd && !negate {
            let mut v = self.facts(func, &b.left, false);
            v.extend(self.facts(func, &b.right, false));
            return v;
        }
        // As `x op c`.
        let (x, c, op) = match (self.fixed(func, strip(&b.left)), int_literal(&b.right)) {
            (Some(x), Some(c)) => (x, c, b.op),
            _ => match (int_literal(&b.left), self.fixed(func, strip(&b.right))) {
                (Some(c), Some(x)) => {
                    let flipped = match b.op {
                        B::Lt => B::Gt,
                        B::LtEq => B::GtEq,
                        B::Gt => B::Lt,
                        B::GtEq => B::LtEq,
                        _ => return Vec::new(),
                    };
                    (x, c, flipped)
                }
                _ => return Vec::new(),
            },
        };
        let (lo, hi) = match (op, negate) {
            (B::Lt, false) | (B::GtEq, true) => (I32.0, c - 1),
            (B::LtEq, false) | (B::Gt, true) => (I32.0, c),
            (B::Gt, false) | (B::LtEq, true) => (c + 1, I32.1),
            (B::GtEq, false) | (B::Lt, true) => (c, I32.1),
            _ => return Vec::new(),
        };
        vec![(x, lo, hi)]
    }

    /// The values an integer expression can have, as far as the literals and
    /// the bounds in scope show.
    fn range(&self, func: &Func, e: &ast::Expr) -> (i64, i64) {
        use ast::BinaryOp as B;
        let e = strip(e);
        if let Some(c) = int_literal(e) {
            return (c, c);
        }
        if let Some(x) = self.fixed(func, e) {
            return func.bounds.iter().filter(|b| b.0 == x).fold(I32, |(lo, hi), b| (lo.max(b.1), hi.min(b.2)));
        }
        if let ast::Expr::Bin(b) = e {
            let (a, c) = (self.range(func, &b.left), self.range(func, &b.right));
            let r = match b.op {
                B::Add => (a.0 + c.0, a.1 + c.1),
                B::Sub => (a.0 - c.1, a.1 - c.0),
                _ => I32,
            };
            return (r.0.max(I32.0), r.1.min(I32.1));
        }
        I32
    }

    fn console_log(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<()> {
        self.impure(func);
        let stderr = console_method(&c.callee) == Some(2);
        if stderr {
            func.emit("i32.const 2\nglobal.set $rt_fd");
        }
        // `%d` and the like, and arguments whose number is not known here.
        let formats = |a: &ast::ExprOrSpread| matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Str(s)) if s.value.to_string_lossy().contains('%'));
        let grouped = self.spec.library.contains("__console_group");
        if grouped || c.args.len() > 1 && formats(&c.args[0]) || c.args.iter().any(|a| a.spread.is_some()) {
            let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt("__format".into(), c.span));
            self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), ..c.clone() })?;
            if grouped {
                self.library_call(func, c.span, "__grouped", Ty::Str, Vec::new(), None)?;
            }
            func.emit("call $str_print");
            self.end_line(func, stderr);
            return Ok(());
        }
        // Past the end of an array of TypeScript there is `undefined` to print.
        let missing = if self.in_javascript || func.name.starts_with("__") { records::Missing::Key } else { records::Missing::Undefined };
        // Each argument is printed as soon as it is computed. An argument that
        // may print or throw must not run after a part of the line is out, so
        // then all are computed first.
        let mut held = Vec::new();
        if c.args.iter().skip(1).any(|a| runs_code(&a.expr)) {
            for arg in &c.args {
                if is_str_lit(&arg.expr) {
                    held.push(None);
                    continue;
                }
                let ty = self.expr_missing(func, &arg.expr, missing)?;
                if ty == Ty::Void {
                    return self.unprintable(arg.span());
                }
                let tmp = func.temp(ty);
                func.emit(&format!("local.set {tmp}"));
                held.push(Some((tmp, ty)));
            }
        }
        for (i, arg) in c.args.iter().enumerate() {
            if i > 0 {
                func.emit("i32.const 32");
                func.emit("call $rt_ch");
            }
            if let ast::Expr::Lit(ast::Lit::Str(s)) = &*arg.expr {
                let bytes = s.value.to_string_lossy().into_owned().into_bytes();
                let at = STRING_BASE + self.strings.len() as u32;
                self.strings.extend_from_slice(&bytes);
                func.emit(&format!("i32.const {at}"));
                func.emit(&format!("i32.const {}", bytes.len()));
                func.emit("call $rt_str");
                continue;
            }
            let ty = match held.get(i) {
                Some(Some((tmp, ty))) => {
                    func.emit(&format!("local.get {tmp}"));
                    *ty
                }
                _ => self.expr_missing(func, &arg.expr, missing)?,
            };
            match ty {
                Ty::Int => func.emit("call $rt_int"),
                Ty::Num => {
                    self.use_str_fn("$num_print");
                    func.emit("call $num_print");
                }
                Ty::Bool => func.emit("call $rt_bool"),
                Ty::Str if self.spec.null_strings => {
                    let t = func.temp(Ty::Str);
                    let (at, len) = if self.lost_strings() { (8205, 9) } else { (8201, 4) };
                    func.emit(&format!("local.tee {t}\nref.is_null\nif\ni32.const {at}\ni32.const {len}\ncall $rt_str\nelse\nlocal.get {t}\ncall $str_print\nend"));
                }
                Ty::Str => func.emit("call $str_print"),
                Ty::Union(u) if self.members(u).iter().all(|m| matches!(m, Ty::Num | Ty::Str | Ty::Bool | Ty::Null | Ty::Undef)) => {
                    self.use_str_fn("$u_print");
                    func.emit("call $u_print");
                }
                Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Union(_) | Ty::Any => {
                    self.library_call(func, arg.span(), "__show", ty, Vec::new(), None)?;
                    func.emit("call $str_print");
                }
                Ty::Null => func.emit("drop\ni32.const 8201\ni32.const 4\ncall $rt_str"),
                Ty::Undef => func.emit("drop\ni32.const 8205\ni32.const 9\ncall $rt_str"),
                _ => return self.unprintable(arg.span()),
            }
        }
        self.end_line(func, stderr);
        Ok(())
    }

    fn end_line(&self, func: &mut Func, stderr: bool) {
        func.emit("i32.const 10\ncall $rt_ch\ncall $rt_flush");
        if stderr {
            func.emit("i32.const 1\nglobal.set $rt_fd");
        }
    }

    fn unprintable<T>(&self, span: Span) -> R<T> {
        self.err(span, "only numbers, booleans and string literals can be printed yet")
    }

    fn expr(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        let before = self.enter(e.span());
        let opt = std::mem::take(&mut func.opt) == opt::id(e);
        if opt && matches!(e, ast::Expr::Paren(_)) {
            func.opt = opt::id(e);
        }
        let number = if opt && !self.in_javascript { self.map_number(func, e).transpose() } else { None };
        let mut r = number.unwrap_or_else(|| self.expr_in(func, e));
        if let (Ok(Ty::Opt), false) = (&r, opt) {
            r = Ok(self.boxed(func, Ty::Opt));
        }
        // The value of a function that returns none.
        if matches!((&r, strip(e)), (Ok(Ty::Void), ast::Expr::Call(_))) && self.loose_arrays(func) {
            func.emit("global.get $undef");
            r = Ok(Ty::Undef);
        }
        self.in_javascript = before;
        r
    }

    fn expr_in(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        use ast::Expr as E;
        if let E::Ident(i) = e {
            if i.optional && self.asked.as_deref() != Some(&*i.sym) && self.var(func, i.span, &tdz::flag(&i.sym)).is_ok() {
                let raw = std::mem::take(&mut func.raw);
                self.effect(func, &tdz::question(&i.sym, i.span))?;
                func.raw = raw;
            }
        }
        match e {
            E::Lit(ast::Lit::Num(n)) => Ok(Self::number(func, n.value)),
            E::Lit(ast::Lit::Str(s)) => Ok(self.string_lit(func, s)),
            E::Tpl(t) => self.template(func, t),
            E::Lit(ast::Lit::Bool(b)) => {
                func.emit(if b.value { "i32.const 1" } else { "i32.const 0" });
                Ok(Ty::Bool)
            }
            E::Ident(i) if &*i.sym == "Infinity" && func.binding("Infinity").is_none() => {
                func.emit("f64.const inf");
                Ok(Ty::Num)
            }
            E::Ident(i) if &*i.sym == "NaN" && func.binding("NaN").is_none() => {
                func.emit("f64.const nan");
                Ok(Ty::Num)
            }
            E::Ident(i) if &*i.sym == "undefined" && func.binding("undefined").is_none() => {
                func.emit("global.get $undef");
                Ok(Ty::Undef)
            }
            E::Ident(i) if func.binding(&i.sym).is_none() && self.consts.contains_key(&*i.sym) => {
                Ok(Self::number(func, self.consts[&*i.sym]))
            }
            E::Ident(i)
                if func.binding(&i.sym).is_none()
                    && !self.globals.contains_key(&*i.sym)
                    && self.fns.contains_key(&*i.sym) =>
            {
                if let Some(&f) = self.decls.get(&*i.sym) {
                    // Inside the function itself, the next compile knows.
                    let _ = self.infer_fn(&i.sym, f);
                }
                self.fn_value(func, &i.sym)
            }
            E::Ident(i) if self.is_generic(func, &i.sym) => match self.generic_value(func, e, None)? {
                Some(ty) => Ok(ty),
                None => self.err(i.span, format!("`{}` is not declared", i.sym)),
            },
            // `{ log: console.log }`, which takes any number of arguments.
            E::Arrow(ast::ArrowExpr { span, params, body, .. })
                if !self.in_javascript && matches!((&params[..], &**body), ([ast::Pat::Ident(p)], ast::ArrowFunctionBody::Expr(b)) if p.id.sym.starts_with(desugar::CONSOLE) && b.is_call()) =>
            {
                let ast::ArrowFunctionBody::Expr(b) = &**body else { unreachable!("looked at above") };
                let ast::Callee::Expr(log) = &b.as_call().expect("looked at above").callee else { unreachable!("a function of `console`") };
                self.closure(func, &desugar::console_rest(log, *span), None)
            }
            // `const logger: Logger = console`
            E::Ident(i) if !self.in_javascript && &*i.sym == "console" && self.is_unknown_name(func, "console") => {
                self.expr(func, &ast::Expr::Object(desugar::console_object(i.span, &desugar::LOGS)))
            }
            E::Arrow(_) | E::Fn(_) => match self.generic_value(func, e, None)? {
                Some(ty) => Ok(ty),
                None => self.closure(func, e, None),
            },
            // `const f = encodeURIComponent`
            E::Ident(i) if !self.in_javascript && desugar::global_takes(&i.sym).is_some() && self.is_unknown_name(func, &i.sym) => {
                let f = desugar::global_value(i).expect("it is a function");
                self.closure(func, &f, None)
            }
            E::Ident(i) if func.binding(&i.sym).is_none() && self.is_absent(func, &i.sym) => {
                if i.optional {
                    // `globalThis.x`
                    func.emit("global.get $undef");
                    return Ok(self.unknown());
                }
                self.absent(func, i.span, &i.sym)
            }
            E::Ident(_) if self.typed_class(func, e, None).is_some() => {
                let made = self.typed_class(func, e, None).expect("just checked");
                self.expr(func, &made)
            }
            E::Ident(i) => {
                let raw = std::mem::take(&mut func.raw);
                let (var, ty) = self.var(func, i.span, &i.sym)?;
                Self::get(func, &var);
                let key = match &var {
                    Var::Local(w, _) | Var::Global(w) => w,
                };
                Ok(self.narrowed_read(func, raw, Some(key), ty))
            }
            E::Paren(p) => {
                if tdz::name(p).is_some() {
                    return self.expr_hint(func, e, None);
                }
                self.expr(func, &p.expr)
            }
            E::Lit(ast::Lit::Null(_)) => {
                func.emit("ref.null none");
                Ok(Ty::Null)
            }
            E::This(t) => self.this(func, t.span),
            E::New(n) => self.new_expr(func, n, None),
            E::Member(m) => self.member(func, m),
            E::Array(_) | E::Object(_) => self.expr_hint(func, e, None),
            E::Assign(a) => self.assign(func, a, true),
            E::Update(u) => self.update(func, u, true),
            E::Unary(u) => self.unary(func, u),
            E::Bin(b) => match Self::const_string(e) {
                Some(units) => Ok(self.string_units(func, units)),
                None => self.binary(func, b),
            },
            E::Cond(_) => self.expr_hint(func, e, None),
            // `x as typeof a` (`queries.rs`).
            E::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == queries::THERE)) => {
                let want = match self.type_aside(func, &c.args[0].expr)? {
                    Ty::Int => Ty::Num,
                    t => t,
                };
                let got = self.expr_hint(func, &c.args[1].expr, Some(want))?;
                self.cast(func, c.span, want, got)
            }
            E::Call(c) => self.call(func, c),
            E::OptChain(o) => self.opt_chain(func, o),
            E::Seq(s) => {
                let (last, rest) = s.exprs.split_last().unwrap();
                for e in rest {
                    self.effect(func, e)?;
                }
                self.expr(func, last)
            }
            E::TsAs(a) if aliases::parts(&a.type_ann).is_some() => {
                let (record, keys) = aliases::parts(&a.type_ann).expect("just checked");
                let of = desugar::uncast(&a.expr);
                let itself = matches!(self.type_aside(func, of)?, t if self.is_unknown(t)) || !matches!(of, E::Call(_)) && matches!(self.type_aside(func, of)?, t @ Ty::Obj(c) if self.record_value(t).is_none() && !self.is_tuple(c) && self.named(c).next().is_some() && keys.iter().all(|k| self.field(c, k).is_some()));
                if itself {
                    return self.expr(func, of);
                }
                self.expr(func, &E::TsAs(ast::TsAsExpr { type_ann: Box::new(record.clone()), ..a.clone() }))
            }
            E::TsAs(a) => {
                let want = self.with_queried(func, |this, _| this.ty(&a.type_ann))?;
                if self.json_read(func, &a.expr, want)? {
                    return Ok(want);
                }
                if let Some(ty) = self.typed_json(func, &a.expr, want)? {
                    return Ok(ty);
                }
                if self.bare_as(func, &a.expr, want) {
                    return Ok(want);
                }
                if let Some(o) = self.entries_as(func, &a.expr, want)? {
                    let before = std::mem::replace(&mut self.moving, true);
                    let ty = self.expr_hint(func, &o, Some(want));
                    self.moving = before;
                    func.scopes.pop();
                    self.type_env.borrow_mut().pop();
                    self.coerce(func, a.span, want, ty?)?;
                    return Ok(want);
                }
                // `null as unknown as string`
                if let (Ty::Str, false, ast::Expr::Lit(ast::Lit::Null(_))) = (want, self.in_javascript, desugar::uncast(&a.expr)) {
                    self.spec.null_strings = true;
                    self.spec.null_casts = true;
                    func.emit("ref.null none");
                    return Ok(Ty::Str);
                }
                if let Some((o, env)) = self.fields_cast(func, &a.expr, want) {
                    self.type_env.borrow_mut().push(env);
                    let ty = self.expr_hint(func, &o, Some(want));
                    self.type_env.borrow_mut().pop();
                    return self.cast(func, a.span, want, ty?);
                }
                // `f as unknown as <T>(x: T) => T`
                if self.is_generic_fn(want) && !self.in_javascript && matches!(strip(&a.expr), E::TsAs(_)) {
                    let of = desugar::uncast(&a.expr);
                    if matches!(self.type_aside(func, of)?, Ty::Fn(_)) {
                        let got = self.expr(func, of)?;
                        return self.cast(func, a.span, want, got);
                    }
                }
                let begins = self.begins(func, &a.expr, want);
                let before = std::mem::replace(&mut self.beginning, begins);
                let got = self.expr_hint(func, if begins { desugar::uncast(&a.expr) } else { &a.expr }, Some(want));
                self.beginning = before;
                let mut got = got?;
                if let (Ty::Arr(w), Ty::Arr(g)) = (want, got) {
                    // `Object.entries(o) as [string, any][]`
                    if want != got && !self.assignable(want, got) && !self.same_fields(self.elem(w), self.elem(g)) {
                        got = self.fresh_as(func, &a.expr, true, want, got)?;
                        // `args as T[]` of a rest parameter that is not used again.
                        if want != got && matches!(self.elem(g), Ty::Union(_)) && self.last_casts.contains(&a.span.lo.0) && !self.in_javascript && !func.name.starts_with("__") {
                            self.library_call_as(func, a.span, "__array_filterAs", got, Vec::new(), self.elem(w))?;
                            return Ok(want);
                        }
                    }
                }
                // `Object.fromEntries(all) as Record<string, number>`: nothing
                // else has the record, so it can become another one.
                if let (Some(to), Some(from), false) = (self.record_value(want), self.record_value(got), self.in_javascript) {
                    let made = matches!(strip(&a.expr), E::Call(c) if is_member(&c.callee, "Object", "fromEntries")) || self.last_casts.contains(&a.span.lo.0)
                        || matches!(strip(&a.expr), E::Seq(s) if applied::is_last_use(s));
                    if made && want != got && self.is_unknown(from) && !self.is_unknown(to) && !func.name.starts_with("__") {
                        let from = [to, from];
                        self.with_value(func, a.span, got, |this, func, x| this.library_of(func, a.span, "__recordAs", vec![x], &from))?;
                        return Ok(want);
                    }
                }
                // `x as readonly Rule<A | B>[]` of a `Rule<A>[] | Rule<B>[]`: a
                // new array, as nothing is stored in this one.
                let reads = matches!(&*a.type_ann, ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly);
                if reads && !self.in_javascript && !self.assignable(want, got) && self.arrays_fit(want, got) {
                    let unknown = self.unknown();
                    self.coerce(func, a.span, unknown, got)?;
                    self.take(func, want);
                    return Ok(want);
                }
                // `(hooks[k] as (A | B)[]).push(f)` of an `A[] | B[]`: it stays
                // what it is, as a new array would lose what is pushed.
                if let (Ty::Arr(k), Ty::Union(u), false) = (want, got, self.in_javascript || self.is_unknown(got)) {
                    let elems: Option<Vec<Ty>> = self.members(u).iter().map(|t| if let Ty::Arr(k) = t { Some(self.elem(*k)) } else { None }).collect();
                    if elems.is_some_and(|e| !self.assignable(want, got) && self.union_of(e) == self.elem(k)) {
                        return Ok(got);
                    }
                }
                // One of the types of a union that was tested for (`union_copy`).
                if objects::is_kind_name(&a.type_ann) && matches!(got, Ty::Union(u) if self.members(u).contains(&want)) {
                    self.from_union(func, want);
                    return Ok(want);
                }
                self.made_rows = matches!(strip(&a.expr), E::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(strip(f), E::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if p.sym == *"map"))));
                let ty = self.cast(func, a.span, want, got);
                self.made_rows = false;
                ty
            }
            E::TsConstAssertion(a) => {
                let hint = match self.fixed_rows(func, &a.expr)? {
                    None => self.fixed_row(func, &a.expr)?,
                    rows => rows,
                };
                if let (false, ast::Expr::Object(o)) = (self.in_javascript, strip(&a.expr)) {
                    return self.expr_hint(func, &objects::const_values(o), hint);
                }
                self.expr_hint(func, &a.expr, hint)
            }
            E::TsSatisfies(a) => {
                let mut want = self.ty(&a.type_ann)?;
                if want == Ty::Void {
                    // `x satisfies never`: a test of the types only.
                    return self.expr(func, &a.expr);
                }
                if matches!(strip(&a.expr), ast::Expr::Arrow(_)) {
                    want = self.non_nullish(want);
                }
                // It has its own type if that can be told without the other.
                let functions = |o: &ast::ObjectLit| !o.props.is_empty() && o.props.iter().all(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if matches!(strip(&kv.value), ast::Expr::TsSatisfies(_)))));
                let inner = if let ast::Expr::TsConstAssertion(c) = strip(&a.expr) { strip(&c.expr) } else { strip(&a.expr) };
                if let (ast::Expr::Object(o), false) = (inner, self.in_javascript) {
                    let own = functions(o) || self.record_value(want).is_some() && strip(&a.expr).is_object();
                    if own && self.type_aside(func, &a.expr).is_ok() {
                        return self.expr(func, &a.expr);
                    }
                }
                // `Object.freeze({ .. }) satisfies T` can have more than a `T`.
                if matches!(strip(&a.expr), ast::Expr::Call(_)) && !self.in_javascript && self.type_aside(func, &a.expr).is_ok() {
                    return self.expr(func, &a.expr);
                }
                let got = self.expr_hint(func, &a.expr, Some(want))?;
                self.check(a.span, want, got)?;
                Ok(got)
            }
            // Where what is not there is asked for, it is not taken away again.
            E::TsNonNull(n) if func.missing != records::Missing::Trap && matches!(opt::sure(e), E::Member(_)) => self.expr(func, &n.expr),
            E::TsNonNull(n) => {
                if let ast::Expr::Call(c) = strip(&n.expr) {
                    func.non_null = matches!(&c.callee, ast::Callee::Expr(e) if matches!(&**e, ast::Expr::Member(_)));
                }
                let ty = self.expr_opt(func, &n.expr);
                func.non_null = false;
                Ok(self.non_null(func, ty?))
            }
            // The parent's getter.
            E::SuperProp(s) if matches!(s.prop, ast::SuperProp::Ident(_)) => self.super_accessor(func, s, "get.", Vec::new()),
            e => self.err(e.span(), "this expression is not supported yet"),
        }
    }

    /// `test ? a : b`; `hint` is the type expected of it.
    /// An arm of `a ? b : c`, compiled aside.
    fn arm(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<(Ty, String)> {
        let Some(call) = desugar::never(e) else { return self.aside_hint(func, e, hint) };
        let before = std::mem::take(&mut func.code);
        let done = self.effect(func, call);
        func.emit("unreachable");
        let code = std::mem::replace(&mut func.code, before);
        done.map(|()| (Ty::Void, code))
    }

    fn conditional(&mut self, func: &mut Func, c: &ast::CondExpr, hint: Option<Ty>) -> R<Ty> {
        if let Some(yes) = self.decided(func, &c.test) {
            let arm = if yes { &c.cons } else { &c.alt };
            return match hint {
                Some(h) => self.expr_hint(func, arm, Some(h)),
                None => self.expr(func, arm),
            };
        }
        // `{ c: { d = 9 } = {} }` of an object that always has a `c`: the `{}`,
        // which has no `d`, is not used.
        if let (false, ast::Expr::Bin(t), ast::Expr::Object(o), ast::Expr::Member(m)) = (self.in_javascript || func.name.starts_with("__"), &*c.test, &*c.cons, &*c.alt) {
            if o.props.is_empty() && t.op == ast::BinaryOp::EqEqEq && *t.left == *c.alt && matches!(m.prop, ast::MemberProp::Ident(_)) {
                let of = self.type_aside(func, &m.obj)?;
                let ty = self.type_aside(func, &c.alt)?;
                if matches!((of, ty), (Ty::Obj(o), Ty::Obj(_)) if self.classes[o].object.is_some() && self.record_value(of).is_none()) && self.record_value(ty).is_none() && !self.takes_undefined(ty) {
                    return self.expr(func, &c.alt);
                }
            }
        }
        // `ok ? xs[i] : undefined`
        let nothing = |e: &ast::Expr| matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined");
        let mut missing = std::mem::replace(&mut func.arms_missing, records::Missing::Trap);
        if !self.in_javascript && (nothing(&c.cons) || nothing(&c.alt)) {
            missing = records::Missing::Undefined;
        }
        let (yes, no) = (
            self.facts(func, &c.test, false),
            self.facts(func, &c.test, true),
        );
        self.cond(func, &c.test)?;
        let (narrow_yes, narrow_no) = (
            self.narrowings(func, &c.test, false),
            self.narrowings(func, &c.test, true),
        );
        // `x === undefined ? {} : x`, as for `{ a = 1 }: { a?: number } = {}`:
        // the literal is one of what `x` can be.
        let default = |b: &ast::BinExpr| b.op == ast::BinaryOp::EqEqEq && matches!(&*b.right, ast::Expr::Ident(i) if &*i.sym == "undefined") && swc_common::EqIgnoreSpan::eq_ignore_span(&b.left, &c.alt);
        let literal = match strip(&c.cons) {
            ast::Expr::Object(_) | ast::Expr::Array(_) => true,
            // `= (a, b) => a === b` for an `(a: T, b: T) => boolean`.
            ast::Expr::Arrow(a) => a.params.iter().any(|p| matches!(p, ast::Pat::Ident(b) if b.type_ann.is_none())),
            // `= new Map()` for a `Map<string, number>`.
            ast::Expr::New(n) => n.type_args.is_none() && n.args.as_ref().is_none_or(|a| a.is_empty()) && matches!(&*n.callee, ast::Expr::Ident(i) if self.generic_classes.contains_key(&*i.sym)),
            _ => false,
        };
        let hint = match &*c.test {
            ast::Expr::Bin(b) if hint.is_none() && literal && !self.loose_arrays(func) && default(b) => {
                let ty = self.type_aside(func, &c.alt)?;
                Some(self.non_nullish_undefined(ty)).filter(|t| !self.is_unknown(*t) && *t != Ty::Undef)
            }
            _ if hint.is_none() => self.both_literals(func, (&c.cons, &narrow_yes), (&c.alt, &narrow_no))?,
            _ => hint,
        };
        // `x.ok ? x.name : []`
        let empty = |e: &ast::Expr| matches!(strip(e), ast::Expr::Array(a) if a.elems.is_empty());
        let (mut hint_yes, mut hint_no) = (hint, hint);
        if hint.is_none() && !self.in_javascript && empty(&c.cons) != empty(&c.alt) {
            let (e, other, narrow) = if empty(&c.cons) { (&c.cons, &c.alt, &narrow_no) } else { (&c.alt, &c.cons, &narrow_yes) };
            let before = func.narrow.clone();
            func.narrow_to(narrow.clone());
            let ty = self.type_aside(func, other);
            func.narrow = before;
            if let Some(t) = self.empty_beside(e, ty?) {
                *(if empty(&c.cons) { &mut hint_yes } else { &mut hint_no }) = Some(t);
            }
        }
        // `x ? x.fields : {}`, where these are a record.
        let bare = |e: &ast::Expr| matches!(strip(e), ast::Expr::Object(o) if o.props.is_empty());
        if hint.is_none() && !self.in_javascript && !func.name.starts_with("__") && bare(&c.cons) != bare(&c.alt) {
            let (other, narrow) = if bare(&c.cons) { (&c.alt, &narrow_no) } else { (&c.cons, &narrow_yes) };
            let before = func.narrow.clone();
            func.narrow_to(narrow.clone());
            let ty = self.type_aside(func, other);
            func.narrow = before;
            if let Some(t) = ty.ok().filter(|t| self.record_value(*t).is_some()) {
                *(if bare(&c.cons) { &mut hint_yes } else { &mut hint_no }) = Some(t);
            }
        }
        // The result type is known once both arms are compiled.
        let bounds = func.bounds.len();
        let before = func.narrow.clone();
        func.bounds.extend(yes);
        func.narrow_to(narrow_yes);
        self.missing_in(func, &c.cons, missing);
        let cons = self.arm(func, &c.cons, hint_yes);
        func.bounds.truncate(bounds);
        let after_cons = std::mem::replace(&mut func.narrow, before);
        func.bounds.extend(no);
        func.narrow_to(narrow_no);
        self.missing_in(func, &c.alt, missing);
        let alt = self.arm(func, &c.alt, hint_no);
        func.bounds.truncate(bounds);
        let ((mut cons_ty, mut cons), (mut alt_ty, mut alt)) = (cons?, alt?);
        // An arm that never returns has the type of the other, and what is
        // known after the other holds.
        match (desugar::never(&c.cons), desugar::never(&c.alt)) {
            (Some(_), None) => cons_ty = alt_ty,
            (None, Some(_)) => {
                alt_ty = cons_ty;
                func.narrow = after_cons;
            }
            _ => func.narrow = self.merged(after_cons, std::mem::take(&mut func.narrow)),
        }
        // `ok ? resolve(x) : reject(e)`
        if !self.in_javascript && (hint == Some(Ty::Void) || (cons_ty, alt_ty) == (Ty::Void, Ty::Void)) {
            for (ty, code, before) in [(cons_ty, cons, "if"), (alt_ty, alt, "else")] {
                func.emit(before);
                func.code.push_str(&code);
                if ty != Ty::Void {
                    func.emit("drop");
                }
            }
            func.emit("end");
            return Ok(Ty::Void);
        }
        for (ty, code) in [(&mut cons_ty, &mut cons), (&mut alt_ty, &mut alt)] {
            if *ty == Ty::Void {
                code.push_str("global.get $undef\n");
                *ty = Ty::Undef;
            }
        }
        if let ast::Expr::Bin(b) = &*c.test {
            if !self.in_javascript && !func.name.starts_with("__") && default(b) && self.is_unknown(cons_ty) && matches!(alt_ty, Ty::Obj(_) | Ty::Arr(_) | Ty::Str | Ty::Num) {
                if self.spec.defaults {
                    let before = std::mem::replace(&mut func.code, cons);
                    self.take(func, alt_ty);
                    cons = std::mem::replace(&mut func.code, before);
                    cons_ty = alt_ty;
                } else {
                    self.defaults.set(true);
                }
            }
        }
        let optional = |t: Ty| t.numeric() || matches!(t, Ty::Undef | Ty::Opt);
        // Two functions of different types, of which one can stand for the other.
        if let (Ty::Fn(_), Ty::Fn(_), true) = (cons_ty, alt_ty, cons_ty != alt_ty && !self.loose_arrays(func)) {
            // One that gives anything can be taken for one that gives a number,
            // but here that would say that it does.
            let gives = |t: Ty| if let Ty::Fn(f) = t { self.sig_of(f).ret } else { Ty::Void };
            let loose = |want: Ty, got: Ty| self.is_unknown(gives(got)) && !self.is_unknown(gives(want)) && gives(want) != Ty::Void;
            let fits = |want: Ty| [cons_ty, alt_ty].into_iter().all(|got| self.assignable(want, got) && (hint == Some(want) || !loose(want, got)));
            let wanted = hint.map(|h| if let Ty::Union(_) = h { self.non_nullish(h) } else { h });
            if let Some(want) = wanted.filter(|h| matches!(h, Ty::Fn(_))).into_iter().chain([alt_ty, cons_ty]).find(|t| fits(*t)) {
                cons.push_str(&self.convert(cons_ty, want));
                alt.push_str(&self.convert(alt_ty, want));
                (cons_ty, alt_ty) = (want, want);
            }
        }
        let ty = if hint == Some(Ty::Opt) && optional(cons_ty) && optional(alt_ty) { Ty::Opt } else { self.joined_of(cons_ty, alt_ty) };
        self.note_boolean(ty, &[(cons_ty, &c.cons), (alt_ty, &c.alt)]);
        cons.push_str(Self::join_code(cons_ty, ty));
        alt.push_str(Self::join_code(alt_ty, ty));
        func.emit(&format!("if (result {})", self.wt(ty)));
        func.code.push_str(&cons);
        func.emit("else");
        func.code.push_str(&alt);
        func.emit("end");
        Ok(ty)
    }

    /// `x === 1` in a function with `x: T`, where `T` is `string` now, or in
    /// `xs.some((x) => x === 1)` for the `string[]` of a `string[] | number[]`.
    fn never_equal(&self, b: &ast::BinExpr, l: Ty, r: Ty) -> bool {
        use ast::BinaryOp as B;
        let kind = |t: Ty| match t {
            Ty::Int | Ty::Num => 1,
            Ty::Str => 2,
            Ty::Bool => 3,
            // `v !== 0` with a `v` of `[...x]`, where `x instanceof Map` told
            // more of `x` than TypeScript knows.
            Ty::Arr(_) | Ty::Fn(_) => 4,
            Ty::Obj(_) if !self.is_bigint(t) && !self.is_symbol(t) => 4,
            _ => 0,
        };
        let differ = kind(l) != kind(r) && kind(l) != 0 && kind(r) != 0;
        differ && matches!(b.op, B::EqEqEq | B::NotEqEq) && (kind(l) == 4 || kind(r) == 4 || self.one_of > 0 || self.type_env.borrow().last().is_some_and(|e| !e.is_empty()))
    }

    /// Whether `want` is a record of functions, and object type `got` has
    /// only functions that can be used as those.
    fn functions_for(&self, want: Ty, got: usize) -> bool {
        let fields = &self.classes[got].fields;
        let plain = matches!(self.classes[got].object, Some(objects::Object::Shape(_))) && !fields.is_empty() && self.classes[got].methods.is_empty();
        let is = |v: Ty, t: Ty| matches!((v, t), (Ty::Fn(_), Ty::Fn(_))) && self.assignable(v, t);
        !self.in_javascript && plain && self.record_value(want).is_some_and(|v| self.named(got).all(|(name, t)| !name.contains(['.', '#', '%']) && is(v, *t)))
    }

    /// Whether functions of type `from` give all that those of type `to` do,
    /// and more, for the same arguments.
    fn gives_more(&self, to: usize, from: usize) -> bool {
        let (to, from) = (self.sig_of(to), self.sig_of(from));
        !to.rest && !from.rest && from.params.len() <= to.params.len()
            && from.params.iter().zip(&to.params).all(|(p, got)| self.assignable(*p, *got))
            && !matches!(to.ret, Ty::Void)
            && self.assignable(from.ret, to.ret)
    }

    /// Whether `got` is an array, or one of several, whose elements can each be
    /// one of those of the array `want`.
    fn arrays_fit(&self, want: Ty, got: Ty) -> bool {
        let Ty::Arr(w) = want else { return false };
        let of = self.elem(w);
        let all = |t: Ty| if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
        let twins = |t: Ty| matches!((of, t), (Ty::Obj(a), Ty::Obj(b)) if self.twins(a, b));
        let one = |t: Ty| self.assignable(of, t) || self.assignable(t, of) || twins(t);
        !self.is_unknown(got) && all(got).into_iter().all(|t| match t {
            Ty::Arr(k) => all(self.elem(k)).into_iter().all(one),
            t => matches!(t, Ty::Null | Ty::Undef),
        })
    }

    /// `e as T`, with `e` on the stack. Where TypeScript would believe it, a
    /// value that is not a `T` traps.
    pub(crate) fn cast(&mut self, func: &mut Func, span: Span, want: Ty, got: Ty) -> R<Ty> {
        // `f as { (): void; label: string }`
        if self.with_fields(func, want, got)? {
            return Ok(want);
        }
        // `x as Record<string, string | undefined>` of a `Record<string, string>`
        // stays what it is: only those that store `undefined` in it would differ.
        if let (Some(to), Some(from), false) = (self.record_value(self.non_nullish(want)), self.record_value(got), self.in_javascript) {
            if from != to && !self.is_unknown(to) && self.non_nullish(to) == from {
                return Ok(got);
            }
        }
        match (want, got) {
            // `undefined as T`, for what gets its value later.
            (_, Ty::Undef) if !self.in_javascript && !func.name.starts_with("__") && !self.takes_undefined(want) && want != Ty::Void => {
                let to = if want.numeric() { Ty::Opt } else { self.optional(want) };
                func.emit(&format!("drop\n{}", self.undefined_of(to)));
                Ok(to)
            }
            _ if want == got || (want.numeric() && got.numeric()) => Ok(got),
            _ if self.is_unknown(got) && !self.is_unknown(want) && want != Ty::Void => {
                self.take(func, want);
                Ok(want)
            }
            _ if self.other_function(want, got) => {
                self.take(func, want);
                Ok(want)
            }
            // `providers.get(key) as Provider<T> | undefined` of a
            // `Provider<any>` (`instances.rs`).
            _ if !self.in_javascript && self.copied_instance(self.non_nullish(got), self.non_nullish(want)) => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            _ if self.assignable(want, got) => {
                self.coerce(func, span, want, got)?;
                Ok(want)
            }
            // `f as (x: string | number) => void`, which can hold a function
            // of another type.
            (Ty::Fn(_), Ty::Union(u)) if self.members(u).iter().any(|m| matches!(m, Ty::Fn(_)) && *m != want) => {
                self.take(func, want);
                Ok(want)
            }
            // `name as string` of a `string | null` may still be `null`.
            (Ty::Str, Ty::Union(u)) if !self.in_javascript && !func.name.starts_with("__") && self.members(u).contains(&Ty::Null) && self.assignable(got, Ty::Str) => {
                self.spec.null_strings = true;
                self.spec.null_casts = true;
                func.emit("ref.cast (ref null $S)");
                Ok(want)
            }
            // `(props ?? {}) as Record<string, unknown>`: what is no record yet
            // becomes one.
            (want, Ty::Union(u)) if !self.in_javascript && self.record_value(want).is_some() && self.members(u).iter().any(|m| matches!(m, Ty::Obj(_)) && self.record_value(*m).is_none()) => {
                self.take(func, want);
                Ok(want)
            }
            // `(e as { code?: string }).code` of what a `catch` has, which can
            // be any object.
            (Ty::Obj(c), Ty::Union(_)) if !self.in_javascript && !func.name.starts_with("__") && self.classes[c].object.is_some() && got == self.caught_type() => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `(a as Record<string, Json>)[k]` of such a type: the record, or one
            // of the elements of an array.
            (Ty::Obj(_), Ty::Union(u)) if !self.in_javascript && !func.name.starts_with("__") && self.record_value(want).is_some()
                && self.members(u).iter().any(|m| matches!(m, Ty::Arr(_)))
                && self.members(u).iter().any(|m| self.record_value(*m).is_some() && self.assignable(want, *m)) =>
            {
                let (unknown, t) = (self.unknown(), func.temp(got));
                let fit = self.members(u).into_iter().filter(|m| self.record_value(*m).is_some() && self.assignable(want, *m)).collect();
                let fit = self.union_of(fit);
                let lists: Vec<Ty> = self.members(u).into_iter().filter(|m| matches!(m, Ty::Arr(_))).collect();
                func.emit(&format!("local.tee {t}"));
                self.test_any(func, &lists);
                func.emit(&format!("if (result {})\nlocal.get {t}", self.wt(want)));
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                func.emit(&format!("else\nlocal.get {t}"));
                self.from_union(func, fit);
                self.coerce(func, span, want, fit)?;
                func.emit("end");
                Ok(want)
            }
            // `v as object` of a `number | { c: number } | number[]`.
            (Ty::Any, Ty::Union(_)) if !self.in_javascript && !func.name.starts_with("__") && !self.is_unknown(got) => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `options as Defaulted` of one of several, of which some may lack
            // what it has.
            (Ty::Obj(w), Ty::Union(u)) if !self.in_javascript && !func.name.starts_with("__") && self.members(u).iter().any(|m| matches!(m, Ty::Obj(g) if self.fits_but_missing(w, *g))) => {
                for m in self.members(u) {
                    if matches!(m, Ty::Obj(g) if self.fits_but_missing(w, g) || self.assignable(want, m)) {
                        self.flow(want, m);
                    }
                }
                self.from_union(func, want);
                Ok(want)
            }
            (want, Ty::Union(_)) if self.assignable(got, want) => {
                self.from_union(func, want);
                Ok(want)
            }
            // `v as { a: Json[] }` of a `type Json = string | Json[] |
            // { [k: string]: Json }`, which says as little as `unknown`.
            (want, Ty::Union(u)) if !self.in_javascript && !func.name.starts_with("__") && !self.is_unknown(want)
                && self.members(u).iter().any(|m| self.record_value(*m).is_some())
                && (if let Ty::Union(w) = want { self.members(w) } else { vec![want] }).iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_)) && self.record_value(*m).is_none() && !self.members(u).contains(m)) =>
            {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `v as string | null` of a `string | boolean`: one that both have.
            (Ty::Union(w), Ty::Union(g)) if !self.in_javascript && !self.is_unknown(want) && self.members(w).iter().any(|m| self.members(g).contains(m)) => {
                let both: Vec<Ty> = self.members(w).into_iter().filter(|m| self.members(g).contains(m)).collect();
                let t = func.temp(got);
                func.emit(&format!("local.tee {t}"));
                self.test_any(func, &both);
                func.emit(&format!("i32.eqz\nif\nunreachable\nend\nlocal.get {t}"));
                Ok(want)
            }
            // `shape as { radius: number }`: one of those that have it.
            (Ty::Obj(_), Ty::Union(u)) if !self.in_javascript && self.members(u).iter().any(|m| matches!(m, Ty::Obj(_)) && self.assignable(want, *m)) => {
                let fit = self.members(u).into_iter().filter(|m| matches!(m, Ty::Obj(_)) && self.assignable(want, *m)).collect();
                let fit = self.union_of(fit);
                self.from_union(func, fit);
                self.coerce(func, span, want, fit)?;
                Ok(want)
            }
            // `this as Next<T> | Failed` of a class with a `kind: "N" | "E"`
            (Ty::Union(u), Ty::Obj(g)) if !self.in_javascript && !self.is_unknown(want) && self.members(u).iter().any(|m| matches!(m, Ty::Obj(_))) && self.members(u).iter().all(|m| m.nullish() || matches!(m, Ty::Obj(w) if self.all_but_literals(*w, g))) => {
                self.members(u).into_iter().filter(|m| !m.nullish()).for_each(|m| self.flow(m, got));
                Ok(want)
            }
            (Ty::Obj(w), Ty::Obj(g)) if !self.in_javascript && self.all_but_literals(w, g) => {
                self.flow(want, got);
                Ok(want)
            }
            // `out as User` of a `Partial<User>`.
            (Ty::Obj(w), Ty::Obj(g)) if !self.in_javascript && !func.name.starts_with("__") && !self.subclass(w, g) && self.conforms(g, w) && self.twins(w, g) => {
                let key = self.ty_key(want);
                let made = self.spec.made_as.entry(self.classes[g].name.clone()).or_insert_with(|| Some(key.clone()));
                if made.as_ref().is_some_and(|m| *m != key) {
                    *made = None;
                }
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `defaults as Record<string, any>` of a `{}`, which can be a
            // record or any other object.
            (Ty::Obj(_), Ty::Obj(g)) if !self.in_javascript && !func.name.starts_with("__") && self.classes[g].object.is_some() && self.named(g).next().is_none()
                && self.record_value(got).is_none() && self.record_value(want).is_some() =>
            {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `validated as Curve` of an object that may lack some of it.
            (Ty::Obj(w), Ty::Obj(g)) if !self.in_javascript && !func.name.starts_with("__") && self.fits_but_missing(w, g) => {
                self.flow(want, got);
                Ok(want)
            }
            (Ty::Obj(w), Ty::Obj(g)) if self.subclass(w, g) || self.conforms(g, w) => {
                func.emit(&format!("ref.cast {}", self.wt(want)));
                Ok(want)
            }
            // A generic function as one for values of any type.
            (Ty::Fn(w), Ty::Obj(_)) if !self.in_javascript && self.is_generic_fn(got) && {
                let sig = self.sig_of(w);
                sig.params.iter().chain([&sig.ret]).all(|t| self.is_unknown(*t) || matches!(t, Ty::Arr(_) | Ty::Fn(_)))
            } =>
            {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `dispatch as <T extends A>(action: T) => T`: for each way in
            // which that is called, a function that takes what this one gives.
            (Ty::Obj(w), Ty::Fn(_)) if !self.in_javascript && self.is_generic_fn(want) && self.named(w).all(|f| self.method_base(&f.0) == objects::CALL) => {
                let from = format!("%as{}", func.label_ids);
                func.label_ids += 1;
                func.scopes.push(Default::default());
                self.bind_local(func, &from, got);
                let mut props = Vec::new();
                for (i, (name, ty)) in self.classes[w].fields.clone().into_iter().enumerate() {
                    let unknown = self.unknown();
                    self.expr(func, &records::ident(&from, span))?;
                    self.coerce(func, span, unknown, got)?;
                    self.take(func, ty);
                    let one = format!("{from}.{i}");
                    self.bind_local(func, &one, ty);
                    let key = ast::PropName::Ident(ast::IdentName::new(name.as_str().into(), span));
                    let value = Box::new(records::ident(&one, span));
                    props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value }))));
                }
                let ty = self.object_lit(func, &ast::ObjectLit { span, props }, Some(want));
                func.scopes.pop();
                self.coerce(func, span, want, ty?)?;
                Ok(want)
            }
            // `get as () => T` of a `() => T | undefined`: a function that
            // calls it and takes what it gives as that.
            (Ty::Fn(w), Ty::Fn(g)) if !self.in_javascript && !func.name.starts_with("__") && self.gives_more(w, g) => {
                let (to, from) = (self.sig_of(w), format!("%as{}", func.label_ids));
                func.label_ids += 1;
                func.scopes.push(Default::default());
                self.bind_local(func, &from, got);
                func.fixed.insert(from.clone());
                let mut f = desugar::passing_all(&records::ident(&from, span), to.params.len());
                if let ast::Expr::Arrow(a) = &mut f {
                    if let ast::ArrowFunctionBody::Expr(e) = &mut *a.body {
                        let t = ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("%as".into(), span)), type_params: None };
                        **e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: e.clone(), type_ann: Box::new(ast::TsType::TsTypeRef(t)) });
                    }
                }
                let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                env.insert("%as".into(), to.ret);
                self.type_env.borrow_mut().push(env);
                let ty = self.expr_hint(func, &f, Some(want));
                self.type_env.borrow_mut().pop();
                func.scopes.pop();
                self.coerce(func, span, want, ty?)?;
                Ok(want)
            }
            // `Object.entries(o) as [Name, V][]`: elements that differ only in
            // the strings that they may hold.
            (Ty::Arr(w), Ty::Arr(g)) if self.same_fields(self.elem(w), self.elem(g)) => Ok(got),
            // `out as User` for a `Record<string, unknown>` that a program has
            // filled: an object with those fields.
            (Ty::Obj(c), Ty::Obj(_))
                if self.classes[c].object.is_some()
                    && self.record_value(got).is_some_and(|v| self.is_unknown(v) || !self.in_javascript && self.record_value(want).is_none()
                        // Also `{ name?: string }` of a `Record<string, string | number>`: each is looked at.
                        && self.named(c).all(|f| self.assignable(f.1, v) || self.assignable(v, self.non_nullish_undefined(f.1)))) =>
            {
                self.fields_of_record(func, span, c, got)?;
                Ok(want)
            }
            // `(point as Record<string, unknown>)[k]`: a record of its fields.
            (Ty::Obj(_), Ty::Obj(g)) if !self.in_javascript && !self.functions_for(want, g) && self.record_value(got).is_none() && !self.is_tuple(g) && self.named(g).next().is_some()
                && self.record_value(want).is_some_and(|v| self.is_unknown(v) || self.named(g).all(|f| self.assignable(v, f.1))) =>
            {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `arms as Record<string, (x: T) => R>`, where each of the
            // functions takes some of `T`: a record of the same functions.
            (Ty::Obj(_), Ty::Obj(g)) if self.functions_for(want, g) => {
                let from = format!("%arms{}", func.label_ids);
                func.label_ids += 1;
                func.scopes.push(Default::default());
                self.bind_local(func, &from, got);
                let props = self.named(g).map(|(name, _)| {
                    let ident = ast::IdentName::new(name.as_str().into(), span);
                    let value = ast::MemberExpr { span, obj: Box::new(records::ident(&from, span)), prop: ast::MemberProp::Ident(ident) };
                    let key = ast::PropName::Str(name.as_str().into());
                    ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Member(value)) })))
                });
                let copy = ast::Expr::Object(ast::ObjectLit { span, props: props.collect() });
                let ty = self.expr_hint(func, &copy, Some(want));
                func.scopes.pop();
                self.coerce(func, span, want, ty?)?;
                Ok(want)
            }
            // `p as Promise<number>` of a `Promise<number | string>`
            (Ty::Obj(w), Ty::Obj(g)) if !self.in_javascript && [w, g].iter().all(|c| self.classes[*c].generic.as_ref().is_some_and(|x| x.0 == "Promise")) => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, got)?;
                self.take(func, want);
                Ok(want)
            }
            // `xs.map(f) as [number, number]`: a tuple of the elements.
            (Ty::Obj(c), Ty::Arr(k)) if self.is_tuple(c) => {
                // `rows.map((r) => [...r]) as [[number, number], [number, number]]`
                let rows = matches!(self.elem(k), Ty::Arr(_)) && std::mem::take(&mut self.made_rows);
                let casts = !self.in_javascript && (matches!(self.elem(k), Ty::Union(_)) || rows) && self.named(c).any(|f| !self.assignable(f.1, self.elem(k)));
                let from = format!("%list{}", func.label_ids);
                func.label_ids += 1;
                func.scopes.push(Default::default());
                self.bind_local(func, &from, got);
                let element = |i: usize| {
                    let index = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None })));
                    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: index });
                    let expr = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(records::ident(&from, span)), prop }));
                    // One of a `(number | string)[]` is the type that it has
                    // in the tuple.
                    let type_ann = Box::new(library::type_named(&format!("%cast{i}"), span));
                    Some(records::arg(if casts { ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann }) } else { *expr }))
                };
                let elems = (0..self.classes[c].fields.len()).map(element).collect();
                let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                env.extend(self.classes[c].fields.iter().enumerate().map(|(i, f)| (format!("%cast{i}"), if f.1 == Ty::Int { Ty::Num } else { f.1 })));
                self.type_env.borrow_mut().push(env);
                let ty = self.expr_hint(func, &ast::Expr::Array(ast::ArrayLit { span, elems }), Some(want));
                self.type_env.borrow_mut().pop();
                func.scopes.pop();
                self.coerce(func, span, want, ty?)?;
                Ok(want)
            }
            // `undefined as T`, where `T` is `void`.
            (Ty::Void, Ty::Undef) if !self.in_javascript => {
                func.emit("drop");
                Ok(want)
            }
            (_, Ty::Void) if !self.in_javascript && (want == Ty::Undef || self.takes_undefined(want)) => {
                self.coerce(func, span, want, got)?;
                Ok(want)
            }
            _ => self.err(span, format!("{} cannot be taken as {}", self.tn(got), self.tn(want))),
        }
    }

    fn unary(&mut self, func: &mut Func, u: &ast::UnaryExpr) -> R<Ty> {
        use ast::UnaryOp as U;
        match u.op {
            U::Minus => {
                if let ast::Expr::Lit(ast::Lit::Num(n)) = &*u.arg {
                    return Ok(Self::number(func, -n.value));
                }
                let mut ty = self.expr(func, &u.arg)?;
                if let Some(ty) = self.big_unary(func, u.span, ty, false)? {
                    return Ok(ty);
                }
                if matches!(ty, Ty::Str | Ty::Obj(_)) || self.is_unknown(ty) || self.loose_arrays(func) && ty.is_ref() {
                    ty = self.to_number(func, u.arg.span(), ty)?;
                }
                self.check(u.arg.span(), Ty::Num, ty)?;
                if ty == Ty::Int && func.kind != Kind::Int {
                    func.emit("f64.convert_i32_s\nf64.neg");
                    return Ok(Ty::Num);
                }
                if ty == Ty::Int {
                    // -0 and -(-2^31) are not i32s.
                    func.emit("local.tee $ta\ni32.eqz\nlocal.get $ta\ni32.const 0x80000000\ni32.eq\ni32.or");
                    func.emit("if\nthrow $int_overflow\nend\ni32.const 0\nlocal.get $ta\ni32.sub");
                } else {
                    func.emit("f64.neg");
                }
                Ok(ty)
            }
            U::Plus => {
                let ty = self.expr(func, &u.arg)?;
                self.to_number(func, u.arg.span(), ty)
            }
            U::Bang => {
                self.cond(func, &u.arg)?;
                func.emit("i32.eqz");
                Ok(Ty::Bool)
            }
            U::TypeOf => {
                let ty = self.type_of_expr(func, &u.arg)?;
                self.type_of_inherited(func, &u.arg, ty)
            }
            U::Tilde => {
                if self.has_bigints(func) && !self.only_numbers(func, &u.arg) {
                    let ty = self.expr_opt(func, &u.arg)?;
                    if let Some(ty) = self.big_unary(func, u.span, ty, true)? {
                        return Ok(ty);
                    }
                    self.int32(func, u.arg.span(), ty)?;
                } else {
                    self.operand32(func, &u.arg)?;
                }
                func.emit("i32.const -1\ni32.xor");
                Ok(self.from_int32(func, false))
            }
            U::Void => {
                self.effect(func, &u.arg)?;
                func.emit("global.get $undef");
                Ok(Ty::Undef)
            }
            U::Delete => self.delete(func, u),
        }
    }

    /// `left op right` for an arithmetic `op`, with `left` (of type `l`)
    /// already on the stack.
    /// Takes a value of a union that has numbers as the number that it is.
    fn number_in(&self, func: &mut Func, ty: Ty) -> Ty {
        match ty {
            Ty::Union(u) if self.members(u).contains(&Ty::Num) && !self.members(u).iter().any(|t| self.is_bigint(*t) || t.nullish()) => {
                self.from_union(func, Ty::Num);
                Ty::Num
            }
            ty => ty,
        }
    }

    fn arith(
        &mut self,
        func: &mut Func,
        span: Span,
        op: ast::BinaryOp,
        l: Ty,
        left: Option<&ast::Expr>,
        right: &ast::Expr,
    ) -> R<Ty> {
        use ast::BinaryOp as B;
        if self.as_nan(func, right, op != B::Add || l.numeric() || l == Ty::Opt) {
            func.missing = records::Missing::NaN;
        } else if op == B::Add && l == Ty::Str && self.may_be_past_end(func, right, true) {
            func.missing = records::Missing::Undefined;
        }
        let (mut r, mut code) = self.aside_opt(func, right)?;
        let mut l = l;
        if let Some(ty) = self.big_binary(func, span, op, l, (r, &code))? {
            return Ok(ty);
        }
        if op != B::Add || ((l.numeric() || l == Ty::Opt) && (r.numeric() || r == Ty::Opt)) {
            // `undefined` counts as NaN.
            l = if l == Ty::Opt { Ty::Num } else { l };
            r = if r == Ty::Opt { Ty::Num } else { r };
        } else {
            l = self.boxed(func, l);
            let before = std::mem::replace(&mut func.code, code);
            r = self.boxed(func, r);
            code = std::mem::replace(&mut func.code, before);
        }
        // Only objects can say what they are as a primitive value.
        let plain = |t: Ty| t.numeric() || matches!(t, Ty::Str | Ty::Bool | Ty::Null | Ty::Undef | Ty::Opt);
        if op == B::Add && (l == Ty::Str || r == Ty::Str) && (plain(l) && plain(r) || !self.has_primitives(func)) {
            return self.string_add(func, span, l, r, code);
        }
        if self.is_unknown(l) || self.is_unknown(r) || (self.loose_arrays(func) && !(l.numeric() && r.numeric())) {
            if op == B::Add {
                let text = l == Ty::Str || r == Ty::Str;
                let got = self.dynamic_call(func, span, "__plus", l, (r, code), None)?;
                if text {
                    self.coerce(func, span, Ty::Str, got)?;
                    return Ok(Ty::Str);
                }
                return Ok(got);
            }
            l = self.to_number(func, span, l)?;
            let before = std::mem::replace(&mut func.code, code);
            r = self.to_number(func, right.span(), r)?;
            code = std::mem::replace(&mut func.code, before);
        }
        if op != B::Add {
            l = self.date_time(l, &mut func.code);
            r = self.date_time(r, &mut code);
        }
        if op != B::Add && !self.in_javascript {
            // `o[k] * 2`, where TypeScript knows that `o[k]` is a number.
            l = self.number_in(func, l);
            let before = std::mem::replace(&mut func.code, code);
            r = self.number_in(func, r);
            code = std::mem::replace(&mut func.code, before);
        }
        if !(l.numeric() && r.numeric()) {
            return self.err(
                span,
                format!("`{}` on {} and {}", op.as_str(), self.tn(l), self.tn(r)),
            );
        }
        let int = match op {
            B::Add => Some("i64.add"),
            B::Sub => Some("i64.sub"),
            B::Mul => Some("i64.mul"),
            _ => None,
        };
        // Elsewhere an i32 (a field's) can overflow with no fallback to catch it.
        if let (Some(int), Ty::Int, Ty::Int, Kind::Int) = (int, l, r, func.kind) {
            func.code.push_str(&code);
            let (a, b) = (
                left.map_or(I32, |e| self.range(func, e)),
                self.range(func, right),
            );
            let sum = match op {
                B::Add => Some((a.0 + b.0, a.1 + b.1)),
                B::Sub => Some((a.0 - b.1, a.1 - b.0)),
                _ => None,
            };
            match sum {
                // Cannot overflow, and integer + and - never give -0.
                Some((lo, hi)) if lo >= I32.0 && hi <= I32.1 => {
                    func.emit(if op == B::Add { "i32.add" } else { "i32.sub" })
                }
                _ => Self::int_op(func, int),
            }
            return Ok(Ty::Int);
        }
        // The remainder of an int32 has its sign, also when it is 0.
        if let (B::Mod, Ty::Int, Some(by)) = (op, l, int_literal(right).filter(|by| *by != 0)) {
            let x = func.temp(Ty::Int);
            func.emit(&format!("local.tee {x}\ni32.const {by}\ni32.rem_s\nf64.convert_i32_s\nlocal.get {x}\nf64.convert_i32_s\nf64.copysign"));
            return Ok(Ty::Num);
        }
        if l == Ty::Num && matches!(right, ast::Expr::Lit(ast::Lit::Num(n)) if n.raw.as_deref() == Some(OLD)) {
            let old = func.temp(Ty::Num);
            func.emit(&format!("local.tee {old}"));
            func.old = Some(old);
        }
        self.to_f64(func, l, r, code);
        func.emit(match op {
            B::Add => "f64.add",
            B::Sub => "f64.sub",
            B::Mul => "f64.mul",
            B::Div => "f64.div",
            _ => "call $rt_rem",
        });
        Ok(Ty::Num)
    }

    /// Pushes `right` (compiled aside) after `left`, both as f64s.
    fn to_f64(&self, func: &mut Func, l: Ty, r: Ty, right: String) {
        if l == Ty::Int {
            func.emit("f64.convert_i32_s");
        }
        func.code.push_str(&right);
        if r == Ty::Int {
            func.emit("f64.convert_i32_s");
        }
    }

    /// A compile-time value: number literals, known `const`s and
    /// arithmetic and bitwise operators on them.
    fn const_value(&self, func: &Func, e: &ast::Expr) -> Option<f64> {
        use ast::BinaryOp as B;
        match strip(e) {
            ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value),
            // Unless it could be read before it is there (`tdz.rs`).
            ast::Expr::Ident(i) if func.binding(&i.sym).is_none() && !(i.optional && self.asked.as_deref() != Some(&*i.sym)) => {
                self.consts.get(&*i.sym).copied()
            }
            ast::Expr::Unary(u) => {
                let v = self.const_value(func, &u.arg)?;
                match u.op {
                    ast::UnaryOp::Minus => Some(-v),
                    ast::UnaryOp::Plus => Some(v),
                    ast::UnaryOp::Tilde => Some(!to_int32(v) as f64),
                    _ => None,
                }
            }
            ast::Expr::Bin(b) => {
                let (l, r) = (
                    self.const_value(func, &b.left)?,
                    self.const_value(func, &b.right)?,
                );
                let (a, c) = (to_int32(l), to_int32(r) as u32 & 31);
                Some(match b.op {
                    B::Add => l + r,
                    B::Sub => l - r,
                    B::Mul => l * r,
                    B::Div => l / r,
                    B::BitAnd => (a & to_int32(r)) as f64,
                    B::BitOr => (a | to_int32(r)) as f64,
                    B::BitXor => (a ^ to_int32(r)) as f64,
                    B::LShift => a.wrapping_shl(c) as f64,
                    B::RShift => (a >> c) as f64,
                    B::ZeroFillRShift => ((a as u32) >> c) as f64,
                    _ => return None,
                })
            }
            _ => None,
        }
    }

    /// Whether `e` is an int32 by construction: a bitwise operator or an
    /// int32 constant.
    fn is_int32(&self, func: &Func, e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Bin(b) => bitwise(b.op) && b.op != ast::BinaryOp::ZeroFillRShift && (!self.has_bigints(func) || self.only_numbers(func, e)),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde => !self.has_bigints(func) || self.only_numbers(func, e),
            e => self
                .const_value(func, e)
                .is_some_and(|v| to_int32(v) as f64 == v && !(v == 0.0 && v.is_sign_negative())),
        }
    }

    /// Whether `e` is an operation on bits, or one of several.
    fn makes_bits(e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Bin(b) => bitwise(b.op),
            ast::Expr::Unary(u) => u.op == ast::UnaryOp::Tilde,
            ast::Expr::Lit(ast::Lit::Num(_)) => true,
            ast::Expr::Cond(c) => Self::makes_bits(&c.cons) && Self::makes_bits(&c.alt),
            _ => false,
        }
    }

    /// Whether `e` is an int32, or a sum of int32s: with the low 32 bits of
    /// each step, the result has the same low 32 bits.
    fn int_sum(&self, func: &Func, e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub) => self.int_sum(func, &b.left) && self.int_sum(func, &b.right),
            ast::Expr::Ident(i) => matches!(func.binding(&i.sym), Some((_, Ty::Int, Slot::Local | Slot::Param(_)))),
            // `__I8`, `__I16` and `__I32` of the library.
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) => {
                matches!(strip(obj), ast::Expr::Ident(i) if matches!(func.binding(&i.sym), Some((_, Ty::Arr(0..=2), _))))
            }
            e => self.is_int32(func, e),
        }
    }

    /// Whether `e` is an int32: also a variable or a field that only holds
    /// them.
    pub(crate) fn int_value(&mut self, func: &mut Func, e: &ast::Expr) -> bool {
        let named = match strip(e) {
            ast::Expr::Ident(_) => true,
            ast::Expr::Member(m) => m.prop.is_ident(),
            _ => false,
        };
        self.int_sum(func, e) && !matches!(strip(e), ast::Expr::Bin(b) if !bitwise(b.op)) || named && self.type_aside(func, e) == Ok(Ty::Int)
    }

    /// `e` converted with ToInt32, as an i32 on the stack.
    fn operand32(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        if let Some(v) = self.const_value(func, e) {
            func.emit(&format!("i32.const {}", to_int32(v)));
            return Ok(());
        }
        match strip(e) {
            ast::Expr::Bin(b) if bitwise(b.op) && (!self.has_bigints(func) || self.only_numbers(func, e)) => {
                self.operand32(func, &b.left)?;
                self.operand32(func, &b.right)?;
                func.emit(bit_op(b.op));
                Ok(())
            }
            ast::Expr::Bin(b) if self.int_sum(func, e) => {
                self.operand32(func, &b.left)?;
                self.operand32(func, &b.right)?;
                func.emit(if b.op == ast::BinaryOp::Add { "i32.add" } else { "i32.sub" });
                Ok(())
            }
            // `h * 31 + s.charCodeAt(i)`
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub | ast::BinaryOp::Mul) && self.sum_bits(func, e)?.is_some() => self.low_bits(func, e),
            // `(i % 10) | 0`
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::Mod && int_literal(&b.right).is_some_and(|by| by != 0) && self.int_value(func, &b.left) => {
                self.operand32(func, &b.left)?;
                func.emit(&format!("i32.const {}\ni32.rem_s", int_literal(&b.right).expect("just checked")));
                Ok(())
            }
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Tilde && (!self.has_bigints(func) || self.only_numbers(func, e)) => {
                self.operand32(func, &u.arg)?;
                func.emit("i32.const -1\ni32.xor");
                Ok(())
            }
            ast::Expr::Cond(c) if Self::makes_bits(&c.cons) && Self::makes_bits(&c.alt) => {
                self.cond(func, &c.test)?;
                func.emit("if (result i32)");
                let before = func.narrow.clone();
                func.narrow_to(self.narrowings(func, &c.test, false));
                self.operand32(func, &c.cons)?;
                func.narrow.clone_from(&before);
                func.narrow_to(self.narrowings(func, &c.test, true));
                func.emit("else");
                self.operand32(func, &c.alt)?;
                func.narrow = before;
                self.forget_assigned(func, &c.cons);
                self.forget_assigned(func, &c.alt);
                func.emit("end");
                Ok(())
            }
            // Half of a number's bits.
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. })
                if matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, "__hi" | "__lo")) =>
            {
                let ty = self.expr(func, &args[0].expr)?;
                self.coerce(func, e.span(), Ty::Num, ty)?;
                func.emit("i64.reinterpret_f64");
                if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__hi") {
                    func.emit("i64.const 32\ni64.shr_u");
                }
                func.emit("i32.wrap_i64");
                Ok(())
            }
            e => {
                let ty = self.expr_opt(func, e)?;
                self.int32(func, e.span(), ty)
            }
        }
    }

    /// Converts a number on the stack to an i32 the way JS's ToInt32 does;
    /// an f64 that is already an int32 converts inline.
    fn int32(&mut self, func: &mut Func, span: Span, ty: Ty) -> R<()> {
        match ty {
            t if self.is_unknown(t) || self.loose_arrays(func) && t.is_ref() => {
                let ty = self.to_number(func, span, t)?;
                self.int32(func, span, ty)
            }
            Ty::Int => Ok(()),
            // An i32, too.
            Ty::Bool if self.loose_arrays(func) => Ok(()),
            Ty::Num | Ty::Opt => {
                if Self::was_i32(func) {
                    return Ok(());
                }
                // The low half of an i64 is right below 2^63, also for what
                // `>>>` gives.
                let x = func.temp(Ty::Num);
                func.emit(&format!(
                    "local.tee {x}\nf64.abs\nf64.const 0x1p63\nf64.lt\n\
                     if (result i32)\nlocal.get {x}\ni64.trunc_sat_f64_s\ni32.wrap_i64\nelse\nlocal.get {x}\ncall $rt_toint32\nend"
                ));
                Ok(())
            }
            t => self.err(
                span,
                format!("bitwise operators take numbers, not {}", self.tn(t)),
            ),
        }
    }

    /// Takes back the conversion of an i32 to the number on the stack, if
    /// that is the last thing in the code.
    fn was_i32(func: &mut Func) -> bool {
        let Some(n) = ["f64.convert_i32_s\n", "f64.convert_i32_u\n"].iter().find_map(|c| func.code.strip_suffix(c)).map(str::len) else { return false };
        func.code.truncate(n);
        true
    }

    /// The i32 result of a bitwise operator as a number; `unsigned` for `>>>`.
    fn from_int32(&self, func: &mut Func, unsigned: bool) -> Ty {
        if func.kind == Kind::Int {
            if unsigned {
                func.emit("local.tee $ta\ni32.const 0\ni32.lt_s\nif\nthrow $int_overflow\nend\nlocal.get $ta");
            }
            return Ty::Int;
        }
        func.emit(if unsigned {
            "f64.convert_i32_u"
        } else {
            "f64.convert_i32_s"
        });
        Ty::Num
    }

    fn binary(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        use ast::BinaryOp as B;
        let hint = func.hint.take();
        let missing = std::mem::replace(&mut func.arms_missing, records::Missing::Trap);
        if self.unit_test(func, b)? {
            return Ok(Ty::Bool);
        }
        if matches!(b.op, B::LogicalAnd | B::LogicalOr) {
            if let Some(l) = self.decided(func, &b.left) {
                if l == (b.op == B::LogicalOr) {
                    func.emit(if l { "i32.const 1" } else { "i32.const 0" });
                    return Ok(Ty::Bool);
                }
                return match hint {
                    Some(h) => self.expr_hint(func, &b.right, Some(h)),
                    None => self.expr(func, &b.right),
                };
            }
            // On booleans: `a && b` as `if a then b else false`.
            let l = if b.op == B::LogicalOr { self.expr_missing(func, opt::sure(&b.left), records::Missing::False)? } else { self.expr(func, &b.left)? };
            if l != Ty::Bool {
                return self.logical_value(func, b, (l, l), hint, missing);
            }
            // The right side runs only when the left decided nothing.
            let before = func.narrow.clone();
            func.narrow_to(self.narrowings(func, &b.left, b.op == B::LogicalOr));
            let right = self.aside(func, &b.right);
            self.note_right(func, &b.right);
            func.narrow = before;
            self.forget_assigned(func, &b.right);
            let (r, right) = right?;
            if r != Ty::Bool {
                return self.logical_value(func, b, (l, l), hint, missing);
            }
            func.emit("if (result i32)");
            if b.op == B::LogicalOr {
                func.emit("i32.const 1\nelse");
            }
            func.code.push_str(&right);
            if b.op == B::LogicalAnd {
                func.emit("else\ni32.const 0");
            }
            func.emit("end");
            return Ok(Ty::Bool);
        }
        if b.op == B::Exp && self.has_bigints(func) && !(self.only_numbers(func, &b.left) && self.only_numbers(func, &b.right)) {
            let l = self.expr(func, &b.left)?;
            let (r, code) = self.aside(func, &b.right)?;
            if let Some(ty) = self.big_binary(func, b.span, b.op, l, (r, &code))? {
                return Ok(ty);
            }
            func.emit("drop");
        }
        if b.op == B::Exp {
            let mut args = [&b.left, &b.right].map(|e| ast::ExprOrSpread { spread: None, expr: e.clone() }).to_vec();
            if self.loose_arrays(func) {
                self.to_numbers(func, &mut args)?;
            }
            let callee = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("__Math_pow".into(), b.span)));
            return self.call(func, &ast::CallExpr { span: b.span, callee: ast::Callee::Expr(callee), args, ..Default::default() });
        }
        if b.op == B::NullishCoalescing {
            if matches!(opt::sure(&b.left), ast::Expr::Member(_)) {
                func.missing = records::Missing::Flag;
            } else if strip(&b.left).is_cond() {
                // `(c ? f() : xs[i]) ?? y`
                self.missing_in(func, &b.left, records::Missing::Undefined);
            }
            if !self.in_javascript && strip(&b.left).is_call() {
                func.opt = opt::id(&b.left);
            }
            let (l, now) = self.expr_raw(func, &b.left)?;
            // An `Opt` that is not `undefined` is a number.
            let now = if l == Ty::Opt && !self.in_javascript { Ty::Num } else { now };
            // Not for a read that comes later.
            func.missing = records::Missing::Trap;
            return self.logical_value(func, b, (l, now), hint, missing);
        }
        if let Some(ty) = self.typeof_compare(func, b)? {
            return Ok(ty);
        }
        if let Some(ty) = self.nullish_compare(func, b)? {
            return Ok(ty);
        }
        if b.op == B::InstanceOf {
            return self.instance_of(func, b);
        }
        if let Some(ty) = self.made_by(func, b)? {
            return Ok(ty);
        }
        if b.op == B::In {
            return self.has_key(func, b);
        }
        // `table[x] > 0`, where nothing need be at `x`.
        let order = matches!(b.op, B::Lt | B::LtEq | B::Gt | B::GtEq);
        let equal = matches!(b.op, B::EqEqEq | B::NotEqEq | B::EqEq | B::NotEq);
        let (lack_l, lack_r) = (order && self.may_lack(func, &b.left), order && self.may_lack(func, &b.right));
        if let Some(op) = cmp32(b.op).filter(|_| !lack_l && !lack_r) {
            let (li, ri) = (self.is_int32(func, &b.left), self.is_int32(func, &b.right));
            if li && ri {
                self.operand32(func, &b.left)?;
                self.operand32(func, &b.right)?;
                func.emit(op);
                return Ok(Ty::Bool);
            }
            // An int32 constant or bitwise result next to an i32 (a field's)
            // compares as an i32.
            if li || ri {
                if let Some(missing) = self.beside_literal(func, b).filter(|_| !li) {
                    func.missing = missing;
                }
                if (order || equal) && self.as_nan(func, &b.left, !li) {
                    func.missing = records::Missing::NaN;
                }
                let (l, left) = self.side(func, &b.left, li)?;
                if (order || equal) && self.as_nan(func, &b.right, !ri) {
                    func.missing = records::Missing::NaN;
                }
                let (r, right) = self.side(func, &b.right, ri)?;
                if l.numeric() && r.numeric() {
                    func.code.push_str(&left);
                    return self.num_cmp(func, b, l, r, right);
                }
                if self.never_equal(b, l, r) {
                    let no = i32::from(b.op == B::NotEqEq);
                    func.emit(&format!("{left}\ndrop\n{right}\ndrop\ni32.const {no}"));
                    return Ok(Ty::Bool);
                }
                if order && !self.in_javascript && [(l, r), (r, l)].iter().any(|(a, b)| a.numeric() && *b == Ty::Undef) {
                    // `s.length < o.max`, where the type of `o` has no `max`:
                    // as with NaN.
                    func.emit(&format!("{left}\ndrop\n{right}\ndrop\ni32.const 0"));
                    return Ok(Ty::Bool);
                }
                if !matches!((l, r), (Ty::Union(_), _) | (_, Ty::Union(_))) && !self.loose_arrays(func) && !self.is_bigint(l) && !self.is_bigint(r) {
                    return self.err(b.span, format!("`{}` on {} and {}", b.op.as_str(), self.tn(l), self.tn(r)));
                }
            }
        }
        if bitwise(b.op) && self.is_int32(func, &b.left) {
            self.operand32(func, &b.left)?;
            self.operand32(func, &b.right)?;
            func.emit(bit_op(b.op));
            return Ok(self.from_int32(func, b.op == B::ZeroFillRShift));
        }
        if let Some(ty) = self.beside_string(func, b)? {
            return Ok(ty);
        }
        if lack_l {
            func.missing = records::Missing::Undefined;
        }
        let compares = matches!(b.op, B::Lt | B::LtEq | B::Gt | B::GtEq);
        if (compares || matches!(b.op, B::Add | B::Sub | B::Mul | B::Div | B::Mod)) && self.as_nan(func, &b.left, true) {
            if b.op != B::Add || matches!(self.type_aside(func, &b.right), Ok(t) if t.numeric() || t == Ty::Opt) {
                func.missing = records::Missing::NaN;
            }
        }
        // `xs[i] + "a"` shows `undefined`.
        if b.op == B::Add && func.missing == records::Missing::Trap && self.may_be_past_end(func, &b.left, true) && self.type_aside(func, &b.right) == Ok(Ty::Str) {
            func.missing = records::Missing::Undefined;
        }
        // `xs[i] === ys[k]`, where nothing need be at `i` or `k`: `undefined`
        // is the same as another one, and nothing else.
        let (past_l, past_r) = if equal && func.missing == records::Missing::Trap && self.beside_literal(func, b).is_none() {
            (self.may_be_past_end(func, &b.left, true), self.may_be_past_end(func, &b.right, true))
        } else {
            (false, false)
        };
        // Without a box for each: two numbers, or two strings that can be null.
        let marks = past_l && past_r && self.as_nan(func, &b.left, true) && self.as_nan(func, &b.right, true);
        let nulls = (past_l || past_r) && self.type_aside(func, &b.left) == Ok(Ty::Str) && self.type_aside(func, &b.right) == Ok(Ty::Str);
        let past = |me: &mut Self, func: &mut Func, e: &ast::Expr, other: &ast::Expr, other_past: bool| {
            let number = !other_past && me.as_nan(func, e, true) && matches!(me.type_aside(func, other), Ok(t) if t.numeric());
            match () {
                _ if marks => records::Missing::Mark,
                _ if nulls => records::Missing::Lost,
                _ if number => records::Missing::NaN,
                _ => records::Missing::Undefined,
            }
        };
        if past_l {
            func.missing = past(self, func, &b.left, &b.right, past_r);
        }
        let mut l = match self.beside_literal(func, b) {
            Some(missing) => self.expr_missing(func, &b.left, missing)?,
            None => self.expr_opt(func, &b.left)?,
        };
        if matches!(b.op, B::Add | B::Sub | B::Mul | B::Div | B::Mod) {
            return self.arith(func, b.span, b.op, l, Some(&b.left), &b.right);
        }
        if bitwise(b.op) {
            if self.has_bigints(func) {
                let (r, code) = self.aside_opt(func, &b.right)?;
                if let Some(ty) = self.big_binary(func, b.span, b.op, l, (r, &code))? {
                    return Ok(ty);
                }
            }
            self.int32(func, b.left.span(), l)?;
            self.operand32(func, &b.right)?;
            func.emit(bit_op(b.op));
            return Ok(self.from_int32(func, b.op == B::ZeroFillRShift));
        }
        if lack_r {
            func.missing = records::Missing::Undefined;
        }
        if compares && self.as_nan(func, &b.right, l.numeric() || l == Ty::Opt) {
            func.missing = records::Missing::NaN;
        }
        if past_r {
            func.missing = past(self, func, &b.right, &b.left, past_l);
        }
        let (mut r, mut code) = self.aside_opt(func, &b.right)?;
        if l == Ty::Opt || r == Ty::Opt {
            let equal = matches!(b.op, B::EqEqEq | B::EqEq | B::NotEqEq | B::NotEq);
            if (l, r) == (Ty::Opt, Ty::Opt) && equal {
                func.code.push_str(&code);
                let (x, y) = (func.temp(Ty::Num), func.temp(Ty::Num));
                func.emit(&format!("local.set {y}\nlocal.tee {x}\nlocal.get {y}\nf64.eq\nif (result i32)\ni32.const 1\nelse\nlocal.get {x}\nlocal.get {x}\nf64.eq\nif (result i32)\ni32.const 0\nelse\nlocal.get {x}\nlocal.get {y}\ncall $opt_same\nend\nend"));
                if matches!(b.op, B::NotEqEq | B::NotEq) {
                    func.emit("i32.eqz");
                }
                return Ok(Ty::Bool);
            }
            // Next to a number, `undefined` is as NaN: neither equal nor
            // smaller nor greater.
            if (compares || equal) && (l.numeric() || l == Ty::Opt) && (r.numeric() || r == Ty::Opt) {
                l = if l == Ty::Opt { Ty::Num } else { l };
                r = if r == Ty::Opt { Ty::Num } else { r };
            } else {
                l = self.boxed(func, l);
                let before = std::mem::replace(&mut func.code, code);
                r = self.boxed(func, r);
                code = std::mem::replace(&mut func.code, before);
            }
        }
        if matches!(b.op, B::Lt | B::LtEq | B::Gt | B::GtEq) {
            l = self.date_time(l, &mut func.code);
            r = self.date_time(r, &mut code);
            if !self.loose_arrays(func) {
                let of_left = self.primitive(func, b.left.span(), l, "number")?;
                let said = of_left.is_some();
                l = of_left.unwrap_or(l);
                let before = std::mem::replace(&mut func.code, code);
                let of_right = self.primitive(func, b.right.span(), r, "number")?;
                r = of_right.unwrap_or(r);
                // Two strings or not is only known when it runs.
                let mixed = matches!(l, Ty::Union(_)) || matches!(r, Ty::Union(_));
                if (said || of_right.is_some()) && mixed {
                    let unknown = self.unknown();
                    self.coerce(func, b.right.span(), unknown, r)?;
                    let right = std::mem::replace(&mut func.code, before);
                    self.coerce(func, b.left.span(), unknown, l)?;
                    (l, r, code) = (unknown, unknown, right);
                } else {
                    code = std::mem::replace(&mut func.code, before);
                }
            }
        }
        if (l, r) == (Ty::Str, Ty::Str) && matches!(b.op, B::Lt | B::LtEq | B::Gt | B::GtEq) {
            func.code.push_str(&code);
            self.use_str_fn("$str_cmp");
            func.emit("call $str_cmp\ni32.const 0");
            func.emit(match b.op {
                B::Lt => "i32.lt_s",
                B::LtEq => "i32.le_s",
                B::Gt => "i32.gt_s",
                _ => "i32.ge_s",
            });
            return Ok(Ty::Bool);
        }
        if (l, r) == (Ty::Str, Ty::Str) && matches!(b.op, B::EqEqEq | B::EqEq | B::NotEqEq | B::NotEq) {
            match Self::const_string(&b.right).as_deref() {
                // `c === "("`
                Some([unit]) => {
                    self.use_str_fn("$str_is");
                    func.emit(&format!("i32.const {unit}\ncall $str_is"));
                }
                _ if nulls => {
                    func.code.push_str(&code);
                    let (x, y) = (func.temp(Ty::Str), func.temp(Ty::Str));
                    func.emit(&format!("local.set {y}\nlocal.tee {x}\nref.is_null\nlocal.get {y}\nref.is_null\ni32.or\nif (result i32)\nlocal.get {x}\nlocal.get {y}\nref.eq\nelse\nlocal.get {x}\nlocal.get {y}\ncall $str_eq\nend"));
                }
                _ => {
                    func.code.push_str(&code);
                    func.emit("call $str_eq");
                }
            }
            if matches!(b.op, B::NotEqEq | B::NotEq) {
                func.emit("i32.eqz");
            }
            return Ok(Ty::Bool);
        }
        let compares = matches!(b.op, B::Lt | B::LtEq | B::Gt | B::GtEq) && l.is_ref();
        let big = (self.is_bigint(l) || self.is_bigint(r) || self.has_bigints(func) && (self.may_be_bigint(l) || self.may_be_bigint(r))) && l != Ty::Void && r != Ty::Void;
        let order = [B::Lt, B::LtEq, B::Gt, B::GtEq].iter().position(|o| *o == b.op);
        if let (Some(op), true) = (order, self.is_unknown(l) && r.numeric() || l.numeric() && self.is_unknown(r)) {
            // Most often both are numbers: then the library is not asked.
            let first = l.numeric();
            let (x, n) = (func.temp(self.unknown()), func.temp(Ty::Num));
            if first {
                self.coerce(func, b.left.span(), Ty::Num, l)?;
                func.emit(&format!("local.set {n}"));
                func.code.push_str(&code);
                func.emit(&format!("local.set {x}"));
            } else {
                func.emit(&format!("local.set {x}"));
                func.code.push_str(&code);
                self.coerce(func, b.right.span(), Ty::Num, r)?;
                func.emit(&format!("local.set {n}"));
            }
            let number = format!("local.get {x}\nref.cast (ref $Num)\nstruct.get $Num 0");
            let boxed = format!("local.get {n}\nstruct.new $Num");
            let sides = if first { format!("local.get {n}\n{number}") } else { format!("{number}\nlocal.get {n}") };
            func.emit(&format!("local.get {x}\nref.test (ref $Num)\nif (result i32)\n{sides}\nf64.{}\nelse", ["lt", "le", "gt", "ge"][op]));
            let get = format!("local.get {x}\n");
            let (left, right) = if first { (boxed, get) } else { (get, format!("{boxed}\n")) };
            func.emit(left.trim_end());
            let unknown = self.unknown();
            self.dynamic_call(func, b.span, "__compared", unknown, (unknown, right), Some(op as f64))?;
            func.emit("end");
            return Ok(Ty::Bool);
        }
        // `a[k] < b[k]`, where they can be numbers and strings.
        let mixed = order.is_some() && [l, r].iter().any(|t| matches!(t, Ty::Union(_)));
        if (big || mixed || self.loose_arrays(func) && (l != r || compares)) && !(l.numeric() && r.numeric()) && l != Ty::Void && r != Ty::Void {
            let unknown = self.unknown();
            self.coerce(func, b.left.span(), unknown, l)?;
            let before = std::mem::replace(&mut func.code, code);
            let done = self.coerce(func, b.right.span(), unknown, r);
            code = std::mem::replace(&mut func.code, before);
            done?;
            (l, r) = (unknown, unknown);
        }
        if let (true, Some(op)) = (self.is_unknown(l) || self.is_unknown(r), order) {
            return self.dynamic_call(func, b.span, "__compared", l, (r, code), Some(op as f64));
        }
        if order.is_some() && !self.in_javascript && [(l, r), (r, l)].iter().any(|(a, b)| a.numeric() && *b == Ty::Undef) {
            // `s.length < o.max`, where the type of `o` has no `max`: as with
            // NaN.
            func.emit(&format!("drop\n{code}\ndrop\ni32.const 0"));
            return Ok(Ty::Bool);
        }
        if l.is_ref() || r.is_ref() {
            if matches!((l, r), (Ty::Union(_), _) | (_, Ty::Union(_)))
                && matches!(b.op, B::EqEqEq | B::EqEq | B::NotEqEq | B::NotEq)
            {
                if matches!(b.op, B::EqEq | B::NotEq) {
                    self.dynamic_call(func, b.span, "__looseEqual", l, (r, code), None)?;
                    if b.op == B::NotEq {
                        func.emit("i32.eqz");
                    }
                    return Ok(Ty::Bool);
                }
                return Ok(self.union_equal(func, l, r, &code, b.op == B::NotEqEq));
            }
            let (eq, ne) = (
                matches!(b.op, B::EqEqEq | B::EqEq),
                matches!(b.op, B::NotEqEq | B::NotEq),
            );
            if self.never_equal(b, l, r) {
                func.emit(&format!("drop\n{code}\ndrop\ni32.const {}", i32::from(ne)));
                return Ok(Ty::Bool);
            }
            if !(eq || ne) || !(self.assignable(l, r) || self.assignable(r, l)) {
                return self.err(
                    b.span,
                    format!("`{}` on {} and {}", b.op.as_str(), self.tn(l), self.tn(r)),
                );
            }
            // An `object` is an eqref.
            if l == Ty::Any {
                func.emit("ref.cast (ref null eq)");
            }
            // The same function may be behind different adapters.
            let own = |t: Ty| matches!(t, Ty::Fn(_));
            if own(l) {
                func.emit("call $fn_own");
            }
            func.code.push_str(&code);
            if own(r) {
                func.emit("call $fn_own");
            }
            if r == Ty::Any {
                func.emit("ref.cast (ref null eq)");
            }
            func.emit("ref.eq");
            if ne {
                func.emit("i32.eqz");
            }
            return Ok(Ty::Bool);
        }
        if l.numeric() && r.numeric() {
            return self.num_cmp(func, b, l, r, code);
        }
        if self.never_equal(b, l, r) {
            let no = i32::from(b.op == B::NotEqEq);
            func.emit(&format!("drop\n{code}\ndrop\ni32.const {no}"));
            return Ok(Ty::Bool);
        }
        if l != r {
            return self.err(
                b.span,
                format!("`{}` on {} and {}", b.op.as_str(), self.tn(l), self.tn(r)),
            );
        }
        func.code.push_str(&code);
        let op = match b.op {
            B::EqEqEq | B::EqEq => "i32.eq",
            B::NotEqEq | B::NotEq => "i32.ne",
            // `false < true`, as numbers.
            B::Lt if l == Ty::Bool => "i32.lt_s",
            B::LtEq if l == Ty::Bool => "i32.le_s",
            B::Gt if l == Ty::Bool => "i32.gt_s",
            B::GtEq if l == Ty::Bool => "i32.ge_s",
            _ => {
                return self.err(
                    b.span,
                    format!("`{}` on {} is not supported yet", b.op.as_str(), self.tn(l)),
                );
            }
        };
        func.emit(op);
        Ok(Ty::Bool)
    }

    /// Compares the number on the stack (of type `l`) with `right`, compiled
    /// aside: as i32s when both are, else as f64s.
    fn num_cmp(&self, func: &mut Func, b: &ast::BinExpr, l: Ty, r: Ty, code: String) -> R<Ty> {
        use ast::BinaryOp as B;
        let int = l == Ty::Int && r == Ty::Int;
        if !int {
            self.to_f64(func, l, r, code);
        } else {
            func.code.push_str(&code);
        }
        let op = match (b.op, int) {
            (B::Lt, true) => "i32.lt_s",
            (B::LtEq, true) => "i32.le_s",
            (B::Gt, true) => "i32.gt_s",
            (B::GtEq, true) => "i32.ge_s",
            (B::EqEqEq | B::EqEq, true) => "i32.eq",
            (B::NotEqEq | B::NotEq, true) => "i32.ne",
            (B::Lt, false) => "f64.lt",
            (B::LtEq, false) => "f64.le",
            (B::Gt, false) => "f64.gt",
            (B::GtEq, false) => "f64.ge",
            (B::EqEqEq | B::EqEq, false) => "f64.eq",
            (B::NotEqEq | B::NotEq, false) => "f64.ne",
            _ => {
                return self.err(
                    b.span,
                    format!("`{}` on number is not supported yet", b.op.as_str()),
                );
            }
        };
        func.emit(op);
        Ok(Ty::Bool)
    }

    /// `e` compiled aside; as an i32 when it is an int32 by construction.
    fn side(&mut self, func: &mut Func, e: &ast::Expr, int32: bool) -> R<(Ty, String)> {
        if !int32 {
            return self.aside(func, e);
        }
        let before = std::mem::take(&mut func.code);
        let done = self.operand32(func, e);
        let code = std::mem::replace(&mut func.code, before);
        done.map(|()| (Ty::Int, code))
    }

    fn call(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        if let Some(c) = self.quick_new(func, c) {
            return self.call(func, &c);
        }
        if let ast::Callee::Expr(e) = &c.callee {
            if let ast::Expr::Ident(i) = &**e {
                if let (Some(all), None) = (self.overloads.get(&*i.sym).cloned(), func.binding(&i.sym)) {
                    let (want, wants) = self.overload(func, c, &i.sym, &all, None)?;
                    let own = self.fns.get(&*i.sym).map(|s| s.params.clone()).unwrap_or_default();
                    let got = self.with_overload(c, wants, &own, |me, c| me.call_one(func, c))?;
                    let of: Vec<&ast::Function> = self.decls.get(&*i.sym).copied().into_iter().collect();
                    return self.overload_result(func, c.span, &of, (want, got));
                }
            }
        }
        self.fill_by_call(func, c);
        if let Some(ty) = self.call_for_each(func, c)? {
            return Ok(ty);
        }
        let got = self.call_one(func, c)?;
        if !narrow::keeps_elements(c) {
            narrow::forget_elements(func);
        }
        self.picked(func, c, got)
    }

    /// `((h) => h.times(h))(x)`: the parameters without a type have those of
    /// the arguments. `None` for anything else.
    fn called_at_once(&mut self, func: &mut Func, c: &ast::CallExpr, callee: &ast::Expr) -> R<Option<Ty>> {
        let ast::Expr::Arrow(a) = strip(callee) else { return Ok(None) };
        let untyped = |p: &ast::Pat| matches!(p, ast::Pat::Ident(b) if b.type_ann.is_none());
        if self.in_javascript || !a.params.iter().any(untyped) || a.params.len() > c.args.len() || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let mut a = a.clone();
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        for (p, given) in a.params.iter_mut().zip(&c.args) {
            let ast::Pat::Ident(b) = p else { continue };
            if b.type_ann.is_some() {
                continue;
            }
            let ty = match self.type_aside(func, &given.expr)? {
                Ty::Int => Ty::Num,
                Ty::Void | Ty::Null | Ty::Undef => return Ok(None),
                ty => ty,
            };
            let name = format!("%given{}", b.id.span.lo.0);
            b.type_ann = Some(Box::new(ast::TsTypeAnn { span: b.id.span, type_ann: Box::new(library::type_named(&name, b.id.span)) }));
            env.insert(name, ty);
        }
        self.type_env.borrow_mut().push(env);
        let r = self.call_one(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Arrow(a))), ..c.clone() });
        self.type_env.borrow_mut().pop();
        r.map(Some)
    }

    fn call_one(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let callee = match &c.callee {
            ast::Callee::Expr(e) => e,
            _ => return self.err(c.span, "this call is not supported yet"),
        };
        if let Some(ty) = self.called_at_once(func, c, callee)? {
            return Ok(ty);
        }
        let given = func.hint;
        if is_member(&c.callee, "String", "fromCharCode") {
            if c.args.iter().any(|a| a.spread.is_some()) {
                let f = ast::Expr::Ident(ast::Ident::new_no_ctxt("__fromCharCodes".into(), c.span));
                return self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(f)), ..c.clone() });
            }
            return self.from_char_code(func, c);
        }
        if console_method(&c.callee).is_some() {
            self.console_log(func, c)?;
            return Ok(Ty::Void);
        }
        // `const [a, b = 1] = tuple`
        if let (ast::Expr::Ident(i), [of, ast::ExprOrSpread { expr: at, .. }]) = (&**callee, &c.args[..]) {
            if &*i.sym == "__element" {
                if let (Ty::Obj(t), ast::Expr::Lit(ast::Lit::Num(n))) = (self.aside(func, &of.expr)?.0, &**at) {
                    if self.is_tuple(t) {
                        if n.value as usize >= self.classes[t].fields.len() {
                            func.emit("global.get $undef");
                            return Ok(Ty::Undef);
                        }
                    }
                    if self.is_tuple(t) || self.library_class(Ty::Obj(t), "RegExpMatchArray").is_some() {
                        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span: c.span, expr: at.clone() });
                        let read = ast::Expr::Member(ast::MemberExpr { span: c.span, obj: of.expr.clone(), prop });
                        return self.expr_missing(func, &read, records::Missing::Undefined);
                    }
                }
            }
        }
        // No function of the program reads it.
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__giveThis") && !self.takes_this() {
            return Ok(Ty::Void);
        }
        if let Some(ty) = self.surely_free(func, c)? {
            return Ok(ty);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__hash") {
            return self.hash(func, c);
        }
        if let ast::Expr::Ident(i) = &**callee {
            if let Some(ty) = self.thread_call(func, c, &i.sym)? {
                return Ok(ty);
            }
            if let Some(ty) = self.system_call(func, c, &i.sym)? {
                return Ok(ty);
            }
            if let Some(ty) = self.store_call(func, c, &i.sym)? {
                return Ok(ty);
            }
            if let Some(ty) = self.gap_call(func, c, &i.sym)? {
                return Ok(ty);
            }
            if let Some(ty) = self.view_call(func, c, &i.sym)? {
                return Ok(ty);
            }
            if let Some(ty) = self.dynamic_intrinsic(func, c, &i.sym, given)? {
                return Ok(ty);
            }
        }
        if let (ast::Expr::TsNonNull(n), false) = (&**callee, self.in_javascript) {
            if let ast::Expr::Member(m) = strip(&n.expr) {
                if matches!(self.type_aside(func, callee), Ok(Ty::Fn(f)) if self.sig_of(f).this) {
                    // `o.f!(x)` as `o.f!.call(o, x)`
                    let of = self.expr(func, &m.obj)?;
                    return self.with_value(func, c.span, of, |me, func, x| {
                        let f = ast::Expr::Member(ast::MemberExpr { obj: Box::new(x.clone()), ..m.clone() });
                        let f = Box::new(ast::Expr::TsNonNull(ast::TsNonNullExpr { span: n.span, expr: Box::new(f) }));
                        let prop = ast::MemberProp::Ident(ast::IdentName::new("call".into(), m.span));
                        let args = std::iter::once(records::arg(x)).chain(c.args.iter().cloned()).collect();
                        me.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: f, prop }))), args, ..c.clone() })
                    });
                }
            }
        }
        if let Some(ty) = self.promise_call(func, c, None)? {
            return Ok(ty);
        }
        if let Some(ty) = self.method_form(func, c)? {
            return Ok(ty);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__given") {
            return self.given_object(func, c, None);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__learn") {
            return self.learn(func, c);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__delegated") {
            return self.delegated(func, c);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__passed") {
            return self.passed(func, c);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__firsts") {
            return self.firsts(func, c);
        }
        if matches!(&**callee, ast::Expr::Ident(i) if &*i.sym == "__rest") {
            return self.object_rest(func, c);
        }
        if let Some(ty) = self.object_static(func, c)? {
            return Ok(ty);
        }
        if let Some(ty) = self.array_static(func, c)? {
            return Ok(ty);
        }
        if is_member(&c.callee, "performance", "now") && c.args.is_empty() {
            self.impure(func);
            func.emit("call $rt_now");
            return Ok(Ty::Num);
        }
        if let Some(m) = math_member(callee) {
            let (arity, op) = match m {
                "floor" => (1, "f64.floor"),
                "ceil" => (1, "f64.ceil"),
                "trunc" => (1, "f64.trunc"),
                "sqrt" => (1, "f64.sqrt"),
                "abs" => (1, "f64.abs"),
                "min" => (2, "f64.min"),
                "max" => (2, "f64.max"),
                "round" => (1, "call $rt_round"),
                _ => match self.static_call(func, c)? {
                    Some(ty) => return Ok(ty),
                    None => return self.err(c.span, format!("`Math.{m}` is not supported yet")),
                },
            };
            if matches!(m, "min" | "max") && (c.args.len() != 2 || c.args.iter().any(|a| a.spread.is_some())) {
                // Any number of them, by way of an array.
                let mut args = c.args.clone();
                if self.loose_arrays(func) {
                    self.to_numbers(func, &mut args)?;
                }
                let elems = args.into_iter().map(Some).collect();
                let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems });
                let nums = self.array(Ty::Num);
                self.expr_hint(func, &all, Some(nums))?;
                let name = format!("__math_{m}");
                self.library.insert(name.clone());
                self.impure(func);
                let wrap = func.kind == Kind::Plain && self.int_version(&name);
                func.emit(&format!("call ${}_{name}", if wrap { "w" } else { "f" }));
                return Ok(Ty::Num);
            }
            if c.args.len() != arity {
                return self.err(c.span, format!("`Math.{m}` takes {arity} arguments here"));
            }
            for a in &c.args {
                let ty = self.expr_opt(func, &a.expr)?;
                let ty = if self.is_unknown(ty) || self.loose_arrays(func) { self.to_number(func, a.span(), ty)? } else { ty };
                self.coerce(func, a.span(), Ty::Num, ty)?;
            }
            func.emit(op);
            return Ok(Ty::Num);
        }
        if let Some(ty) = self.static_call(func, c)? {
            return Ok(ty);
        }
        if let ast::Expr::Member(m @ ast::MemberExpr { prop: ast::MemberProp::Ident(_), .. }) = &**callee {
            return self.method_call(func, c, m);
        }
        if let (ast::Expr::Member(m @ ast::MemberExpr { prop: ast::MemberProp::Computed(_), .. }), true) = (&**callee, self.takes_this()) {
            if self.in_javascript || self.type_aside(func, callee).is_ok_and(|t| self.is_unknown(t) || matches!(t, Ty::Fn(_))) {
                return self.method_call(func, c, m);
            }
        }
        if let ast::Expr::SuperProp(s) = &**callee {
            return self.super_method(func, c, s);
        }
        let named = match &**callee {
            ast::Expr::Ident(i) => {
                func.binding(&i.sym).is_none()
                    && !self.globals.contains_key(&*i.sym)
                    && (self.fns.contains_key(&*i.sym) || self.generics.contains_key(&*i.sym))
            }
            _ => false,
        };
        if let ast::Expr::Ident(i) = &**callee {
            if !named && !i.optional && func.binding(&i.sym).is_none() && self.is_absent(func, &i.sym) {
                return self.expr(func, callee);
            }
            let undefined = i.optional && self.is_absent(func, &i.sym);
            if !named && !undefined && func.binding(&i.sym).is_none() && !self.globals.contains_key(&*i.sym) && !self.top_vars.contains_key(&*i.sym) {
                self.signed(i.span, &i.sym)?;
                return self.err(i.span, format!("`{}` is not a function", i.sym));
            }
        }
        if !named {
            if let Some(ty) = self.method_by_key(func, c, callee)? {
                return Ok(ty);
            }
            let (ty, code) = self.aside(func, callee)?;
            if self.is_unknown(ty) {
                func.code.push_str(&code);
                return self.any_call(func, c.span, &c.args);
            }
            if ty.nullish() && self.loose_arrays(func) || self.either_fn(func, ty) {
                func.code.push_str(&code);
                return self.either_call(func, c.span, ty, &c.args);
            }
            if self.is_generic_fn(ty) {
                return self.generic_call(func, c, callee);
            }
            let mut code = code;
            let before = std::mem::replace(&mut func.code, code);
            let ty = self.as_function(func, ty);
            code = std::mem::replace(&mut func.code, before);
            let Ty::Fn(f) = ty else {
                return self.err(c.span, format!("{} cannot be called", self.tn(ty)));
            };
            func.callee = if let ast::Expr::Ident(i) = strip(callee) { Some(i.sym.to_string()) } else { None };
            return self.call_closure(func, c.span, f, &code, &c.args);
        }
        let ast::Expr::Ident(name) = &**callee else { unreachable!() };
        if let Some(f) = self.generics.get(&*name.sym).copied().filter(|_| self.is_generic(func, &name.sym)) {
            if let Some(each) = self.by_each_key(func, c, f, &HashMap::new()) {
                return self.expr(func, &each);
            }
        }
        let callee = if self.is_generic(func, &name.sym) {
            self.instance(func, c, &name.sym, name.span)?
        } else {
            name.sym.to_string()
        };
        if let Some(&f) = self.decls.get(&*callee) {
            self.infer_fn(&callee, f)?;
        }
        let Some(sig) = self.fns.get(&callee).cloned() else {
            self.signed(name.span, &name.sym)?;
            return self.err(name.span, format!("`{}` is not a function", name.sym));
        };
        let given = if c.args.iter().any(|a| a.spread.is_some()) { usize::MAX } else { c.args.len() };
        let args = self.arguments(func, &c.args, &sig.params, sig.rest)?;
        let args = &args[..];
        let (params, ret) = (sig.params, sig.ret);
        if name.sym.starts_with("__") && !self.generics.contains_key(&*name.sym) {
            self.library.insert(callee.clone());
        }
        let defaults: Vec<Option<&'a ast::Expr>> = match self.decls.get(&*name.sym) {
            Some(f) => f
                .params
                .iter()
                .map(|p| match &p.pat {
                    ast::Pat::Assign(a) => Some(&*a.right),
                    _ => None,
                })
                .collect(),
            None => vec![None; params.len()],
        };
        let left_out = |i: usize| defaults[i].is_some() || self.takes_undefined(params[i]);
        let least = (0..params.len()).rposition(|i| !left_out(i)).map_or(0, |i| i + 1);
        let args = &self.fitting(func, args, params.len())?[..];
        if self.loose_arrays(func) && args.iter().any(|a| a.spread.is_some()) {
            let ty = self.expr(func, &ast::Expr::Ident(name.clone()))?;
            let unknown = self.unknown();
            self.coerce(func, c.span, unknown, ty)?;
            return self.any_call(func, c.span, &c.args);
        }
        // In JavaScript the functions of the language take anything.
        let anything = callee.starts_with("__") && !func.name.starts_with("__") && self.loose_arrays(func);
        if args.len() < least && !anything || args.len() > params.len() {
            let n = if least == params.len() { format!("{least}") } else { format!("{least} to {}", params.len()) };
            return self.err(c.span, format!("`{}` takes {n} arguments", name.sym));
        }
        if let Some(a) = args.iter().find(|a| a.spread.is_some()) {
            return self.err(a.span(), "only an array literal or a tuple can be spread into these parameters");
        }
        if !self.pure(&callee) {
            self.impure(func);
        }
        // An integer version calls integer versions; a pure f64 version calls
        // f64 versions; anything else goes through the wrapper.
        let int = func.kind == Kind::Int && self.int_version(&callee);
        for (i, want) in params.into_iter().enumerate() {
            // One that is left out before a rest parameter.
            let left_out = sig.rest && i >= given && i + 1 < args.len() && defaults[i].is_some();
            let a: &ast::Expr = match args.get(i).filter(|_| !left_out) {
                Some(a) => &a.expr,
                None => match defaults[i] {
                    Some(value) => value,
                    None if anything && !self.takes_undefined(want) => {
                        func.emit("global.get $undef");
                        let unknown = self.unknown();
                        self.for_language(func, c.span, &callee, want, unknown)?;
                        continue;
                    }
                    None => {
                        func.emit(self.undefined_of(want));
                        continue;
                    }
                },
            };
            let want = if int { self.int_param(&callee, i, want) } else { self.plain_param(&callee, i, want) };
            let got = if !int && want == Ty::Int && self.is_int32(func, a) {
                self.operand32(func, a)?;
                Ty::Int
            } else {
                if callee.starts_with("__") { self.expr_hint(func, a, Some(want))? } else { self.init(func, a, Some(want), records::Missing::Trap)? }
            };
            if leaves_int(want, got) {
                self.spec.num_params.insert((callee.clone(), i));
            }
            // A default, which is a constant, takes the place of `undefined`.
            if let (Some(value), false) = (defaults[i].filter(|_| args.get(i).is_some()), callee.starts_with("__") && func.name.starts_with("__") || self.is_unknown(got) || self.in_javascript) {
                let lost = got == Ty::Str && want == Ty::Str && self.lost_strings() && !callee.starts_with("__") && matches!(strip(a), ast::Expr::Ident(_) | ast::Expr::Member(_));
                if (self.takes_undefined(got) || lost) && !self.takes_undefined(want) && !matches!(got, Ty::Union(u) if self.members(u).contains(&Ty::Null)) {
                    if int && want == Ty::Int {
                        // It takes any number in the next compile.
                        self.spec.num_params.insert((callee.clone(), i));
                        self.or_constant(func, a.span(), (Ty::Num, got), value)?;
                        func.emit("i32.trunc_sat_f64_s");
                    } else {
                        self.or_constant(func, a.span(), (want, got), value)?;
                    }
                    continue;
                }
            }
            // In JavaScript the language makes a number of what its functions get.
            let number = matches!(want, Ty::Num | Ty::Int) && !matches!(got, Ty::Num | Ty::Int | Ty::Void) && !(got == Ty::Undef && defaults[i].is_some());
            if number && callee.starts_with("__") && !func.name.starts_with("__") && self.loose_arrays(func) {
                let got = match defaults[i].filter(|_| self.takes_undefined(got) || self.is_unknown(got)) {
                    Some(value) => {
                        let or = ast::ExprOrSpread { spread: None, expr: Box::new(value.clone()) };
                        self.library_call(func, a.span(), "__numberOr", got, vec![or], None)?
                    }
                    None => self.to_number(func, a.span(), got)?,
                };
                self.pass(func, a.span(), want, got)?;
                continue;
            }
            let copied = !callee.starts_with("__") && !(sig.rest && i + 1 == args.len()) && self.wide_copy_of(func, a.span(), (&name.sym, i), (want, got))?;
            if !copied && anything {
                self.for_language(func, a.span(), &callee, want, got)?;
            } else if !copied {
                self.pass(func, a.span(), want, got)?;
            }
        }
        if callee == "__construct" || callee.len() == 6 && callee.starts_with("__new") {
            self.site(func, c.span);
        }
        if int {
            func.emit(&format!("call $i_{callee}"));
            return Ok(self.int_ret(&callee));
        }
        let wrap = func.kind == Kind::Plain && self.int_version(&callee);
        func.emit(&format!("call ${}_{callee}", if wrap { "w" } else { "f" }));
        Ok(ret)
    }
}

impl<'a> Compiler<'a> {
    /// The value on the stack, a `got`, as a `want`, or the constant `value`
    /// if it is `undefined`.
    fn or_constant(&mut self, func: &mut Func, span: Span, (want, got): (Ty, Ty), value: &'a ast::Expr) -> R<()> {
        if got == Ty::Undef {
            func.emit("drop");
            let default = self.init(func, value, Some(want), records::Missing::Trap)?;
            return self.coerce(func, span, want, default);
        }
        let name = format!("%d{}", func.label_ids);
        func.label_ids += 1;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &name, got);
        let x = func.binding(&name).expect("bound above").0;
        func.emit(&format!("local.get {x}"));
        self.test_nullish(func, got, false, true);
        func.emit(&format!("if (result {})", self.wt(want)));
        let default = self.init(func, value, Some(want), records::Missing::Trap)?;
        self.coerce(func, span, want, default)?;
        func.emit(&format!("else\nlocal.get {x}"));
        if got == Ty::Opt {
            self.coerce(func, span, want, Ty::Num)?;
        } else {
            let rest = self.non_nullish(got);
            self.take(func, rest);
            self.coerce(func, span, want, rest)?;
        }
        func.emit("end");
        func.scopes.pop();
        Ok(())
    }
}

fn to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    (v.trunc().rem_euclid(4294967296.0) as u32) as i32
}

fn bitwise(op: ast::BinaryOp) -> bool {
    use ast::BinaryOp as B;
    matches!(
        op,
        B::BitAnd | B::BitOr | B::BitXor | B::LShift | B::RShift | B::ZeroFillRShift
    )
}

fn bit_op(op: ast::BinaryOp) -> &'static str {
    use ast::BinaryOp as B;
    match op {
        B::BitAnd => "i32.and",
        B::BitOr => "i32.or",
        B::BitXor => "i32.xor",
        B::LShift => "i32.shl",
        B::RShift => "i32.shr_s",
        _ => "i32.shr_u",
    }
}

/// The i32 comparison for `op`, when it has one.
fn cmp32(op: ast::BinaryOp) -> Option<&'static str> {
    use ast::BinaryOp as B;
    Some(match op {
        B::Lt => "i32.lt_s",
        B::LtEq => "i32.le_s",
        B::Gt => "i32.gt_s",
        B::GtEq => "i32.ge_s",
        B::EqEqEq | B::EqEq => "i32.eq",
        B::NotEqEq | B::NotEq => "i32.ne",
        _ => return None,
    })
}

fn strip(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => strip(tdz::asked(p).unwrap_or(&p.expr)),
        e => e,
    }
}

/// See `Spec::no_char`.
const NO_CHAR: &str = "(global $no_char (ref $S) (struct.new $S (i32.const 0) (array.new_default $U (i32.const 0)) (ref.null none) (ref.null none)))\n";

/// The most literals that one with spreads becomes.
const MOST_COPIES: usize = 512;

/// An integer literal that fits an i32, possibly negated.
fn int_literal(e: &ast::Expr) -> Option<i64> {
    let v = match strip(e) {
        ast::Expr::Lit(ast::Lit::Num(n)) => n.value,
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Minus => match strip(&u.arg) {
            ast::Expr::Lit(ast::Lit::Num(n)) => -n.value,
            _ => return None,
        },
        _ => return None,
    };
    (v.fract() == 0.0 && v >= I32.0 as f64 && v <= I32.1 as f64 && !(v == 0.0 && v.is_sign_negative())).then_some(v as i64)
}

/// Where a method of `console` writes: 1 for the standard output, 2 for the
/// standard error; `None` for any other call.
fn console_method(callee: &ast::Callee) -> Option<u8> {
    if ["log", "info", "debug"].iter().any(|m| is_member(callee, "console", m)) {
        return Some(1);
    }
    ["error", "warn"].iter().any(|m| is_member(callee, "console", m)).then_some(2)
}

/// `t` without parentheses.
fn strip_ts(t: &ast::TsType) -> &ast::TsType {
    match t {
        ast::TsType::TsParenthesizedType(p) => strip_ts(&p.type_ann),
        ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => strip_ts(&o.type_ann),
        t => t,
    }
}

impl Func {
    /// Whether control never reaches the end of `s`, which is compiled.
    fn leaves(&self, s: &ast::Stmt) -> bool {
        match s {
            ast::Stmt::Return(_) | ast::Stmt::Break(_) | ast::Stmt::Continue(_) | ast::Stmt::Throw(_) => true,
            ast::Stmt::Block(b) => b.stmts.last().is_some_and(|s| self.leaves(s)),
            ast::Stmt::If(i) => i.alt.as_ref().is_some_and(|a| self.leaves(&i.cons) && self.leaves(a)),
            ast::Stmt::Switch(s) => self.ended.contains(&s.span.lo),
            _ => false,
        }
    }
}

fn is_member(callee: &ast::Callee, object: &str, prop: &str) -> bool {
    let ast::Callee::Expr(e) = callee else {
        return false;
    };
    let ast::Expr::Member(m) = &**e else {
        return false;
    };
    matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == object)
        && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == prop)
}

fn math_member(e: &ast::Expr) -> Option<&str> {
    let ast::Expr::Member(m) = e else { return None };
    let ast::Expr::Ident(o) = &*m.obj else {
        return None;
    };
    match (&*o.sym, &m.prop) {
        ("Math", ast::MemberProp::Ident(p)) => Some(&p.sym),
        _ => None,
    }
}

fn f64_text(v: f64) -> String {
    if v.is_infinite() {
        if v > 0.0 { "inf".into() } else { "-inf".into() }
    } else if v.is_nan() {
        "nan".into()
    } else {
        format!("{v:?}")
    }
}

thread_local! {
    /// The memory of the last `Text`.
    static LAST_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A text that grows to many megabytes in each compile of a program, and that
/// has the memory of the one before.
struct Text(String);

impl Text {
    fn again() -> Text {
        let mut text = LAST_TEXT.take();
        text.clear();
        Text(text)
    }

    fn give(mut self) -> String {
        std::mem::take(&mut self.0)
    }
}

impl std::ops::Deref for Text {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}

impl std::ops::DerefMut for Text {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.0
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        LAST_TEXT.set(std::mem::take(&mut self.0));
    }
}

fn escape(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 3);
    for b in bytes {
        out.push('\\');
        out.push(DIGITS[usize::from(b >> 4)].into());
        out.push(DIGITS[usize::from(b & 15)].into());
    }
    out
}

impl Compiler<'_> {
    fn render(&self, export: &str, name: &str, params: &[(String, Ty)], func: &Func) -> String {
        let mut out = format!("(func ${name} {export}");
        for (p, ty) in params {
            let _ = write!(out, " (param {p} {})", self.wt(*ty));
        }
        if func.ret != Ty::Void {
            let _ = write!(out, " (result {})", self.wt(func.ret));
        }
        out.push('\n');
        let locals = func.locals.iter().map(|(l, ty)| (l.clone(), self.wt(*ty).to_string()));
        let (locals, code) = slots::share(locals.chain(func.raw_locals.iter().cloned()).collect(), self.typed_marks(func));
        for (l, ty) in &locals {
            let _ = writeln!(out, "(local {l} {ty})");
        }
        if func.kind == Kind::Int {
            out.push_str("(local $t64 i64) (local $ta i32) (local $tb i32)\n");
        }
        out.push_str(&code);
        out.push_str(")\n");
        out
    }
}

/// Replaces each cell (a local and its type `$B{n}`) by a copy.
fn renew_cells(func: &mut Func, cells: &[(String, usize)]) {
    for (cell, b) in cells {
        func.emit(&format!("local.get {cell}\nstruct.get $B{b} 0\nstruct.new $B{b}\nlocal.set {cell}"));
    }
}

/// What an assignment stores to, as an expression.
fn assign_target(a: &ast::AssignExpr) -> ast::Expr {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => ast::Expr::Ident(i.id.clone()),
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => ast::Expr::Member(m.clone()),
        t => ast::Expr::Invalid(ast::Invalid { span: t.span() }),
    }
}

/// Whether a function in `e` uses `name`.
pub(crate) fn calls_later(e: &ast::Expr, name: &str) -> bool {
    struct Later<'a> {
        name: &'a str,
        depth: usize,
        found: bool,
    }
    impl Later<'_> {
        /// Whether the name is one of a parameter in the function.
        fn is_param<'p>(&self, mut params: impl Iterator<Item = &'p ast::Pat>) -> bool {
            params.any(|p| {
                let p = if let ast::Pat::Assign(a) = p { &*a.left } else { p };
                matches!(p, ast::Pat::Ident(b) if *b.id.sym == *self.name)
            })
        }
    }
    impl swc_ecma_visit::Visit for Later<'_> {
        fn visit_function(&mut self, f: &ast::Function) {
            if self.is_param(f.params.iter().map(|p| &p.pat)) {
                return;
            }
            self.depth += 1;
            swc_ecma_visit::VisitWith::visit_children_with(f, self);
            self.depth -= 1;
        }
        fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
            if self.is_param(f.params.iter()) {
                return;
            }
            self.depth += 1;
            swc_ecma_visit::VisitWith::visit_children_with(f, self);
            self.depth -= 1;
        }
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.found |= self.depth > 0 && *i.sym == *self.name;
        }
    }
    let mut later = Later { name, depth: 0, found: false };
    swc_ecma_visit::VisitWith::visit_with(e, &mut later);
    later.found
}

fn is_str_lit(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Lit(ast::Lit::Str(_)))
}

/// Whether evaluating `e` may call something or assign to a variable.
fn runs_code(e: &ast::Expr) -> bool {
    #[derive(Default)]
    struct Runs(bool);
    impl swc_ecma_visit::Visit for Runs {
        fn visit_call_expr(&mut self, _: &ast::CallExpr) {
            self.0 = true;
        }
        fn visit_new_expr(&mut self, _: &ast::NewExpr) {
            self.0 = true;
        }
        fn visit_opt_call(&mut self, _: &ast::OptCall) {
            self.0 = true;
        }
        fn visit_assign_expr(&mut self, _: &ast::AssignExpr) {
            self.0 = true;
        }
        fn visit_update_expr(&mut self, _: &ast::UpdateExpr) {
            self.0 = true;
        }
        fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
            self.0 |= u.op == ast::UnaryOp::Delete;
            swc_ecma_visit::VisitWith::visit_children_with(u, self);
        }
        fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
            self.0 = true;
        }
        fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
            self.0 = true;
        }
        fn visit_tagged_tpl(&mut self, _: &ast::TaggedTpl) {
            self.0 = true;
        }
    }
    let mut runs = Runs::default();
    swc_ecma_visit::VisitWith::visit_with(e, &mut runs);
    runs.0
}

#[cfg(test)]
mod tests {
    use super::compile;

    fn ok(src: &str) {
        if let Err(e) = compile("t.ts", src) {
            panic!("{e}");
        }
    }

    fn fails(src: &str, msg: &str) {
        match compile("t.ts", src) {
            Ok(_) => panic!("compiled: {src}"),
            Err(e) => assert!(e.contains(msg), "{e}"),
        }
    }

    /// Compiles main.ts of `files`; the error, if any.
    fn compile_files(files: &[(&str, &str)]) -> Result<String, String> {
        let load = |path: &std::path::Path| {
            files.iter().find(|(n, _)| path == std::path::Path::new(n)).map(|(_, s)| s.to_string())
        };
        super::compile_to_wat_with("main.ts", &load(std::path::Path::new("main.ts")).unwrap(), &load)
    }

    /// Each compile has hash maps of its own, with an order of their own.
    #[test]
    fn output_is_the_same_every_time() {
        let src = "function f(a: number, b: number, c: number, d: number): () => number { return () => a + b + c + d; } console.log(f(1, 2, 3, 4)());";
        let first = compile("t.ts", src).unwrap();
        for _ in 0..20 {
            assert!(compile("t.ts", src).unwrap() == first);
        }
    }

    #[test]
    fn imports_find_files() {
        let a = ("a.ts", "export const x = 1; export class C {} export function f(): number { return 1; }");
        for spec in ["./a.ts", "./a", "./a.js", "./b/../a"] {
            compile_files(&[("main.ts", &format!("import {{ x }} from '{spec}'; console.log(x);")), a]).unwrap();
        }
        compile_files(&[("main.ts", "import { x } from './d'; console.log(x);"), ("d/index.ts", "export { x } from '../a';"), a]).unwrap();
        // A local that hides an import, and one with a new name's spelling.
        compile_files(&[
            ("main.ts", "import { x } from './a'; const f$m1 = 2; function f(x: number): number { return x; } console.log(f(x), f$m1);"),
            a,
        ])
        .unwrap();
    }

    #[test]
    fn import_errors() {
        let a = (
            "a.ts",
            "export let x = 1;\nexport class C { y: number = 1; }\nexport function f(): number { return 1; }\nconst own = 1;",
        );
        for (main, msg) in [
            ("import { x } from 'react';", "main.ts:1:19: cannot import `react`"),
            ("import { x } from './no';", "main.ts:1:19: cannot find `./no`"),
            ("import { own } from './a';", "main.ts:1:10: the imported file has no export `own`"),
            ("import a from './a';", "no export `default`"),
            ("import * as a from './a'; console.log(a.own);", "`a` has no export `own`"),
            // A copy would not follow a variable that changes.
            ("import * as a from './count'; const b = a;", "`a` is a namespace"),
            ("import * as a from './a'; a.x = 2;", "cannot assign to the import `a`"),
            ("import * as a from './a'; a.x++;", "cannot assign to the import `a`"),
            ("import { x } from './a'; x = 2;", "cannot assign to the import `x`"),
            ("import { x } from './a'; x++;", "cannot assign to the import `x`"),
            ("import { x } from './a'; const x = 2;", "main.ts:1:10: `x` is both imported and declared"),
            ("import type { x } from './runs'; let y: typeof x;", "runs.ts:1:8: a file that is only imported with `import type`"),
            ("export { nothing };", "main.ts:1:10: `nothing` is exported but not declared"),
            ("export * from './a'; export * from './b'; import { f } from './main';", "exported by more than one `export *`"),
            ("import * as m from './both'; console.log(m.f());", "exported by more than one `export *`"),
            // Errors name things as the program does.
            ("import { C } from './a'; const c = new C(); class D {} console.log(c.z);", "`C` has no field `z`"),
            ("import { C } from './b'; class D { y: number = 1; } const f = 1; const c: C = new D();", "D"),
        ] {
            let b = ("b.ts", "export function f(): number { return 2; }\nclass D {}\nexport class C extends D {}");
            match compile_files(&[("main.ts", main), a, b, ("both.ts", "export * from './a'; export * from './b';"), ("runs.ts", "export let x = Date.now();"), ("count.ts", "export let x = 1; export function up(): void { x++; }")]) {
                Ok(_) => panic!("compiled: {main}"),
                Err(e) => {
                    println!("{e}");
                    assert!(e.contains(msg) && !e.contains("$m"), "{main}: {e}")
                }
            }
        }
        // A local variable can have the name of an import.
        for main in [
            "import { x, x as y } from './a'; function g(x: number): number { return x + y; } console.log(g(x));",
            "import * as a from './a'; import { x } from './a'; function g(x: number): number { return x + a.x; } console.log(g(x));",
            "import * as a from './a'; function g(a: number): number { return a; } console.log(g(a.x));",
            // All that it exports is constant.
            "import * as a from './a'; const b = a; console.log(b.x);",
        ] {
            compile_files(&[("main.ts", main), ("a.ts", "export const x = 1;")]).unwrap_or_else(|e| panic!("{main}: {e}"));
        }
        let bad = compile_files(&[("main.ts", "import { q } from './a';"), ("a.ts", "export const q = 1;\nconst z = q.w;")]);
        assert!(bad.unwrap_err().starts_with("a.ts:2:"));
    }

    #[test]
    fn numbers_booleans_and_control_flow() {
        ok(
            "function f(a: number, b: boolean): number { if (b && a > 1) return a % 3; return -a; }",
        );
        ok(
            "let s = 0; for (let i = 0; i < 10; i++) { if (i === 3) continue; if (i > 7) break; s += i; } console.log('s', s, s > 1);",
        );
        ok("let n = 3; do { n--; } while (n > 0); while (true) { break; }");
        ok(
            "function g(): void { return; } g(); let x: number; x = Math.max(1, Math.floor(2.5)); const y = x ? 1 : 2;",
        );
        ok("console.log(h(1)); function h(x: number): number { return x; }");
    }

    #[test]
    fn fields_holding_only_int32s_are_i32s() {
        let wat = super::compile_to_wat(
            "t.ts",
            "class T { s: number = 0; n: number = 0; v: number = 1; f(): void { this.s = this.s | 4; this.n++; this.v = this.v / 2; } } new T().f();",
        )
        .unwrap();
        assert!(wat.contains("(type $C_T (sub final (struct (field i32) (field (mut i32)) (field (mut f64)) (field (mut f64)))))"), "{wat}");
    }

    #[test]
    fn closures_hold_a_function_number() {
        let wat = super::compile_to_wat(
            "t.ts",
            "function one(x: number): number { return 1; } function call(f: (x: number) => number): number { return f(2); }
             console.log(call(one) + call((x) => x) + call(one));",
        )
        .unwrap();
        assert!(wat.contains("(table $fns funcref (elem $fv_one $cl0))"), "{wat}");
        assert!(!wat.contains("call_ref"), "{wat}");
        // A function type that no closure has.
        ok("function call(f: (x: number) => number): number { return f(2); }");
    }

    #[test]
    fn pure_functions_get_an_integer_version() {
        let fib = "function fib(k: number): number { return k < 2 ? k : fib(k - 1) + fib(k - 2); } console.log(fib(10));";
        let wat = super::compile_to_wat("t.ts", fib).unwrap();
        let int = &wat[wat.find("(func $i_fib").expect("no integer version")..];
        let int = &int[..int.find("\n)\n").unwrap()];
        assert!(int.starts_with("(func $i_fib  (param $p_k i32) (result i32)"), "{int}");
        // `k - 1` and `k - 2` cannot overflow when `k >= 2`; only the sum is checked.
        assert_eq!(int.matches("throw $int_overflow").count(), 1, "{int}");
        assert!(wat.contains("call $w_fib"));
        ok(fib);
        // Side effects: no integer version, and callers call it directly.
        let wat = super::compile_to_wat(
            "t.ts",
            "let n = 0; function f(x: number): number { n = x; return x + 1; } f(1);",
        )
        .unwrap();
        assert!(!wat.contains("$i_f") && wat.contains("call $f_f"));
        // A variable that is assigned may break what the test proved.
        let wat = super::compile_to_wat(
            "t.ts",
            "function g(k: number): number { if (k < 5) { k = 9; return k + 1; } return k; } g(1);",
        )
        .unwrap();
        let int = &wat[wat.find("(func $i_g").unwrap()..];
        assert!(int.contains("throw $int_overflow"));
    }

    #[test]
    fn class_mistakes_are_errors() {
        fails(
            "abstract class A { abstract f(): number; }\nconst a = new A();",
            "t.ts:2:11: `A` is abstract",
        );
        fails(
            "class A { constructor(x: number) {} }\nclass B extends A { constructor() {} }",
            "must call `super(...)`",
        );
        fails("class A {} class B extends A { m(): void { super.m(); } }", "`A` has no method `m`");
        fails("class A { m<T>(x: T): T { return x; } } class B extends A { m(x: number): number { return x; } }", "`m` overrides a method with another signature");
        fails("class A { m(x: number): number { return x; } } class B extends A { m<T>(x: T): T { return x; } }", "`m` overrides a method with another signature");
        ok("class A { m<T>(): void {} } new A().m();");
        ok("class A { m<T>(x: T | null): void {} } new A().m(null);");
        fails("class A { m<T>(x: T): T { return x; } } new A().m<number, string>(1);", "`m` takes 1 type argument");
        // Each call needs a larger instance (`Compiler::not_too_deep`).
        ok("class B<T> { v: T; constructor(v: T) { this.v = v; } } class A { m<T>(x: T): void { this.m(new B<T>(x)); } } new A().m(1);");
        fails("class A { m(): void { super.m(); } }", "`super` outside a subclass");
        fails(
            "abstract class A { abstract m(): void; } class B extends A { m(): void { super.m(); } }",
            "`m` has no body in `A`",
        );
        fails(
            "class A { f(): number { return 1; } }\nclass B extends A { f(): boolean { return true; } }",
            "another signature",
        );
        fails(
            "class A { x: number = 0; }\nconst a = new A();\nconsole.log(a.y);",
            "`A` has no field `y`",
        );
        fails(
            "class A { x: number = 0; }\nlet a: A = null;\nlet n: number = a;",
            "expected number, found A",
        );
    }

    #[test]
    fn unsupported_code_is_an_error_with_its_place() {
        fails("function f(x: typeof import(\"a\")): number { return 1; }", "t.ts:1:29: cannot import `a`");
        ok("function f(x) { return 1; }");
        ok("function f(x: number) { return f(x); }");
        fails(
            "let a = 1; let b = true; a = b;",
            "expected number, found boolean",
        );
        fails("interface P { x: number; }\nconst p: P = {};", "`x` of `P` is missing");
        fails("interface P { x: number; }\nconst p: P = { x: 1, y: 2 };", "`P` has no field `y`");
        fails("interface P { x: number; }\nclass A implements P { y: number = 0; }", "`A` does not implement `x` of `P`");
        fails("interface P { x: number; }\nclass A { y: number = 0; }\nconst p: P = new A();", "expected P, found A");
        fails("interface P { k: \"a\"; }\nconst p: P = { k: \"b\" };", "this is not a value of `k` of `P`");
        fails("interface P extends P { x: number; }", "`P` extends itself");
        fails("type T = T | null;\nlet t: T;", "`T` stands for itself");
        fails("let s = 'x'.anchor();", "string has no method `anchor` yet");
        fails("missing();", "`missing` is not a function");
        fails("const p = { x: 1 };\ndelete p.x;", "`delete` is only supported on records yet");
        fails("type P = { x: number };\nconst p: P = { x: 1 };\nlet r: Record<string, number> = p;", "expected Record<string, number>");
        ok("const p = { x: 1 };\nlet r: Record<string, number> = p;");
        fails("const k = 1;\nenum E { A = k }", "the value of an enum's member must be a constant");
        fails("function f(a: number, b: number = 1): number { return a + b; }\nf();", "`f` takes 1 to 2 arguments");
        ok("function none<T>(): T[] { return []; }\nnone();");
        ok("function none<T>(x: T | null): T[] { return []; }\nnone(null);");
        fails("function id<T>(x: T): T { return x; }\nid<number, string>(1);", "`id` takes 1 type argument");
        fails("function f(u?: string): number { return u.length; }", "of undefined | string");
        fails("function f(a?: number, b?: number): void {}\nf(1, 2, 3);", "`f` takes 0 to 2 arguments");
        fails("function f(u: number | string): number { return u + 1; }", "`+` on");
    }

    #[test]
    fn flow_errors() {
        // The parser rejects jumps to nowhere.
        for src in [
            "break;",
            "switch (1) { case 1: continue; }",
            "a: while (true) { break b; }",
            "a: { while (true) { continue a; } }",
            "a: while (true) { a: while (true) {} }",
        ] {
            assert!(compile("t.ts", src).is_err(), "compiled: {src}");
        }
        fails("for (const x of 1) {}", "number cannot be iterated yet");
        ok("function f(): void { let x = 1; for (x of [1]) {} }");
        fails("function f(): void { let x = \"\"; for (x of [1]) {} }", "expected string, found number");
    }

    #[test]
    fn generic_class_errors() {
        let class = "class Box<T> { v: T; constructor(v: T) { this.v = v; } }\n";
        fails(&format!("{class}let b: Box = new Box(1);"), "`Box` takes 1 type argument");
        fails(&format!("{class}let b = new Box<number, string>(1);"), "`Box` takes 1 type argument");
        // These compile with one class for every `Box`.
        ok(&format!("{class}let b = new Box(null);"));
        ok(&format!("{class}let b: Box<string> = new Box<number>(1);"));
        fails(&format!("{class}let b = new Box(1); console.log(b.w);"), "`Box<number>` has no field `w`");
        fails("class A { x: number = 0; }\nlet a = new A<number>();", "`A` takes no type arguments");
        // As nothing can say what `T` is, it is `unknown`.
        fails("class L<T> { v: T[] = []; }\nlet a = new L(); let s: string = a;", "expected string, found L<unknown>");
        // Every instance names a larger one: a few levels down, it is `unknown`.
        ok("class G<T> { g: G<G<T>> | null = null; }\nlet a = new G<number>();");
    }

    #[test]
    fn a_generic_class_is_made_once_per_type() {
        let src = "class Box<T> { v: T; constructor(v: T) { this.v = v; } }\n\
                   let a = new Box(1); let b = new Box<number>(2); let c: Box<number> = new Box(3); let d = new Box(\"s\");";
        let wat = super::compile_to_wat("t.ts", src).unwrap();
        assert_eq!(wat.matches("(type $C_Box__c").count(), 2, "{wat}");
    }
}
