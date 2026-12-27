// Events, optional fields in records, functions that stop what gave them, and members of generic types.
{
  type E = { t: [n: number]; i: [] }; class B<E extends Record<string, unknown[]>> { m: { [K in keyof E]?: Set<(...a: E[K]) => void> } = {}; on<K extends keyof E>(k: K, f: (...a: E[K]) => void) { (this.m[k] ??= new Set()).add(f); return () => { this.m[k]?.delete(f); }; } once<K extends keyof E>(k: K): Promise<E[K]> { return new Promise(r => { const off = this.on(k, (...a) => { off(); r(a); }); }); } emit<K extends keyof E>(k: K, ...a: E[K]) { this.m[k]?.forEach(f => f(...a)); } } const b = new B<E>(); const p = b.once("t"); b.emit("t", 1); console.log(await p);
}
{
  type O = { a?: number; b: string; c?: string }; const f = (o: O) => { const r: Record<string, string | number> = { ...o, z: 1 }; return r; }; console.log(f({ b: "x" }), f({ a: 1, b: "x", c: "y" }));
}
{
  const o: { a?: number; b?: number } = { b: 2 }; const r: Record<string, number> = { a: 5, ...o }; console.log(r);
}
{
  type O = { a: number; note: string | null }; const d: Partial<O> = {}; const r: O = { a: 1, note: null }; const f = { ...d, ...r, id: 1 } as O & { id: number }; console.log(f);
}
{
  const on = (f: (x: number) => void) => { setTimeout(() => f(1), 1); return () => console.log("off"); }; const off = on(x => { off(); console.log(x); });
}
{
  function w() { return new Promise<number>(r => { const on = (f: (x: number) => void) => { setTimeout(() => f(1), 1); return () => console.log("off"); }; const off = on(x => { off(); r(x); }); }); } console.log(await w());
}
{
  class Q<T> { xs: T[]; constructor(xs: T[]) { this.xs = xs; } by() { const xs = this.xs; return { agg: <A extends Record<string, (rs: T[]) => number>>(a: A): number[] => Object.keys(a).map(k => a[k]!(xs)) }; } } console.log(new Q([1, 2]).by().agg({ n: r => r.length }), new Q(["a"]).by().agg({ s: r => r[0]!.length }));
}
{
  class Q<T> { xs: T[]; constructor(xs: T[]) { this.xs = xs; } by() { const xs = this.xs; return { agg: <A extends Record<string, (rs: T[]) => number>>(a: A) => Object.keys(a).map(k => a[k]!(xs)) }; } } console.log(new Q([1, 2]).by().agg({ n: r => r.length }), new Q(["a"]).by().agg({ s: r => r[0]!.length }));
}
{
  type Task<T> = { id: string; run(n: number): T }; const f = <T>(run: Task<T>["run"]) => run(2); console.log(f(n => n + 1), f(n => `${n}`).length);
}
{
  interface Box<T> { value: T; map: (f: (x: T) => T) => Box<T> } function g<T>(v: Box<T>["value"], m: Box<T>["map"]): T { return m(x => x).value; } const b: Box<number> = { value: 3, map: f => ({ ...b, value: f(3) }) }; console.log(g(3, b.map));
}
{
  type Opts<T> = { init: T; step?: (x: T) => T }; class C<T> { v: T; constructor(init: Opts<T>["init"], step: Opts<T>["step"]) { this.v = step ? step(init) : init; } } console.log(new C(4, x => x * 2).v, new C("a", undefined).v);
}
export {};
