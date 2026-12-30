function m(fn, v) { Object.defineProperty(fn, "name", { value: v }); console.log(fn.name); return fn; } const f = m(function () {}, "x"); const o = [f, 1]; console.log(o[0].name);
