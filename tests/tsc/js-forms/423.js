class A { m() {} go(x) { return this.m(x); } } class B extends A { m(x) { return x; } } console.log(new B().go(3), new A().go(3));
