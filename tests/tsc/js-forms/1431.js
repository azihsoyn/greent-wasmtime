class X { w() { return 1; } } const x = new X(); console.log(x.w()); const old = X.prototype.w; X.prototype.w = function () { return 2 + old.call(this); }; console.log(x.w());
