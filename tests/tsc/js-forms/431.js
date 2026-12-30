class A { m(x) { if (x) return; } go() { return this.m(0); } } class B extends A { m(x) { return "s"; } } console.log(new B().go(), new A().go());
