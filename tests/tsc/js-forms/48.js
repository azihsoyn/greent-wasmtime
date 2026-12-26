function f(o = {}, ...r) { return typeof o.b + r.length; } console.log(f(), f({ b: 1 }, 7, 8));
