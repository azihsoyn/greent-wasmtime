function A(v) { this.v = v; } A.prototype.t = function () { return "A" + this.v; }; A.prototype[Symbol.iterator] = A.prototype.t; console.log(new A(3).t());
