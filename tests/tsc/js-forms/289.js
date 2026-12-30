class A { m() { return 1; } } class B { x = 1; } const f = (o) => { if ("m" in o) return o.m(); return 0; }; console.log(f(new B()), f(new A()));
