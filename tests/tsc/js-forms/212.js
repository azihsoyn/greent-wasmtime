function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); return fn; } const f = m(function g() {}, "x"); console.log(f.name);
