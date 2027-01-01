function F(a) { if (this instanceof F) { this.n = a; } else { return F(a); } } F.prototype.neg = function () { return new F(1); }; console.log(new F("s").n);
