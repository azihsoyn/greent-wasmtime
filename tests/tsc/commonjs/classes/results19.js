class C { constructor(x) { if (x instanceof C) return x; this.x = x; } } const make = (K, x) => new K(x);
const a = make(C, 3);
console.log(make(C, a) === a, a);
