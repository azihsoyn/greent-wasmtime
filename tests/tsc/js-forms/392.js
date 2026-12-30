function F(a) { this.a = a; } F.prototype.a = 1; F.prototype.dbl = function () { return this.a * 2; }; const f = Object.create(F.prototype); console.log(f.dbl());
