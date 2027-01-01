class A { m() { return 1; } } function b(o, k) { o[k] = () => 9; return o; } const a = b(new A(), "m"); const m = a.m; console.log(m());
