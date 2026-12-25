const q = (function () { var A = (function () { function B() { this.t = 1; } return B; })(); return new A(); })();
console.log(q);
