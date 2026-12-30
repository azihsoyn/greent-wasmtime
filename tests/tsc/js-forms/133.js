let a, b; const r = [1, 2]; console.log(([a, b] = r) === r, a, b, ({ a } = { a: 5, c: 1 }).c, a);
