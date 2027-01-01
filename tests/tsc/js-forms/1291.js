class Z { n = 1; get b() { return f; } } function f(k) { return this.n + k; } const z = new Z(); console.log(z.b(2), z.b.call({ n: 5 }, 1));
