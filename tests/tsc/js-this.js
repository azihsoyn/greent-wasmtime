{ function f(a, b) { return this.x + a + b; } console.log(f.call({ x: 1 }, 2, 3), f.apply({ x: 1 }, [2, 3])); }
{ function f(a, b) { return this.x + a + b; } const g = f.bind({ x: 5 }, 1); console.log(g(2)); }
{ const o = { x: 3, get() { return this.x; } }; const g = o.get; console.log(o.get.call({ x: 9 }), g.call({ x: 8 }), o.get()); }
{ const o = { x: 3, get: function () { return this.x; } }; const p = { x: 4, get: o.get }; console.log(p.get(), o.get()); }
{ function f() { return this === undefined ? "none" : this.n; } const o = { n: "o" }; o.f = f; console.log(o.f()); }
{ const o = { n: 1 }; o.inc = function (d) { this.n += d; return this; }; o.inc(2).inc(3); console.log(o.n); }
{ [1, 2].forEach(function (x) { console.log(this.k + x); }, { k: 10 }); }
{ function each(xs, f, self) { for (const x of xs) f.call(self, x); } each([1, 2], function (x) { this.s += x; }, { s: 0 }); const t = { s: 0 }; each([3, 4], function (x) { this.s += x; }, t); console.log(t.s); }
{ function wrap(f) { return function (...a) { return f.apply(this, a); }; } const o = { v: 7, m: wrap(function (d) { return this.v + d; }) }; console.log(o.m(1)); }
{ const base = { hi() { return "hi " + this.name; } }; const o = Object.assign({ name: "z" }, base); console.log(o.hi()); }
{ const m = { a() { return this.b() + 1; }, b() { return 1; } }; const n = { ...m, b() { return 10; } }; console.log(m.a(), n.a()); }
{ const w = (...a) => a.length; const mk = () => w; console.log([1, 2].map(mk()), mk()(1, 2, 3)); [1].forEach(mk()); }
{ const w = a => a + 1; const mk = () => w; const f = mk(); console.log([1, 2].map(mk()), f(1), f === w, mk() === mk()); }
{ const o = { n: 1, ["go"](d) { return this.n + d; } }; const k = "go"; console.log(o[k](4)); }
{ const o = { n: 5, async f() { await null; return this.n; }, g: async function () { return this.n + 1; } }; const p = { n: 7, f: o.f, g: o.g }; p.f().then(console.log); o.f().then(console.log); p.g().then(console.log); }
{ const o = { n: 5, f() { return [1, 2].map(x => x + this.n); } }; const { f } = o; console.log(o.f(), f.call({ n: 10 })); }
function debounce(fn) { let last; return function (...args) { last = fn.apply(this, args); return last; }; } const q = { k: 2, f: debounce(function (a, b) { return a * b * this.k; }) }; console.log(q.f(3, 4)); class C { constructor() { this.k = 5; this.f = debounce(function (a) { return this.k + a; }); } } console.log(new C().f(1));
{ function mixin(t, s) { for (const k in s) t[k] = s[k]; return t; } const a = mixin({ n: "a" }, { hi() { return "hi " + this.n; }, get2: function () { return this.n + "2"; } }); console.log(a.hi(), a.get2()); }
{ const calls = []; const o = { a: 1, f() { calls.push(this.a); return this; } }; o.f().f(); const g = o.f; g.call({ a: 2 }); console.log(calls); }
{ const o = { n: 1, go(d) { return this.n + d; } }; const k = "go"; console.log(o[k](4)); const g = o.go; console.log(g.call({n: 3}, 1)); const l = [1, 2]; console.log(l["concat"]([3]), l["map"](x => x + 1)); class A { constructor() { this.q = 1; } m(x) { return this.q + x; } } const a = new A(); console.log(a["m"](2)); }
{ const h = { a() { return 1; }, b(x) { return this.a() + x; } }; const g = h.b; for (const k of ["a", "b"]) console.log(h[k](2)); console.log([x => x + 1, x => x * 2].map((f, i, all) => all[i](5))); }
