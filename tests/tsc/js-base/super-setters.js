// `super.x = v` calls the setter above the class.
class A { constructor() { this.v = 1; } get x() { return this.v; } set x(n) { this.v = n; } } class B extends A { set x(n) { super.x = n * 10; } get x() { return super.x + 1; } } const b = new B(); b.x = 2; console.log(b.x, b.v);
