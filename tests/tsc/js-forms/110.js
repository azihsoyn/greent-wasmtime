function D(v) { this.v = v; } D.make = function (x) { return new this(x); }; console.log(D.make(3).v);
