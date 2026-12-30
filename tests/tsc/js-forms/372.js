class A { m() { return "a"; } } class B extends A { m() { return "b" + super.m(); } } const f = B.prototype.m; console.log(f.call(new B()), A.prototype.m.call(new B()));
