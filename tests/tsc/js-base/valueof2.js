function A() {} A.prototype.valueOf = function () { return 8; }; console.log(new A() / 2, +new A());
