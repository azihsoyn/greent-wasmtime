(function () { class P { constructor(a, b) { Object.assign(this, { a, b, c: 1, d: a ?? 2, list: [], m: new Map() }); } sum() { return this.a + this.b + this.c; } } const p = new P(1, 2); p.list.push(3); console.log(p, p.sum(), Object.keys(p)); })();
(function () { class P { constructor(a, b) { this.a = 1; this.b = 2; Object.assign(this, { a: this.b, b: this.a }); } } console.log(new P()); })();
(function () { class P { set x(v) { this.y = v * 2; } constructor(x) { Object.assign(this, { x, z: -1 }); } } console.log(new P(4).y, new P(4).z); })();
(function () { class P { constructor(o) { Object.assign(this, { a: 1, b: 2 }, o); } } console.log(new P({ b: 3 })); })();
(function () { class A { constructor(n) { Object.assign(this, { n }); } } class B extends A { constructor(n, m) { super(n); Object.assign(this, { m, n: m }); } } console.log(new B(1, 2), new A("x")); })();
(function () { function F(a) { Object.assign(this, { a, f: () => a + 1 }); } const f = new F(1); console.log(f.a, f.f()); })();
(function () { class P { constructor(a) { if (a) Object.assign(this, { a }); else Object.assign(this, { b: 1 }); } set(k) { Object.assign(this, { k, a: k }); return this; } } console.log(new P(1).a, new P(0).b, new P(1).set(5)); })();
(function () { class C { constructor() { Object.assign(this, { f() { return this.v; }, v: 7 }); } } console.log(new C().f()); })();
(function () { const Obj = { assign(t, o) { return "own"; } }; class C { constructor(v) { const r = Object.assign(this, { v }); this.same = r === this; } } console.log(new C(1), Obj.assign()); })();
