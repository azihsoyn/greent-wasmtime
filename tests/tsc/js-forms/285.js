class A { m() { return 1; } } class B { x = 1; } const f = (o) => "m" in o; console.log(f(new A()), f(new B()), f({ m: 1 }));
