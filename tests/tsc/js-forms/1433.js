class X { w() { return 1; } } const x = new X(); console.log(x.w()); const k = "w"; X.prototype[k] = function () { return 2; }; console.log(x.w());
