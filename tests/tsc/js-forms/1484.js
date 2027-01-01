class A { m() { return 1; } } function b(o, k) { o[k] = () => 9; return o; } const a = b(new A(), "m"); const f = a["m"]; console.log(f(), a.m());
