class A { m() { return this.v; } constructor() { this.v = 3; } } function b(o, k) { o[k] = o[k].bind(o); return o; } const a = b(new A(), "m"); const m = a.m; console.log(m());
