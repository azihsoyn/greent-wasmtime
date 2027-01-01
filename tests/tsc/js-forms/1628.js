const ONE = 1; function F(a) { this.s = ONE; } F.prototype = { s: ONE }; function D(v) { this.s = 1; } const T = (y) => { y.s *= 2; }; console.log(new F(1).s, new D(2).s);
