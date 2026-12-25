function f(l) { const m = l.slice; return m ? m.call(l, 1) : null; } console.log(f([1, 2]), f("abc"), f({}));
