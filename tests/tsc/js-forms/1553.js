var P = { a: 1 }; P.neg = function () { return -this.s; }; function clone(obj) { function D(v) { this.s = v; } D.prototype = P; return D; } var D = clone(); console.log(new D(-2).neg());
