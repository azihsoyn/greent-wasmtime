function f(l) { if (l && l.forEach) return "each"; return l.trim ? "text" : "no"; } console.log(f([1]), f("a"), f({}), f(new Map()));
