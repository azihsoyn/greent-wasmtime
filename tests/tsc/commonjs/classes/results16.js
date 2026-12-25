class C { constructor(x) { if (x instanceof C) return x; this.x = x; } } const a = new C(1);
console.log(new C(a) === a, new C(2), a.x, new C(a).x + 1);
