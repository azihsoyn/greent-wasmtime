function clone(obj) { function D(v) { this.s = v; } D.prototype = P; return D; } var P = { neg: function () { return -this.s; } }; var E = clone(); console.log(new E(-2).neg());
