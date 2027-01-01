class A { m() { return 1; } } function b(o) { o.m = () => 9; return o; } const a = b(new A()); console.log(a.m(), new A().m());
