function f(k) { var A = (function () { function B(x) { this.x = x + k; } B.prototype.g = function () { return this.x; }; return B; })(); return new A(1).g(); } console.log(f(1), f(5));
