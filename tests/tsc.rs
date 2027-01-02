//! Compiles the TypeScript programs in tests/tsc with greent-tsc, runs them
//! with `greent`, and compares the output with Node's, kept in `<name>.out`.

use std::path::Path;
use std::process::Command;

fn run(name: &str) {
    run_file(name, "ts");
}

fn run_file(name: &str, extension: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc");
    let file = dir.join(format!("{name}.{extension}"));
    let source = std::fs::read_to_string(&file).unwrap();
    // As the command does it, but no statement may be left out.
    let load = |path: &Path| std::fs::read_to_string(path).ok();
    let (wasm, stops) = greent_tsc::compile_leniently(file.to_str().unwrap(), &source, &load).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(stops.is_empty(), "{stops:?}");
    let path = std::env::temp_dir().join(format!("greent-tsc-{}-{}.wasm", name.replace('/', "-"), std::process::id()));
    std::fs::write(&path, wasm).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).arg("--workers").arg("1").arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(dir.join(format!("{name}.out"))).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{name}");
}

/// Runs `<name>-1` to `<name>-<count>`, as many at a time as there are CPUs: one
/// test of hundreds of programs would otherwise use only one.
fn run_numbered(name: &str, count: usize) {
    let next = std::sync::atomic::AtomicUsize::new(1);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i > count {
                        break;
                    }
                    run(&format!("{name}-{i}"));
                }
            });
        }
    });
}

#[test]
fn numbers_match_node() {
    run("numbers");
}

/// Integer versions: overflow and -0 fall back to the f64 version.
#[test]
fn integers_match_node() {
    run("integers");
}

/// Classes with inheritance and overriding, null, arrays and bitwise operators.
#[test]
fn classes_match_node() {
    run("classes");
}

/// Number fields that only hold int32s are i32s; overflow, -0 and stores of
/// other numbers keep JS's results.
#[test]
fn fields_match_node() {
    run("fields");
}

/// Number parameters of methods and constructors that only get int32s are
/// i32s; overrides share their parameters' types.
#[test]
fn params_match_node() {
    run("params");
}

/// Arrays grow with `push` and shrink with `pop`; arrays of a type that
/// neither touches stay plain WasmGC arrays.
#[test]
fn arrays_match_node() {
    run("arrays");
}

/// Strings: concatenation builds a rope once the result is longer than 16
/// code units; length, charCodeAt, equality, truthiness and printing read it.
#[test]
fn strings_match_node() {
    run("strings");
}

/// String methods (slice, indexOf, trim, repeat, ...), String.fromCharCode
/// and comparison, with JavaScript's handling of odd arguments.
#[test]
fn string_methods_match_node() {
    run("string-methods");
}

/// Numbers to strings: template literals, + with a string and console.log,
/// with the shortest digits that read back, as JavaScript writes them.
#[test]
fn number_strings_match_node() {
    run("number-strings");
}

/// split: by a string separator, an empty one, with a limit, and into an
/// array of strings that grows afterwards.
#[test]
fn string_split_matches_node() {
    run("string-split");
}

/// Closures: arrow functions and function expressions as values, function
/// types, top-level functions as values, captured variables shared with the
/// function that declares them, and `this` in arrows.
#[test]
fn closures_match_node() {
    run("closures");
}

/// Unions: `typeof`, `instanceof` and `null` tests narrow them in `if`,
/// `?:`, `&&` and after an `if` that returns; numbers are boxed.
#[test]
fn unions_match_node() {
    run("unions");
}

/// Exceptions: `throw` of any value, `try`/`catch`/`finally`, nesting,
/// `Error` and its subclasses, and catch variables narrowed by tests.
#[test]
fn exceptions_match_node() {
    run("exceptions");
}

/// Generic functions, made once per list of type arguments, with type
/// arguments given or inferred (closure arguments last).
#[test]
fn generics_match_node() {
    run("generics");
}

/// Generic classes: type arguments given, expected or inferred, instances of
/// instances, and inheritance between generic and plain classes.
#[test]
fn generic_classes_match_node() {
    run("generic-classes");
}

/// console.log computes all its arguments before it prints any of them.
#[test]
fn console_log_matches_node() {
    run("console");
}

/// Closures that capture a `for` loop's variables: each pass has its own.
#[test]
fn loop_closures_match_node() {
    run("loop-closures");
}

/// `return`, `break` and `continue` out of a `try` with `finally`.
#[test]
fn finally_matches_node() {
    run("finally");
}

/// A program in several files, with names that mean other things in others.
#[test]
fn imports_match_node() {
    run("imports");
}

/// `import * as ns` as a value, `typeof ns` and `import("./a.ts").T`.
#[test]
fn namespace_values_match_node() {
    run("namespace-values");
}

/// Literals with so many elements that a text holds them.
#[test]
fn long_lists_match_node() {
    run("long-lists");
}

/// `super.m()`, in methods, closures and constructors.
#[test]
fn super_methods_match_node() {
    run("super-methods");
}

/// Methods with type parameters, and `instanceof` with a generic class.
#[test]
fn generic_methods_match_node() {
    run("generic-methods");
}

/// `switch`: jump tables, fall through, `default` anywhere and narrowing.
#[test]
fn switch_matches_node() {
    run("switch");
}

/// `for...of` over arrays that change and strings, and labels.
#[test]
fn for_of_matches_node() {
    run("for-of");
}

/// `var`: one variable for the whole function.
#[test]
fn var_matches_node() {
    run("var");
}

/// A `var` in a closure with the name of one outside.
#[test]
fn inner_var_matches_node() {
    run("inner-var");
}

/// `undefined`, `??`, `||` and `&&` as values, and optional chaining.
#[test]
fn undefined_matches_node() {
    run("undefined");
}

/// Unions narrowed by tests and assignments, along the program's flow.
#[test]
fn narrowing_matches_node() {
    run("narrowing");
}

/// Object literals, object types and discriminated unions.
#[test]
fn objects_match_node() {
    run("objects");
}

/// Interfaces that classes and literals implement.
#[test]
fn interfaces_match_node() {
    run("interfaces");
}

/// Array methods, spreads and `new Array`.
#[test]
fn array_methods_match_node() {
    run("array-methods");
}

/// Destructuring, defaults of parameters and functions in functions.
#[test]
fn destructuring_matches_node() {
    run("destructuring");
}

/// Static members, parameter properties and enums. Node only removes types,
/// so the expected output is from `tsc --target es2022`, then Node.
#[test]
fn class_members_match_node() {
    run("class-members");
}

/// A library function that uses a class the program does not name.
#[test]
fn reduce_matches_node() {
    run("reduce");
}

/// Map and Set, tuples, getters and setters.
#[test]
fn map_set_match_node() {
    run("map-set");
    run("map-numbers");
    run("map-strides");
    run("int-uses");
    run("object-keys");
}

/// Return types that are not written, rest parameters and `**`.
#[test]
fn inferred_returns_and_rest_parameters_match_node() {
    run("inferred");
}

/// Numbers to strings and back, in every form.
#[test]
fn number_library_matches_node() {
    run("number-library");
}

/// The functions of `Math`.
#[test]
fn math_matches_node() {
    run("math");
}

/// String methods written in TypeScript, and the classes of errors.
#[test]
fn string_library_matches_node() {
    run("string-library");
}

/// Locals that start as int32s, past int32, at -0 and in closures.
#[test]
fn int_locals_match_node() {
    run("int-locals");
}

/// `console.log` of objects, arrays, maps and sets, and `unknown`.
#[test]
fn inspect_matches_node() {
    run("inspect");
}

/// The same for random values, for where the lines break.
#[test]
fn inspect_random_matches_node() {
    run("inspect-random");
}

/// Records: reading, storing and deleting by key, and the functions of `Object`.
#[test]
fn records_match_node() {
    run("records");
}

/// `JSON.parse` and `JSON.stringify`, `any`, and `unknown` as other types.
#[test]
fn json_matches_node() {
    run("json");
}

/// Generators: `next(x)`, `return`, `throw`, and leaving a `for...of`.
#[test]
fn generators_match_node() {
    run("generators");
}

/// `yield` in branches, loops, `switch`, expressions and recursion.
#[test]
fn generator_flow_matches_node() {
    run("generator-flow");
}

/// `Iterable` parameters, and classes and literals with an iterator.
#[test]
fn iterables_match_node() {
    run("iterables");
}

