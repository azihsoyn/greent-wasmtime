class D extends Error {} const all = [new D()]; for (const e of all) { Object.defineProperty(e, "_z", { value: 1, enumerable: false }); console.log(e._z, e instanceof Error); }
