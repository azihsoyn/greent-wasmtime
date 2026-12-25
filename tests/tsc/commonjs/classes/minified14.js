const root = Function("return this")();
console.log(typeof root, root === globalThis, root.Object === Object);
