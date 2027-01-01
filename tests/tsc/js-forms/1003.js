class A { } if (typeof Symbol === "function") Object.defineProperty(A.prototype, Symbol.toStringTag, { configurable: true, get() { return "AA"; } }); console.log(String(new A()));
