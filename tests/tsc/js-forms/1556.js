var P = { neg: function () { return -this.s; } }; function clone(obj) { function D(v) { this.s = v; } D.prototype = P; D.q = 1; return D; } var E = clone(); console.log(new E(-2).neg());
