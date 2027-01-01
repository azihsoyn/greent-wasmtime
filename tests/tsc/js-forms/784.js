const mk = () => { const m = { a: { x: 1 } }; return { node: (k) => m[k], m }; }; const e = mk(); Object.entries({ a: 5 }).forEach(([t, r]) => e.node(t).x = r); console.log(e.m);
