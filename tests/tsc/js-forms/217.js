function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); const k = fn; console.log(k.name); } const h = function g() {}; m(h, "x"); console.log(h.name);
