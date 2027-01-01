class D extends Error {} function f(x) { return x ? new D() : {}; } const e = f(1); Object.defineProperty(e, "_z", { value: 1, enumerable: false }); console.log(e._z, e instanceof Error);
