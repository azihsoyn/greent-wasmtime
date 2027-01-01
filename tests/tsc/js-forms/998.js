class D extends Date { n() { return +this; } m() { return this - 1; } } const d = new D(5); console.log(d.n(), d.m(), `${d.n() + 1}`);
