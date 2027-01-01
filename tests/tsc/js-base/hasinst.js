class A { static [Symbol.hasInstance](x) { return x === 1; } } console.log(1 instanceof A, 2 instanceof A);
