{ const r = "a b".split(" ").reduce((m, w) => ({ ...m, [w]: 1 }), {}); console.log(r); }
{ const r = ["a", "b"].reduce((m, w) => ({ ...m, [w]: 1 }), {}); console.log(r, Object.entries(r)[0]); }
{ const r = ["a", "b"].reduce((m, w) => ({ ...m, [w]: (m[w] || 0) + 1 }), {}); console.log(Object.entries(r).sort(([, a], [, b]) => b - a)[0]); }
{ const r = ["a", "b", "c"].reduce((m, w) => ({ ...m, [w]: 1 }), {}); console.log(r); }
{ const r = ["the", "cat"].reduce((m, w) => ({ ...m, [w]: 1 }), {}); console.log(r); }
{ const r = ["a", "b"].reduce((m, w) => ({ ...m, [w]: (m[w] || 0) + 1 }), {}); console.log(r); }
{ const f = (m, w) => ({ ...m, [w]: (m[w] || 0) + 1 }); console.log(f(f({}, "a"), "b")); }
{ const f = (m, w) => ({ ...m, [w]: m[w] || 0 }); console.log(f({ a: 1 }, "b")); }
{ const f = (m, w) => ({ ...m, [w]: m[w] }); console.log(f({ a: 1 }, "b")); }
{ const f = (m, w) => ({ ...m, q: m[w] }); console.log(f({ a: 1 }, "b")); }
{ const m = { a: 1 }; const o = { ...m, q: m["z" + 1] || 0 }; console.log(o); let k = 0; const p = { ...m, q: k++ }; console.log(p); }
{ const r = "a b".split(" ").reduceRight((m, w) => ({ ...m, [w]: 1 }), {}); console.log(r); }
{ const add = (m, w) => { return { n: m.n + 1, w }; }; console.log("a b".split(" ").reduce(add, { n: 0 })); console.log("1 2".split(" ").reduce(function (a, b) { return a + Number(b); }, 0), "1 2".split(" ").reduce((a, b) => a + +b, 0)); }
{ console.log("a b a".split(" ").reduce((m, w) => { m[w] = (m[w] || 0) + 1; return m; }, {}), "a b".split(" ").reduce((m, w) => m.set(w, 1), new Map()), "a b".split(" ").reduce((l, w) => [...l, w + w], []), "a b".split(" ").reduce((l, w) => l.concat(w), [])); }
{ const rows = JSON.parse('[{"k":"a","v":1},{"k":"b","v":2}]'); console.log(rows.reduce((m, { k, v }) => ({ ...m, [k]: v }), {}), rows.map((r) => r.k).reduce((m, k) => ({ ...m, [k]: 1 }), {}), Object.keys(rows[0]).reduce((m, k) => ({ ...m, [k]: 1 }), {})); }
{ let acc = {}; "a b".split(" ").forEach((w) => { acc = { ...acc, [w]: 1 }; }); console.log(acc); const st = { v: {} }; for (const w of "a b".split(" ")) st.v = { ...st.v, [w]: 1 }; console.log(st); }
{ const f = (m) => m; let z = {}; z = [{ q: 1 }].map(f)[0]; console.log(z); let y = {}; y = JSON.parse('{"a":1}'); console.log(y); function g16(d = {}) { return d; } console.log(g16(JSON.parse('{"a":1}')), [{}].concat(JSON.parse('[{"a":1}]'))); }
{ const set = (o, k, v) => { o[k] = v; return o; }; class P17 { constructor() { this.a = 1; } } console.log(set(new P17(), "z", 3), set({}, "q", 1), set(new P17(), "a", 2).a); }
{ function extend18(t, ...s) { for (const x of s) for (const k in x) t[k] = x[k]; return t; } class Q18 { constructor(o) { extend18(this, { d: 1 }, o); } sum() { return this.d + this.e; } } console.log(new Q18({ e: 2 }).sum(), new Q18({ d: 5, e: 1 }), extend18({}, { a: 1 })); }
{ class V19 { constructor() { this.x = 1; this.y = 2; } scale(n) { for (const k of ["x", "y"]) this[k] *= n; return this; } } console.log(new V19().scale(3)); const v = new V19(); for (const k of Object.keys(v)) v[k]++; console.log(v); }
{ const memo = (f) => { const c = new Map(); return (...a) => { const k = JSON.stringify(a); if (!c.has(k)) c.set(k, f(...a)); return c.get(k); }; }; const fib = memo((n) => n < 2 ? n : fib(n - 1) + fib(n - 2)); console.log(fib(50)); }
{ const once = (f) => { let d = false, r; return () => { if (!d) { d = true; r = f(); } return r; }; }; const init = once(() => { console.log("init"); return { again: () => init() }; }); console.log(init().again() === init()); }
{ function main22() { const memo = (f) => { const c = {}; return (n) => c[n] ?? (c[n] = f(n)); }; const fib = memo((n) => n < 2 ? n : fib(n - 1) + fib(n - 2)); return fib(40); } console.log(main22()); }
{ const o = { a: 1, get b() { return this.a + 1; }, ["c" + 1]: 3 }; console.log(o.b, o.c1, o); console.log({ ...o }); o.a = 5; console.log(o.b, Object.keys(o)); }
{ const base = { x: 1 }; const o = { ...base, get y() { return this.x * 2; } }; o.x = 4; console.log(o.y, o); }
{ const f = (b) => ({ ...b, get y() { return this.x * 2; }, set y(v) { this.x = v; } }); const o = f(JSON.parse('{"x":3}')); o.y = 7; console.log(o.x, o.y, JSON.stringify(o)); }
{ const k = "dyn" + 1; const o = { get [k]() { return 9; }, z: 1 }; console.log(o.dyn1, o); const p = { [k]: 1, set q(v) { this.w = v; }, w: 0 }; p.q = 3; console.log(p.w, p.q); }
{ const o = { get a() { return 1; }, m() { return this.a + this.z; }, ...{ z: 5 } }; console.log(o.m()); const c = { n: 0, get next() { return ++this.n; }, ["r" + 1]() { return this.next; } }; console.log(c.r1(), c.r1(), c.n); }
{ const store = (init) => { const s = { ...init, subs: [], get size() { return this.subs.length; }, on(f) { this.subs.push(f); } }; return s; }; const s = store({ a: 1 }); s.on(() => 1); console.log(s.size, s.a); }
{ const k = "m" + 1; const o = { [k]() { return this.v; }, v: 3 }; console.log(o.m1(), o[k](), Object.keys(o)); const q = { [k](a, b = 2) { return a + b; } }; console.log(q[k](1)); }
{ const make = (n) => ({ [`get${n}`]() { return n; }, ["on" + n]: (x) => x, async ["a" + n]() { return n; } }); const m = make("X"); console.log(m.getX(), m.onX(5)); m.aX().then(console.log); }
