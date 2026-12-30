class A { constructor() { this.n = 3; this.h = this.h.bind(this); } h(a) { return this.n + (a || 0); } } var a = new A(), f = a.h; console.log(f(1), a.h === f, a.h(2), [1, 2].map(a.h));
