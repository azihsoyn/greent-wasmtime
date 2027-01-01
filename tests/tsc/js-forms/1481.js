class A { m() { return this.v; } constructor() { this.v = 3; } } function b(o, k) { o[k] = () => 9; return o; } const a = b(new A(), "m"); const m = a.m; console.log(m());
