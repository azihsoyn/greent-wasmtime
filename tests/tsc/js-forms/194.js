function C(a) { this.z = a; } C.prototype.k = 1; function E(a) { this.b = a; } E.prototype = Object.create(C.prototype); E.prototype.constructor = C; console.log(new E(2).k);
