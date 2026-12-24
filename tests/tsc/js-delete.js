"use strict";
// `delete` of fields of classes and of objects.
{
  class C { constructor() { this.a = 1; this.b = 2; } drop() { delete this.a; return this; } } const c = new C(); console.log(c, c.drop(), Object.keys(c), "a" in c, c.a);
}
{
  class C { constructor() { this.cache = { x: 1 }; } reset() { delete this.cache; } get() { return this.cache ? "hit" : "miss"; } } const c = new C(); console.log(c.get()); c.reset(); console.log(c.get(), JSON.stringify(c));
}
{
  const o = { a: 1, b: 2 }; delete o.a; console.log(o, o.a, "a" in o);
}
{
  const o = { a: 1, m() { return this.a; } }; delete o.a; console.log(o.m(), Object.keys(o));
}
{
  const f = (u) => { const c = { ...u }; delete c.password; return c; }; console.log(f({ id: 1, password: "x" }));
}
{
  class C { constructor() { this.a = 1; } } const c = new C(); delete c.a; c.a = 5; console.log(c, c.a + 1);
}
{
  const { a, ...r } = { a: 1, b: 2, c: 3 }; delete r.b; console.log(r);
}
{
  class C { a = 1; b = 2; } const c = new C(); console.log(c); delete c.a; console.log(c, Object.keys(c), new C());
}
{
  class A { constructor() { this.t = 1; } } class B extends A { stop() { delete this.t; } } const b = new B(); b.stop(); console.log(b, new A(), b.t === undefined);
}
{
  class C { constructor() { this.n = 1; } } const c = new C(); console.log(delete c.n, delete c.n, c.hasOwnProperty("n"), { ...c }, JSON.stringify(c)); for (const k in c) console.log(k);
}
{
  class C { constructor() { this.s = "x"; } len() { return this.s.length; } } const c = new C(); console.log(c.len()); delete c.s; try { c.len(); } catch (e) { console.log(e instanceof TypeError); }
}
