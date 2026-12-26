class A { constructor(v) { this.v = v; } t() { return "A" + this.v; } } A.prototype[Symbol.for("nodejs.util.inspect.custom")] = A.prototype.t; console.log(new A(3));
