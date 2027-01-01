class A { m() { return this.v; } constructor() { this.v = 3; } } function b(o, k) { const f = o[k].bind(o); o[k] = () => f(); return o; } const a = b(new A(), "m"); const m = a.m; console.log(m());
