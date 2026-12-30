function mark(f, k) { return Reflect.defineProperty(f, k, { value: 5, configurable: true }); } const g = function a() {}; console.log(mark(g, "zz"), g.zz);
