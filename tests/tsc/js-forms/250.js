const f = (o, c) => [1, 2, 3].slice(c && o.x, o.y ?? o.x); console.log(f({}, true), f({ x: 2 }, true), f({ x: "1", y: 2 }, true), f({}, false));
