function F(a) { if (this instanceof F) { this.n = a; } else { return new F(a); } } F.prototype.neg = function () { return new F(-this.n); }; const g = (x) => new F(x); console.log(g(3n).n);
