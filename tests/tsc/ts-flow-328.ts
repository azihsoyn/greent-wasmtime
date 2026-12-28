// Types that name themselves in `T extends (infer U)[] ? ... : ...`.
{ type R<T> = T extends (infer U)[] ? readonly R<U>[] : T extends object ? { readonly [K in keyof T]: R<T[K]> } : T; const f = <T,>(x: T): R<T> => x as R<T>; console.log(f({ a: [1, 2] }).a[0]! + 1); }
{ type R<T> = T extends (infer U)[] ? R<U>[] : T; const f = <T,>(x: T): R<T> => x as R<T>; console.log(f([1, 2])[0]! + 1); }
{ type R<T> = T extends (infer U)[] ? readonly R<U>[] : T; const f = <T,>(x: T): R<T> => x as R<T>; console.log(f([1, 2])[0]! + 1); }
{ type R<T> = T extends (infer U)[] ? readonly U[] : T; const f = <T,>(x: T): R<T> => x as R<T>; console.log(f([1, 2])[0]! + 1); }
{ type R<T> = T extends readonly (infer U)[] ? readonly R<U>[] : T extends object ? { readonly [K in keyof T]: R<T[K]> } : T; const f = (x: { a: number[] }): R<{ a: number[] }> => x; console.log(f({ a: [1, 2] }).a[0]! + 1); }
{ type R<T> = T extends (infer U)[] ? R<U>[] : T extends object ? { [K in keyof T]: R<T[K]> } : T; const f = (x: { a: string[] }): R<{ a: string[] }> => x; console.log(f({ a: ["p"] }).a[0]!.length); }
{ type R<T> = T extends object ? { readonly [K in keyof T]: R<T[K]> } : T; const f = <T,>(x: T): R<T> => x as R<T>; const c = f({ a: [1, 2], b: { c: "x" } }); console.log(c.a.map((x) => x + 1), c.b.c); }
{ type P<T> = { [K in keyof T]?: T[K] extends object ? P<T[K]> : T[K] }; const m = <T extends object>(a: T, b: P<T>): T => { const r = { ...a }; for (const k in b) { const v = b[k]; r[k] = (typeof v === "object" && v && !Array.isArray(v) ? m(a[k] as object, v as object) : v) as T[typeof k]; } return r; }; console.log(m({ a: 1, b: { c: 2, d: "x" }, e: [1] }, { b: { c: 3 }, e: [2] })); }
{ type J<T> = T extends (infer E)[] ? J<E>[] : T; const f = (x: J<number[]>) => x[0]! + 1; console.log(f([1])); }
{ type J<T> = T extends (infer E)[] ? J<E>[] : T; const x: J<number[]> = [1]; console.log(x[0]! + 1); }
{ type J<T> = T extends (infer E)[] ? J<E>[] : T extends object ? { [K in keyof T]: J<T[K]> } : T; const x: J<{ a: number[] }> = { a: [1] }; console.log(x.a[0]! + 1); }
{ type J<T> = T extends Date ? string : T extends (infer E)[] ? J<E>[] : T; const x: J<{ a: number }[]> = [{ a: 1 }]; console.log(x[0]!.a + 1); }
{ type J<T> = T extends (infer E)[] ? { w: J<E> } : T; const x: J<number[]> = { w: 1 }; console.log(x.w + 1); }
{ interface N { v: number; kids: N[] } type J<T> = T extends (infer E)[] ? readonly J<E>[] : T extends object ? { readonly [K in keyof T]: J<T[K]> } : T; const f = (n: J<N>): number => n.v + n.kids.length; const n: N = { v: 1, kids: [{ v: 2, kids: [] }] }; console.log(f(n)); }
{ type Flat<T> = T extends (infer U)[] ? Flat<U> : T; const x: Flat<number[][]> = 3; const deep = <T,>(a: T[]): Flat<T>[] => a.flat(Infinity) as Flat<T>[]; console.log(x + 1, deep([[1, [2]], [3]] as (number | (number | number[])[])[])); }
{ type U<T> = T extends Promise<infer V> ? U<V> : T extends (...a: any[]) => infer R ? U<R> : T; const x: U<() => Promise<number>> = 1; const y: { a: U<Promise<string>>[] } = { a: ["q"] }; console.log(x + 1, y.a[0]!.length); }
{ type Json<T> = T extends { toJSON(): infer R } ? R : T extends (infer E)[] ? Json<E>[] : T extends object ? { [K in keyof T]: Json<T[K]> } : T; const back = <T,>(x: T): Json<T> => JSON.parse(JSON.stringify(x)) as Json<T>; const r = back({ at: new Date(0), xs: [{ n: 1 }] }); console.log(r.at.length, r.xs[0]!.n + 1); }
{ type RO<T> = T extends (infer U)[] ? readonly RO<U>[] : T extends object ? { readonly [K in keyof T]: RO<T[K]> } : T; type Tree = { v: number; kids: Tree[]; up?: Tree }; const t: Tree = { v: 1, kids: [{ v: 2, kids: [] }] }; const sum = (t: RO<Tree>): number => t.v + t.kids.reduce((a, k) => a + sum(k), 0); console.log(sum(t)); const frozen = <T,>(x: T) => x as RO<T>; console.log(frozen(t).kids[0]!.v, sum(frozen(t))); }
{ type Ser<T> = T extends Date ? string : T extends (infer U)[] ? Ser<U>[] : T extends object ? { [K in keyof T]: Ser<T[K]> } : T; interface C { at: Date; sub: C[] } const enc = (c: C): Ser<C> => JSON.parse(JSON.stringify(c)); const e = enc({ at: new Date(0), sub: [{ at: new Date(1), sub: [] }] }); console.log(e.at.length, e.sub.length, e); }
{ type J<T> = T extends (infer E)[] ? J<E>[] : T extends object ? { [K in keyof T]: J<T[K]> } : T; const f = (x: { a: string[] }): J<{ a: string[] }> => x; console.log(f({ a: ["p"] }).a[0]!.length); }
{ type R<T> = T extends (infer E)[] ? R<E>[] : T extends object ? { [K in keyof T]: R<T[K]> } : T; const f = (x: { a: string[] }): R<{ a: string[] }> => x; console.log(f({ a: ["p"] }).a[0]!.length); }
{ type R<T> = T extends (infer U)[] ? R<U>[] : T; const x: R<number[]> = [1]; console.log(x[0]! + 1); }
{ type J<T> = T extends (infer U)[] ? J<U>[] : T; const x: J<number[]> = [1]; console.log(x[0]! + 1); }
{ type R<T> = T extends (infer E)[] ? R<E>[] : T; const x: R<number[]> = [1]; console.log(x[0]! + 1); }
export {};
