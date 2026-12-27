{ interface P { [k: string]: unknown; kids?: string[] } const p: P = { a: 1, kids: ["x"] }; p.b = 2; console.log(p.kids?.length, Object.keys(p), p); }
{ type P = { [k: string]: string | number | undefined; n: number }; const p: P = { a: "1", n: 1 }; console.log(p.n + 1, p["a"], Object.entries(p)); p.n = 5; p.n += 2; console.log(p.n * 2); }
{ type P = Record<string, unknown> & { kids?: string[] }; const p: P = { a: 1, kids: ["x"] }; console.log(p.kids?.length); const q: Record<string, unknown> = p; q.z = 1; console.log(p, q === p); }
{ type P = Record<string, string | number>; type Q = P & { key?: string }; const f = (q: Q | null) => { const { key, ...rest } = q ?? {}; return [key, rest]; }; console.log(f({ key: "a", b: 1 }), f(null), f({ c: "x" })); }
{ interface B { id: string } interface P extends B { [k: string]: unknown; run(x: number): number } const p: P = { id: "i", run: (x) => x * 2, z: [1] }; console.log(p.id.toUpperCase(), p.run(4), p.z, "id" in p); }
{ type P = Record<string, number> & { total: number }; const p = { a: 1, b: 2, total: 0 } as P; for (const k of Object.keys(p)) if (k !== "total") p.total += p[k]; console.log(p.total, p); }
{ type P = Record<string, unknown> & { kids?: string[] }; const g = (a: { x: number }) => { const { x, ...rest } = { ...a, y: 1 } as P; return [x, rest, rest.kids]; }; console.log(g({ x: 1 })); }
