function* f(n) { const r = yield n; return r; } const all = [f]; const g = all[0](1); g.next(); console.log(g.next("v"));
