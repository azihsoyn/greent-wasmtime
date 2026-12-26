class A { constructor() { this.p = 1; } } const b = new A(); console.log(Object.keys(b)); b.late = 1; console.log(b);
