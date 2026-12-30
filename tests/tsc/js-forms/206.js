function m(fn, v) { Object.defineProperty(fn, "name", Object.assign({}, { configurable: true, value: v })); return fn; } console.log(m(function () {}, "x").name);
