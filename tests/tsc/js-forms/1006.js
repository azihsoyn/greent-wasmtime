class D extends Date { constructor(...a) { super(...a); this.z = 1; } } const f = (d) => d - 0; console.log(f(new D(5)), f(new Date(7)), new D(5) < new D(6), new D(3) - new D(1));
