function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); console.log(fn.name); } const h = function g() {}; m(h, "x");
