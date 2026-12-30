const f = (x) => new x.constructor(); const c = f({ a: 1 }); const g = (o, k) => { o[k] = 1; }; g(c, "z"); console.log(c, Object.keys(c));
