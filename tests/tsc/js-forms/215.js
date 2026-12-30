function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); return 1; } const h = function () {}; const f = m(h, "x"); console.log(h.name);