/// Objects with their own `next()`, and generators in `try` and closures.
#[test]
fn iterators_match_node() {
    run("iterators");
}

/// The order in which jobs, timers and the rest of the program run.
#[test]
fn async_order_matches_node() {
    run("async-order");
}

/// `await` in every kind of statement and expression, and `Promise.all` and the like.
#[test]
fn async_matches_node() {
    run("async");
}

/// `async function*`, `for await`, top-level `await` and timers.
#[test]
fn async_iteration_matches_node() {
    run("async-iteration");
}

/// Pools, retries, emitters and other uses of async functions.
#[test]
fn async_patterns_match_node() {
    run("async-patterns");
}

/// Loop counters and parameters that are kept as integers, up to the ends of int32.
#[test]
fn counters_match_node() {
    run("counters");
}

/// Typed arrays, their methods, `DataView`, `TextEncoder` and `TextDecoder`.
#[test]
fn typed_arrays_match_node() {
    run("typed-arrays");
}

/// Random reads and writes through views of every type on one buffer.
#[test]
fn typed_array_views_match_node() {
    run("typed-array-views");
}

/// Regular expressions: matching, groups, the string methods, printing.
#[test]
fn regexp_matches_node() {
    run("regexp");
}

/// Patterns in fields and unions, and functions that `replace` calls.
#[test]
fn regexp_uses_match_node() {
    run("regexp-uses");
}

/// Random patterns on random strings.
#[test]
fn random_regexps_match_node() {
    run("regexp-random");
}

/// What `a?.b` in a condition says of `a.b`.
#[test]
fn optional_narrowing_matches_node() {
    run("optional-narrowing");
}

