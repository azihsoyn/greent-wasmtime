function A(v) { this.v = v; } A.prototype[Symbol.toStringTag] = "AA"; console.log(Object.prototype.toString.call(new A(1)), new A(2));
