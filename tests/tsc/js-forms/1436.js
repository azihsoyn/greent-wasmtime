class X { w(a) { return a + 1; } } const x = new X(); console.log(x.w(1)); const saved = X.prototype.w; X.prototype.w = () => 7; console.log(x.w(1)); X.prototype.w = saved; console.log(x.w(1));
