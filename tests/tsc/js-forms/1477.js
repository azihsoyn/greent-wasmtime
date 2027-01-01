class A { m() { return this.v; } constructor() { this.v = 3; } } function b(o) { for (const k of ["m"]) o[k] = o[k].bind(o); return o; } const a = b(new A()); const m = a.m; console.log(m());
