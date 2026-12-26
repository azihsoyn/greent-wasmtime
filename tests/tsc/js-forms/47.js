function f(a, { b = 2 } = {}, ...r) { return a + b + r.length; } console.log(f(1), f(5, { b: 1 }, 7, 8));
