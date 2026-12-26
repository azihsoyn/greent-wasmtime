function f(a = 1, { b = 2 } = {}, ...r) { return a + b + r.length; } console.log(f(), f(5, { b: 1 }, 7, 8));
