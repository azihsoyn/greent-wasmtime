var P = { s: 1 }; function clone() { function D(v) { this.s = v; } D.prototype = P; return D; } var B = clone(); B.prototype = { type: "B" }; console.log(new B(3).type, P.type);
