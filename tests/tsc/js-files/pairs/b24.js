function G(a) { this["n"] = a; } G.prototype = { s: 1n, n: 0n, neg() { return new G(-this.n); } }; console.log(new G(3n).neg().n);
