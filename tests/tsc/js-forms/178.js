function C(a) { return new D(a); } C.prototype._version = 3; D.prototype = Object.create(C.prototype); function D(a) { this.a = a; } D.prototype._version = 4; console.log(new C(2)._version);
