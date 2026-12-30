// Methods as values: one function for each class and name, which takes its
// `this` from the call.
{
  class A {
    v = 1;
    on: (() => number)[] = [];
    m(): number { return 1; }
    add() { this.on.push(this.m); }
    has() { return this.on.indexOf(this.m); }
  }
  const a = new A();
  const b = new A();
  a.add();
  const f = a.m;
  const s = new Set<() => number>();
  s.add(a.m);
  console.log(a.has(), a.m === a.m, f === a.m, s.has(a.m), b.m === a.m, A.prototype.m === a.m);
}
{
  class A {
    n = 3;
    h(a: number) { return this.n + a; }
    k() { return 5; }
  }
  const a = new A();
  const x = a as any;
  const f = x.h;
  console.log(x.h(1), x["h"](2), x.k(), f.call(a, 1), f.bind(a)(2), f.apply(a, [4]), x.h === x.h, x.k === x.k);
  try { f(1); } catch (e) { console.log((e as Error).name); }
  const g = x.h as (a: number) => number;
  try { console.log(g(1)); } catch (e) { console.log((e as Error).name); }
  console.log(g.call(a, 5), g.bind(a)(6), g.apply(a, [7]), ["h", "k"].map((m) => (a as any)[m](1)));
}
// Methods that make other arrays than the interface says.
{
  interface F<T> { ZERO: T; ibatch: (l: T[]) => T[] }
  class FF implements F<bigint> { ZERO = 1n; ibatch(l: bigint[]): bigint[] { return l.map((x) => x + this.ZERO); } }
  const g = (f: F<any>) => f.ibatch([1n, 2n]);
  console.log(g(new FF()));
}
// Functions that only give null.
{
  const f = () => null;
  const x: string | null = f();
  console.log(x, f() === null, [1, 2].map(() => null));
  class K { p() { return null; } }
  class L extends K { p() { return null; } }
  console.log(new L().p());
  type N = { next: N | null };
  const n: N = { next: f() };
  console.log(n);
}
// Splitting text into what a reader sees as characters.
{
  const seg = new Intl.Segmenter("en", { granularity: "grapheme" });
  console.log([...seg.segment("e\u0301👨‍👩‍👧🇯🇵ก็")].map((x) => x.segment.length + ":" + x.index).join(" "));
  console.log("a👨‍👩‍👧1".replace(/\p{RGI_Emoji}/gv, "E"), /^[\p{L}--[a-z]]+$/v.test("Éß"), /^[\p{L}--[a-z]]+$/v.test("Éa"));
}
{
  const map = <A, B>(a: A, f: (a: A) => B): B[] => [f(a)];
  const x: (string | null)[] = map(1, () => null);
  console.log(map(1, () => null), map("a", () => null), x);
}
