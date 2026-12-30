const m = new Map([["a", 1], ["b", 2]]); const o = { m }; const f = (x) => new Set(x.m.keys()); console.log(f(o), new Set(m.keys()));
