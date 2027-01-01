const f = (x) => { const p = Object.getPrototypeOf(x); return [p.zz, p.isFoo, "zz" in p]; }; console.log(f([1]), f(new Uint8Array(1)), f(new TypeError("q")), f(new Date()), f(Promise.resolve()));
