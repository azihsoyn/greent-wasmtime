function A() { } Object.defineProperty(A.prototype, Symbol.toStringTag, { value: "AA" }); console.log(String(new A()));
