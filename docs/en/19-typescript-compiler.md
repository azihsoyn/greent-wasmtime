# Compiling typed TypeScript to wasm ahead of time (2026-12-14)

## Goal

greent's end goal is TypeScript running in parallel on several cores, and how fast that is depends on how fast each thread is. QuickJS is an interpreter, so one thread runs at a few hundredths of Node.js or Bun ([13](13-quickjs.md)). Compiling to wasm while running with NightMonkey reaches 2.3 to 16 times QuickJS on Octane, and 1/3.8 of Node on Richards ([18](18-javascript-compiled-at-run-time.md)).

TypeScript states its types. Code that follows them can be compiled to wasm ahead of time, without the guesses a JIT makes. `crates/greent-tsc` compiles typed TypeScript ahead of time to wasm that uses WasmGC.

## Checks before building it

The wasm the compiler would emit was written by hand and measured on greent (Apple M5 Pro, best of 5).

| | Hand-written wasm | Node 26 | Bun 1.3 | QuickJS (greent) |
| --- | ---: | ---: | ---: | ---: |
| fib(30) × 4 | f64 11.2 ms / i32 6.7 ms | 16.4 ms | 10.8 ms | about 190 ms |
| One Richards run | 47 µs | 44 µs | 40 µs | 2,274 µs |
| One Splay run | 69–71 µs (rope strings) | 85 µs | 84 µs | 1,164 µs |

Richards took 146 µs when it called funcrefs read from GC objects with `call_ref`. With an i32 class index and `call_indirect` it took 74 µs, with `GREENT_INLINING=true` 55 µs, and with a `br_table` on the class index and direct calls 47–49 µs. The work started once this showed that Node and Bun are within reach.

## Existing tools

| Tool | Output | Why it was not used |
| --- | --- | --- |
| js2 | JS/TS → WasmGC | Written in TypeScript and needs Node, so it cannot be built into greent's single executable. `number` is always an f64 |
| Wasmnizer-ts | TS → WasmGC | No updates since April 2024 |
| Static Hermes | Typed JS → native code | Does not emit wasm |
| Porffor | JS → wasm | Keeps objects in linear memory instead of using WasmGC |
| AssemblyScript | A TypeScript-like language → wasm | Not TypeScript itself |

greent-tsc is written in Rust and parses with swc, so it can be built into greent. It differs from the other tools in four ways:

- Integer versions: a version in which a `number` that only ever holds integers is an i32
- Output shaped for greent and Cranelift
- Multithreading through shared structs ([17](17-shared-everything-threads.md))
- Being part of greent (`greent app.ts`)

## How it works

