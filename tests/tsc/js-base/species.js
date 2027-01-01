class A extends Array { static get [Symbol.species]() { return Array; } } const a = new A(1, 2, 3); console.log(a.map((x) => x) instanceof A, a.length);
