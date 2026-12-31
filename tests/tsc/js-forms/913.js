function f(P) { class D extends P {} return new D(); } const e = f(Error); Object.defineProperty(e, "_z", { value: 1, enumerable: false }); console.log(e._z, e instanceof Error);
