class A { } const T = Symbol.toStringTag; Object.defineProperty(A.prototype, T, { value: "AA" }); console.log(String(new A()), Object.keys(new A()), new A());
