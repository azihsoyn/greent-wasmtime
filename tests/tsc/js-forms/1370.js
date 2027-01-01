const q = { a: 1 }; const p = { get [Symbol.toStringTag]() { return "Pino"; } }; Object.setPrototypeOf(p, q); console.log(p[Symbol.toStringTag], String(p));
