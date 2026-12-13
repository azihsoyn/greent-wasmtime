# Compiling JavaScript to wasm while it runs (2026-12-13)

## Goal

QuickJS runs as an interpreter inside wasm, so one thread is tens of times slower than Node.js or Bun (about 60 times on Octane's Richards). Inside wasm a JIT cannot write machine code for itself, and another JS engine run as an interpreter does not close the gap.

[NightMonkey](https://github.com/bytecodealliance/nightmonkey) compiles JS to wasm on top of SpiderMonkey. In a local build, StarlingMonkey compiled ahead of time was 4.5 to 14 times QuickJS on Octane. NightMonkey also has a path where the engine running in wasm asks the host to compile its scripts and the host adds the functions to the same instance (in-process). greent implements it as host calls (`--features night`, `src/night.rs`).

## How it works

| Host call | What it does |
| --- | --- |
| `env.night_compile(req, len, resp)` | Walks the guest's JS heap from its registration block, compiles the scripts to wasm with NightMonkey's compiler (`night-compiler`), and adds them to the calling thread's function table |
| `env.wasm_add_funcs` / `wasm_add_funcs2` | Adds functions the guest built itself (a function type and a code body) the same way |
| `env.wasm_table_size` | The size of table 0 |

- The added functions form one new module, instantiated in the calling thread's store. It imports the guest's memories, tables and globals, so a module that asks for these host calls (and only such a module) is rewritten when loaded: every memory, table and global is exported as `__wjr_*`, and the tables lose their maximum
- A C function pointer is an index into table 0, so an added function's index is returned as its pointer
- greent gives every wasi thread its own store and table, so a function lands only in the thread that asked for it. SpiderMonkey's Workers each have their own runtime (JSRuntime) and scripts, so that is enough
- greent's stores are async, so instantiation, growing the table and calling back the guest's allocator use the `_async` APIs. The compiler runs on its own threads (rayon) and asks the calling store whenever it needs guest memory
- An instance that received functions is not reused for the next thread (`reusable_instances = false`)

## When to compile

NightMonkey's `--night-inprocess` compiles right after the script is parsed, before its top level runs. No prototype or object exists yet, so the type prediction has no heap to work from and most property accesses become generic calls. The ahead-of-time path (a wizer snapshot) analyses the heap after the top level ran.

`guests/nightmonkey/late-compile.patch` adds `--night-late`: the script is registered as for a snapshot, the top level runs, its heap is recorded, greent compiles, and the program's `main()` is called.

| Octane (higher is faster, greent) | `--night-inprocess` | `--night-late` |
| --- | ---: | ---: |
| Richards | 1,716 | 20,807-20,980 |
| DeltaBlue | 10,136 | 19,333-19,650 |

One compilation takes 0.3-0.45 s (about 300-400 functions).

## Speed

M5 Pro, Octane scores (higher is faster). `--night-late` is the range of 3 runs, the others 1 run.

| | Node.js | Bun | greent + `--night-late` | greent + QuickJS | vs QuickJS | Behind Node.js |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Richards | 80,241 | 82,494 | 20,807-20,980 | 1,372 | 15x | 3.8x |
| DeltaBlue | 217,012 | 142,570 | 19,333-19,650 | 1,242 | 16x | 11x |
| RayTrace | 129,942 | 353,641 | 20,477-21,343 | 2,567 | 8x | 6x |
| NavierStokes | 67,225 | (error) | 41,321-41,510 | 3,699 | 11x | 1.6x |
| Splay | 94,367 | 64,117 | 11,971-12,199 | 5,207 | 2.3x | 7.8x |
| EarleyBoyer | 164,351 | 141,494 | 45,624-45,976 | 3,640 | 13x | 3.6x |
| Box2D | 184,346 | 195,037 | 18,234-18,697 | 6,701 | 2.8x | 10x |

- The same SpiderMonkey interpreting only (without `--night-late`) scores 428 on Richards, slower than QuickJS (1,372)
- The rest of the gap comes from not observing types at run time (NightMonkey predicts them)

## Left to do

- Compilation happens once. Code loaded later (`eval`, modules loaded afterwards) is interpreted
- SpiderMonkey is built without threads (wasm32-wasip1). Workers need a wasm32-wasip1-threads build and greent's Workers, `go()` and channels ported over
- Recompiling with the types observed while running (a JIT)
- The guest heap is read while the thread that asked is stopped. What to do when other threads write the same memory is decided when Workers run
