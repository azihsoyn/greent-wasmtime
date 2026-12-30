const f = (o, c) => [1, 2, 3].slice(0, o.y ?? o.x); console.log(f({}, true), f({ x: 2 }, true), f({ y: "1" }));
