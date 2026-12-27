// Functions of `any` for records, and values of `unknown` that are lists and objects.
{ type F<T> = { run: (a: T) => void }; const p: F<{ x: number; y?: string }> = { run: ({ x, y }) => console.log(x, y) }; const m = new Map<string, F<any>>([["p", p]]); const r: Record<string, unknown> = { x: 3 }; m.get("p")!.run(r); }
{ type F<T> = { run: (a: T) => void }; const p: F<{ x: number; y?: string }> = { run: ({ x, y }) => console.log(x, y) }; const q: F<any> = p; const r: Record<string, string | number> = { x: 3, y: "k" }; q.run(r); q.run({ x: 1 }); q.run({ x: 1, y: "z", w: 2 }); }
{ type F<T> = { run: (a: T) => void }; const p: F<{ x: number; y?: string }> = { run: (a) => console.log(a.x, a.y) }; const q: F<any> = p; const r: Record<string, number> = { x: 3 }; q.run(r); }
{ const p = (a: { x: number; y?: string }) => console.log(a.x, a.y); const q: (a: any) => void = p; const r: Record<string, number> = { x: 3 }; q(r); }
{ const p = (a: { x: number; y?: string }) => console.log(a.x, a.y); const q: (a: any) => void = p; const r: Record<string, number> = { x: 3 }; q(r); console.log(r); }
{ const v: Record<string, unknown> = {}; v.a = []; (v.a as string[]).push("x"); (v.a as string[]).push("y"); console.log(v, (v.a as string[]).length); }
{ const v: Record<string, unknown> = {}; ((v.a ??= []) as string[]).push("x", "y"); ((v.a ??= []) as string[]).push("z"); console.log(v); }
{ const v = new Map<string, unknown>(); v.set("a", []); (v.get("a") as number[]).push(1); console.log(v); }
{ const v: Record<string, unknown> = {}; const xs = (v.a ??= []) as string[]; xs.push("q"); console.log(v, xs === v.a); }
{ const v: Record<string, unknown> = { a: {} }; (v.a as Record<string, number>).k = 1; console.log(v); }
{ const v: Record<string, unknown> = {}; v.a = ["p"]; (v.a as string[]).push("x"); console.log(v); v.n = [1, 2]; const n = v.n as number[]; n[0] = 7; n.push(3); console.log(v); }
{ const v: { list: unknown; map?: unknown } = { list: [] }; (v.list as number[]).push(4); v.map = {}; (v.map as Record<string, number>)["k"] = 3; console.log(v); }
{ class Bag { readonly #all: Record<string, unknown> = {}; add(k: string, x: string) { if (!(k in this.#all)) this.#all[k] = []; (this.#all[k] as string[]).push(x); return this; } get(k: string) { return this.#all[k] as string[]; } } console.log(new Bag().add("a", "1").add("a", "2").get("a")); }
{ const m = new Map<string, unknown>(); const add = (k: string, n: number) => { let xs = m.get(k) as number[] | undefined; if (!xs) m.set(k, (xs = [])); xs.push(n); }; add("a", 1); add("a", 2); console.log(m); }
{ const v: Record<string, unknown> = {}; v.a = []; console.log(Array.isArray(v.a), v.a, (v.a as string[]).length); v.a = [1]; console.log((v.a as number[])[0]); }
{ interface U { n: number; s?: string } const v: Record<string, unknown> = {}; v.u = { n: 1 }; (v.u as U).n = 2; (v.u as U).s = "q"; console.log(v); const u = v.u as U; u.n++; console.log(v, u === v.u); }
{ interface U { n: number } const v: Record<string, unknown> = {}; v.u = { n: "x" }; console.log(v); v.u = { n: 1, more: true }; console.log(v, (v.u as U).n); }
