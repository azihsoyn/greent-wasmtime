function C(a) { this.b = a; } C.prototype.k = 3; function D(a) { this.a = a; } D.prototype = Object.create(C.prototype); D.prototype.j = 6; console.log(new D(1).j);
