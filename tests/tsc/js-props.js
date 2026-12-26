"use strict";
// Properties of functions, fields stored from outside, computed keys next to
// methods, `bind`, and `Object.entries` of functions.
{
  const f1 = () => {}; f1.count = 1; f1.count++; console.log(f1.count); function g1() { g1.calls = (g1.calls || 0) + 1; } g1(); g1(); console.log(g1.calls);
}
{
  function memo(n) { if (memo.cache[n]) return memo.cache[n]; return memo.cache[n] = n < 2 ? n : memo(n - 1) + memo(n - 2); } memo.cache = {}; console.log(memo(30));
}
{
  function id() { return ++id.last; } id.last = 0; id(); id(); console.log(id(), id.last);
}
{
  function outer() { function inner() { inner.n = (inner.n ?? 0) + 1; return inner.n; } inner(); return inner(); } console.log(outer(), outer());
}
{
  class P5 { constructor(n) { this.n = n; } } const p5 = new P5(1); p5.extra = 5; console.log(p5, p5.extra, Object.keys(p5)); console.log(new P5(2), "extra" in new P5(3), JSON.stringify(new P5(4)));
}
{
  class P6 { constructor(n) { this.n = n; if (n > 1) this.big = true; } } console.log(new P6(1), new P6(2), Object.keys(new P6(1)));
}
{
  class A7 { constructor() { this.a = 1; } } class B7 extends A7 { constructor() { super(); this.b = 2; } } const b7 = new B7(); b7.c = 3; b7.a = 4; console.log(b7, new B7(), new A7());
}
{
  class A8 { constructor() { this.a = 1; } load() { this.data = [1]; return this; } } console.log(new A8(), new A8().load(), Object.entries(new A8()));
}
{
  const o = { ["k" + 1]: 1, m() { return this.k1; } }; console.log(o.m());
}
{
  const k = "x"; const o = { [k]: 1, n: 2, sum() { return this.x + this.n; }, twice: function () { return this.sum() * 2; } }; console.log(o.sum(), o.twice(), Object.keys(o));
}
{
  const k = "x"; const o = { [k]: 1, hi: (a) => a + 1 }; console.log(o.hi(2), o[k], o);
}
{
  const make = (k, v) => ({ [k]: v, get(n) { return this[n]; } }); console.log(make("a", 1).get("a"), make("b", "z").get("b"));
}
{
  const it = { n: 0, [Symbol.iterator]() { let i = 0; return { next: () => ({ done: i > 1, value: i++ }) }; } }; console.log([...it]);
}
{
  const c = { n: 0, inc() { this.n++; } }; const b = c.inc.bind(c); b(); console.log(c.n);
}
{
  const c = { n: 0, inc() { this.n++; } }; const b = c.inc.bind(c); b(); b(); console.log(c.n, c.inc.call(c));
}
{
  const c = { n: 0, inc() { this.n++; return this.n; } }; [1, 2].forEach(c.inc.bind(c)); console.log(c.n);
}
{
  const c = { n: 0, inc() { this.n++; return 1; } }; const b = c.inc.bind(c); console.log(b(), c.n);
}
{
  const c = { n: 5, get() { return this.n; } }; const b = c.get.bind(c); console.log(b());
}
{
  const c = { n: 5, get: function () { return this.n; } }; const b = c.get.bind(c); console.log(b());
}
{
  const h = { add: (a, b) => a + b, sub: (a, b) => a - b }; for (const [n, f] of Object.entries(h)) console.log(n, f(5, 3));
}
{
  const h = { add: (a, b) => a + b, sub: (a, b) => a - b }; console.log(Object.keys(h), Object.values(h).map((f) => f(1, 2)));
}
{
  const h = { add: (a, b) => a + b }; console.log(["add"].map((k) => h[k](1, 2)));
}
{
  const h = { add(a, b) { return a + b; } }; for (const [n, f] of Object.entries(h)) console.log(n, f(5, 3));
}
{
  const h = { a: () => 1, b: () => "x" }; for (const k in h) console.log(k, h[k]()); for (const k of Object.keys(h)) console.log(h[k]());
}
{
  const h = { add: (a, b) => a + b, sub: (a, b) => a - b }; for (const [n, f] of Object.entries(h)) console.log(n, f(5, 3)); console.log(["add", "sub"].map((k) => h[k](1, 2)));
}
{
  function f26() {} f26.a = 1; f26.b = "x"; f26.c = [1, 2]; f26.a += 1; console.log(f26.a, f26.b, f26.c, f26.a + f26.c.length);
}
{
  function mk() { function f27() {} f27.n = 0; return () => ++f27.n; } const x27 = mk(), y27 = mk(); x27(); x27(); console.log(x27(), y27());
}
{
  class P28 { constructor() { this.n = 1; } get x28() { return 5; } set x28(v) { this.n = v; } } const p28 = new P28(); p28.x = 3; console.log(p28.n, p28.x);
}
