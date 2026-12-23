{ const o = Object.create(null); o.a = 1; o["b"] = 2; console.log(o.a, Object.keys(o), "a" in o, o.toString); }
{ const base = { hi() { return "hi " + this.name; } }; const o = Object.create(base); o.name = "x"; console.log(o.hi(), Object.keys(o), Object.getPrototypeOf(o) === base); }
{ class A {} const a = new A(); console.log(Object.getPrototypeOf(a).constructor.name, A.prototype.constructor === A); }
{ const o = {}; Object.defineProperty(o, "x", { value: 5, enumerable: true, writable: true }); console.log(o.x, Object.keys(o)); }
{ const o = { a: 1 }; Object.defineProperty(o, "b", { get() { return this.a + 1; }, enumerable: true }); o.a = 4; console.log(o.b); }
{ const o = { a: 1 }; Object.defineProperty(o, "hidden", { value: 7 }); console.log(o.hidden, Object.keys(o), JSON.stringify(o)); }
{ console.log(Object.getOwnPropertyDescriptor({ a: 1 }, "a"), Object.getOwnPropertyDescriptor({ a: 1 }, "b")); }
{ const p = new Proxy({ a: 1 }, { get(t, k) { return k in t ? t[k] : "no " + String(k); } }); console.log(p.a, p.b, p["c"]); }
{ const log = []; const p = new Proxy({}, { set(t, k, v) { log.push(k); t[k] = v; return true; } }); p.x = 1; p["y"] = 2; console.log(log, p.x, p.y); }
{ const p = new Proxy({ a: 1, b: 2 }, { has(t, k) { return k === "z" || k in t; }, deleteProperty(t, k) { delete t[k]; return true; }, ownKeys(t) { return Reflect.ownKeys(t); } }); delete p.a; console.log("z" in p, "q" in p, Object.keys(p)); }
{ const f = new Proxy((a, b) => a + b, { apply(t, self, args) { return t(...args) * 10; } }); console.log(f(1, 2)); }
{ console.log(Reflect.ownKeys({ a: 1, b: 2 }), Reflect.has({ a: 1 }, "a"), Reflect.get({ a: 5 }, "a")); }
{ class A { constructor(x) { this.x = x; } } console.log(Reflect.construct(A, [3]).x, Reflect.apply(Math.max, null, [1, 5, 2])); }
{ const p = new Proxy([1, 2, 3], { get(t, k, r) { return Reflect.get(t, k, r); } }); console.log(p[0], p.length, p.map((x) => x * 2), [...p], p); }
{ const log = []; const p = new Proxy([], { set(t, k, v) { log.push(k + "=" + v); t[k] = v; return true; } }); p.push(5); p.push(6, 7); console.log(log, p.length, p); }
{ function reactive(o, f) { return new Proxy(o, { get(t, k) { const v = t[k]; return typeof v === "object" && v !== null ? reactive(v, f) : v; }, set(t, k, v) { t[k] = v; f(k, v); return true; } }); } const s = reactive({ a: { b: 1 }, c: 2 }, (k, v) => console.log("set", k, v)); s.a.b = 5; s.c++; console.log(s.a.b, s.c, JSON.stringify(s)); }
{ class A { constructor() { this.x = 1; } inc() { this.x++; return this.x; } } const p = new Proxy(new A(), {}); console.log(p.inc(), p.x, p instanceof A); }
{ const p = new Proxy({}, { set(t, k, v) { if (typeof v !== "number") throw new TypeError("no " + k); t[k] = v; return true; } }); p.a = 1; try { p.b = "x"; } catch (e) { console.log(e.message, p.a); } }
{ const calls = []; const api = new Proxy({}, { get: (t, name) => (...args) => { calls.push(name + args.length); return name; } }); console.log(api.foo(1), api.bar(1, 2), calls); }
{ const animal = { eats: true, walk() { return this.name + " walks"; } }; const rabbit = Object.create(animal); rabbit.name = "R"; const long = Object.create(rabbit); long.ear = 5; console.log(long.walk(), long.eats, "eats" in long, long.hasOwnProperty("eats")); for (const k in long) console.log(k); console.log(long); }
{ const o = Object.create({ greet() { return this.n; } }, { n: { value: 4, enumerable: true }, h: { value: 1 } }); console.log(o.greet(), o.n, o.h, Object.keys(o)); }
{ const o = { _v: 1 }; Object.defineProperty(o, "v", { get() { return this._v; }, set(x) { this._v = x * 2; }, enumerable: true, configurable: true }); o.v = 5; console.log(o.v, o, JSON.stringify(o), Object.entries(o)); }
{ const o = {}; Object.defineProperties(o, { a: { value: 1, enumerable: true, writable: true }, b: { get() { return 2; } } }); console.log(o, o.a, o.b, { ...o }, Object.getOwnPropertyDescriptors(o)); }
{ const plain = (x) => { if (typeof x !== "object" || x === null) return false; const p = Object.getPrototypeOf(x); return p === null || p === Object.prototype; }; class A {} console.log(plain({}), plain({ a: 1 }), plain(new A()), plain([]), plain(new Map()), plain(Object.create(null))); }
{ const { proxy, revoke } = { proxy: 1, revoke: 2 }; const handler = { get: function (target, name) { return name in target ? target[name] : 37; } }; const p = new Proxy({}, handler); p.a = 1; p.b = undefined; console.log(p.a, p.b, "c" in p, p.c); }
{ const memo = (f) => { const c = new Map(); return new Proxy(f, { apply(t, self, a) { const k = a.join(); if (!c.has(k)) c.set(k, t(...a)); return c.get(k); } }); }; let n = 0; const sq = memo((x) => { n++; return x * x; }); console.log(sq(4), sq(4), n); }
{ console.log(new Proxy({ a: 1 }, {}), new Proxy([1], {}), [new Proxy({}, {})], new Proxy(new Map([[1, 2]]), {}), { p: new Proxy([], {}) }); }
{ class A { x = 1; } console.log(new Proxy(new A(), {}), String(new Proxy({}, {})), Array.isArray(new Proxy([], {})), typeof new Proxy([], {})); }
{ const h = { get(t, k, r) { return Reflect.get(t, k, r); }, set(t, k, v, r) { return Reflect.set(t, k, v, r); }, deleteProperty(t, k) { return Reflect.deleteProperty(t, k); }, has(t, k) { return Reflect.has(t, k); }, ownKeys(t) { return Reflect.ownKeys(t); } }; const p = new Proxy({ a: 1 }, h); p.b = 2; delete p.a; console.log(p.a, p.b, "b" in p, Object.keys(p), Reflect.getPrototypeOf(p) === Object.prototype, { ...p }); }
{ const q = { apply(x) { return x + 1; }, call() { return "c"; } }; function f(a, b) { return a + b; } console.log(q.apply(1), q.call(), f(1, 2), f.apply(null, [3, 4]), f.call(null, "x", "y"), Math.max.apply(null, [1, 5])); }
{ const q = { apply(x) { return x + 1; } }; function g(a) { return this.v + a; } console.log(q.apply(1), g.apply({ v: 1 }, [2]), g.call({ v: 5 }, 1)); }
{ class Q { call(x) { return x; } } function g(a) { return this.v + a; } const fs = [g, (a) => a]; console.log(new Q().call(3), fs[0].call({ v: 2 }, 3), fs[1].call(null, 9)); }
{ const f = new Proxy((a, b) => a + b, { apply(t, self, args) { return t.apply(self, args) * 10; } }); console.log(f(1, 2), f.call(null, 3, 4), Reflect.apply(f, null, [1, 1])); }
{ const o = Object.create({ hi() { return this.n; } }); o.n = 4; console.log(o.hi()); }
{ const d = { _a: 2 }; Object.defineProperty(d, "a", { get() { return this._a * 2; } }); console.log(d.a); }
{ const base = { hi() { return this.n; } }; const o = Object.create(base); o.n = 4; console.log(o.hi()); }
