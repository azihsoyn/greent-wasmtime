class A { m() { return 1; } go() { return this.m(); } } function mk() { return new A(); } const a = mk(); a.m = () => 9; console.log(a.m(), a.go(), new A().go());
