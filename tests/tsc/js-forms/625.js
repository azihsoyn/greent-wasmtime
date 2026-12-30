const g = (v) => new v.constructor(v.length); console.log(g([1, 2, 3]).length, g(new Uint8Array(2)), g([]).length);
