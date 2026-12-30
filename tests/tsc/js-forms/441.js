const f = (x) => new x.constructor(); const c = f({ a: 1 }); c["k"] = 2; console.log(c);
