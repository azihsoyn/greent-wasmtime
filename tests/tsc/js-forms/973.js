function f(x) { const o = Object(x), n = o.length >>> 0; let s = ""; for (let i = 0; i < n; i++) if (i in o) s += o[i]; return s; } console.log(f("abc"), f([1, 2]), f({ length: 1, 0: "q" }));
