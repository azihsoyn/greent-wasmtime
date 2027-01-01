class X { w() { return 1; } } const x = new X(); console.log(x.w()); function patch() { X.prototype.w = function () { return 2; }; } patch(); console.log(x.w());
