function F(a) { if (this instanceof F) { this.n = a; } else { return new F(a); } } F.prototype.neg = function () { return new F(1); }; console.log(new F(2).neg().n, new F("s").n);
