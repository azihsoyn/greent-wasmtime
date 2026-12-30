class A { m(a) { return a; } go() { return this.m(1, 2); } } class B extends A { m(a, b = 5) { return a + b; } } console.log(new B().go(), new A().go(), new B().m(1));
