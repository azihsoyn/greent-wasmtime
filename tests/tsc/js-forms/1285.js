class Z { get b() { return () => this.q; } q = 3; } const f = (z) => z.b(); console.log(f(new Z()), f({ b() { return 7; } }));
