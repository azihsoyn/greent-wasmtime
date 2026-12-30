class A { a() { return this.x; } } const call = (p, n, x) => p[n].call(x); console.log(call(A.prototype, "a", { x: 5 }));
