// Interfaces that extend records and iterables, and the values and entries of objects with optional fields.
{ type T = { tag: "a"; id: number } | { tag: "b"; name: string }; const f = (): T => ({ tag: "a", id: 3 }); console.log((f() as { id: number }).id); }
{ interface C<T> extends Iterable<T> { size: number } class A implements C<number> { size = 2; *[Symbol.iterator]() { yield 1; yield 2; } } const c: C<number> = new A(); for (const x of c) console.log(x); console.log(c.size); }
{ interface C<T> extends Iterable<T> { size: number } const s: C<number> = new Set([1, 2]); console.log([...s], s.size); }
{ type Row = Record<string, string | number>; interface U extends Row { id: number; name: string } const u: U = { id: 1, name: "a" }; console.log(u.id + 1, u.name.length, u["name"], u); }
{ type Row = Record<string, string | number>; interface U extends Row { id: number } const u: U = { id: 1, x: "a" }; const k: string = "x"; console.log(u[k], Object.keys(u), u); }
{ type Row = Record<string, string | number>; interface U extends Row { id: number } const f = <R extends Row>(r: R, k: keyof R) => r[k]; const u: U = { id: 1 }; console.log(f(u, "id")); }
{ interface U { [k: string]: string | number; id: number } const u: U = { id: 1, z: "q" }; console.log(u.id + 1, u.z, u); }
{ interface C<T> { [Symbol.iterator](): Iterator<T>; add(x: T): this } abstract class B<T> implements C<T> { abstract add(x: T): this; abstract [Symbol.iterator](): Iterator<T>; all(xs: Iterable<T>) { for (const x of xs) this.add(x); return [...this]; } } class A<T> extends B<T> { a: T[] = []; add(x: T) { this.a.push(x); return this; } *[Symbol.iterator]() { yield* this.a; } } console.log(new A<number>().all([1, 2])); const c: C<number> = new A<number>(); console.log([...c.add(3).add(4)]); }
{ interface Chain { n: number; inc(): this } interface Named extends Chain { name: string } const mk = (): Named => ({ n: 0, name: "c", inc() { this.n++; return this; } }); console.log(mk().inc().inc().name, mk().inc().n); }
{ type S = { k: "c"; r: number } | { k: "s"; w: number } | { k: "r"; w: number; h: number }; const xs: S[] = [{ k: "c", r: 1 }, { k: "s", w: 2 }, { k: "r", w: 3, h: 4 }]; console.log((xs[1] as { w: number }).w + (xs[2] as { w: number }).w); (xs[2] as { w: number }).w = 9; console.log(xs[2]); }
{ const f = (c: { a?: number; b?: string }) => Object.entries(c); console.log(f({ a: 1 }), f({ b: "q", a: 2 }), f({})); }
{ const f = (c: { a?: number | string; b?: string }) => Object.values(c); console.log(f({ a: 1 }), f({ b: "x" })); }
{ const f = (c: { a?: number | string; b?: string }) => (Object.entries(c) as [string, any][]).map(([k, w]) => k + w); console.log(f({ a: 1 })); }
{ const f = (c: { a?: number }) => { let s = 0; for (const v of Object.values(c)) s += v; return s; }; console.log(f({ a: 1 }), f({})); }
{ class P { x = 1; y?: string; } const f = (c: P) => Object.values(c); const p = new P(); console.log(f(p)); p.y = "q"; console.log(f(p), Object.entries(p)); }
{ const f = (c: { a?: number }) => { const r: string[] = []; for (const [k, v] of Object.entries(c)) r.push(`${k}=${v}`); return r; }; console.log(f({ a: 1 }), f({})); }
{ interface Opts { host?: string; port?: number; tags?: string[] } const show = (o: Opts) => Object.entries(o).map(([k, v]) => `${k}:${Array.isArray(v) ? v.join("|") : v}`).join(); console.log(show({ port: 1, tags: ["a", "b"] }), show({ host: "h" })); }
{ interface A { a: number } interface B extends A { b: number } const f = (x: A) => Object.values(x); const b: B = { a: 1, b: 2 }; console.log(f(b), f({ a: 3 })); }
{ type T = { p?: { q: number }; r?: { q: number } }; const t: T = { p: { q: 1 } }; for (const v of Object.values(t)) v.q++; console.log(t, Object.values(t).reduce((n, v) => n + v.q, 0)); }
{ const o: { a: number | undefined; b: number } = { a: undefined, b: 2 }; console.log(Object.values(o), Object.entries(o).length); }
