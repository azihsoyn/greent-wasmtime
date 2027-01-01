function f(k) { class A { constructor() { this[k] = 1; } } return new A(); } const s = Symbol("q"); console.log(Object.getOwnPropertySymbols(f(s)), f(s)[s], f(s));