/// `greent app.ts`: compiles the program and what it imports, again after an
/// import has changed; mistakes are errors with their place.
#[test]
fn greent_runs_typescript() {
    let dir = std::env::temp_dir().join(format!("greent-app-ts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.ts");
    std::fs::write(&main, "import { twice } from \"./lib\";\nconsole.log(twice(21));\n").unwrap();
    let lib = |body: &str| std::fs::write(dir.join("lib.ts"), format!("export function twice(x: number): number {{ return {body}; }}\n")).unwrap();
    let greent = |file: &Path| Command::new(env!("CARGO_BIN_EXE_greent")).arg("--workers").arg("1").arg(file).output().unwrap();
    // The second run finds the module in the cache.
    lib("x * 2");
    for _ in 0..2 {
        let out = greent(&main);
        assert_eq!(String::from_utf8_lossy(&out.stdout), "42\n", "{}", String::from_utf8_lossy(&out.stderr));
    }
    lib("x + x + 1");
    assert_eq!(String::from_utf8_lossy(&greent(&main).stdout), "43\n");
    std::fs::write(&main, "const x: number = \"a\";\n").unwrap();
    let out = greent(&main);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("main.ts:1:19: expected number, found string"), "{err}");
    // An exception that nothing catches, after what was printed before it.
    std::fs::write(&main, "console.log(1);\nfunction f(): void { throw new TypeError(\"no\"); }\nf();\n").unwrap();
    let out = greent(&main);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!((&*out.stdout, &*out.stderr), (&b"1\n"[..], &b"TypeError: no\n"[..]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `greent app.js`, and what cannot be compiled: it goes to the module that
/// `GREENT_QUICKJS` names, with the arguments after its name.
#[test]
fn greent_runs_javascript() {
    let dir = std::env::temp_dir().join(format!("greent-app-js-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.js");
    let run = |quickjs: Option<&Path>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_greent"));
        c.env_remove("GREENT_QUICKJS").args(quickjs.map(|_| "--dir=.")).arg("--workers=1").arg(&main).args(["a", "b"]);
        quickjs.map(|q| c.env("GREENT_QUICKJS", q));
        c.output().unwrap()
    };
    std::fs::write(&main, "const f = (a, b) => a + b;\nconsole.log(f(1, 2), f(\"x\", 2));\n").unwrap();
    let out = run(None);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3 x2\n", "{}", String::from_utf8_lossy(&out.stderr));
    // The second run finds the error in the cache.
    std::fs::write(&main, "console.log(eval(\"1 + 2\"));\n").unwrap();
    for _ in 0..2 {
        let out = run(None);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("main.js:1:"), "{}", String::from_utf8_lossy(&out.stderr));
    }
    // Writes its arguments, each ended by a NUL.
    let quickjs = dir.join("qjs.wat");
    let source = r#"(module
        (import "wasi_snapshot_preview1" "args_sizes_get" (func $sizes (param i32 i32) (result i32)))
        (import "wasi_snapshot_preview1" "args_get" (func $get (param i32 i32) (result i32)))
        (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "_start")
            (drop (call $sizes (i32.const 0) (i32.const 12)))
            (drop (call $get (i32.const 64) (i32.const 1024)))
            (i32.store (i32.const 8) (i32.const 1024))
            (drop (call $write (i32.const 1) (i32.const 8) (i32.const 1) (i32.const 0)))))"#;
    std::fs::write(&quickjs, source).unwrap();
    let out = run(Some(&quickjs));
    let want = [quickjs.to_str().unwrap(), main.to_str().unwrap(), "a", "b", ""].join("\0");
    assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Overloaded functions and methods.
#[test]
fn overloads_match_node() {
    run("overloads");
}

/// Local variables with the names of imports.
#[test]
fn hidden_imports_match_node() {
    run("hidden-imports");
}

/// Functions with and without rest parameters where the other is expected.
#[test]
fn rest_functions_match_node() {
    run("rest-functions");
}

/// `require` and `module.exports`, also of `node:events` and `node:assert`.
#[test]
fn commonjs_matches_node() {
    run_file("commonjs/main", "js");
    run_file("commonjs/events", "js");
    run_file("commonjs/assert", "js");
    run_file("commonjs/inside", "js");
}

/// `process.nextTick`, `error.stack`, `Reflect` and others.
#[test]
fn js_everyday5_matches_node() {
    run_file("js-everyday5", "js");
}

/// `process.nextTick` in a file with imports: other jobs come first.
#[test]
fn ticks_of_modules_match_node() {
    run_file("ticks", "mjs");
}

/// `this` of functions that are no methods of a class.
#[test]
fn js_this_matches_node() {
    run_file("js-this", "js");
}

/// Symbols as values and as the names of properties, in JavaScript.
#[test]
fn js_symbols_match_node() {
    run_file("js-symbols", "js");
}

/// `symbol` and `unique symbol`.
#[test]
fn symbols_match_node() {
    run("symbols");
}

/// Methods of prototypes, raw strings of templates, sets and iterators.
#[test]
fn js_everyday6_matches_node() {
    run_file("js-everyday6", "js");
}

/// `map`, `filter` and others of iterators, and `union` and others of sets.
#[test]
fn iterator_helpers_match_node() {
    run("iterator-helpers");
}

/// Methods of arrays, strings and numbers with computed names.
#[test]
fn js_computed_methods_match_node() {
    run_file("js-computed-methods", "js");
}

/// `Object.freeze` and what asks for it, and holes in arrays.
#[test]
fn js_frozen_matches_node() {
    run_file("js-frozen", "js");
}

/// The error class and the function for inheritance that Peggy generates.
#[test]
fn js_peggy() {
    run_file("js-peggy", "js");
}

/// `Object.freeze` keeps the type of the object.
#[test]
fn frozen_matches_node() {
    run("frozen");
}

/// Functions that extend the class they are given.
#[test]
fn js_mixins_match_node() {
    run_file("js-mixins", "js");
}

/// `valueOf`, `toString` and `Symbol.toPrimitive`.
#[test]
fn bigint_matches_node() {
    run_file("bigint", "ts");
    run_file("bigint-types", "ts");
    run_file("bigint-random", "ts");
    run_file("bigint-sizes", "ts");
}

#[test]
fn js_bigint_matches_node() {
    run_file("js-bigint", "js");
}

#[test]
fn normalize_matches_node() {
    run_file("normalize", "ts");
}

#[test]
fn collections_match_node() {
    run_file("collections", "ts");
}

#[test]
fn js_collections_match_node() {
    run_file("js-collections", "js");
}

#[test]
fn gaps_match_node() {
    run_file("gaps", "ts");
}

#[test]
fn js_programs_2_match_node() {
    run_file("js-programs-2", "js");
}

#[test]
fn class_values_beside_javascript_match_node() {
    run_file("class-values-js", "ts");
}

#[test]
fn js_props_match_node() {
    run_file("js-props", "js");
}

#[test]
fn js_class_factories_match_node() {
    run_file("js-class-factories", "js");
}

#[test]
fn js_delete_matches_node() {
    run_file("js-delete", "js");
}

#[test]
fn js_captures_match_node() {
    run_file("js-captures", "js");
}

#[test]
fn js_tags_match_node() {
    run_file("js-tags", "js");
}

#[test]
fn js_made_classes_match_node() {
    run_file("js-made-classes", "js");
}

#[test]
fn js_reflect_matches_node() {
    run_file("js-reflect", "js");
    run_file("js-created", "js");
}

#[test]
fn js_primitives_match_node() {
    run_file("js-primitives", "js");
}

/// Forms that the JavaScript of published packages has.
#[test]
fn js_packages_match_node() {
    run_file("js-packages", "js");
}

/// Classes as values.
#[test]
fn js_class_values_match_node() {
    run_file("js-class-values", "js");
}

/// Methods of classes whose names are computed.
#[test]
fn js_method_names_match_node() {
    run_file("js-method-names", "js");
}

/// `const` functions used by functions before them.
#[test]
fn js_later_functions_match_node() {
    run_file("js-later-functions", "js");
}

/// Names of fields in files that are joined, and functions that never return.
#[test]
fn import_names_match_node() {
    run("import-names");
}

/// The functions of `node:fs` that take a callback.
#[test]
fn file_callbacks_match_node() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/node/callbacks.ts");
    let dir = std::env::temp_dir().join(format!("greent-node-callbacks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).current_dir(&dir).args(["--dir", "."]).arg(&file).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(file.with_extension("out")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want);
}

/// Folders of `node:fs` with their entries and the folders below.
#[test]
fn folders_match_node() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/node/dirs.ts");
    let dir = std::env::temp_dir().join(format!("greent-node-dirs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).current_dir(&dir).args(["--dir", "."]).arg(&file).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(file.with_extension("out")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want);
}

/// A statement that does not compile ends the program where it is reached,
/// past every `catch` and `finally`; the rest of the program runs.
#[test]
fn a_lenient_program_ends_where_it_cannot_go_on() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/lenient.js");
    let source = std::fs::read_to_string(&file).unwrap();
    let load = |path: &Path| std::fs::read_to_string(path).ok();
    let name = file.to_str().unwrap();
    let strict = greent_tsc::compile_with(name, &source, &load).unwrap_err();
    assert!(strict.contains("lenient.js:4:"), "{strict}");
    let (wasm, stops) = greent_tsc::compile_leniently(name, &source, &load).unwrap();
    assert_eq!(stops, [strict]);
    let path = std::env::temp_dir().join(format!("greent-tsc-lenient-{}.wasm", std::process::id()));
    std::fs::write(&path, wasm).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_greent")).arg(&path).args(args).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    assert_eq!(run(&[]), (Some(0), "before\nfinally\nafter\n".into(), String::new()));
    let (code, out, error) = run(&["x"]);
    assert_eq!((code, out.as_str()), (Some(1), "before\n"));
    assert!(error.starts_with("greent-tsc cannot compile this yet: ") && error.contains("lenient.js:4:"), "{error}");
    let _ = std::fs::remove_file(&path);
}

/// `node:fs`, `node:path` and `process`.
#[test]
fn node_modules_match_node() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/node/files.ts");
    let dir = std::env::temp_dir().join(format!("greent-node-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let greent = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_greent")).current_dir(&dir).args(args).output().unwrap();
    let file = file.to_str().unwrap();
    let out = greent(&["--dir", ".", "--env", "GREETING=hi", file, "one", "two"]);
    assert_eq!(out.status.code(), Some(3), "{}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(file.replace(".ts", ".out")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want);
    // Without `--dir`, no file is there.
    let out = greent(&[file]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("EACCES"), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Collections of only the young objects keep what old objects refer to:
/// six threads change old trees, maps and arrays, and fill the old part; then a
/// program without threads, whose store has a heap of its own. With a young
/// part of 1 MiB, of the usual size, and without one.
#[test]
fn generations_keep_live_objects() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc");
    for name in ["gc-old-to-young", "gc-generations", "gc-large-array", "gc-one-store"] {
        let want = std::fs::read_to_string(dir.join(format!("{name}.out"))).unwrap();
        let settings =
            [("GREENT_GC_YOUNG", "1048576"), ("GREENT_GENERATIONAL_GC", "true"), ("GREENT_GENERATIONAL_GC", "false")];
        for (key, value) in settings {
            let mut greent = Command::new(env!("CARGO_BIN_EXE_greent"));
            let out = greent.env(key, value).arg(dir.join(format!("{name}.ts"))).output().unwrap();
            assert!(out.status.success(), "{key}={value}: {}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{name} {key}={value}");
        }
    }
}

/// `node:timers/promises`, `node:querystring` and `parseArgs` of `node:util`.
#[test]
fn more_node_modules_match_node() {
    run("node/modules");
}

/// `process.on`, `EventEmitter` with types, `styleText` and `console.table`.
#[test]
fn exits_match_node() {
    run("node/exits");
}

/// Streams of files, `node:readline` and `process.stdin`.
#[test]
fn input_matches_node() {
    run_with_input("input.ts");
}

/// `node:stream` with files, `process.stdin` and `process.stdout`.
#[test]
fn file_streams_match_node() {
    run_with_input("file-streams.ts");
    run_with_input("file-streams-required.js");
}

/// Runs `node/<name>` in a folder of its own, with a line of input.
fn run_with_input(name: &str) {
    use std::io::Write;
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/tsc/node/{name}"));
    let dir = std::env::temp_dir().join(format!("greent-node-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut greent = Command::new(env!("CARGO_BIN_EXE_greent"));
    greent.current_dir(&dir).args(["--dir", "."]).arg(&file);
    greent.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = greent.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"Ann\n").unwrap();
    let out = child.wait_with_output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(file.with_extension("out")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want);
}

/// `Date`, with UTC as the local time.
#[test]
fn date_matches_node() {
    run("date");
}

/// Classes that get properties with names that only the running program knows.
#[test]
fn grown_classes_match_node() {
    run_file("js-grown", "js");
}

/// Objects whose names are not all known, built from others and with getters.
#[test]
fn tables_match_node() {
    run_file("js-tables", "js");
}

/// Constants that functions in their own value use.
#[test]
fn late_names_match_node() {
    run("late-names");
}

/// What is sent through `yield*`, objects with a `then`, `reduceRight`
/// without a first value, and functions of any type where one type is expected.
#[test]
fn delegation_matches_node() {
    run_file("js-delegate", "js");
}

#[test]
fn typed_delegation_matches_node() {
    run("delegate");
}

/// Functions in blocks that are used outside of them.
#[test]
fn functions_in_blocks_match_node() {
    run_file("js-hoist", "js");
}

/// Methods of the language that are called by a computed name.
#[test]
fn methods_by_name_match_node() {
    run_file("js-by-name", "js");
}

/// `Intl`, and `toLocaleString` with a locale and options.
#[test]
fn intl_matches_node() {
    run_file("js-intl", "js");
}

#[test]
fn intl_types_match_node() {
    run("intl");
}

/// Names and properties that are not there.
#[test]
fn absent_names_match_node() {
    run_file("js-absent", "js");
}

/// `URL`, `URLSearchParams` and `node:url`.
#[test]
fn urls_match_node() {
    run("url");
    run_file("js-url", "js");
}

/// Calls that never return, as a part of an expression.
#[test]
fn never_matches_node() {
    run("never");
}

/// Type aliases that name themselves.
#[test]
fn recursive_types_match_node() {
    run("recursive-types");
}

/// Object literals whose place in a union depends on a value.
#[test]
fn union_literals_match_node() {
    run("union-literals");
}

/// Functions that tell a type, and `Array.isArray`.
#[test]
fn guards_match_node() {
    run("guards");
}

/// `#private` members, static and other getters and setters, `WeakMap`.
#[test]
fn accessors_match_node() {
    run("accessors");
}

/// `typeof x`, `keyof` and `T[K]` as types, and `as const`.
#[test]
fn typeof_types_match_node() {
    run("typeof-types");
}

/// Tuples as arrays, arrays of functions, `Object.assign` and `groupBy`.
#[test]
fn tuples_match_node() {
    run("tuples");
}

/// `console.group`, `table`, `count`, `assert` and `dir`.
#[test]
fn console_methods_match_node() {
    run("console-methods");
}

/// Getters and setters of object literals, and tagged templates.
#[test]
fn literals_match_node() {
    run("literals");
}

/// Functions that run on threads of their own and share objects.
#[test]
fn threads_give_what_they_return() {
    run("threads");
}

/// Locks and channels between threads, and `finally` on a thread.
#[test]
fn channels_pass_values_between_threads() {
    run("channels");
    run("channels-in-order");
}

/// `Atomics` and `SharedArrayBuffer`.
#[test]
fn atomics_match_node() {
    run("atomics");
}

/// The same between threads.
#[test]
fn atomics_work_between_threads() {
    run("atomics-threads");
}

/// `structuredClone`, with cycles, maps and typed arrays.
#[test]
fn structured_clone_matches_node() {
    run("structured-clone");
}

/// Arrays as keys of a `Map` and in a `Set`.
#[test]
fn arrays_are_keys_by_identity() {
    run("array-keys");
}

/// `node:worker_threads`: errors, exits, ports and shared memory.
#[test]
fn workers_match_node() {
    run("workers");
}

/// A `Worker` with a file of its own.
#[test]
fn worker_files_match_node() {
    run("worker-file");
}

/// `for...of` and spreads of an `any`.
#[test]
fn any_is_iterated() {
    run("any-iteration");
}

/// A function is the same one wherever it goes.
#[test]
fn functions_keep_their_identity() {
    run("function-identity");
}

/// Operators on an `any`, and `==` on unions.
#[test]
fn any_operators_match_node() {
    run("any-operators");
}

/// Methods of arrays, strings and numbers that are `any`.
#[test]
fn any_methods_match_node() {
    run("any-methods");
}

/// Calls of functions that are `any`.
#[test]
fn any_calls_match_node() {
    run("any-calls");
}

/// Members of class instances that are `any`.
#[test]
fn any_objects_match_node() {
    run("any-objects");
}

/// Stores in what is `any`.
#[test]
fn any_stores_match_node() {
    run("any-stores");
}

/// Arguments of calls of an `any`.
#[test]
fn any_arguments_match_node() {
    run("any-arguments");
}

/// Records of few and of many keys.
#[test]
fn records_of_any_size_match_node() {
    run("record-sizes");
}

/// JavaScript: classes and generators.
#[test]
fn js_classes_matches_node() {
    run_file("js-classes", "js");
}

/// JavaScript: object literals, destructuring and `reduce`.
#[test]
fn js_objects_matches_node() {
    run_file("js-objects", "js");
}

/// JavaScript: inheritance, closures, `Map` and `Set`.
#[test]
fn js_inheritance_matches_node() {
    run_file("js-inheritance", "js");
}

/// JavaScript: promises and `async` functions.
#[test]
fn js_async_matches_node() {
    run_file("js-async", "js");
}

/// JavaScript: getters, `switch`, labels and iteration.
#[test]
fn js_syntax_matches_node() {
    run_file("js-syntax", "js");
}

/// JavaScript: arrays of arrays and records as tables.
#[test]
fn js_memo_matches_node() {
    run_file("js-memo", "js");
}

/// JavaScript: elements, properties and arguments that are not there.
#[test]
fn js_missing_matches_node() {
    run_file("js-missing", "js");
}

/// JavaScript: operators on values of different types, and sorting in place.
#[test]
fn js_operators_matches_node() {
    run_file("js-operators", "js");
}

/// JavaScript: lists and trees of objects that can be null.
#[test]
fn js_lists_matches_node() {
    run_file("js-lists", "js");
}

/// JavaScript: functions, variables and fields that get values of several types.
#[test]
fn js_mixed_types_matches_node() {
    run_file("js-mixed-types", "js");
}

/// JavaScript: functions that are given to others, scopes and number edge cases.
#[test]
fn js_closures_matches_node() {
    run_file("js-closures", "js");
}

/// JavaScript: classes with defaults, getters and callbacks.
#[test]
fn js_programs_matches_node() {
    run_file("js-programs", "js");
}

/// JavaScript: a parser, generators, promises, loops and `finally`.
#[test]
fn js_control_matches_node() {
    run_file("js-control", "js");
}

/// JavaScript: `var` that is declared again, or in a block.
#[test]
fn js_var_matches_node() {
    run_file("js-var", "js");
}

/// JavaScript and TypeScript in one program.
#[test]
fn js_imports_matches_node() {
    run_file("js-imports", "js");
}

/// JavaScript: the elements of arrays.
#[test]
fn js_array_elements_matches_node() {
    run_file("js-array-elements", "js");
}

/// JavaScript: arrays of arrays and of objects, and elements that are not there.
#[test]
fn js_nested_arrays_matches_node() {
    run_file("js-nested-arrays", "js");
}

/// JavaScript: rows, spreads and destructuring of arrays.
#[test]
fn js_array_uses_matches_node() {
    run_file("js-array-uses", "js");
}

/// JavaScript: arrays that several places hold, and store other values in.
#[test]
fn js_shared_arrays_matches_node() {
    run_file("js-shared-arrays", "js");
}

/// JavaScript: keys that are no strings.
#[test]
fn js_keys_matches_node() {
    run_file("js-keys", "js");
}

/// JavaScript: `Object.assign` to arrays and objects.
#[test]
fn js_assign_matches_node() {
    run_file("js-assign", "js");
}

/// JavaScript: numbers past int32 that come out of values of any type.
#[test]
fn js_numbers_matches_node() {
    run_file("js-numbers", "js");
}

/// JavaScript: classes, functions and values that other files export.
#[test]
fn js_modules_matches_node() {
    run_file("js-modules", "js");
}

/// JavaScript: files that import each other, with the same names in them.
#[test]
fn js_cycles_matches_node() {
    run_file("js-cycles", "js");
}

/// JavaScript: a file of TypeScript that changes what files of JavaScript made.
#[test]
fn js_with_ts_matches_node() {
    run_file("js-with-ts", "js");
}

/// Enums as the keys of objects and types.
#[test]
fn enum_keys_match_node() {
    run("enum-keys");
}

/// Enums that TypeScript has compiled to JavaScript, used from TypeScript.
#[test]
fn js_enums_match_node() {
    run("js-enums");
}

/// JavaScript: `console.log` as a value, and patterns that ask for more than there is.
#[test]
fn js_console_values_matches_node() {
    run_file("js-console-values", "js");
}

/// JavaScript: object literals that keep their properties, and those that are used as dictionaries.
#[test]
fn js_shapes_matches_node() {
    run_file("js-shapes", "js");
}

/// JavaScript: objects that are used as dictionaries.
#[test]
fn js_dictionaries_matches_node() {
    run_file("js-dictionaries", "js");
}

/// JavaScript: objects of several shapes in one place.
#[test]
fn js_tagged_matches_node() {
    run_file("js-tagged", "js");
}

/// JavaScript: methods as values, `bind`, `call` and `apply`.
#[test]
fn js_method_values_matches_node() {
    run_file("js-method-values", "js");
}

/// JavaScript: iterators of any type, and `reduce`.
#[test]
fn js_iterators_matches_node() {
    run_file("js-iterators", "js");
}

/// JavaScript: numbers from values of any type, and `var` before its declaration.
#[test]
fn js_loose_values_matches_node() {
    run_file("js-loose-values", "js");
}

/// JavaScript: a program with closures, an emitter and promises.
#[test]
fn js_everyday_matches_node() {
    run_file("js-everyday", "js");
}

/// JavaScript: a program with a heap, a parser and classes.
#[test]
fn js_everyday2_matches_node() {
    run_file("js-everyday2", "js");
}

/// JavaScript: a program with a cache, a lexer, bytes and a pool.
#[test]
fn js_everyday3_matches_node() {
    run_file("js-everyday3", "js");
}

#[test]
fn local_classes_match_node() {
    run_file("local-classes", "ts");
}

#[test]
fn js_errors_matches_node() {
    run_file("js-errors", "js");
}

#[test]
fn js_local_classes_matches_node() {
    run_file("js-local-classes", "js");
}

#[test]
fn js_function_names_matches_node() {
    run_file("js-function-names", "js");
}

#[test]
fn js_prototypes_matches_node() {
    run_file("js-prototypes", "js");
}

#[test]
fn js_everyday4_matches_node() {
    run_file("js-everyday4", "js");
}

/// JavaScript: arrays and objects of unknown type.
#[test]
fn js_any_arrays_matches_node() {
    run_file("js-any-arrays", "js");
}

/// JavaScript: spreads in object literals.
#[test]
fn js_spread_matches_node() {
    run_file("js-spread", "js");
}

/// JavaScript: patterns, and objects in classes, arrays and functions.
#[test]
fn js_patterns_matches_node() {
    run_file("js-patterns", "js");
}

/// JavaScript: the characters of a string, and arguments of any type for its methods.
#[test]
fn js_chars_matches_node() {
    run_file("js-chars", "js");
}

/// Functions with rest parameters where the type has none.
#[test]
fn rest_closures_match_node() {
    run("rest-closures");
}

/// Storing to the `length` of an array.
#[test]
fn array_length_matches_node() {
    run("array-length");
}

/// JavaScript: `Buffer`, `atob`, and storing in typed arrays.
#[test]
fn js_buffer_matches_node() {
    run_file("js-buffer", "js");
}

/// `Buffer` as a `Uint8Array`.
#[test]
fn buffer_matches_node() {
    run("buffer");
}

/// Overriding a method with one that takes more and gives less.
#[test]
fn overrides_match_node() {
    run("overrides");
}

/// JavaScript: typed arrays in parameters, fields and results.
#[test]
fn js_typed_matches_node() {
    run_file("js-typed", "js");
}

/// Bitwise operators on numbers of every size.
#[test]
fn to_int32_matches_node() {
    run("to-int32");
}

/// `\p{…}` in regular expressions.
#[test]
fn js_regexp_properties_matches_node() {
    run_file("js-regexp-properties", "js");
}

/// Methods of arrays called on strings, `arguments` and other objects.
#[test]
fn js_array_like_matches_node() {
    run_file("js-array-like", "js");
}

/// The flag `d` of regular expressions.
#[test]
fn regexp_indices_matches_node() {
    run("regexp-indices");
    run_file("js-regexp-indices", "js");
}

/// `delete` on elements of arrays.
#[test]
fn js_delete_elements_matches_node() {
    run_file("js-delete-elements", "js");
}

/// Constructor functions that can be called without `new`.
#[test]
fn js_without_new_matches_node() {
    run_file("js-without-new", "js");
}

/// Methods of strings, and `toString`, of values whose type is not known.
#[test]
fn js_untyped_strings_matches_node() {
    run_file("js-untyped-strings", "js");
}

/// Larger programs: a Markdown converter, a Lisp, and reports on orders.
#[test]
fn js_programs_match_node() {
    for name in ["js-program-markdown", "js-program-lisp", "js-program-shop"] {
        run_file(name, "js");
    }
}

/// Sums of int32s inside bitwise operators, and tables of `Map` and `Set`
/// around the size at which they get an index.
#[test]
fn int_sums_match_node() {
    run_file("int-sums", "ts");
}

#[test]
fn keys_that_begin_with_a_hash_match_node() {
    run_file("hash-keys", "ts");
}

/// `for...of`, spreads and array methods on values without a type.
#[test]
fn js_untyped_iteration_matches_node() {
    run_file("js-untyped-iteration", "js");
}

/// `Object.assign(this, { ... })`, which mostly becomes stores.
#[test]
fn js_object_assign_matches_node() {
    run_file("js-object-assign", "js");
}

/// Regular expressions that match late or only at the start.
#[test]
fn js_regexp_starts_matches_node() {
    run_file("js-regexp-starts", "js");
}

/// `$1`, `$<name>` and the like in what replaces a match.
#[test]
fn replace_templates_match_node() {
    run_file("replace-templates", "ts");
}

/// Regular expressions that need a certain character.
#[test]
fn js_regexp_must_matches_node() {
    run_file("js-regexp-must", "js");
}

/// Properties that objects with methods get later.
#[test]
fn js_object_methods_match_node() {
    run_file("js-object-methods", "js");
}

/// `for await` over values whose type is not known.
#[test]
fn js_for_await_matches_node() {
    run_file("js-for-await", "js");
}

/// Classes that extend `Array`.
#[test]
fn js_extends_array_matches_node() {
    run_file("js-extends-array", "js");
}

/// Methods of objects that are tables.
#[test]
fn js_table_methods_match_node() {
    run_file("js-table-methods", "js");
}

/// `valueOf` and `toString` that objects get later.
#[test]
fn js_stored_values_match_node() {
    run_file("js-stored-values", "js");
}

/// Names that nothing declares.
#[test]
fn js_undeclared_matches_node() {
    run_file("js-undeclared", "js");
}

/// `Math`, timers and `globalThis` as values.
#[test]
fn js_global_values_match_node() {
    run_file("js-global-values", "js");
}

/// `const O = Object`, `const { keys } = Object` and the like.
#[test]
fn js_builtin_aliases_match_node() {
    run_file("js-builtin-aliases", "js");
}

/// `var A = (function (b) { ...; return A; })(c)`, whose classes use its
/// variables.
#[test]
fn js_whole_functions_match_node() {
    run_file("js-whole-functions", "js");
}

/// Larger programs: a template engine, a scheduler, and queries over CSV.
#[test]
fn js_apps_match_node() {
    for name in ["js-app-template", "js-app-scheduler", "js-app-csv", "js-app-bundler", "js-app-store", "js-app-sheet", "js-app-diff", "js-app-language", "js-app-router", "js-app-orm", "js-app-simulation"] {
        run_file(name, "js");
    }
}

/// Code for older engines and several kinds of modules, as `tsc` and bundlers
/// write it.
#[test]
fn compiled_js_matches_node() {
    run_file("compiled/main", "js");
    for n in 1..=12 {
        run_file(&format!("compiled/case{n}"), "js");
    }
    for name in ["generator", "generator-async"] {
        run_file(&format!("compiled/{name}"), "js");
    }
    // What Node gives with functions that do the same as those of `tslib`.
    run_file("compiled/tslib", "js");
}

/// `for (var k in o)`, `for (k of xs)`, `for (this.k of xs)`.
#[test]
fn js_loop_heads_match_node() {
    run_file("js-loop-heads", "js");
}

#[test]
fn js_same_functions_match_node() {
    run_file("js-same-functions", "js");
}

#[test]
fn js_later_variables_match_node() {
    run_file("js-later-variables", "js");
}

/// Functions of type `any` where another function type is wanted.
#[test]
fn any_functions_match_node() {
    run("any-functions");
}

/// Errors made with functions and prototypes, and errors with properties.
#[test]
fn js_error_functions_match_node() {
    run_file("js-error-functions", "js");
}

/// The methods of values whose types are not known, and `x++` of them.
#[test]
fn js_unknown_methods_match_node() {
    run_file("js-unknown-methods", "js");
}

/// What `x++` gives for fractions and large numbers.
#[test]
fn update_values_match_node() {
    run("update-values");
}

/// Properties of functions that are also used as values.
#[test]
fn js_function_properties_match_node() {
    run_file("js-function-properties", "js");
}

/// Static fields that a class gets once the program stores through it.
#[test]
fn js_static_fields_match_node() {
    run_file("js-static-fields", "js");
}

/// `Object.defineProperty` with a value on instances of classes.
#[test]
fn js_hidden_properties_match_node() {
    run_file("js-hidden-properties", "js");
}

#[test]
fn js_assert_strict_matches_node() {
    run_file("js-assert-strict", "js");
}

/// `export * as a from "./b.mjs"`, used as `all.a.name`.
#[test]
fn js_namespaces_match_node() {
    run_file("js-namespaces", "mjs");
}

/// `null` of type `any` where a union with an object is wanted.
#[test]
fn null_from_any_matches_node() {
    run("null-from-any");
}

/// What published packages do to work everywhere.
#[test]
fn js_published_matches_node() {
    run_file("js-published", "js");
}

/// Methods replaced in one instance.
#[test]
fn js_replaced_methods_match_node() {
    run_file("js-replaced-methods", "js");
}

/// Methods of the language with arguments of any type.
#[test]
fn js_any_arguments_match_node() {
    run_file("js-any-arguments", "js");
}

/// Functions with the name of a variable elsewhere.
#[test]
fn js_same_names_match_node() {
    run_file("js-same-names", "js");
}

/// `Symbol.for("nodejs.util.inspect.custom")`.
#[test]
fn js_inspect_custom_matches_node() {
    run_file("js-inspect-custom", "js");
}

/// Moment.js, from Wasmtime's documentation. Another version of Wasmtime may
/// not have the file.
#[test]
fn js_moment_matches_node() {
    if Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/wasmtime-src/docs/js/moment.min.2.30.1.js").exists() {
        run_file("js-moment", "js");
    }
}

/// Other ways to write CommonJS modules, packages in `node_modules`, and when
/// the statements of each file run.
#[test]
fn commonjs_forms_match_node() {
    run_file("commonjs/forms", "js");
}

/// Classes made by functions that are called where they are written, and
/// constructors that return something.
#[test]
fn commonjs_classes_match_node() {
    run_file("commonjs/classes", "js");
}

/// Functions with defaults, called through a value with fewer arguments.
#[test]
fn function_defaults_match_node() {
    run("function-defaults");
    run_file("js-function-defaults", "js");
}

/// Fields that only other code than the class's stores.
#[test]
fn js_fields_from_outside_match_node() {
    run_file("js-fields-from-outside", "js");
}

#[test]
fn js_dates_of_values_match_node() {
    run_file("js-dates-of-values", "js");
}

/// `node:crypto` and `node:os`.
#[test]
fn node_crypto_matches_node() {
    run("node/crypto");
}

/// What published packages ask about the language, and its methods and
/// classes as values.
#[test]
fn js_asks_the_language_matches_node() {
    run_file("js-asks-the-language", "js");
}

/// Functions that replace themselves, and those used before their variable
/// has a value.
#[test]
fn js_functions_that_change_match_node() {
    run_file("js-functions-that-change", "js");
}

/// `Object.create(P.prototype)`, prototypes from `Object.create(null)`,
/// accessors as Bublé and Babel write them, and properties of arrays.
#[test]
fn js_instances_without_constructors_match_node() {
    run_file("js-instances-without-constructors", "js");
}

/// `module.exports = exports.default`, and an object with a `default`.
#[test]
fn commonjs_one_export_matches_node() {
    run_file("commonjs/one-export", "js");
}

/// `P.prototype[name] = f` and `C[name] = v` with computed names.
#[test]
fn js_computed_prototypes_match_node() {
    run_file("js-computed-prototypes", "js");
}

/// `x[-1] = v`, `(a = b).push.apply(a, c)`, `Symbol.iterator in x` and `new
/// Function`.
#[test]
fn js_below_zero_matches_node() {
    run_file("js-below-zero", "js");
}

/// Folders with a `package.json`, `exports["default"]`, and methods that are
/// replaced in an instance of another file's class.
#[test]
fn commonjs_methods_match_node() {
    run_file("commonjs/methods", "js");
}

/// Classes from functions that name themselves, properties of regular
/// expressions, and the global `crypto`.
#[test]
fn js_factories_match_node() {
    run_file("js-factories", "js");
}

/// `o.m?.(x)`.
#[test]
fn optional_methods_match_node() {
    run("optional-methods");
}

/// The ways in which published packages write classes, copies, errors and
/// tests for methods.
#[test]
fn js_forms_match_node() {
    run_file("js-forms", "js");
}

/// What `require` gives for a function in `exports.default`.
#[test]
fn commonjs_exported_matches_node() {
    run_file("commonjs/exported", "js");
}

/// Texts of `JSON.stringify`: escapes, numbers, objects that hold themselves,
/// `toJSON` and fields that are not there.
#[test]
fn js_json_texts_match_node() {
    run_file("js-json-texts", "js");
}

/// `JSON.parse` and back, with wrong texts.
#[test]
fn js_json_values_match_node() {
    run_file("js-json-values", "js");
}

/// Decimal texts of numbers, the nearest one of 64 bits.
#[test]
fn js_decimals_match_node() {
    run_file("js-decimals", "js");
}

/// Async functions with and without `await`, and variables that closures use,
/// assigned or not.
#[test]
fn js_async_forms_match_node() {
    run_file("js-async-forms", "js");
}

/// `split` with limits, and short parts of strings.
#[test]
fn js_split_matches_node() {
    run_file("js-split", "js");
}

/// Default values of parameters before a rest parameter.
#[test]
fn rest_defaults_match_node() {
    run("rest-defaults");
}

/// Files of many lengths, as text and as bytes, with characters that are not
/// ASCII at the start, in the middle and at the end.
#[test]
fn file_texts_match_node() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/node/texts.js");
    let dir = std::env::temp_dir().join(format!("greent-node-texts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).current_dir(&dir).args(["--dir", "."]).arg(&file).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), std::fs::read_to_string(file.with_extension("out")).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Prototypes of functions and objects, functions used as methods, and
/// callbacks of `replace` that return nothing.
#[test]
fn js_forms_2_match_node() {
    run_file("js-forms-2", "js");
}

/// Classes from functions that are called with arguments, functions stored on
/// classes that use `this`, and symbols as names on prototypes.
#[test]
fn js_forms_3_match_node() {
    run_file("js-forms-3", "js");
}

/// Values on prototypes that instances store over, comparisons of methods,
/// constructors that make other objects, and what compilers to JavaScript
/// write.
#[test]
fn js_forms_4_match_node() {
    run_file("js-forms-4", "js");
}

/// The same, with `constructor` as a value, properties of functions, and
/// methods of iterators.
#[test]
fn js_forms_5_match_node() {
    run_file("js-forms-5", "js");
    run_file("js-forms-6", "js");
}

/// Iterators of the program's own, wrapper objects, `apply` without a list,
/// objects with getters that grow, collections made from any value, `in` for
/// methods, and numbers from what the language's functions are given.
#[test]
fn js_forms_7_match_node() {
    run_file("js-forms-7", "js");
}

#[test]
fn js_forms_8_match_node() {
    run_file("js-forms-8", "js");
}

/// Names used before their declarations, parameters of generators, `||=` of
/// accessors, prototypes filled by functions, and `constructor` in patterns.
#[test]
fn js_forms_9_match_node() {
    run_file("js-forms-9", "js");
}

#[test]
fn js_forms_10_match_node() {
    run_file("js-forms-10", "js");
}

#[test]
fn js_forms_11_match_node() {
    run_file("js-forms-11", "js");
}

#[test]
fn js_forms_12_match_node() {
    run_file("js-forms-12", "js");
}

#[test]
fn js_forms_13_match_node() {
    run_file("js-forms-13", "js");
}

#[test]
fn js_forms_14_match_node() {
    run_file("js-forms-14", "js");
}

/// Objects that are frozen, variables that are read before they are there, and
/// `for...in` over what a prototype has.
#[test]
fn js_forms_15_match_node() {
    run_file("js-forms-15", "js");
}

/// Methods that an instance of one of Node's classes gets in place of its own,
/// `super` in branches, functions that name themselves, and what is exported
/// in other ways.
#[test]
fn js_forms_16_match_node() {
    run_file("js-forms-16", "js");
}

/// Holes of arrays, typed arrays with other properties, functions that store
/// in `this` and are no constructors, prototypes that functions are given,
/// Node's classes as values, and repeats of large groups.
#[test]
fn js_forms_17_match_node() {
    run_file("js-forms-17", "js");
}

/// Methods that a prototype gets, or that replace others, as the program runs.
#[test]
fn js_forms_18_match_node() {
    run_file("js-forms-18", "js");
}

/// Prototypes made from descriptors, variables that hold classes of the
/// language, proxies of instances, and named properties of arrays.
#[test]
fn js_forms_19_match_node() {
    run_file("js-forms-19", "js");
}

/// Classes whose parent is known only at run time, prototypes given at run
/// time, and getters defined on instances and errors.
#[test]
fn js_forms_20_match_node() {
    run_file("js-forms-20", "js");
}

/// More of them.
#[test]
fn js_forms_21_match_node() {
    run_file("js-forms-21", "js");
}

/// Classes that extend what a function is given. A class is copied for at most
/// 24 parents, so they are in several programs.
#[test]
fn js_forms_22_to_27_match_node() {
    run_file("js-forms-22", "js");
    run_file("js-forms-23", "js");
    run_file("js-forms-24", "js");
    run_file("js-forms-25", "js");
    run_file("js-forms-26", "js");
    run_file("js-forms-27", "js");
}

#[test]
fn js_forms_28_and_29_match_node() {
    run_file("js-forms-28", "js");
    run_file("js-forms-29", "js");
}

/// Stores in constants, objects with `__proto__`, own symbols, and methods of
/// arrays on other objects.
#[test]
fn js_forms_30_matches_node() {
    run_file("js-forms-30", "js");
}

/// Classes whose parent only the running program knows, prototypes that borrow
/// the methods of arrays, methods copied onto prototypes, and int32 arithmetic.
#[test]
fn js_forms_31_matches_node() {
    run_file("js-forms-31", "js");
}

/// Errors and names of the language, and functions of classes as values.
#[test]
fn js_forms_32_matches_node() {
    run_file("js-forms-32", "js");
}

/// Prototypes of Node's classes as values, and listeners.
#[test]
fn js_forms_33_matches_node() {
    run_file("js-forms-33", "js");
}

/// Prototypes that are replaced, filled by key, or stored in from functions.
#[test]
fn js_forms_34_matches_node() {
    run_file("js-forms-34", "js");
}

/// Numbers of any size made by constructors, and `toJSON` of prototypes.
#[test]
fn js_forms_35_matches_node() {
    run_file("js-forms-35", "js");
}

/// Static properties that functions store.
#[test]
fn js_forms_36_matches_node() {
    run_file("js-forms-36", "js");
}

/// Names and prototypes of classes that functions make.
#[test]
fn js_forms_37_matches_node() {
    run_file("js-forms-37", "js");
}

/// Classes whose parent is a parameter, one of the language's errors.
#[test]
fn js_forms_38_matches_node() {
    run_file("js-forms-38", "js");
}

/// The same with methods of symbols and brackets.
#[test]
fn js_forms_39_matches_node() {
    run_file("js-forms-39", "js");
}

/// Classes that functions extend with what they are given.
#[test]
fn js_forms_40_matches_node() {
    run_file("js-forms-40", "js");
}

/// Classes in functions with variables around them.
#[test]
fn js_forms_41_matches_node() {
    run_file("js-forms-41", "js");
}

/// What timers, promises and emitters do with what is no function.
#[test]
fn js_forms_42_matches_node() {
    run_file("js-forms-42", "js");
}

/// Programs of several files of CommonJS and of modules.
#[test]
fn programs_of_several_files_match_node() {
    run_file("js-files", "mjs");
}

/// Files by their descriptors, in JavaScript.
#[test]
fn file_descriptors_match_node() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/node/descriptors.js");
    let dir = std::env::temp_dir().join(format!("greent-node-descriptors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_greent")).current_dir(&dir).args(["--dir", "."]).arg(&file).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let want = std::fs::read_to_string(file.with_extension("out")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), want);
}

/// Files of CommonJS whose exports are one value, or are joined into one.
#[test]
fn whole_exports_match_node() {
    run_file("js-whole", "js");
}

/// Files of CommonJS that require each other, also from functions.
#[test]
fn cycles_of_files_match_node() {
    run_file("js-cycles", "js");
}

/// Classes that functions of other files make, and classes of TypeScript that
/// JavaScript takes from static fields.
#[test]
fn classes_of_other_files_match_node() {
    run_file("js-class-files", "mjs");
}

/// `import(...)` of files that run late, once or never, and `import.meta`.
#[test]
fn dynamic_imports_match_node() {
    run_file("js-dynamic", "mjs");
    run_file("ts-dynamic", "ts");
}

/// Small programs with `node:` modules, streams and async functions.
#[test]
fn js_modules_2_match_node() {
    run_file("js-modules-2", "mjs");
    run_file("js-modules-3", "mjs");
    run_file("js-modules-4", "mjs");
    run_file("js-modules-5", "mjs");
    run_file("js-modules-6", "mjs");
    run_file("js-modules-7", "mjs");
    run_file("js-modules-8", "mjs");
    run_file("js-modules-9", "mjs");
    run_file("js-modules-10", "mjs");
    run_file("js-modules-11", "mjs");
    run_file("js-modules-12", "mjs");
    run_file("js-generator-jobs", "mjs");
}

/// Threads that use the same objects as keys for the first time at once, and
/// `Symbol.for` on several threads.
#[test]
fn threads_agree_on_keys_and_symbols() {
    run("thread-identity");
    run_file("js-thread-symbols", "mjs");
}

/// Programs in which every thread waits for another end with an error: a
/// channel that nobody sends to, two channels, two locks, a thread that never
/// gives its result, and a lock taken twice.
#[test]
fn deadlocks_end_the_program() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/deadlock");
    for n in 1..=5 {
        let file = dir.join(format!("{n}.ts"));
        let out = Command::new(env!("CARGO_BIN_EXE_greent")).arg(&file).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains("deadlock: all threads wait"), "{n}: {err}");
    }
}

/// Many locks and channels that are no deadlock.
#[test]
fn waiting_threads_are_no_deadlock() {
    for _ in 0..5 {
        run("thread-waits");
    }
}

/// `Atomics.waitAsync`, alone and between threads.
#[test]
fn wait_async_gives_promises() {
    run_file("js-wait-async", "mjs");
    run("wait-async-threads");
}

/// Properties of functions, whose places are remembered by their names.
#[test]
fn js_function_places_match_node() {
    run_file("js-function-places", "js");
    run_file("js-function-places-2", "js");
}

/// More of `Intl`: relative times, parts, units, locales and the options in
/// use, and programs that ask what is there.
#[test]
fn intl_parts_match_node() {
    run_file("js-intl-2", "js");
    run_file("js-intl-units", "js");
    run_file("js-intl-asked", "js");
}

/// Namespaces of compiled TypeScript, `new.target`, and a package whose main
/// file asks V8 for the callers of a function.
#[test]
fn commonjs_namespaces_match_node() {
    run_file("commonjs/namespaces/main", "js");
}

/// Files that webpack has joined into one, and what JSON shows of the values
/// of the language.
#[test]
fn commonjs_bundles_match_node() {
    run_file("commonjs/bundle/main", "js");
}

/// Properties that are stored in objects whose classes do not have them.
#[test]
fn js_added_fields_match_node() {
    run_file("js-added-fields", "js");
}

/// `Atomics` on typed arrays other than `Int32Array`.
#[test]
fn atomics_kinds_match_node() {
    run("atomics-kinds");
}

/// The same between threads.
#[test]
fn atomics_kinds_between_threads() {
    run("atomics-kinds-threads");
}

/// `BigInt64Array`, `BigUint64Array` and the BigInts of `DataView`.
#[test]
fn big_arrays_match_node() {
    run("big-arrays");
}

/// The same in JavaScript.
#[test]
fn js_big_arrays_match_node() {
    run_file("js-big-arrays", "js");
}

/// `Atomics` on a `BigInt64Array` between threads.
#[test]
fn big_arrays_between_threads() {
    run("big-arrays-threads");
}

/// Names of functions of the language, `Error.captureStackTrace` and `EvalError`.
#[test]
fn js_gaps_9_match_node() {
    run_file("js-gaps-9", "js");
}

/// `toUpperCase` and `toLowerCase`, also of characters that become several.
#[test]
fn change_case_matches_node() {
    run("change-case");
}

/// Strings as keys, of which a joined one keeps its hash.
#[test]
fn string_hashes_match_node() {
    run("string-hashes");
}

/// Threads that join, hash and compare the same strings at the same time.
#[test]
fn string_hashes_between_threads() {
    run("string-hashes-threads");
}

/// `JSON.parse(s) as T`, which reads the type from the text at once.
#[test]
fn json_typed_matches_node() {
    run("json-typed");
}

/// The text of numbers of all sizes, as strings and in JSON.
#[test]
fn number_text_matches_node() {
    run("number-text");
}

/// Types that are computed from types: mapped and conditional ones.
#[test]
fn type_maps_match_node() {
    run("type-maps");
}

/// `namespace N { ... }`, with several blocks, in another, and of another
/// file. Node does not run these: the output is that of the program that Bun
/// makes of it.
#[test]
fn namespaces_match_node() {
    run("namespaces");
}

/// `typeof` of names of the language, `s.raw` of tagged templates, and
/// parameters that are taken apart and have a default.
#[test]
fn ts_gaps_match_node() {
    run("ts-gaps");
}

/// `String.raw` as a function, in JavaScript.
#[test]
fn js_string_raw_matches_node() {
    run_file("js-string-raw", "js");
}

/// Classes as values in TypeScript: `new () => T` and `typeof C`. The output
/// is that of Node for what Bun makes of the program, which has parameter
/// properties.
#[test]
fn constructors_match_node() {
    run("constructors");
}

/// Stores right after the end of an array, enums as objects, pairs, tuples as
/// rest parameters, and literals of type parameters. The output is that of
/// Node for what Bun makes of the program, which has enums.
#[test]
fn more_ts_gaps_match_node() {
    run("ts-gaps-2");
}

/// Narrowing at the top level, `new.target`, rest parameters that are passed
/// on, fields of unions by name, and classes made for an interface.
#[test]
fn ts_gaps_3_match_node() {
    run("ts-gaps-3");
}

/// Loops that keep a narrowed type, elements that need not be there, functions
/// of the language as values, getters for an interface, methods of unions.
#[test]
fn ts_gaps_4_match_node() {
    run("ts-gaps-4");
}

/// `Result<T, never>`, generic functions in functions, stores by a key that is
/// not known, spreads and groups that may not be there.
#[test]
fn ts_gaps_5_match_node() {
    run("ts-gaps-5");
}

/// Functions with fields of their own: `{ (x: number): number; label: string }`,
/// `F & { cache: C }`, `Object.assign(f, ...)` and `f.n = 0`.
#[test]
fn function_fields_match_node() {
    run("function-fields");
}

/// Typed emitters, brands, generic functions in objects, functions that tell a
/// type, and `AbortController`.
#[test]
fn ts_gaps_6_match_node() {
    run("ts-gaps-6");
}

/// `const AC = AbortController; new AC()`, and the same for `URL` and others.
#[test]
fn js_library_classes_match_node() {
    run_file("js-library-classes", "js");
}

/// Objects list their fields in the order of the literals that make them.
#[test]
fn ts_field_order_matches_node() {
    run("ts-field-order");
}

/// `Symbol.toPrimitive`, `Symbol.toStringTag`, `valueOf` and calls through
/// prototypes in typed code.
#[test]
fn ts_symbol_methods_match_node() {
    run("ts-symbol-methods");
}

/// `pick` and `omit`, `delete o[k]`, and instances that are found in another
/// order when a program is compiled again.
#[test]
fn ts_pick_omit_matches_node() {
    run("ts-pick-omit");
}

/// Rest parameters that are used as arrays, generic functions that capture
/// variables, and static methods with a `this` type.
#[test]
fn ts_gaps_7_matches_node() {
    run("ts-gaps-7");
}

/// `using` and `await using`.
#[test]
fn ts_using_matches_node() {
    run("ts-using");
}

/// Generic methods of object types, and generic functions as values.
#[test]
fn ts_generic_values_match_node() {
    for name in ["visitor", "container", "functions", "option", "inherited", "tools", "api", "shown", "limit"] {
        run(&format!("ts-generic-{name}"));
    }
}

/// Setters without types, and `x.constructor === C`.
#[test]
fn ts_setters_match_node() {
    run("ts-setters");
}

/// Tuples in `as const`, mapped names, keys as literals, functions with
/// properties, and other forms that programs of TypeScript use.
#[test]
fn ts_more_matches_node() {
    for name in ["tuples", "mapped", "guards", "matrix", "sorting", "shapes", "keys", "signal", "schema", "empty", "unions"] {
        run(&format!("ts-more-{name}"));
    }
}

/// Functions that extend the class they are given, with types.
#[test]
fn ts_mixins_match_node() {
    run("ts-mixins");
    run("ts-mixins-parents");
    run("ts-mixins-names");
    run_file("js-mixins-names", "js");
}

/// `{ ...o }` where `o` has methods that use `this`, getters or setters, and
/// spreads that come after a method of the same name.
#[test]
fn ts_spread_matches_node() {
    for name in ["getters", "this", "order", "assign", "async", "defaults", "instances"] {
        run(&format!("ts-spread-{name}"));
    }
}

/// Identity, order of evaluation, classes that make themselves, arrays of a
/// given length and the type `object`.
#[test]
fn ts_forms_match_node() {
    for name in ["identity", "order", "classes", "values", "object", "counted", "made", "money"] {
        run(&format!("ts-forms-{name}"));
    }
}

/// Programs with event logs, a parser, async pools and generic collections,
/// and the parts of them that did not compile at first.
#[test]
fn ts_apps_match_node() {
    for name in ["chained", "chained-types", "events", "parser", "async", "generics", "optional", "pairs", "typeof", "local-types", "null"] {
        run(&format!("ts-app-{name}"));
    }
}

/// Programs with a heap, a router, a validator, observables and a small VM,
/// and the parts of them that did not compile or were wrong at first.
#[test]
fn ts_programs_match_node() {
    for name in [
        "heap", "router", "schema", "observable", "vm", "past-end", "and-match", "and-object", "sort-by", "returned", "returned-generic", "flat",
        "flat-depth", "pipe", "overloads", "spread-choice", "spread-fields", "spread-more",
    ] {
        run(&format!("ts-prog-{name}"));
    }
}

/// Programs with events, a Pratt parser, signals, text and computed types,
/// and the parts of them that did not compile or were wrong at first.
#[test]
fn ts_uses_match_node() {
    for name in [
        "events", "pratt", "async", "classes", "signals", "text", "types", "never", "default-map", "promise-or", "object-of-functions", "entries",
        "entries-mixed", "pick", "pick-loop", "tuples", "is-array",
    ] {
        run(&format!("ts-use-{name}"));
    }
}

/// `{ ...o }` of a value with more fields than its type says, `call`, `apply`
/// and `bind`, and arrays given to functions that take wider ones.
#[test]
fn ts_copies_match_node() {
    for i in 1..=16 {
        run(&format!("ts-copy-{i}"));
    }
}

/// An interpreter, a store, reports, helpers for promises and more, with
/// recursive types of functions, async methods called through fields, literals
/// `as const` in fields and async iterables made by hand.
#[test]
fn ts_more_programs_match_node() {
    for i in 1..=24 {
        run(&format!("ts-more-{i}"));
    }
}

/// Observables, routers, containers with typed tokens, patches of JSON and
/// more: classes of `any`, recursive types narrowed by functions, records
/// returned as objects, and properties with symbols as names.
#[test]
fn ts_wide_programs_match_node() {
    for i in 1..=24 {
        run(&format!("ts-wide-{i}"));
    }
}

/// Caches, breakers, graphs, plugins, parsers and tables: parameters whose
/// types only their defaults tell, function expressions that name themselves,
/// arrays of a recursive type and keys picked by the types of fields.
#[test]
fn ts_form_programs_match_node() {
    for i in 1..=35 {
        run(&format!("ts-form-{i}"));
    }
}

/// Pools, pipelines, actors, graphs of tasks, searches and tables on green
/// threads. The output is Node's with `greent:threads` written there for
/// one thread.
#[test]
fn threads_programs_match_one_thread() {
    run_numbered("threads-program", 112);
}

/// A promise that another thread rejects before the turn that handles it ends.
#[test]
fn threads_reject_before_the_handler_is_there() {
    run("threads-late-handler");
}

/// Threads that use one pattern, format, date, encoder, map or string at once.
#[test]
fn threads_share_objects_of_the_library() {
    for i in 1..=8 {
        run(&format!("threads-share-{i}"));
    }
}

/// Lists of what functions without a value give, `null[]`, `return []` in
/// functions without a return type, functions out of unions, and `match` with
/// patterns whose flags only the running program knows.
#[test]
fn ts_flow_programs_match_node() {
    run_numbered("ts-flow", 392);
}

/// Classes in functions of JavaScript that only store in the functions'
/// variables.
#[test]
fn js_class_assigns_matches_node() {
    run_file("js-class-assigns", "js");
}

/// Programs on the common base of JavaScript (docs/20-javascript-base.md), from
/// `part` of 4 parts. Each has one form only: what a program has turns parts of
/// the library on, and other forms would hide that one is missing.
fn on_the_base(part: usize) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tsc/js-base");
    let mut names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap();
        if path.is_dir() {
            names.push(format!("js-base/{name}/main"));
        } else if path.extension().is_some_and(|e| e == "js") {
            names.push(format!("js-base/{name}"));
        }
    }
    names.sort();
    assert!(names.len() > 40);
    names.iter().skip(part).step_by(4).for_each(|n| run_file(n, "js"));
}

#[test]
fn js_on_the_base_matches_node() {
    on_the_base(0);
}

#[test]
fn js_on_the_base_2_matches_node() {
    on_the_base(1);
}

#[test]
fn js_on_the_base_3_matches_node() {
    on_the_base(2);
}

#[test]
fn js_on_the_base_4_matches_node() {
    on_the_base(3);
}
