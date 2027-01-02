# A common base for JavaScript (2027-01-01)

The design of a new base for untyped JavaScript in greent-tsc, and the result of a trial.

## Why

- Today many passes each recognise one way of writing a class. A way that none of them knows does not work, or gives a wrong result without an error
- The passes depend on their order. Programs that work alone can break when they are combined
- Of 20 packages tried for the first time, 15, 9 and 8 worked. The number does not rise (the packages are different each time)

## How it works

Every way of writing becomes one form, the one of the specification. What the compiler does not understand is then slow, and no longer broken.

- **Functions**: a function that can be called with `new` has its `prototype` as an ordinary object. `new F(a)` becomes `__construct(F, [a])`, which looks at `prototype` when it runs
- **Classes** become a function and definitions on its prototype: `__member(proto, name, kind, function)` for methods, `__classLink(C, parent)` for `extends`, `__superNew(C, new.target, arguments)` for `super(...)` and `__superCall(...)` for `super.m()`. The parent can be any expression
- **The prototype chain** is the field `__under` of a record. `Object.setPrototypeOf`, `Object.create` and `util.inherits` only change that field
- **Classes that extend built-in ones** (`Error`, `Map`, `EventEmitter`, streams): an instance is a struct of the built-in class, so that the typed library can take it. The prototype of the program is in `__above` of the struct's table, and methods are looked up there first. `EventEmitter.call(this)` fills an instance that is already there

## Result of the trial

A transform outside the compiler rewrote programs to this form before they were compiled.

| | Result |
| --- | --- |
| JavaScript tests (one in seven, 240 programs) | 220 the same as Node (92%) |
| The ninth set of 20 packages, with no fix for any of them | 11 (today's way: 8 at first, 19 after the fixes up to branch 116) |
| Speed of class code | 20 to 100 times slower than today's typed path |
| Size (9 packages that worked) | 6 at most 1.1 times as large, the others 1.27, 1.55 and 3.0 times |

These 20 packages are not new to the compiler. The library has what was fixed for them up to branch 116, and the general fixes of the trial came from failures of these packages and the tests. Only 20 new packages can show what works at first.

Besides code made from text (`pug`), the packages that still fail do so because the old passes also change the transformed code, and because of properties added to functions later and classes with `Stream` as their parent.

## Decisions

- The base alone is too slow, so classes that are certain stay on today's fast path. What is known to fit takes the fast path and everything else the base, and the conditions for the fast path stay narrow
- The conditions apply to all classes that inheritance connects: each parent is known, and no prototype is used as a value or changed later
- A wrong result without an error is fixed by narrowing the conditions, not by adding a pass

## Order

1. Move the transform into the compiler (`base.rs`), and keep the old passes away from code on the base
2. Decide the conditions of the fast path, and choose for each group of classes
3. Count 20 new packages, both today's way and the base, before fixing anything
4. Make reading and storing properties on the base faster (shapes of objects, and a memory for each place)
5. Remove the passes that are no longer needed

## State (2027-01-02)

Steps 1 to 3 are done, and the first part of step 4. The base is now the default; `GREENT_TSC_BASE=false` goes back to the old way, to compare. Step 5 is still to come.

| | The old way | The base |
| --- | --- | --- |
| The tenth set of 20 packages, new, before any fix | 12 | 13 |
| The same 20 after fixes to the base | not measured | 19 |
| JavaScript tests (1,681 programs) | all the same as Node | all the same as Node |
| TypeScript tests (848 programs) | all the same as Node | all the same as Node |
| The packages of the first six sets (129) | 116 | 118 |

Further sets of 20 that were new. For each, the choice and the programs were written before trying, and they were counted once without changing the compiler. The aim is 16.

| | New | After fixes |
| --- | --- | --- |
| The eleventh set | 14 | 20 |
| The twelfth set | 10 | 20 |
| The thirteenth set | 12 | 19 |
| The fourteenth set | 15 | 20 |
| The fifteenth set | 16 | 19 |

- The thirteenth set first counted 11. The program for `short-unique-id` printed a random order, which differs between two runs of Node, so that part was changed and counted again
- The fourteenth set is 16 if the program for `until-async` is corrected: it printed the stack of an error, whose lines are those of V8
- Not fixed: `jsdom` (needs `node:http2`, `net`, `tls` and more) and `mockdate` (replaces the global `Date`). Both are errors, not wrong results
- Functions made from text (`new Function("a", "return a")`) are run by a small evaluator in the program (`node/evaluator.js`). Only programs that use it are larger, by about 2 MB

- **Classes that stay on the fast path** (`certain.rs`): those at the top of a file whose name is only used in `new`, `instanceof`, `extends` and for static members of their own, if all classes that inheritance connects are like that. If any file looks at prototypes or `constructor`, or stores over a method, they go to the base
- **Shapes** (`__Shape`): records that got the same names in the same order share one list of names. Where a name is in a shape is remembered, so a read along the prototypes takes one comparison for each level. Records that are used as dictionaries have a list of their own

Time for each, in nanoseconds (the best of 3 runs of a million each; before and after took turns; 1 ns is the least that this can tell):

| | Before shapes | With shapes | Node |
| --- | --- | --- | --- |
| `new P(1, 1)` | 430 | 105 | 3 |
| `new` of a class that extends another | 777 | 236 | 2 |
| Read | 29 | 10 | at most 1 |
| Store | 17 | 7 | at most 1 |
| Call of a method | 62 | 29 | at most 1 |
| Getter | 93 | 38 | at most 1 |

Classes on the base are still one to two orders of magnitude slower than in Node.
