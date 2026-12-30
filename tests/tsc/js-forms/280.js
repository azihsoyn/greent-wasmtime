function* g() { yield 1; yield 2; yield 1; } const f = (x) => new Set(x); console.log(f(g()), f({ *[Symbol.iterator]() { yield 5; } }));
