function* f(x) { const r = yield 1; return r; } const fs = { f }; const g = fs["f"](3); console.log(g, String(g), Object.prototype.toString.call(g));
