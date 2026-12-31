function f() { class D extends Error {} return new D(); } const e = f(); Object.defineProperty(e, "_z", { value: 1, enumerable: false }); console.log(e._z, e instanceof Error);
