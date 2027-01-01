var K = Symbol("k"); class A { constructor() { this[K] = 1; this.b = 1; } } console.log(Object.getOwnPropertySymbols(new A()));
