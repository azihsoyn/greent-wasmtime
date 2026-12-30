const o = { *f(n) { const r = yield n; return r; } }; const g = o.f.call(null, 1); g.next(); console.log(g.next("v"));
