{ class A { get [Symbol.toStringTag]() { return "Tag"; } } const f = (x) => x[Symbol.toStringTag]; console.log(f(new A()), new A()[Symbol.toStringTag]); }
{ class A { get [Symbol.toStringTag]() { return "Tag"; } } console.log(Object.prototype.toString.call(new A())); }
{ class A { constructor() { this[Symbol.toStringTag] = "Q"; } } console.log(String(new A())); }
{ const o = { [Symbol.toStringTag]: "Lit" }; console.log(String(o)); }
{ class A { get [Symbol.toStringTag]() { return "Tag"; } } class B extends A {} const o = { [Symbol.toStringTag]: "Lit", a: 1 }; console.log(new B(), String(new B()), `${o}`, JSON.stringify(o), Object.keys(o)); }
{ const o = { get [Symbol.toStringTag]() { return "G"; } }; console.log(String(o)); }
{ class A { get [Symbol.toStringTag]() { return "Tag"; } } console.log(String(new A()), Object.prototype.toString.call(new A()), new A(), `${new A()}`, Object.prototype.toString.call([])); }
{ class B { constructor() { this.x = 1; } get [Symbol.toStringTag]() { return "B"; } } console.log(new B(), [new B()], String({}), {}); }
