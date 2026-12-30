function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); } const f = function () {}; m(f, "x"); console.log(f.name);
