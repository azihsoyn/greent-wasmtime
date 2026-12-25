// Static fields that a class gets when the program stores in one that it has
// from another class.
(function () {
  class A { static k(x, y = this.f(x)) { return y; } static f(x) { return x + 1; } static n(s = this.name) { return s; } } class B extends A { static f(x) { return x + 2; } } console.log(A.k(1), B.k(1), A.n(), B.n());
})();
(function () {
  class M { static h = { m: 1 }; static on(k) { if (!Object.hasOwn(this, "h")) this.h = {}; this.h[k] = 1; return this; } } class U extends M {} class V extends M {} console.log(U.h === M.h); U.on("a").on("b"); console.log(M.h, U.h, V.h, Object.hasOwn(U, "h"), Object.hasOwn(V, "h"), "h" in V, Object.hasOwn(M, "h"), U.hasOwnProperty("on"));
})();
(function () {
  class M { static n = 0; static inc() { this.n++; return this.n; } } class U extends M {} class W extends U {} console.log(U.inc(), U.inc(), M.n, U.n, M.inc(), U.n, W.n, W.inc(), U.n, W.n);
})();
(function () {
  class M { static r = {}; static add(k) { this.r[k] = this.name; } } class U extends M {} U.add("x"); M.add("y"); console.log(M.r, U.r === M.r);
})();
(function () {
  class A { static c = null; static get() { return this.c ??= new this(); } static total = 1.5; static add(x) { return this.total += x; } } class B extends A {} console.log(A.get() === A.get(), B.get() === A.get(), B.add(1), A.total, A.add(5), B.total);
})();
(function () {
  class A { static c = null; static get() { return this.c ??= new this(); } } class B extends A {} console.log(B.get() === B.get(), A.get() instanceof B, B.get() instanceof B, A.get() === B.get()); const all = [A, B]; console.log(all.map(k => k.c instanceof k));
})();
(function () {
  class A { static id = 0; constructor() { this.id = ++this.constructor.id; } } class B extends A {} new A(); console.log(new A().id, new B().id, new B().id, A.id, B.id);
})();
(function () {
  class A { static id = 0; static next() { return A.id++; } } class B extends A {} B.next(); console.log(A.id, B.id, B.next(), A.next(), B.id); B.id = 10; console.log(B.next(), B.id, A.id);
})();
