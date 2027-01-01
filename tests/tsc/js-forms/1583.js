var P = { s: 1 }; function clone() { function D(v) { this.s = v; } D.prototype = P; return D; } var B = clone(); B.from = function (v) { return new B(v); }; console.log(B.from(3).s);
