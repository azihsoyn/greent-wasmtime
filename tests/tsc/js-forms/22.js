class D { constructor() { this.a = [1]; } } const c = new D(); Object.defineProperties(c, { z: { value: 6, enumerable: true }, w: { value: 7 } }); console.log(c.z, c.w, c);
function f(l) { return typeof l.map; } console.log(f([1]), f({}), f(new Map()));
