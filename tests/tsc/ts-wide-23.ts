const t = Symbol("t"); const o = { [t]() { return 1; } }; console.log(o, o[t].name);
const p = { [Symbol.iterator]() { return [1][Symbol.iterator](); } }; console.log(p);
const q = { [t]: () => 1, *g() { yield 1; } }; console.log(q);
const r = { *[t]() { yield 1; } }; console.log(r);
const s = { *[Symbol.iterator]() { yield 1; } }; console.log(s);
