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
| 4 | Arrays and rope strings | In progress. Array methods are a library written in TypeScript (`library.ts`), compiled with the program; only what is used is in the output. The main ones (`map`, `filter`, `reduce`, `sort`, `splice` and so on), spreads, `new Array(n)` and `Array.from` are done. The elements of `new Array<number>(n)` are 0, not `undefined`, until they are stored. Pushing, summing and popping 1M numbers, 20 times, takes 135 ms including startup (Bun 129 ms, Node 290 ms). Strings have concatenation, `length`, `charCodeAt`, `===`, `<` and the like, the methods `slice`, `substring`, `charAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `repeat`, `trim`, `trimStart`, `trimEnd`, `concat` and `split`, `String.fromCharCode`, template literals and `+` of numbers and strings. Numbers are written as JavaScript writes them, with the shortest digits that read back (`console.log` too). Building a 1M-code-unit string by appending, reading it with `charCodeAt`, and concatenating and comparing short strings 200,000 times, 10 times over, takes 73 ms (Bun 52 ms, Node 234 ms). Building a 1M-code-unit rope and flattening it, 100 times, takes 197 ms (Bun 186 ms) `Map` and `Set` are in `library.ts` too: arrays in the order of adding and a hash index into them. Adding and deleting while iterating works as specified (an iterator goes from a replaced table to the new one). An object as a key gets a number for its hash, kept above the class number in its first field. Arrays and functions as keys all have the same hash, so many of them are slow. `WeakMap` and `WeakSet` are not supported yet. The other string methods (`padStart`, `replace` with strings, `toUpperCase`, `at` and so on), the functions of `Number` and `Math`, and `**` are in `library.ts` too. `toFixed`, `toPrecision`, `toExponential`, `toString(radix)` and `Number(s)` give what Node gives for 20,000 random numbers. The functions of `Math` are those of fdlibm and are as exact as Node's, except `pow` (0.74 units in the last place at most, Node 0.50); the last bit can differ from Node's. `localeCompare` knows only the order of ASCII characters. A character past the end of a string (`s[9]`) is `""`, not `undefined` |
| 5 | Closures, unions, generics, exceptions, imports | Mostly done. Closures are done: arrow functions and function expressions as values, function types such as `(x: number) => number`, top-level functions passed as values, captured variables (read and written as the declaring function sees them), and `this` in arrow functions. A `for` loop's `let` variables can be captured too: as JS specifies, each pass has its own (only captured variables are copied to a new cell in each pass). Functions that make or call closures get no integer version. Unions are done: a type such as `number | string` is an `anyref` (numbers boxed), narrowed by `typeof`, `instanceof` and comparing with `null`, in `if`, `?:` and `&&`, and after an `if` that returns. Exceptions are done: `throw` of any value, `try`, `catch` and `finally`, and `Error` and its subclasses. A `catch` variable is narrowed with `instanceof` or `typeof` before use. `finally` is compiled once: how it was entered (the end was reached, a throw, `return`, `break` or `continue`) is noted, and goes on after it. Generic functions are done: one function is made per list of type arguments, given or inferred from the arguments (closure arguments last, typed by what the others gave). Generic classes are done: one class is made per list of type arguments, which are given, or taken from the type expected there, or else inferred from the constructor's arguments. When a new list is met, its class is added and the program is compiled from the start (up to 500 lists). `instanceof` with a generic class is true for an instance with any type arguments. Methods with type parameters work the same way: each list of type arguments adds one method, which subclasses can override. Interfaces, type aliases, `implements` and object literals (with spreads and methods) are done; getters and setters in literals are not supported yet. `Record<string, V>` and types with an index signature are a class of the library with a `Map` in it (`records.rs`): reading, storing and `delete` by key, `in`, `for...in`, `Object.keys`, `values`, `entries`, `fromEntries`, `assign` and `hasOwn`, with the keys that are integers first, as in JavaScript. Reading a key that is not there gives `undefined` where the program tests for it (`r[k] === undefined`, `r[k] ?? x`, `if (r[k])`, or a variable that starts as `r[k]` and is tested later), and traps elsewhere, where TypeScript has no `undefined` in the type. Elements past the end of an array work the same way. `Partial`, `Required`, `Pick`, `Omit`, `NonNullable`, `keyof T` and `T[K]` are done. `JSON.parse` and `JSON.stringify` are in `library.ts`, with the error messages of V8. `any` is the same as `unknown`, but its properties can be read. An `unknown` can go where another type is expected (`takes.rs`): a value of that type stays as it is, and a record or array that `JSON.parse` gave becomes a new object of that type, so `const p: Point = JSON.parse(s)` works. A value that does not fit traps right there; fields that the type does not have are lost. Generators are done (`resume.rs`): the body becomes a closure that can leave in the middle and go on from there at the next call. `yield` keeps the locals and a number for the place in the closure itself; the next call looks at that number, skips the statements already done, and enters the branch, loop, `case` or `catch` that has the place. An expression around a `yield` is split into statements first. `next(x)`, `return`, `throw`, `yield*` and `finally` work, also in methods of classes and object literals. `Iterable<T>`, `Iterator<T>` and `[Symbol.iterator]()` are done, and objects with their own `next()` work in `for...of`, spreads and destructuring. `yield*` does not pass the value of `next(x)` or a `throw` on to the inner generator. `yield` in the expression of a `case` is not supported yet. Methods that return `this` are done. `async` functions, `await`, `Promise` and timers are done (`resume.rs`, `promises.rs`): they use the same closures that can leave in the middle, and a job calls the closure again once what it waits for is settled. `Promise`, the queue of jobs and the timers are in `library.ts`, and jobs run in the same order as in Node. The end of `_start` runs jobs and timers until none are left, sleeping with WASI's `poll_oneoff`. A top-level `await` runs jobs on the spot until the promise is settled. `Promise.all` gives an array if its elements have the same type, and otherwise a tuple. `async function*` and `for await` are done. A rejected promise that nobody handles ends the program, as in Node. An object that only has a `then` method is not treated as a promise. An `await` takes about 40 ns, 2 to 3 times as long as in Node. Fields of classes with an initializer need no type. `import` and `export` are done: the files are joined into one program in the order JS runs them (what a file imports comes first), and only top-level names that mean something else in another file are renamed. Named, default, `* as`, re-exported, cyclic and `import type` imports work. Only files (`./` or `../`) can be imported, not packages yet Syntax that can be written in simpler syntax is rewritten before compiling (`desugar.rs`): destructuring, defaults of parameters, `constructor(private x: T)`, functions declared in functions (made right before the first statement that uses them), `static` members and `enum` (members become constants). `static` getters and setters are not supported yet. A tuple is an object type with the fields `0`, `1` and so on. Getters and setters of classes are done. Return types can be left out: they are found from the body, except where a function needs its own to find it. Rest parameters and spread arguments are done. `Error` has `name` and `toString()`, and `TypeError`, `RangeError`, `SyntaxError` and `ReferenceError` are there. `unknown` and `object` are done: at run time, functions tell a value's kind, name and fields (`views.rs`). `console.log` of objects, arrays, `Map` and `Set` is written with them in `library.ts` and gives what Node gives, line breaks included. Four things differ: fields come in the order of the type, not of the literal; an optional field that is `undefined` is left out; functions have no names; and an error has no stack |
| 6 | Mixing the untyped parts with QuickJS | |
| 7 | Running with `greent app.ts` | |
| 8 | Multithreading (shared structs, Workers, Atomics) | |
| 9 | Untyped JS: inferring types over the whole program | |
| 10 | Guards and a way back where inference is wrong (the same shape as integer versions) | |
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

## What is left

Richards takes 42 µs, level with Node (43.3 µs), since #186. Most of the gap was not the number type. A profile showed that every read of a field of a GC object checked the GC heap's bounds and reloaded the heap's base. greent had made the GC heap 1 MiB and movable, for modules that use exceptions. Now only a module that defines GC types itself gets Wasmtime's default heap (4 GiB reserved, a 32 MiB guard, never moving), and it is compiled with inlining.

The next profile showed about a fifth of `TaskControlBlock.run` converting the `state` field from f64 to i32 and checking its range. `state` is only used in bitwise operators. So a `number` field is now an i32 when it only ever receives constants, results of bitwise operators and i32 fields. If one store puts any other value in it, the next compile makes it an f64 again, with the same recompiling as integer versions of functions. `+` and the like on i32 fields compute in f64 outside integer versions of functions, so results past int32 are the same as in JS. Richards went from 42 µs to 34.6 µs, faster than Bun (40 µs).

Fields such as `id` and `priority` stayed f64, because they receive constructor parameters. So `number` parameters of methods and constructors are i32s too, while every call passes int32s and the body assigns them nothing else. An overriding method has the same parameter types as the method in the class that first declares it. Richards takes 30.6 µs. The fields still f64 are counters such as `count++`, which can leave int32.

Next is whatever the profile shows as the next largest cost. When a module that defines GC types starts threads, each thread reserves and releases 4 GiB, so this needs another look when the work moves to multiple threads.
