function F(a) { this["n"] = a; } F.prototype = { s: 1n, n: 0n, neg() { return new F(-this.n); } }; console.log(new F(3n).neg().n);
