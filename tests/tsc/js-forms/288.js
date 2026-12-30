class A { m() { return 1; } } class C extends A { } const f = (o, k) => k in o; console.log(f(new C(), "m"), f(new C(), "q"), f([1], 0), f([1], 1), f([], "push"), f(new Map(), "get"));
