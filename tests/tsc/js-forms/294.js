const p = new Proxy({ a: 1 }, { has: (t, k) => k === "z" || k in t }); console.log("z" in p, "a" in p, "q" in p, "toString" in p);
