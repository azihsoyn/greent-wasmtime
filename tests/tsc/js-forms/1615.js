function F(a) { if (this instanceof F) { this.n = a; } else { return new F(a); } } F.prototype.neg = function () { return new F(-this.n); }; const x = new F(3n); console.log("1");