- A `number` is an f64. A function without side effects also gets an integer version, in which a `number` that only ever holds integers is an i32. When an addition, subtraction or multiplication overflows or gives -0, the integer version throws and the caller runs the f64 version from the start. Without side effects, running it again gives the same answer.
- In functions with side effects too, the counter of a `for` loop stays an i32 if the test compares it with an int32 (`counters.rs`). When a step goes past int32 the test must be false, so the loop ends there. Parameters are i32s until a call that passes another number is found (those of functions used as values are f64s). An index such as `a[y * w + x]` is computed exactly, in i64
- Typed arrays (`Uint8Array` and 8 others; not yet `BigInt64Array` and `BigUint64Array`) are classes made from the template `typed_array.ts`, only for the types that a program uses. The elements are in a WasmGC array of i8, i16, i32 or f64, and `a[i]` reads and writes it in place (`typed.rs`). An `ArrayBuffer` keeps its bytes in elements of the size that its first view has. Only a view with elements of another size calls a function. Writes past the end do nothing, as in JavaScript, and reads past the end trap, as those of arrays do. `DataView`, `TextEncoder` and `TextDecoder` (UTF-8) are in `library.ts` too
- A call of an overloaded function has the result type of the first signature that takes its arguments (`overloads.rs`). The function itself is compiled once, and the call converts its result, often a union. Overloads with type parameters are missing
- `node:fs` (and `fs/promises`), `node:path`, `node:process`, `node:events`, `node:assert`, `node:util` and `node:perf_hooks` are TypeScript modules inside the compiler (`src/node/`), joined to a program that imports them; `process` needs no import. They call WASI through built-in functions (`system.rs`). The program only sees the directories that `greent --dir` gives it. The files of `fs/promises` are read and written at once, and only the results come later. `process.exit` and functions that give `never` end the code after them (`desugar.rs`). `x ?? fail()` and `c ? fail() : x` have the type of the other side
- `Date` is a class of the library with the time in one field. The local time is UTC, as WASI has no time zones. `<`, `-` and `+d` read the field (`date_time`). `toLocaleString` and its kind only write American English. A program with only `Date.now()` does not get the class
- In a type alias that names itself (`type E = { k: "neg"; e: E } | …`), the object types become interfaces (`cycles.rs`). Where it names itself without an object type in between, as `type Json = string | Json[]` does, it is `unknown`. If the value of `x` says which member of a union `{ k: x, … }` is, that is chosen as the program runs (`chosen_literal`). `{ ...o, a: 1 }` has the type of `o` (`spread_member`)
- Type guards (`x is T`, `asserts x`, `asserts x is T`) narrow in conditions and after a statement (`guards.rs`). `xs.filter((x) => x !== null)` is an array of the type of what is left, under the same conditions as in TypeScript. An `unknown` that is narrowed to an object type or an array is converted at each read, as `as` does (`takes.rs`)
- `#x` is a field or method whose name starts with `#` (`private.rs`). In a class that extends another one it also gets its position, as the parent can have a `#x` of its own. Printing, JSON and `Object.keys` leave it out. Static getters and setters are functions, and `C.x += v` calls both (`desugar.rs`). `WeakMap` and `WeakSet` keep their keys, as WebAssembly has no weak references. `structuredClone` copies a struct or array as it is, then copies what it refers to, and remembers the copies by those numbers (`views.rs`). An instance of a class stays one (in Node it becomes a plain object)
- `typeof x` as a type becomes the type that the declaration of a constant or function of the file shows (`queries.rs`); inside of `as const`, the types of the literals. `(typeof NAMES)[number]` and `(typeof Level)[keyof typeof Level]` become unions there too. `typeof` of an imported constant does not work yet
- `length`, the methods, `for...of` and spreads of a tuple work on an array made of its elements. So methods that change it, such as `push` and `sort`, are errors. `Object.assign(o, ...)` stores the fields one by one if the type of `o` is known. `Partial<C>` also works inside class `C`
- `console.group`, `console.table` and the like are functions of the library (`__console_group`, ...). Only a program that uses `console.group` indents the lines of `console.log`. `get x()` and `set x(v)` of an object literal are functions in the fields `get.x` and `set.x`. A tagged template is a call whose first argument is the array of strings; `s.raw` does not work yet
- Regular expressions are in `library.ts` (`__Pattern`). A pattern is compiled at run time, once for each literal, to a list of numbers that a backtracking matcher follows. The choices to go back to are in an array, not on the call stack. Repeats of one character or set have an instruction of their own, and a search skips the characters that no match starts with. `/a/.test(s)` and `s.replace(/a/, t)` use one object for all calls (`desugar.rs`), and `patterns.rs` has the string methods that take a pattern. A group that did not match traps where its type is `string`, as TypeScript says; compare it with `undefined` first. `\p{…}`, the set operations of the flag `v`, and case folding beyond Latin, Greek and Cyrillic letters are missing
- A class is a WasmGC struct whose first field is an i32 class index. A method with one implementation is called directly; with several, the call compares the class index, does `ref.cast` and calls.
- A closure is a struct holding a function number and the captured variables. A call is a `call_indirect` through a table of functions. This is faster than holding a function reference and calling it with `call_ref`, and the struct can become shared without the functions becoming shared.
- `switch` jumps once with `br_table` when its cases are integers close together, and otherwise compares from the top. `for...of` goes over arrays and strings by index, and over other things with their iterator
- `undefined` is an object of its own, so a union can tell it from `null`. Optional parameters and fields, `??`, `?.`, and `||` and `&&` as values work
- Narrowing of unions follows tests and assignments along the program's flow. Fields are narrowed too, by their path (`p.next.name`). As in TypeScript, a call does not undo a narrowing. If the call did change the type of what is there, the next read traps (JavaScript would go on)
- An `interface`, `type P = { ... }` and an object literal are structs too. A literal becomes an instance of the type expected where it stands, so its fields are read directly. When a value of another class is found to go where an interface is expected, that type alone is made open: its fields and methods are reached through functions that look at the class index. As in TypeScript, types match by their fields and methods, not their names. Tests such as `x.kind === "a"` and `switch (x.kind)` narrow a union of objects
- A construct it cannot compile is an error that names its place. A program either compiles whole or runs on QuickJS.

