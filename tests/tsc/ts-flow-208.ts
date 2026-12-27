// Literals and spreads where an `object` or an `any` is expected.
{ const f = (d?: object) => JSON.stringify(d); console.log(f({ a: "x" })); }
{ const f = (d?: object) => JSON.stringify(d); console.log(f({ fields: { text: "is" } })); }
{ const f = (d: object) => JSON.stringify(d); console.log(f({ allow: ["b", "a"].sort(), n: 1 }), f([1, 2]), f({ x: { y: 1, z: [true] } })); }
{ class E2 extends Error { readonly details?: object; constructor(m: string, details?: object) { super(m); if (details) this.details = details; } } const e = new E2("m", { fields: { text: "is" } }); console.log(JSON.stringify({ error: e.message, ...e.details })); }
{ const f = (d: object) => ({ a: 1, ...d }); console.log(f({ b: { c: 2 } }), f({})); }
{ const f = (d?: object) => JSON.stringify({ a: 1, ...d }); console.log(f(), f([1]), f({ q: null })); }
{ type R = (...a: (number | string)[]) => string; const f: R = (a, b = "d", c?) => [a, b, c === undefined].join(); console.log(f(1), f(1, 2, 3)); const g: (...n: number[]) => number = (a, b = 10) => a + b; console.log(g(1), g(1, 2)); }
{ const F: { [n: string]: (...a: number[]) => number } = { J: (sep, ...a) => a.length + sep, K(x, ...r) { return x * r.length; } }; console.log(F.J(1, 2, 3), F.J(5), F.K(2, 3)); }
{ type V = number | string; const flat = (v: (V | V[])[]): V[] => v.flat(); const F: { [n: string]: (...a: (V | V[])[]) => V } = { JOIN: (sep, ...a) => flat(a).join(String(sep)) }; console.log(F.JOIN("-", 1, [2, "x"])); }
{ const p: any = { id: "7" }; const f = (r: Record<string, string>) => r.id + "!"; console.log(f(p)); const g = (o: { id: string }) => o.id; console.log(g(p)); }
{ const xs: any = [1, 2]; const f = (r: number[]) => r.reduce((a, b) => a + b, 0); console.log(f(xs)); const h = () => { const q: any = [["a", 1]]; const m: [string, number][] = q; return m[0][1] + 1; }; console.log(h()); }
{ const f = (d?: object) => { const r = { a: 1, ...d }; return JSON.stringify(r); }; console.log(f(), f({ q: null })); }
{ const f = (d?: object): string => JSON.stringify({ a: 1, ...d }); console.log(f(), f({ q: 1 })); }
{ const f = (d?: object) => { const g = (x: unknown) => typeof x; return g({ a: 1, ...d }); }; console.log(f()); }
