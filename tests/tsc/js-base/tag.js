class A { get [Symbol.toStringTag]() { return "T"; } } console.log(String(new A()), Object.prototype.toString.call(new A()), new A());
