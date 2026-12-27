function f(o = {}, ...r) { return o.b; } console.log(f(), f({ b: 1 }, 7, 8));
