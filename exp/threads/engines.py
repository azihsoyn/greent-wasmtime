"""Prints the commands for threads.py as JSON: name -> [argv, env]."""
import json, os, sys
b, t, here, wasmer, wamr = sys.argv[1:]
E = os.environ
js = here + "/threads.mjs"
r = {
    "native": [[os.path.dirname(b) + "/bench-native"], {}],
    "greent": [[E["GREENT"], b], {}],
    "wasmtime 46": [[E["WASMTIME46"], "run", "--allow-precompiled", "-W", "threads=y,shared-memory=y", "-S", "threads=y", t + "/b.cwasm"], {}],
    "wasmer llvm": [[wasmer, "run", t + "/b.wasmu", "--"], {}],
}
if wamr:
    r["wamr aot"] = [[t + "/iwasm/iwasm", "--max-threads=20000", t + "/b.aot"], {}]
pre = {"PRELOAD": "250"}
r["v8"] = [[E["NODE"], js, b], pre]
r["v8 turbofan"] = [[E["NODE"], "--no-liftoff", "--no-wasm-lazy-compilation", js, b], pre]
r["jsc"] = [[E["BUN"], js, b], pre]
print(json.dumps(r))
