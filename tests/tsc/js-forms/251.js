const f = (o) => isNaN(o.y ?? o.x); console.log(f({}), f({ x: 1 }), f({ y: "a" }), f({ x: "3" }));
