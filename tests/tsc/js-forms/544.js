function C(c) { r.call(this, c); function r(c) { this.c = c; } } function S(c) { C.call(this, c); } S.prototype.m = 1; console.log(new S({ a: 1 }).c, new C({}).c);
