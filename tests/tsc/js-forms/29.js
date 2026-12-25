function f(a, b) { const m = a.slice; return m.call(b, 1); } console.log(f([1, 2], [3, 4]), f("ab", "cd"));
