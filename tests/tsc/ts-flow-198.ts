// Collections of several types, functions called at once, and tuples spread into parameters.
{ const f = (xs: string[] | Set<string>) => { let n = 0; for (const x of xs) { if (x === "b") continue; n += x.length; } return [...xs, n]; }; console.log(f(["a", "bb"]), f(new Set(["b", "ccc"]))); }
{ const f = (xs: number[] | string | Map<string, number>) => { const out: unknown[] = []; for (const x of xs) { out.push(x); if (out.length > 2) break; } return out; }; console.log(f([1, 2, 3, 4]), f("ab"), f(new Map([["k", 1]]))); }
{ const f = (xs: Set<number> | number[]) => Math.max(...xs); console.log(f([1, 5]), f(new Set([7, 2]))); }
{ const f = (v: unknown) => v instanceof Set ? [...v] : v instanceof Map ? [...v.keys()] : []; console.log(f(new Set([1])), f(new Map([["a", 1]])), f(3)); }
{ type V<N extends number> = number[] & { length: N }; const v = [1, 2] as V<2>; console.log(v.length, v.map((x) => x + 1)); type Tagged = string[] & { __tag: "t" }; const t = ["a"] as Tagged; console.log(t); }
{ const f = (xs: Iterable<string> | string[]) => { const r: string[] = []; for (const x of xs) r.push(x.toUpperCase()); return r; }; console.log(f(["a"]), f(new Set(["b"]))); }
{ console.log(((h) => h + 1)(2)); }
{ class M { n: number; constructor(n: number) { this.n = n; } times(o: M) { return new M(this.n * o.n); } pow(n: number): M { return n === 0 ? new M(2) : ((h) => h.times(h))(this.pow(n - 1)); } sq() { return ((h) => h.times(h))(this); } } console.log(new M(2).pow(2).n, new M(3).sq().n); }
{ const f = (n: number): string => n === 0 ? "a" : ((h) => h + h)(f(n - 1)); console.log(f(2), ((a, b) => a.length + b)("xy", 3)); }
{ console.log(((xs, k: number) => xs.map((x) => { const g = (y: number) => y * k + x; return g(1); }))([1, 2], 10), ((o) => { o.a++; return o; })({ a: 1 })); }
{ const f = (a: string) => a + "!"; const b = ["x", "y"]; console.log(f(...(b.splice(0, 1) as [string])), b); }
{ const s = new Set<string>(); const b = ["x", "y"]; s.add(...(b.splice(0, 1) as [string])); console.log(s, b); }
{ let n = 0; const pair = (): [number, string] => [++n, "p"]; function g(a: number, b: string, c = 7) { return a + b + c; } console.log(g(...pair()), g(...pair(), 3), n); }
{ let n = 0; const pair = (): [number, string] => [++n, "p"]; class C { v: string; constructor(a: number, b: string) { this.v = a + b; } m(k: string, a: number, b: string) { return k + a + b + this.v; } } const c = new C(...pair()); console.log(c.v, c.m("k", ...pair()), n); }
{ const m = new Map<string, number>(); const e = (k: string): [string, number] => [k, k.length]; m.set(...e("abc")); console.log(m); const h = (k: string, ...r: number[]) => k + r.length; console.log(h(...e("z"))); }
{ interface N { next: { [c: string]: N | undefined }; end: boolean } const f = () => { let n: N = { next: {}, end: false }; const r = n; for (const c of "ab") n = n.next[c] ??= { next: {}, end: false }; n.end = true; return r; }; console.log(f()); }
{ const f = () => { interface N { next: { [c: string]: N | undefined }; end: boolean } let n: N = { next: {}, end: false }; const r = n; for (const c of "ab") n = n.next[c] ??= { next: {}, end: false }; n.end = true; return r; }; console.log(f()); }
{ const f = () => { interface A { a: number } interface B extends A { b: number } const g = (x: A) => Object.values(x); const b: B = { a: 1, b: 2 }; return [g(b), g({ a: 3 })]; }; console.log(f()); }
{ const f = () => { abstract class B { abstract size: number; bump() { this.size += 2; return this.size; } } class F extends B { size = 1; } class G extends B { #s = 5; get size() { return this.#s; } set size(n: number) { this.#s = n; } } return [new F().bump(), new G().bump()]; }; console.log(f()); }
{ type P = { a: string; b: number }; const f = () => { const set = <K extends keyof P>(p: P, k: K, v: P[K]): P => ({ ...p, [k]: v }); return set({ a: "x", b: 1 }, "b", 2); }; console.log(f()); }
