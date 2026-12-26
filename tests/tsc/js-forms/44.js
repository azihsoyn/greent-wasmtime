function f(a = 1, { b = 2 } = {}) { return a + b; } console.log(f(), f(5, { b: 1 }));
