const f = function* (n) { const r = yield n; return r; }; const o = { f }; const g = o["f"](3); console.log(g.next(), g.next(9));
