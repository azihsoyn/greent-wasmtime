function f(a = 1, b = "x", ...r) { return a + b + r.length; } console.log(f(), f(5), f(5, "y"), f(5, "y", 1), f(undefined, "z"), f(...[7]), f(...[7, "q", 1, 2]));
