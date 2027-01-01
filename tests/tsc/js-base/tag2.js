class A { constructor() { this.k = 1; } get [Symbol.toStringTag]() { return "A"; } } class B extends A { get [Symbol.toStringTag]() { return "Z"; } } console.log(new A(), new B());
