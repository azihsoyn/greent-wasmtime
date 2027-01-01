class Z { n = 1; get b() { return function (k) { return this.n + k; }; } } const f = (z) => z.b(2); console.log(f(new Z()), f({ b() { return 1; } }));
