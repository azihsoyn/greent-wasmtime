const f = (x) => new x.constructor(); const c = f({ a: 1 }); c.before = 1; console.log(c);
