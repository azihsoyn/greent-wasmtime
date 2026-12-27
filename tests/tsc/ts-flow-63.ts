type E = { n: number }; const all: (E | null)[] = []; all[2] = { n: 1 }; all[0] = null; all[1] = null; console.log(all); const xs: number[] = []; xs[2] = 5; xs[0] = 1; xs[1] = 2; console.log(xs);
