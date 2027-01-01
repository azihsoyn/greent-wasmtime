function F(a) { if (this instanceof F) { this.n = a; } else { return new F(a); } } F.prototype = { n: 0n, neg() { return new F(-this.n); } }; console.log(new F(3n).neg().n);
