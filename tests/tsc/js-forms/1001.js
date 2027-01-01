class A { } Object.defineProperty(A.prototype, Symbol.toStringTag, { configurable: true, value: "AA" }); console.log(String(new A()));
