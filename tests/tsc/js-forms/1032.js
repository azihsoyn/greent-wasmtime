const n = Object.setPrototypeOf({ a: 1 }, null); console.log(n.a, n, Object.getPrototypeOf(n), "toString" in n); n.b = 2; for (const k in n) console.log(k);
