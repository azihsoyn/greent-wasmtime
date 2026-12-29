// Classes that functions make, with static members and `instanceof`, without types.
{ function line(p) { function check(o) { return o instanceof P; } class P { x; constructor(x) { this.x = x % p; } ok(o) { return check(o); } } return P; } const A = line(3), B = line(5); console.log(new A(1).ok(new A(2)), new A(1).ok(new B(2))); }
{ function line(p) { class P { x; constructor(x) { this.x = x % p; } ok(o) { return o instanceof P; } } return P; } const A = line(3), B = line(5); console.log(new A(1).ok(new A(2)), new A(1).ok(new B(2)), new A(1) instanceof B); }
{ function line(p) { class P { static Z = new P(1); x; constructor(x) { this.x = x % p; } ok(o) { return o instanceof P; } } return P; } const A = line(3), B = line(5); console.log(new A(1).ok(new A(2)), new A(1).ok(new B(2)), new A(1) instanceof B, A.Z instanceof A, A.Z instanceof B); }
{ function line(p) { class P { x; constructor(x) { this.x = x % p; } static is(o) { return o instanceof P; } } return P; } const A = line(3), B = line(5); console.log(A.is(new A(2)), A.is(new B(2))); }
{ function line(p) { class P { x = p; } return { is: (o) => o instanceof P, make: () => new P() }; } const A = line(3), B = line(5); console.log(A.is(A.make()), A.is(B.make())); }
{ function line() { class P { x = 1; ok(o) { return o instanceof P; } } return P; } const A = line(), B = line(); console.log(new A().ok(new A()), new A().ok(new B()), new A() instanceof B); }
{ const mk = (n) => class { constructor() { this.n = n; } }; const A = mk(1), B = mk(2); console.log(new A() instanceof A, new A() instanceof B, new B() instanceof B); }
{ function mk(n) { class P { get() { return n; } } class K extends P {} return { P, K }; } const a = mk(1), b = mk(2); console.log(new a.K() instanceof a.P, new a.K() instanceof b.P, new a.K() instanceof a.K, new b.K() instanceof a.K, new b.P() instanceof b.K); }
{ function mk(n) { return class P { static make() { return new P(); } is(o) { return o instanceof P; } n() { return n; } }; } const A = mk(1), B = mk(2); console.log(A.make().is(A.make()), A.make().is(B.make()), A.make() instanceof A, A.make() instanceof B); }
{ function mk(n) { class P { constructor() { this.n = n; } } return P; } const A = mk(1), B = mk(2); const is = (x, C) => x instanceof C; console.log(is(new A(), A), is(new A(), B), new A().constructor === A, new A().constructor === B, A === B, mk(1) === A); }
{ function mk(k) { class E extends Error { constructor(m) { super(m); this.k = k; } } return E; } const A = mk(1), B = mk(2); try { throw new A("x"); } catch (e) { console.log(e instanceof A, e instanceof B, e instanceof Error, e.k); } }
{ function f(xs) { class Acc { constructor() { this.t = 0; } add(o) { this.t += o instanceof Acc ? o.t : o; return this; } } const a = new Acc(); for (const x of xs) a.add(x); return a.add(new Acc().add(5)).t; } console.log(f([1, 2]), f([3])); }
{ function f(n) { class P { static k = 3; static m() { return 4; } get() { return n; } } return P; } const A = f(1); console.log(A.k, A.m(), new A().get(), A.name); }
{ function f() { class P { static k = 3; static m() { return this.k; } } return P; } const A = f(), B = f(); A.k = 5; console.log(A.k, A.m(), B.k, new A() instanceof A, new A() instanceof B); }
{ function f() { class P { static k = 3; } return P; } const A = f(); console.log(A.k, new A() instanceof A, Object.keys(A), A); }
{ function f(n) { class P { static of(x) { return new P(x); } constructor(x) { this.x = x * n; } } return P; } const A = f(2), B = f(3); console.log(A.of(2).x, B.of(2).x); }
{ function f(n) { class P { static z = n; } return P; } const A = f(2), B = f(3); console.log(A.z, B.z); }
{ function f() { class P {} P.prototype.hi = function () { return "hi"; }; P.kind = "p"; return P; } const A = f(); console.log(new A().hi(), A.kind); }
{ const xs = []; for (const n of [1, 2]) { class P { v() { return n; } } xs.push(P); } console.log(new xs[0]() instanceof xs[1], new xs[1]() instanceof xs[1], new xs[0]().v()); }
{ function f() { function P(x) { this.x = x; } P.prototype.get = function () { return this.x; }; P.prototype.same = function (o) { return o instanceof P; }; return P; } const A = f(), B = f(); const a = new A(1), b = new B(2); console.log(a.get(), a.same(b), a.same(a), a instanceof B, a instanceof A); }
{ function f() { class P { static get z() { return 9; } } return P; } const A = f(); console.log(A.z); }
{ function f(n) { class P {} P.kind = n; return P; } const A = f(1), B = f(2); console.log(A.kind, B.kind); }
{ function f(n) { class P {} P.kind = n; P.of = function (x) { const p = new P(); p.x = x * n; return p; }; return P; } const A = f(1), B = f(2); A.kind = 7; console.log(A.kind, B.kind, A.of(3).x, B.of(3).x); }
{ function f(n) { class P {} P.of = function (x) { return this.kind + x; }; P.kind = n; return P; } const A = f(1), B = f(2); console.log(A.of(3), B.of(3)); }
{ function f() { class P {} P.list = []; P.add = (x) => { P.list.push(x); return P.list.length; }; return P; } const A = f(), B = f(); A.add(1); A.add(2); console.log(B.add(1), A.list, B.list); }
{ function f() { class P { static list = []; static add(x) { P.list.push(x); return P.list.length; } } return P; } const A = f(), B = f(); A.add(1); A.add(2); console.log(B.add(1), A.list, B.list); }
{ function f() { class P { static c = 0; constructor() { P.c++; } } return P; } const A = f(), B = f(); new A(); new A(); new B(); console.log(A.c, B.c); }
{ function f(n) { class P { me() { return P; } } class Q { p() { return new P(); } c() { return P; } n() { return n; } } return { P, Q }; } const a = f(1), b = f(2); console.log(new a.P().me() === a.P, new a.Q().c() === a.P, new b.Q().c() === a.P, new b.Q().p() instanceof b.P, new b.Q().p() instanceof a.P); }
{ function f(n) { class P { static get z() { return n; } static set z(v) { n = v; } static async w(x) { return x + n; } static *g() { yield n; } } return P; } const A = f(1), B = f(2); A.z = 9; console.log(A.z, B.z, [...A.g()], A.w.name); A.w(1).then(console.log); }
{ function f(n) { class P { static a = n; static b = P.a + 1; static c = this.b + 1; static d = P.e(); static e() { return P.c; } } return P; } console.log(f(1).d, f(5).d, Object.keys(f(1))); }
{ const reg = (() => { const all = []; const mk = (name) => { class T { static all = all; static make(v) { const t = new T(); t.v = v; T.all.push(name); return t; } eq(o) { return o instanceof T && o.v === this.v; } } return T; }; return { mk, all }; })(); const X = reg.mk("x"), Y = reg.mk("y"); console.log(X.make(1).eq(X.make(1)), X.make(1).eq(Y.make(1)), reg.all); }
{ function f() { class A { hi() { return 1; } } const a = new A(); return [Object.getPrototypeOf(a) === A.prototype, A.prototype.hi.call(a), A.prototype.constructor === A, A, a.constructor === A, Object.getPrototypeOf(a).constructor === A]; } console.log(f()); console.log(f()[0]); }
{ function f() { class A { hi() { return 1; } } const a = new A(); return [Object.getPrototypeOf(a) === A.prototype, A]; } console.log(f()); console.log(f()[0]); }
{ function f() { class A { hi() { return 1; } } const a = new A(); const p = A.prototype; return [Object.getPrototypeOf(a) === p, A]; } console.log(f()[0]); }
{ function f() { class P { static c = 0; up() { return ++P.c; } } return new P(); } const a = f(), b = f(); a.up(); a.up(); console.log(a.up(), b.up()); }
{ function f() { class P { static c = 0; static up() { return ++P.c; } } P.up(); return P.up(); } console.log(f(), f()); }
{ function f() { class P { static c = 0; static up() { return ++P.c; } } return () => P.up(); } const a = f(), b = f(); a(); a(); console.log(a(), b()); }
{ function f() { class P { static l = []; up() { return P.l.push(1); } } return new P(); } const a = f(), b = f(); a.up(); a.up(); console.log(a.up(), b.up()); }
{ function f() { class P { static c = 0; static up() { return ++this.c; } } return P; } const a = f(), b = f(); a.up(); a.up(); console.log(a.up(), b.up()); }
{ function f(x) { class P { static all = 0; v = x; up() { return ++P.all; } } return P; } const A = f(1), B = f("s"), C = f(2); new A().up(); console.log(new A().up(), new B().up(), new C().up(), new C().v); }
{ for (const n of [1, 2]) { class P { static c = 0; up() { return ++P.c + n * 0; } } new P().up(); console.log(new P().up()); } }
{ for (const n of [1, 2]) { class P { static c = 0; up() { return ++P.c; } } new P().up(); console.log(new P().up()); } }
{ function line(p) { class P { x = p; } return { is: (o) => o instanceof P, make: () => new P() }; } const A = line(3); console.log(A.is(A.make())); }
{ function line(p) { class P { x = p; } return { make: () => new P() }; } const A = line(3); console.log(A.make().x); }
{ function line() { class P { x = 1; } return { is: (o) => o instanceof P, make: () => new P() }; } const A = line(); console.log(A.is(A.make())); }
{ function line() { class P { x = 1; } const is = (o) => o instanceof P; return is(new P()); } console.log(line()); }
{ function mk(n) { class P { get() { return n; } } class K extends P {} return { P, K }; } const a = mk(1); console.log(new a.K().get()); }
{ function mk(n) { class P { get() { return n; } } class K extends P {} return { P, K }; } const a = mk(1); console.log(new a.K() instanceof a.P); }
{ function mk(n) { class P { get() { return n; } } class K extends P {} return { P, K }; } const a = mk(1), b = mk(2); console.log(new a.K() instanceof a.K, new a.K() instanceof b.K, new a.P() instanceof b.P); }
{ function f(n) { const o = { v: 1 }; o.v = 2; class P { a() { return o.v + n; } } return P; } console.log(new (f(1))().a(), new (f(5))().a()); }
{ function f(n) { const o = { v: undefined }; class P { b() { return o; } a() { return n; } } o.v = () => new P(); return { P }; } const x = f(1); console.log(new x.P().a(), x.P.length); }
{ function f(n) { const o = { v: undefined }; class P { b() { return o; } a() { return n; } } class K extends P {} o.v = () => new P(); return { P, K }; } const x = f(1); console.log(new x.K().a()); }
{ const mk = (n) => { const g = (x) => x + n; g.k = 3; Object.defineProperty(g, "m", { value: function () { return g.k; }, writable: true, configurable: true }); return g; }; const a = mk(1), b = mk(2); a.k = 5; console.log(a(1), a.k, a.m(), b.k, b.m(), Object.keys(a), a.m.name, a); }
{ const mk = (n) => { const g = (x) => x + n; g.k = 3; g.m = { m() { return g.k; } }.m; return g; }; const a = mk(1), b = mk(2); a.k = 5; console.log(a(1), a.k, a.m(), b.k, b.m(), a.m.name); }
{ const mk = (n) => { const g = (x) => x + n; Object.defineProperty(g, "z", { get() { return n * 2; }, configurable: true }); return g; }; const a = mk(1), b = mk(2); console.log(a.z, b.z); }
{ function f() { class P { constructor() { P.c++; } } P.c = 0; return P; } const A = f(); new A(); new A(); console.log(A.c); }
{ function f() { class P { static c = 0; constructor() { P.c = P.c + 1; } } return P; } const A = f(); new A(); new A(); console.log(A.c); }
{ function f() { class P { static c = 0; up() { P.c++; return P.c; } } return P; } const A = f(); console.log(new A().up(), new A().up(), A.c); }
{ function f() { class P { static c = 0; up() { P.c += 2; return P.c; } } return P; } const A = f(); console.log(new A().up(), new A().up(), A.c); }
