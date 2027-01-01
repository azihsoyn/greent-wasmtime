const o = { f: () => 1 }; const g = (x, n) => x[n]; const h = g(o, "f"); h.tag = 5; console.log(g(o, "f").tag);
