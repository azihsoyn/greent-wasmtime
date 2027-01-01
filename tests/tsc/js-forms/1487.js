class A { m() { return 1; } go() { return this.m(); } } const l = [new A(), new A()]; l[0].m = () => 9; l.forEach((x) => console.log(x.go()));
