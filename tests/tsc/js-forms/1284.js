class Z { constructor() { this.a = (x) => x; } get b() { return this.a; } } const f = (z) => z.b(4); console.log(f(new Z()), f({ b: (y) => y + 1 }));
