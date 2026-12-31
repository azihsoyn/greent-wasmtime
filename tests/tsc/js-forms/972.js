function f(x) { const o = Object(x); return o === x; } console.log(f(1), f("a"), f({}), f([]));
