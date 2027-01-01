const q = { a: 1 }; const p = { get z() { return "Pino"; } }; Object.setPrototypeOf(p, q); console.log(p.a);
