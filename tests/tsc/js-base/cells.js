"use strict";
// Properties that were read once are found again by the shape of the object:
// every change after that has to be seen. Each place runs several times.
const log = (...a) => console.log(...a);
function P(a) { this.a = a; this.b = 2; }
P.prototype.m = function () { return "m" + this.a; };
P.prototype.v = 10;
Object.defineProperty(P.prototype, "g", { get() { return "g" + this.a; }, set(x) { this.a = x; }, configurable: true });
const all = [P];
const call = (o) => o.m();
const read = (o) => o.v;
const got = (o) => o.g;
const put = (o, x) => { o.v = x; };
const old = new all[0](1);
for (let i = 0; i < 3; i++) log(call(old), read(old), got(old));
P.prototype.m = function () { return "n" + this.a; };
P.prototype.v = 11;
for (let i = 0; i < 2; i++) log(call(old), read(old));
Object.defineProperty(P.prototype, "g", { get() { return "G" + this.a; }, configurable: true });
log(got(old), got(new all[0](2)));
// An own property hides that of the prototype, until it is deleted.
put(old, 5); log(read(old), read(new all[0](3)));
delete old.v; log(read(old)); delete P.prototype.v; log(read(old), read(new all[0](3)));
P.prototype.v = 12; log(read(old), "v" in old, old.hasOwnProperty("v"));
// Another prototype with the same shape.
const A = { m() { return "A"; }, v: 1 }, B = { m() { return "B"; }, v: 2 };
const xs = [A, B, A, B].map((p) => { const o = Object.create(p); o.x = 1; return o; });
log(xs.map(call).join(), xs.map(read).join());
for (const o of xs) Object.setPrototypeOf(o, o.m() === "A" ? B : A);
log(xs.map(call).join(), xs.map(read).join());
Object.setPrototypeOf(xs[0], null); log(read(xs[0]), typeof xs[0].m);
// Something put in the middle of the chain.
const top = { v: "top" }, mid = Object.create(top), low = Object.create(mid); low.q = 1;
log(read(low), read(low)); mid.v = "mid"; log(read(low)); delete mid.v; log(read(low)); top.v = "TOP"; log(read(low));
Object.setPrototypeOf(mid, { v: "other" }); log(read(low), read(low));
// None has it, and then one does.
const none = (o) => o.nothing; log(none(low), none(low)); top.nothing = 1; log(none(low)); Object.getPrototypeOf(mid).nothing = 2; log(none(low)); low.nothing = 3; log(none(low));
// Setters and properties that cannot be written.
const add = (o) => { o.z = 1; return Object.keys(o).join(); };
const mk = () => ({ k: 1 }); log(add(mk()), add(mk()));
const s = Object.create({ set z(x) { log("set z", x); } }); s.k = 1; log(add(s), add(s));
const proto = {}; const kids = [0, 1, 2].map(() => { const o = Object.create(proto); o.k = 1; return o; }); log(add(kids[0]));
Object.defineProperty(proto, "z", { set(x) { log("late setter", x); } }); log(add(kids[1]));
const tryAdd = (o) => { "use strict"; try { o.w = 1; return Object.keys(o).join(); } catch (e) { return e.message; } };
const two = [mk(), mk(), mk(), mk()]; log(tryAdd(two[0])); Object.freeze(two[1]); log(tryAdd(two[1])); Object.preventExtensions(two[2]); log(tryAdd(two[2])); log(tryAdd(two[3]));
const store = (o) => { "use strict"; try { o.k = 7; return o.k; } catch (e) { return e.message; } };
const fr = [mk(), mk()]; log(store(fr[0])); Object.freeze(fr[1]); log(store(fr[1])); const ro = mk(); Object.defineProperty(ro, "k", { writable: false }); log(store(ro), store(mk()));
// Static members, and functions with properties.
class C { static s(x) { return "s" + x + this.t; } static t = 1; static get u() { return "u" + this.t; } }
class D extends C { static t = 2; }
const ks = [C, D], st = (k) => k.s(1) + k.u; log(ks.map(st).join(), ks.map(st).join());
C.s = (x) => "new" + x; log(ks.map(st).join()); D.s = () => "D"; log(ks.map(st).join()); delete D.s; log(ks.map(st).join()); C.t = 9; log(ks.map(st).join());
function f1() {} function f2() {} f1.q = 1; f2.q = 2; const q = (f) => f.q; log(q(f1), q(f2), q(f1)); f1.q = 3; log(q(f1), q(f2)); delete f2.q; log(q(f1), q(f2));
// What `new` and `instanceof` go by.
function N() {} N.prototype.who = "one"; const ns = [N], make = () => new ns[0](); const n1 = make(); log(make().who, n1 instanceof ns[0]);
N.prototype = { who: "two" }; const n2 = make(); log(n2.who, n1.who, n1 instanceof ns[0], n2 instanceof ns[0]);
Object.setPrototypeOf(n1, N.prototype); log(n1.who, n1 instanceof ns[0]);
class Even { static [Symbol.hasInstance](x) { return x % 2 === 0; } } const es = [Even, N]; log(4 instanceof es[0], 3 instanceof es[0], n2 instanceof es[1]);
function R(x) { this.x = x; if (x === 1) return { other: true }; if (x === 2) return 5; } const rs = [R]; for (const x of [0, 1, 2]) log(JSON.stringify(new rs[0](x)));
function T() { if (!new.target) return "no new"; this.t = new.target === T; } const ts = [T]; log(ts[0](), new ts[0]().t, ts[0]());
class E1 { constructor() { this.n = new.target.name; } } class E2 extends E1 {} const e12 = [E1, E2]; log(e12.map((K) => new K().n).join()); try { e12[0](); } catch (e) { log(e.message); }
class L extends Array {} const ls = [L, Map]; log(new ls[0](3).length, new ls[1]([[1, 2]]).get(1));
const nested = [function (a) { this.a = a; if (a > 0) this.in = new nested[0](a - 1); }]; log(JSON.stringify(new nested[0](2)));
// `super`.
class S1 { m() { return "S1" + this.a; } } class S2 extends S1 { constructor() { super(); this.a = 1; } m() { return "S2" + super.m(); } } const s2 = [new S2(), new S2()];
log(s2.map(call).join()); S1.prototype.m = function () { return "X" + this.a; }; log(s2.map(call).join());
// Literals with many properties, and objects that become dictionaries.
const big = (i) => ({ a: i, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8, i: 9, j: 10, k: 11, m: () => "big" + i }); const b1 = big(1), b2 = big(2);
b1.z = 1; delete b2.c; log(Object.keys(b1).join(""), Object.keys(b2).join(""), call(b1), call(b2), b1.c, b2.c, JSON.stringify(b2));
for (const o of [big(3), big(4)]) { for (let i = 0; i < 100; i++) o["p" + i] = i; log(Object.keys(o).length, o.a, o.p99, call(o)); o.a = 0; delete o.p5; log(o.a, o.p5, o.p6, Object.keys(o).length); }
const grow = {}; for (let i = 0; i < 70; i++) grow["n" + i] = i; grow.v = "dict"; log(read(grow), Object.keys(grow).length, read({ v: 1 }));
const dup = [1, 2].map((i) => ({ a: i, a: i + 1, __proto__: A, "b-c": 1, 5: 5 })); log(dup[0].a, dup[1].m(), Object.keys(dup[0]).join());
// Seen while it is changed.
const loop = []; for (let i = 0; i < 4; i++) { loop.push(call(s2[0]) + read(old)); if (i === 1) S2.prototype.m = () => "changed"; if (i === 2) P.prototype.v = "last"; } log(loop.join());
const own = [new P(1), new P(2)]; own[0].m = () => "own"; log(own.map(call).join(), own.map(call).join()); delete own[0].m; log(own.map(call).join());
Object.assign(P.prototype, { m() { return "assigned"; } }); log(own.map(call).join()); Reflect.set(P.prototype, "v", "reflected"); log(read(own[0])); P.prototype["v"] = "by key"; log(read(own[1]));
Reflect.deleteProperty(P.prototype, "v"); log(read(own[0])); Object.defineProperties(P.prototype, { v: { get() { return "got " + this.a; } } }); log(own.map(read).join());
// What a function has without having it in its table.
function g1() {} const g2 = function two(a, b) {}; const g3 = (x) => x, fs = [g1, g2, g3, class K { static z = 1; }, g1, g2]; for (const f of fs) f.extra = 1;
const ask = (f) => [f.name, f.length, typeof f.prototype, typeof f.call, typeof f.bind, f.missing, f.constructor === Function].join(); const plain = { extra: 1 }; log(ask({ extra: 1 }), ask(plain));
for (let i = 0; i < 2; i++) log(fs.map(ask).join(" "));
const named = (f) => { try { f.name = "other"; } catch (e) { return "refused"; } return f.name; }; log(named(plain), named({ extra: 1 }), fs.map(named).join());
fs[0].prototype.p = 1; fs[1].prototype.p = 2; log(new fs[0]().p, new fs[1]().p, fs[0].prototype === fs[1].prototype);
