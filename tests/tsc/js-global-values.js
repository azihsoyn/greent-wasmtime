// Math, timers and globalThis as values, and variables that nothing declares.
{ const m = Math; console.log(m.max(1, 5, 3), m.PI > 3, m.floor(2.7), typeof m.random()); const { max, min: lo, sqrt } = Math; console.log(max(1, 2), lo(1, 2), sqrt(16)); }
{ const f = (name, x) => Math[name](x); console.log(f("abs", -3), f("ceil", 1.2), ["floor", "round"].map((n) => Math[n](2.5))); }
{ const codec = JSON; console.log(codec.stringify({ a: [1] }), codec.parse("[1,2]").length); const { parse, stringify } = JSON; console.log(stringify(parse('{"x":1}'))); }
{ const logger = console; logger.log("hi", 1); class S { constructor(out = console) { this.out = out; } say(x) { this.out.log("say", x); } } new S().say(2); new S({ log: (...a) => console.log("own", ...a) }).say(3); }
{ const g = typeof window !== "undefined" ? window : typeof self !== "undefined" ? self : globalThis; console.log(typeof g, g === globalThis, g.missing); g.answer = 42; console.log(globalThis.answer, answer, typeof answer); }
{ (function (root) { root.lib = { v: 1, add(a, b) { return a + b; } }; })(globalThis); console.log(globalThis.lib.add(1, 2), "lib" in globalThis, globalThis.lib.v); }
{ globalThis.count = 1; globalThis.count += 2; console.log(globalThis.count, count); function show() { return count * 2; } console.log(show()); if (!globalThis.cache) globalThis.cache = new Map(); globalThis.cache.set("a", 1); console.log(cache.get("a")); }
{ total = 0; for (const x of [1, 2, 3]) total += x; console.log(total); function set() { hidden = "h"; } set(); console.log(hidden, typeof hidden, typeof never); }
{ const f = parseFloat, o = { parseInt: parseInt, Math: 1, max: Math.max }; console.log(o.parseInt("7"), f("1.5"), o.max(1, 2)); }
{ const root = globalThis; console.log(root.Math.min(3, 2), root.parseInt("5"), root.Math === Math); }
{ const sleep = (ms, set = setTimeout) => new Promise((r) => set(r, ms)); sleep(1).then(() => { console.log("slept"); const g = { setTimeout, clearTimeout }; g.clearTimeout(g.setTimeout(() => console.log("never"), 1)); g.setTimeout((a, b) => console.log("later", a, b), 2, 1, 2); }); }
