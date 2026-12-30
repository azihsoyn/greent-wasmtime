const f = (o, c) => [1, 2, 3].slice(c && o.x, 3); console.log(f({}, true), f({ x: 2 }, true));