## Milestones

| # | What | State (2026-12-14) |
| --- | --- | --- |
| 1 | Numbers and booleans | Done (#178). fib(30) × 4 takes 10.8 ms |
| 2 | Integer versions | Done (#178). fib(30) × 4 takes 6.5 ms |
| 3 | Classes | Done (#181). Richards takes 30.0–31.6 µs by default (since integer parameters; 34.4–35.7 µs with integer fields, 41.6–42.5 µs after #186, 84–109 µs before) |
| 4 | Arrays and rope strings | In progress. Array methods are a library written in TypeScript (`library.ts`), compiled with the program; only what is used is in the output. The main ones (`map`, `filter`, `reduce`, `sort`, `splice` and so on), spreads, `new Array(n)` and `Array.from` are done. The elements of `new Array<number>(n)` are 0, not `undefined`, until they are stored. Pushing, summing and popping 1M numbers, 20 times, takes 135 ms including startup (Bun 129 ms, Node 290 ms). Strings have concatenation, `length`, `charCodeAt`, `===`, `<` and the like, the methods `slice`, `substring`, `charAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `repeat`, `trim`, `trimStart`, `trimEnd`, `concat` and `split`, `String.fromCharCode`, template literals and `+` of numbers and strings. Numbers are written as JavaScript writes them, with the shortest digits that read back (`console.log` too). Building a 1M-code-unit string by appending, reading it with `charCodeAt`, and concatenating and comparing short strings 200,000 times, 10 times over, takes 73 ms (Bun 52 ms, Node 234 ms). Building a 1M-code-unit rope and flattening it, 100 times, takes 197 ms (Bun 186 ms) `Map` and `Set` are in `library.ts` too: arrays in the order of adding and a hash index into them. Adding and deleting while iterating works as specified (an iterator goes from a replaced table to the new one). An object as a key gets a number for its hash, kept above the class number in its first field. In a program with arrays as keys, arrays have such a number too (a third field of `$V`). Functions as keys all have the same hash, so many of them are slow. The other string methods (`padStart`, `replace` with strings, `toUpperCase`, `at` and so on), the functions of `Number` and `Math`, and `**` are in `library.ts` too. `toFixed`, `toPrecision`, `toExponential`, `toString(radix)` and `Number(s)` give what Node gives for 20,000 random numbers. The functions of `Math` are those of fdlibm and are as exact as Node's, except `pow` (0.74 units in the last place at most, Node 0.50); the last bit can differ from Node's. `localeCompare` knows only the order of ASCII characters. A character past the end of a string (`s[9]`) is `""`, not `undefined` |
| 5 | Closures, unions, generics, exceptions, imports | Mostly done. Closures are done: arrow functions and function expressions as values, function types such as `(x: number) => number`, top-level functions passed as values, captured variables (read and written as the declaring function sees them), and `this` in arrow functions. A `for` loop's `let` variables can be captured too: as JS specifies, each pass has its own (only captured variables are copied to a new cell in each pass). Functions that make or call closures get no integer version. Unions are done: a type such as `number | string` is an `anyref` (numbers boxed), narrowed by `typeof`, `instanceof` and comparing with `null`, in `if`, `?:` and `&&`, and after an `if` that returns. Exceptions are done: `throw` of any value, `try`, `catch` and `finally`, and `Error` and its subclasses. A `catch` variable is narrowed with `instanceof` or `typeof` before use. `finally` is compiled once: how it was entered (the end was reached, a throw, `return`, `break` or `continue`) is noted, and goes on after it. Generic functions are done: one function is made per list of type arguments, given or inferred from the arguments (closure arguments last, typed by what the others gave). Generic classes are done: one class is made per list of type arguments, which are given, or taken from the type expected there, or else inferred from the constructor's arguments. When a new list is met, its class is added and the program is compiled from the start (up to 500 lists). `instanceof` with a generic class is true for an instance with any type arguments. Methods with type parameters work the same way: each list of type arguments adds one method, which subclasses can override. Interfaces, type aliases, `implements` and object literals (with spreads and methods) are done; getters and setters in literals are not supported yet. `Record<string, V>` and types with an index signature are a class of the library (`records.rs`), which keeps up to 8 keys in an array of names and one of values, and more in a `Map`: reading, storing and `delete` by key, `in`, `for...in`, `Object.keys`, `values`, `entries`, `fromEntries`, `assign` and `hasOwn`, with the keys that are integers first, as in JavaScript. Reading a key that is not there gives `undefined` where the program tests for it (`r[k] === undefined`, `r[k] ?? x`, `if (r[k])`, or a variable that starts as `r[k]` and is tested later), and traps elsewhere, where TypeScript has no `undefined` in the type. Elements past the end of an array work the same way. `Partial`, `Required`, `Pick`, `Omit`, `NonNullable`, `keyof T` and `T[K]` are done. `JSON.parse` and `JSON.stringify` are in `library.ts`, with the error messages of V8. `any` is the same as `unknown`, but its properties can be read, stored and deleted, its methods and functions called, and operators and `for...of` take it (`dynamic.rs`). Functions of `library.ts` look at the values to do an operator, so it is much slower than on typed numbers. For methods there is a function `$dm_<name>_<n>` for each name and number of arguments, which goes by the number of the object's class; so do reads and stores of a named property, which go to the field itself. `$v_call_<n>` calls a function with `n` arguments, converting the arguments to what its type takes. An object literal that is stored in an `any` is a record, so it can get other properties later (unless it has a getter, a setter or a method that uses `this`). Adding a property that its type does not have to any other object, or deleting one that is not optional, is a `TypeError`. An `unknown` can go where another type is expected (`takes.rs`): a value of that type stays as it is, and a record or array that `JSON.parse` gave becomes a new object of that type, so `const p: Point = JSON.parse(s)` works. A value that does not fit traps right there; fields that the type does not have are lost. Generators are done (`resume.rs`): the body becomes a closure that can leave in the middle and go on from there at the next call. `yield` keeps the locals and a number for the place in the closure itself; the next call looks at that number, skips the statements already done, and enters the branch, loop, `case` or `catch` that has the place. An expression around a `yield` is split into statements first. `next(x)`, `return`, `throw`, `yield*` and `finally` work, also in methods of classes and object literals. `Iterable<T>`, `Iterator<T>` and `[Symbol.iterator]()` are done, and objects with their own `next()` work in `for...of`, spreads and destructuring. `yield*` does not pass the value of `next(x)` or a `throw` on to the inner generator. `yield` in the expression of a `case` is not supported yet. Methods that return `this` are done. `async` functions, `await`, `Promise` and timers are done (`resume.rs`, `promises.rs`): they use the same closures that can leave in the middle, and a job calls the closure again once what it waits for is settled. `Promise`, the queue of jobs and the timers are in `library.ts`, and jobs run in the same order as in Node. The end of `_start` runs jobs and timers until none are left, sleeping with WASI's `poll_oneoff`. A top-level `await` runs jobs on the spot until the promise is settled. `Promise.all` gives an array if its elements have the same type, and otherwise a tuple. `async function*` and `for await` are done. A rejected promise that nobody handles ends the program, as in Node. An object that only has a `then` method is not treated as a promise. An `await` takes about 40 ns, 2 to 3 times as long as in Node. Fields of classes with an initializer need no type. `import` and `export` are done: the files are joined into one program in the order JS runs them (what a file imports comes first), and only top-level names that mean something else in another file are renamed. Named, default, `* as`, re-exported, cyclic and `import type` imports work. Only files (`./` or `../`) can be imported, not packages yet Syntax that can be written in simpler syntax is rewritten before compiling (`desugar.rs`): destructuring, defaults of parameters, `constructor(private x: T)`, functions declared in functions (made right before the first statement that uses them), `static` members and `enum` (members become constants). `static` getters and setters are not supported yet. A tuple is an object type with the fields `0`, `1` and so on. Getters and setters of classes are done. Return types can be left out: they are found from the body, except where a function needs its own to find it. Rest parameters and spread arguments are done. `Error` has `name` and `toString()`, and `TypeError`, `RangeError`, `SyntaxError` and `ReferenceError` are there. `unknown` and `object` are done: at run time, functions tell a value's kind, name and fields (`views.rs`). `console.log` of objects, arrays, `Map` and `Set` is written with them in `library.ts` and gives what Node gives, line breaks included. Three things differ: fields come in the order of the type, not of the literal; an optional field that is `undefined` is left out; and an error has no stack |
| 6 | Mixing the untyped parts with QuickJS | Instead of mixing them, a whole program goes to QuickJS. greent-tsc handles `any` values itself, so there is less need to pass values between two engines. If the environment variable `GREENT_QUICKJS` names a `qjs.wasm`, a program that cannot be compiled runs on QuickJS, much more slowly, after the reason is printed to standard error. Without it, the program ends with the error |
| 7 | Running with `greent app.ts` | Done. greent compiles a `.ts`, `.mts`, `.js`, `.mjs` or `.cjs` file to wasm and runs it (`src/typed_ts.rs`). It keeps the wasm in its cache with the hashes of the source and of the files it imports, and uses it as long as none of them has changed; it keeps errors of the compiler in the same way. From the second run on, a program of one line takes 16 ms (Node: 190 ms) |
| 8 | Multithreading (shared structs, Workers, Atomics) | In progress. `go` runs a function on a thread of its own, with shared objects. `Worker` of `node:worker_threads` works too |
| 9 | Untyped JS: inferring types over the whole program | In progress. In a `.js`, `.mjs` or `.cjs` file the types that are left out are written into the syntax tree, and it is then compiled as TypeScript (`untyped.rs`). For each variable, parameter, result and field, the values that can be in it are collected from all stores and calls in all files of JavaScript, up to a fixed point (`infer.rs`). If they are of one kind (numbers, strings, booleans or instances of one class) that is the type; otherwise it is `any`. The parameters of a function that is given to a library are `any`. `.x = v` on an `any` counts as a store of `v` in the field `x` of every class that has one. A field that the constructor does not surely set first can also be `undefined`. Operators on values of different types, other numbers of arguments, and elements past the end of an array are no errors of the compiler, but do at run time what JavaScript does. `fib(27)` takes 0.3 ms (Node 1.1 ms). For arrays, what they hold is collected for each place that makes one (a literal, `new Array` or `map`). As reading past the end gives `undefined` in JavaScript, elements that are numbers have the type `Ty::Opt`, a number or `undefined`: an f64 without a box, in which one NaN stands for `undefined` (`opt.rs`). An array that can be reached from anywhere also counts as holding every value that is stored through an `any`. A sieve up to 300,000 takes 2.2 ms (Node 1.7 ms), a product of 200×200 matrices 19 ms (6.9 ms) and a quicksort of 300,000 numbers 38 ms (26 ms). An object literal is a class without a name for each place in the source. Literals that meet somewhere are one if they have the same properties in the same order. One that gets or loses properties, or is used with a computed key, is a dictionary, a `Record<string, any>`. Where objects of different shapes meet, the type is a union of up to 8 of them. Reading a property tries each shape in turn and reads its field, or gives `undefined` where the shape has none. A method can be read as a value, and always has its `this` (each read makes a new function). `for...of` over a value of unknown type takes the values from its iterator one by one. The accumulator of `reduce` has the type of the first value and of what the function gives. `{ ...a, x: 1 }` has a type too if the shape of `a` is known, as that gives its properties. The names in a pattern get their types from the properties of what comes in. Making and adding `{ x, y }` a million times takes 1.7 ms (Node 1.8 ms). The inference happens after the names of all files are joined into one list (`modules.rs`), so imports and exports make no difference. If the program also has TypeScript files of its own, what they store is not looked at: fields, and the parameters of functions that TypeScript uses by name, are `any`. Adding a property that the class does not mention to an instance of it is a TypeError. Holes in arrays are `undefined`. A function that gets its methods through `prototype` (also with a parent and static members) becomes a class before the inference, if all of it is at the top level of the file (`prototypes.rs`). Methods that are added inside a function or a condition, and other values than functions, are errors of the compiler. `arguments` becomes a rest parameter, so a store in a parameter does not show in it. `Math.max` or `parseInt` as a value is a function that calls it. `Object.getOwnPropertyNames` gives what `Object.keys` gives. Classes and types declared in functions and blocks move to the top level of the file if they use no variables of the functions around them (`nested.rs`, also for TypeScript). A class that does use them works only in `(function () { ... })()` around a whole file, which is taken apart. `require` and `module.exports` become `import` and `export` (`commonjs.rs`). A file of the program can be required only at the start of a file, before anything else runs. In functions and conditions, only `node:` modules can be required. Only the first line of `error.stack` is as in Node; it does not say where the error was made. `Symbol()` and BigInt are not supported yet |
| 10 | Guards and a way back where inference is wrong (the same shape as integer versions) | Not needed for the inference as it is. It looks at the whole program, so it is not wrong, and what it cannot decide is `any`. To be looked at again if types come from what is seen at run time (11) |
| 11 | Compiling at run time inside greent (a JIT), after measuring what 9 and 10 leave | |

Milestones 9 to 11 are for JS without type annotations. Once its types are inferred, it compiles the same way as typed TypeScript. Where an inference can be wrong, the code checks it and falls back, as the integer versions do.

## Types and the heap for threads (2026-12-23, an experiment)

Before milestone 8, this experiment decided how to represent objects that threads pass to each other. It rewrote the WAT that greent-tsc emits and measured it. The compiler does not emit code that uses threads yet.

Time of one Richards run (µs, Apple M5 Pro, median of 5 alternating runs). In the 8-thread column, 8 threads each run their own Richards, and the number is the time per run on one thread. The load average was 14 to 18, so the absolute numbers are slower than in the table above. Use them to compare rows and columns.

| | 1 thread | 8 threads |
| --- | ---: | ---: |
| Today's output (its own memory, no threads) | 35.0 | |
| Imported shared memory, a GC heap per thread | 35.1 | 37.8 |
| Shared GC heap, unshared types | 47.9 | 54.4 |
| Shared GC heap, every type shared | 45.5 | 56.1 |
| Shared GC heap, unshared types, `GREENT_EPOCH=false` | 34.4 | |

- Shared types themselves have no measurable cost. The slowdown comes with the shared GC heap.
- The cause is the places where a collection stops every thread ([17](17-shared-everything-threads.md), stage 2b). They are at function entries and loop headers, and at each one the code writes the live references to the stack and reads them back. `GREENT_EPOCH=false` removes these places, and the difference disappears. It also removes preemption and collection, so it is not a fix.
- Later the same day, these writes and reads moved to blocks that run only during a collection (`wasmtime-cold-safepoints.patch`, [17](17-shared-everything-threads.md)). With every type shared, 1 thread went from 40.5 to 31.8 µs and 8 threads from 45.3 to 34.5 µs. On 1 thread that is about 4% slower than a heap per thread (30.5 µs).
- Starting and finishing 1,000 threads takes 30 ms with the shared heap and 55 ms with a heap per thread. The shared heap avoids reserving and releasing 4 GiB for every thread.

With every type in the output of the 14 programs in `tests/tsc` rewritten as shared, the results are still the same as Node's. A closure's struct cannot be shared while it holds a function reference: the function would have to be shared too, and a shared function cannot use unshared globals, imports or data segments. Holding a function number and calling it with `call_indirect` works. A program in which 8 threads each call the main thread's closure a million times, throw and catch exceptions, and run collections also gave the right answer.

Programs whose threads contend for the same objects have not been measured yet.

## Threads: `go` of `greent:threads` (2026-12-24)

```ts
import { go } from "greent:threads";
const results = await Promise.all([30, 31, 32].map((n) => go(() => fib(n))));
```

`go(f)` runs `f` on a green thread of its own and gives a Promise of its result. The objects that `f` uses are not copied: all threads see the same ones. The `go` of `qjs:tasks` ([15](15-typescript-workers.md)) copies its arguments and takes only exported functions, so this module has another name.

- Only for a program that uses `go`, the WAT is rewritten at the end (`threads.rs`): every GC type becomes shared, and a shared memory and `thread-spawn` are imported. The output for other programs does not change.
- All threads share the program's top-level variables. Each thread makes its own library state, such as jobs and timers, and has 8 KiB of memory for output and scratch.
- A thread that ends puts a job with its result in the inbox of the thread that started it, and wakes that one. A Promise is settled on the thread that made it.
- `node:fs` and the like use one piece of memory, so only one thread at a time can be in them.

Apple M5 Pro (6 performance cores), three runs each:

| | 6 times, one by one | 6 with `go` | times faster |
| --- | ---: | ---: | ---: |
| `fib(35)` | 100–115 ms | 19.3–20.5 ms | 4.9–5.8 |
| making 5 million small objects | 123–128 ms | 19.4–21.1 ms | 6.1–6.4 |

- Starting 1,000 `go(() => 1)` and waiting for all takes 2.6–3.1 ms.
- A program that uses `go` is also slower where only one thread runs: `fib(35)` went from 13.7 to 15.5 ms, and making the objects from 16 to 19 ms (Node: 45.5 and 20.5 ms). The cause is the places where a collection stops every thread.

### `Mutex` and `Channel`

When two threads do `count++` or store into the same `Map` at once, the values can go wrong. `greent:threads` has two things for this:

```ts
const m = new Mutex();
m.run(() => { count++; });
const ch = new Channel<number>(8);
await ch.send(1);
for await (const v of ch) console.log(v);
```

- `lock()` of a `Mutex` stops the green thread until it has the lock. An atomic instruction on a GC array tells whether it is free; only waiting uses words of linear memory (64 of them, used by all mutexes).
- What the `f` of `m.run(f)` does after an `await` runs without the lock.
- `send` and `recv` of a `Channel` give Promises. Values are not copied. A round trip between two threads takes 1.1–1.6 µs.
- `finally` in an async function keeps the exception in an object. A shared struct cannot hold an `exnref`, so a program with threads keeps the thrown value itself and throws it again.
- In greent, `ref.test (shared eq)` of a shared `i31` wrongly gives 0, so `===` compares booleans apart.

### `Atomics`

- The operations of `Atomics` on an `Int32Array` are atomic instructions on a GC array. A `SharedArrayBuffer` is the same inside as an `ArrayBuffer`, and threads can share both.
- `Atomics.wait` puts the thread in a list of those that wait, and waits on a word of its own memory. `Atomics.notify` wakes as many of the list as asked for, the oldest first.

### `Worker`

- The file of `new Worker(new URL("./w.ts", import.meta.url), { workerData })` is known when the program is compiled. It can also be a relative path as a string, or the file itself (`import.meta.url`, `import.meta.filename`, `__filename`).
- That file and what it imports are in the program once more under other names (`modules.rs`, with `$w` in them). Its top-level statements are one function (`$worker_0`), which the new thread calls. Its variables are globals that are not shared, so each thread has its own.
- A message is copied with `structuredClone` and put into the queue of the other thread. A `SharedArrayBuffer` is shared, not copied.
- An exception that nothing catches becomes `error`, and only that thread ends. So does `process.exit()`. `terminate()` takes effect when the worker goes to its next job or waits, so it does not stop one that keeps computing.
- On an M5 Pro, a worker takes 6–10 µs from start to exit (Node 20 ms), and a message there and back 1.3–2.2 µs (Node 7.8 µs).

Not there yet:

- `Atomics` on anything but an `Int32Array` (a `BigInt64Array`, or a view of a buffer that was first used with elements of another size), and `Atomics.waitAsync`.
- Finding out that all threads wait for channels or locks (a deadlock): the program does not end.
- When two threads use the same object as a `Map` key for the first time at once, it may not be found later.
- `greent:threads` in the file of a `Worker`, and options such as `eval` and `stdout`.

## What is left

Richards takes 42 µs, level with Node (43.3 µs), since #186. Most of the gap was not the number type. A profile showed that every read of a field of a GC object checked the GC heap's bounds and reloaded the heap's base. greent had made the GC heap 1 MiB and movable, for modules that use exceptions. Now only a module that defines GC types itself gets Wasmtime's default heap (4 GiB reserved, a 32 MiB guard, never moving), and it is compiled with inlining.

The next profile showed about a fifth of `TaskControlBlock.run` converting the `state` field from f64 to i32 and checking its range. `state` is only used in bitwise operators. So a `number` field is now an i32 when it only ever receives constants, results of bitwise operators and i32 fields. If one store puts any other value in it, the next compile makes it an f64 again, with the same recompiling as integer versions of functions. `+` and the like on i32 fields compute in f64 outside integer versions of functions, so results past int32 are the same as in JS. Richards went from 42 µs to 34.6 µs, faster than Bun (40 µs).

Fields such as `id` and `priority` stayed f64, because they receive constructor parameters. So `number` parameters of methods and constructors are i32s too, while every call passes int32s and the body assigns them nothing else. An overriding method has the same parameter types as the method in the class that first declares it. Richards takes 30.6 µs. The fields still f64 are counters such as `count++`, which can leave int32.

Next is whatever the profile shows as the next largest cost. When a module that defines GC types starts threads, each thread reserves and releases 4 GiB, so this needs another look when the work moves to multiple threads.
