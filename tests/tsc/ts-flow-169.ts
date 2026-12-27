// `T | false`, `[T, ...T[]]` and records that may be missing in a spread.
{ type NE<T> = [T, ...T[]]; const first = <T,>(xs: NE<T>): T => xs[0]; console.log(first([1, 2]), first(["a"])); const xs: NE<number> = [1, 2, 3]; const [a, ...r] = xs; console.log(a, r, xs.length, xs); }
{ const f = (...xs: [number, number, ...number[]]) => xs.reduce((a, b) => a + b); console.log(f(1, 2), f(1, 2, 3)); }
{ type P = { n: string }; type O = P | false | null | undefined | O[]; const flat = (ps: O[]): P[] => ps.flatMap((p) => (Array.isArray(p) ? flat(p) : p ? [p] : [])); console.log(flat([{ n: "a" }, [false, { n: "b" }], null])); }
{ type P = { n: string } & Partial<{ f: (x: number) => void }>; type O = P | false | null | O[]; const flat = (ps: O[]): P[] => ps.flatMap((p) => (Array.isArray(p) ? flat(p) : p ? [p] : [])); console.log(flat([{ n: "a" }, [false, { n: "b" }], null]).length); }
{ type P = { n: string }; const g = (p: P | false): P[] => (p ? [p] : []); console.log(g(false), g({ n: "a" })); }
{ type P = { n: string }; const ps: (P | false)[] = [false, { n: "a" }]; const q = ps.flatMap((p) => (p ? [p] : [])); console.log(q[0].n); const r: P[] = ps.flatMap((p) => p || []); console.log(r); }
{ type P = { n: string }; const f = (p: P | false) => { if (p === false) return "no"; return p.n; }; const g = (p: P | false) => { if (p !== false) return p.n; return "no"; }; console.log(f(false), f({ n: "a" }), g({ n: "b" }), g(false)); }
{ type P = { n: string }; const f = (p: P | false) => (p ? p.n : "no"); const g = (p: P | boolean) => (p ? (p === true ? "yes" : p.n) : "no"); console.log(f(false), g(true), g({ n: "a" }), g(false)); }
{ const find = (xs: number[], n: number): number | false => { const i = xs.indexOf(n); return i < 0 ? false : i; }; const i = find([1, 2], 2); if (i !== false) console.log(i + 1); const j = find([1], 3); console.log(j === false ? "none" : j * 2); }
{ type C = { d: Record<string, string>; n: number }; const merge = (a: C, b: Partial<C>): C => ({ ...a, ...b, d: { ...a.d, ...b.d } }); console.log(merge({ d: { a: "1" }, n: 1 }, { d: { b: "2" } }), merge({ d: { a: "1" }, n: 1 }, { n: 2 })); }
{ const f = (a?: Record<string, number>, b?: Record<string, number> | null) => ({ ...a, z: 0, ...b }); console.log(f(), f({ a: 1 }), f({ a: 1 }, { z: 2 }), f(undefined, null)); }
