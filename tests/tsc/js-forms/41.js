class A { constructor() { this.p = 1; } } const b = new A(), c = new A(); b.late = 1; c.late = 2; console.log(b, c); let s = 0; for (const x of [b, c]) s += x.late; console.log(s);
