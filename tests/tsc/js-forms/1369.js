const q = { a: 1 }; const p = { get z() { return "Pino"; } }; Object.setPrototypeOf(p, q); const c = Object.create(p); console.log(c.z, c.a, String(c));
