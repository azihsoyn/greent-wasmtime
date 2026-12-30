const f = (a) => { return null; }; const g = (a) => { return a.p; }; const h = (x) => (x ? f : g); console.log(h(1)({ p: 2 }), h(0)({ p: 2 }));
