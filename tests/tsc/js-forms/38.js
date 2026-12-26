class A { constructor() { this.p = 1; } } function g(x) { x.late = 1; } const b = new A(); console.log(b); g(b); console.log(b);
