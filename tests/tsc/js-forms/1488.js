class A { m() { return 1; } go() { return this.m(); } } const h = { x: new A() }; Object.assign(h.x, { m: () => 9 }); console.log(h.x.go(), h.x.m());
