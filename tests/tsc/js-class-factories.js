"use strict";
// Classes that use the variables of a function, as values.
{
  const mk = (k) => class { m() { return k; } }; const A = mk(1), B = mk(2); console.log(new A().m(), new B().m());
}
{
  function mk(k) { return class Foo { constructor(...a) { this.a = a; } m() { return k + this.a.length; } }; } const F = mk(1); console.log(new F(1, 2).m(), F, new F(1) instanceof F, ({}) instanceof F);
}
{
  function mk(k) { class A { m() { return k; } } return { A, make: () => new A() }; } const o = mk("z"); console.log(new o.A().m(), o.make().m(), o.make() instanceof o.A);
}
{
  function counter() { let n = 0; class C { constructor() { n++; } static kind = 1; get n() { return n; } } return C; } const C = counter(), D = counter(); new C(); new C(); console.log(new C().n, new D().n, C === C, C === D);
}
{
  function mk(k) { class Base { b() { return k; } } class D extends Base { d() { return this.b() + 1; } } return [Base, D]; } const [P, Q] = mk(3); console.log(new P().b(), new Q().d(), new Q() instanceof P);
}
{
  function mk(k) { class MyErr extends Error { constructor(m) { super(m + k); this.name = "MyErr"; } } return MyErr; } const E1 = mk("!"); try { throw new E1("bad"); } catch (e) { console.log(e.message, e.name, e instanceof E1, e instanceof Error); }
}
{
  function f(k) { class A { m() { return k; } } const g = (A) => A + 1; return [g(1), A, new A().m()]; } const [a, B] = f(7); console.log(a, new B().m());
}
{
  const registry = {}; for (const n of ["x", "y"]) registry[n] = class { name() { return n; } }; console.log(new registry.x().name(), new registry.y().name());
}
{
  function mk(k) { class A { m() { return k; } } return A; } console.log([1, 2].map(mk).map((C) => new C().m()));
}
{
  function mk(k) { class A { constructor(x, y = 2) { this.x = x; this.y = y; } sum() { return this.x + this.y + k; } } return A; } const A = mk(10); console.log(new A(1).sum(), new A(1, 1).sum(), A.name, new A(5));
}
{
  const mk = (n, base) => { const all = []; return class Item { constructor() { all.push(n); } count() { return all.length + base; } }; }; const I = mk("a", 100), J = mk("b", 200); new I(); new I(); console.log(new I().count(), new J().count());
}
{
  function mk(k) { class A { m() { return k; } } const same = A; return [A === same, new same().m(), typeof A]; } console.log(mk(4));
}
{
  if (true) { const n = 5; const make = (C) => new C(); console.log(make(class { get() { return n; } }).get()); }
}
{
  for (let i = 0; i < 2; i++) console.log(new (class { m() { return i * 2; } })().m());
}
{
  for (let i = 0; i < 2; i++) { class A { m() { return i; } } console.log(new A().m()); }
}
{
  const all = []; for (let i = 0; i < 3; i++) { all.push(class { m() { return i; } }); } console.log(all.map((C) => new C().m()));
}
{
  for (let i = 0, j = 5; i < j; i++, j--) { class A { m() { return i + ":" + j; } } console.log(new A().m()); }
}
