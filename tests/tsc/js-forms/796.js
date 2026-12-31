const m = new Map([[1, { a: 2 }]]); m.forEach(({ a }, k) => a += k); console.log(m);
