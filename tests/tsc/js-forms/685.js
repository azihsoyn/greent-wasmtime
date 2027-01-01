function f(a, i, v) { a[i] = v; return a; } console.log(f([], 3, "x"), f([1], 1, 2), f([1, 2], 4, null)); const m = []; m[5] = undefined; console.log(m, m.length, 5 in m, 4 in m);
