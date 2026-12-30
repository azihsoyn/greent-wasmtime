function C() { this.c = 5; } function S() { C.call(this); } S.prototype.m = function () { return 1; }; console.log(new S().c); var c = new C(); console.log(c.c);
