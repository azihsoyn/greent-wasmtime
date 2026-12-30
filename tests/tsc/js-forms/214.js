function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); return fn; } const h = function () {}; const f = m(h, "x"); console.log(f.name);
