const f = (o) => isNaN(o.y || o.x); const g = (o) => isNaN(o.y && o.x); console.log(f({}), f({ x: 1 }), f({ y: "a" }), g({}), g({ x: 1, y: 2 }), g({ y: "" }));
