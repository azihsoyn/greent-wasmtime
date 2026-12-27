// Objects that begin empty as a `Partial` and are used as the whole type, and what a table of codecs gives.
{
  interface C<T> { w(o: string[], v: T): void; r(s: string): T } const n: C<number> = { w: (o, v) => { o.push("" + v); }, r: (s) => +s };
  const b: C<boolean> = { w: (o, v) => { o.push(v ? "t" : "f"); }, r: (s) => s === "t" };
  const st = <F extends Record<string, C<any>>>(f: F) => ({ w(o: string[], v: Record<string, any>) { for (const [k, c] of Object.entries(f)) c.w(o, v[k]); } });
  const o: string[] = []; st({ a: n, b }).w(o, { a: 1, b: true }); console.log(o);
}
{
  interface C<T> { w(o: string[], v: T): void; r(s: string): T } type T<X> = X extends C<infer U> ? U : never;
  const n: C<number> = { w: (o, v) => { o.push("" + v); }, r: (s) => +s };
  const b: C<boolean> = { w: (o, v) => { o.push(v ? "t" : "f"); }, r: (s) => s === "t" };
  type St<F> = { [K in keyof F]: T<F[K]> };
  const st = <F extends Record<string, C<any>>>(f: F): C<St<F>> => { const all = Object.entries(f); return { w(o, v) { for (const [k, c] of all) c.w(o, v[k as keyof F]); }, r(s) { const out: Partial<St<F>> = {};
  for (const [k, c] of all) out[k as keyof F] = c.r(s); return out as St<F>; } }; };
  const o: string[] = [];
  const c = st({ a: n, b }); c.w(o, { a: 1, b: true }); console.log(o, c.r("t"));
}
{
  interface C<T> { w(o: string[], v: T): void } type T<X> = X extends C<infer U> ? U : never;
  const n: C<number> = { w: (o, v) => { o.push("" + v); } };
  const b: C<boolean> = { w: (o, v) => { o.push(v ? "t" : "f"); } };
  type St<F> = { [K in keyof F]: T<F[K]> };
  function st<F extends Record<string, C<any>>>(f: F, v: St<F>) { const o: string[] = [];
  for (const k in f) f[k]!.w(o, v[k]); return o; } console.log(st({ a: n, b }, { a: 1, b: true }));
}
{
  type V = { a: number; b: boolean };
  const g = (k: string): number | boolean => k === "a" ? 1 : true;
  const f = () => { const out: Partial<V> = {};
  for (const k of ["a", "b"]) out[k as keyof V] = g(k) as never; return out as V; }; console.log(f(), f().a + 1);
}
{
  type V = { a: number; b: boolean };
  const g = (k: string): any => k === "a" ? 1 : true;
  const f = () => { const out: Partial<V> = {};
  for (const k of ["a", "b"]) out[k as keyof V] = g(k); return out as V; }; console.log(f(), f().a + 1);
}
{
  type R<T> = { r(): T };
  const rs: { a: R<number>; b: R<boolean> } = { a: { r: () => 1 }, b: { r: () => true } };
  const f = <F extends Record<string, R<any>>>(rs: F) => { const out: { [K in keyof F]?: any } = {};
  for (const [k, c] of Object.entries(rs)) out[k as keyof F] = c.r(); return out; }; console.log(f(rs));
}
{
  type R<T> = { r(): T };
  const rs: { a: R<number>; b: R<boolean> } = { a: { r: () => 1 }, b: { r: () => true } };
  type S<F> = { [K in keyof F]: F[K] extends R<infer U> ? U : never };
  const f = <F extends Record<string, R<any>>>(rs: F) => { const out: Partial<S<F>> = {};
  for (const [k, c] of Object.entries(rs)) out[k as keyof F] = c.r(); return out as S<F>; }; console.log(f(rs));
}
{
  type R<T> = { r(): T };
  const rs: { a: R<number>; b: R<boolean> } = { a: { r: () => 1 }, b: { r: () => true } };
  type S<F> = { [K in keyof F]: F[K] extends R<infer U> ? U : never };
  const f = <F extends Record<string, R<any>>>(rs: F) => { const out = {} as S<F>;
  for (const k in rs) out[k] = rs[k]!.r(); return out; }; console.log(f(rs));
}
{
  type V = { a: number; b: boolean };
  const g = (k: string): any => k === "a" ? 1 : true;
  const f = () => { const out: Partial<V> = {};
  for (const k of ["a", "b"]) out[k as keyof V] = g(k); return out; }; console.log(f());
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; }; console.log(f(), f().a + 1);
}
{
  type V = { a: number; b: string };
  const g = (k: string): any => k === "a" ? 1 : "x";
  const f = () => { const out: Partial<V> = {};
  for (const k of ["a", "b"]) out[k as keyof V] = g(k); return out as V; }; console.log(f(), f().a + 1);
}
{
  type V = { a: number; b: number };
  const f = () => { const out: Partial<V> = {};
  for (const k of ["a", "b"] as (keyof V)[]) out[k] = 1; return out as V; }; console.log(f(), f().a + 1);
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {};
  const k: keyof V = JSON.parse('"b"'); (out as any)[k] = true; return out; }; console.log(f());
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; }; console.log(f(), f().a + 1);
}
{
  type V = { a: number; b: boolean };
  const f = (): V => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; };
  const v = f(); console.log(v.a + 1, v);
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; };
  const v = f(); console.log(v.a + 1);
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; };
  const v = f(); console.log(v);
}
{
  type V = { a: number; b: boolean };
  const f = () => { const out: Partial<V> = {}; out.a = 1; out.b = true; return out as V; }; console.log(f(), f());
}
{
  interface U { id: number; name: string; tags: string[]; next: U | null } const mk = (n: number) => { const u: Partial<U> = { id: n }; console.log(u, u.name, "name" in u); u.name = "n"; u.tags = []; u.next = null;
  const done = u as U; u.tags.push("x"); console.log(done.tags, done === u); return done; }; console.log(mk(1));
}
{
  type V = { a: number; b: string };
  const m = new Map<string, Partial<V>>();
  const get = (k: string) => { let v = m.get(k); if (!v) m.set(k, v = {}); return v; }; get("x").a = 1; get("x").b = "s"; get("y").b = "t";
  const all = [...m.values()].filter((v): v is V => v.a !== undefined); console.log(all, [...m], (get("x") as V).a + 1);
}
{
  type V = { a: number; b: string };
  const p: Partial<V> = JSON.parse('{"a":1,"b":"x"}');
  const v = p as V; console.log(v.a + 1, v.b.length);
  const q = { ...p } as V; console.log(q);
}
{
  type V = { n: number; c?: string };
  const f = (o: Partial<V>) => Object.keys(o).length;
  const x: Partial<V> = {}; console.log(f(x), f({ n: 1 }), JSON.stringify(x), { ...x, c: "q" });
  const y = x as V; console.log(y.n === undefined);
}
{
  type S = { a: number; b: boolean };
  const g = (k: string): number | boolean => k === "a" ? 1 : true;
  const f = () => { const out: Partial<S> = {};
  for (const k of ["a", "b"]) out[k as keyof S] = g(k) as any; return out; }; console.log(f());
}
{
  type S = { a: number; b: boolean };
  const f = <F extends { a: number; b: number }>(rs: F) => { const out: Partial<S> = {};
  for (const [k, c] of Object.entries(rs)) out[k as keyof S] = (k === "a" ? 1 : true) as any; return out; }; console.log(f({ a: 1, b: 2 }));
}
{
  type R<T> = { r(): T };
  const rs: { a: R<number>; b: R<boolean> } = { a: { r: () => 1 }, b: { r: () => true } };
  type S = { a: number; b: boolean };
  const f = <F extends Record<string, R<any>>>(rs: F) => { const out: Partial<S> = {};
  for (const [k, c] of Object.entries(rs)) out[k as keyof S] = c.r(); return out; }; console.log(f(rs));
}
{
  type R<T> = { r(): T };
  const rs: { a: R<number>; b: R<boolean> } = { a: { r: () => 1 }, b: { r: () => true } };
  for (const [k, c] of Object.entries(rs)) console.log(k, c.r());
  const o = Object.entries(rs) as [string, R<any>][];
  for (const [k, c] of o) console.log(k, c.r());
}
export {};
