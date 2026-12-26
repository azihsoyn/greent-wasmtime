function f({ b = 2 } = {}) { return b; } console.log(f(), f({ b: 1 }));
