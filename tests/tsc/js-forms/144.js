const w = (genFn) => function (...args) { return genFn.apply(this, args); }; const f = w(function* (n) { const r = yield n; return r; }); const g = f(3); console.log(g.next(), g.next(9));
