class A { m() {} go() { return this.m(); } } class B extends A { m() { return 3; } } console.log(new B().go(), new A().go());
