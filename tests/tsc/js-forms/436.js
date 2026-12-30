const f = (o) => { const r = []; for (const k in o) r.push(k); return r; }; console.log(f(undefined), f(null), f({ a: 1 }), f("ab"), f(5), f([7]));
