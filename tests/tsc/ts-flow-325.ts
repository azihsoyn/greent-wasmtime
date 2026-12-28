// Tuples where arrays are read, `flat` of tuples, and arrays as tuples.
{ const f = (xs: readonly number[]) => xs.length; const p: [number, number] = [1, 2]; console.log(f(p), f([1, 2] as const)); }
{ const f = (xs: Iterable<string>) => [...xs].join(); const p = ((s: string) => [s, s] as const)("q"); console.log(f(p), [...p], p.map((x) => x + 1), p.includes("q")); }
{ const g = (s: string) => [s, s] as const; const lists: (readonly string[])[] = ["a", "b"].map(g); console.log(lists, lists.map((l) => l.length)); }
{ const g = (s: string) => [s, s + 1] as const; const all: string[] = []; all.push(...g("a")); console.log(all, Math.max(...((n: number) => [n, n + 1] as const)(3))); for (const x of g("z")) console.log(x); }
{ const h = new Map<string, readonly string[]>([["a", ["b"]]]); const add = (k: string, f: (k: string) => readonly string[]) => h.set(k, f(k)); add("q", (k) => [k, k] as const); console.log(h); }
{ const keep: (readonly string[])[] = []; const f = (xs: readonly string[]) => { keep.push(xs); return xs[1]; }; const p = ["a", "b"] as const; console.log(f(p), keep); }
{ class Q { total(xs: number[]) { let n = 0; for (const x of xs) n += x; return n; } } const p: [number, number] = [1, 2]; console.log(new Q().total(p)); const h = { sum: (xs: number[]) => xs.reduce((a, b) => a + b, 0) }; console.log(h.sum(p)); }
{ const rows = ["a", "b"].map((x) => [x, x + 1] as const); const w = (xs: readonly string[]) => xs.join("="); console.log(rows.map(w), rows.map((r) => w(r)), rows.flat()); }
{ const a: [string, number][] = [["a", 1], ["b", 2]]; console.log(a.flat()); }
{ const a: [string, string][] = [["a", "1"], ["b", "2"]]; console.log(a.flat().join()); }
{ const m = new Map([["a", 1], ["b", 2]]); console.log([...m].flat(), Object.entries({ x: "1" }).flat()); }
{ console.log([1, 2].flatMap((x): [number, string] => [x, "n" + x])); }
{ const deep: [string, [number, boolean][]][] = [["a", [[1, true]]], ["b", []]]; console.log(deep.flat(2), deep.flat(), deep.flat(Infinity)); }
{ const e: [number, number?][] = [[1], [2, 3]]; console.log(e.flat()); const x: (string | [string, number])[] = ["a", ["b", 2]]; console.log(x.flat()); }
{ const o = { a: 1, b: 2 }; console.log(Object.entries(o).flatMap(([k, v]) => [k, String(v)] as const).join("&"), Object.entries(o).flat().length); }
{ const pts: [number, number][] = [[1, 2], [3, 4]]; const all = new Float64Array(pts.flat()); console.log(all, Math.max(...pts.flat()), pts.flat().reduce((a, b) => a + b, 0)); }
{ const t: [number, string] = [1, "a"]; const u: unknown = t; console.log(Array.isArray(u), Array.isArray(t)); if (Array.isArray(u)) { for (const x of u) console.log(x); console.log(u.length, u[1], u.map((x) => typeof x)); } }
{ const vs: unknown[] = [[1, 2], [["a", 1] as [string, number]], 3]; const walk = (v: unknown): number => Array.isArray(v) ? v.reduce((n: number, x) => n + walk(x), 0) : 1; console.log(vs.map(walk)); }
{ const f = (xs: { i: number }[]) => xs.length; console.log(f([1].map((i) => ({ i, j: 1 })))); }
{ type P = { n: string; k?: number }; const f = (): P[] => ["a"].map((n) => ({ n, extra: true })); console.log(f()); }
{ type P = { n: string }; const get = async (): Promise<P[]> => ["a"].map((n) => ({ n, extra: true })); console.log(await get()); }
{ const vs: unknown[] = [1, "a", [2]]; const [a, b, c] = vs as [number, string, number[]]; console.log(a + 1, b.length, c[0]); const m = "k=v".split("=") as [string, string]; console.log(m[0], m[1]); }
{ const r = await Promise.all([1, "x"].map(async (x) => x)) as [number, string]; console.log(r[0] + 1, r[1].length); const o = [1, undefined].slice() as [number, number | undefined]; console.log(o[1] === undefined, o); }
export {};
