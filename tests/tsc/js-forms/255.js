const f = (o) => Math.max(o.y ?? o.x, 1, o.z || o.x); console.log(f({}), f({ x: 1 }), f({ y: "5", z: 2 }), f({ x: "3" }));
