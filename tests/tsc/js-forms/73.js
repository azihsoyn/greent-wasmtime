const p = Object.getPrototypeOf({ a: 1 }); const o = Object.create(p); o.x = 1; console.log(o, Object.keys(o), Object.getPrototypeOf(p));
