class C { r = 1; } class D { w = 2; }
interface V<R> { c(x: C): R; d(x: D): R } const visit = <R>(s: C | D, v: V<R>): R => s instanceof C ? v.c(s) : v.d(s);
console.log(visit(new C(), { c: (x) => "r" + x.r, d: (x) => "w" + x.w }), visit(new D(), { c: (x) => x.r, d(x) { return x.w; } }));
function opts<T, U>(xs: T[], o: { map: (x: T) => U; keep?: (x: T) => boolean }): U[] { return xs.filter(o.keep ?? (() => true)).map(o.map); }
console.log(opts([1, 2, 3], { map: (x) => x + "!", keep: (x) => x > 1 }), opts(["a"], { map: (s) => s.length }));
