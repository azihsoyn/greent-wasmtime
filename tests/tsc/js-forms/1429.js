function X() {} X.prototype.w = function () { return 1; }; const x = new X(); console.log(x.w()); X.prototype.w = function () { return 2; }; console.log(x.w());
