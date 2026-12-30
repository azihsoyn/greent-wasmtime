class A { m() { return arguments.length; } go() { return this.m(1, 2); } } class B extends A { m(x) { return x; } } console.log(new B().go(), new A().go());
