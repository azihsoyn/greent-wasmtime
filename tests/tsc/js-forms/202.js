function mark(f, k) { Object.defineProperty(f, k, { value: 5, configurable: true }); return f; } console.log(mark(function a() {}, "zz").zz);
