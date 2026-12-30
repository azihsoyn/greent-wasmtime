function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); return fn; } const f = m(function () {}, "x"); console.log(f.name);
