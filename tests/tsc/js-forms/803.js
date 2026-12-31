const r = [7]; const f = (o) => { const a = o.rank - 0; r[a] || (r[a] = []); r[a].push(1); }; f({}); f({ rank: 1 }); console.log(r); r.forEach((x) => console.log(x));
