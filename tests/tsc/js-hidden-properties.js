// Properties that are defined on instances of classes.
(function () {
  class A { constructor() { this.a = 1; Object.defineProperty(this, "h", { value: 5, enumerable: false }); } } const a = new A(); console.log(a, a.h, Object.keys(a), JSON.stringify(a), { ...a }, "h" in a, a.hasOwnProperty("h"));
})();
(function () {
  class A { constructor() { this.a = 1; Object.defineProperty(this, "h", { value: [], writable: true }); } add(x) { this.h.push(x); return this.h.length; } } const a = new A(); a.add(1); console.log(a.add(2), a);
})();
(function () {
  class A { constructor() { Object.defineProperty(this, "id", { value: 7, enumerable: true }); } } class B extends A { constructor() { super(); this.z = 1; Object.defineProperty(this, "s", { value: "q" }); } } console.log(new B(), new B().s, Object.entries(new B()));
})();
(function () {
  function P(n) { this.n = n; Object.defineProperty(this, "secret", { value: n * 2 }); } P.prototype.get = function () { return this.secret; }; const p = new P(3); console.log(p, p.get());
})();
(function () {
  class A { constructor(a) { this.a = a; } } const x = new A(1); for (const k of ["p", "q"]) Object.defineProperty(x, k, { value: k + 1, enumerable: true }); console.log(x, x.p, x.q);
})();
(function () {
  class A { #p = 1; h = 2; constructor() { Object.defineProperty(this, "h", { value: 3, enumerable: false, writable: false, configurable: true }); } get p() { return this.#p + this.h; } } console.log(new A().p, Object.keys(new A()), Object.assign({}, new A()));
})();
