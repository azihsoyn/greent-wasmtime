// Global functions as values, object types in both sides of `&`, and pairs with `as const`.
{ const f = encodeURIComponent; console.log(f("a b"), ["%20", "a"].map(decodeURIComponent)); }
{ const codecs: Record<string, (s: string) => string> = { url: encodeURIComponent, b64: btoa, up: (s) => s.toUpperCase() }; for (const k in codecs) console.log(k, codecs[k]!("a b")); }
{ const casts = { n: Number, s: String, b: Boolean, f: parseFloat }; console.log(casts.n("3") + 1, casts.s(4), casts.b(""), casts.f("1.5x")); }
{ const f = Number; console.log(f("4") + 1, [f, parseInt].length); }
{ const conv = (x: string, f: (s: string) => unknown = String) => f(x); console.log(conv("1"), conv("2", Number), conv("[1]", JSON.parse), conv("x", (s) => s.length)); }
{ const by: { [k: string]: (s: string) => string | number | boolean } = { int: parseInt, float: parseFloat, bool: Boolean, str: String }; console.log(by["int"]!("42px"), by["bool"]!("")); }
{ const m = new Map<string, (s: string) => number>([["n", Number], ["l", (s) => s.length]]); console.log(m.get("n")!("7") + m.get("l")!("abc")); }
{ type A = { a: number; n: { x: number; y: number } }; type B = { b: number; n: { y: number; z: string } }; const v: A & B = { a: 1, b: 2, n: { x: 1, y: 2, z: "q" } }; const show = (a: A) => a.n.x; console.log(v, v.n.x + v.n.y, v.n.z, show(v)); }
{ type Base = { opts: { a?: number } }; type Ext = Base & { opts: { b: string } }; const f = (e: Ext) => `${e.opts.a ?? "-"}${e.opts.b}`; console.log(f({ opts: { b: "x" } }), f({ opts: { a: 1, b: "y" } })); }
{ interface T1 { meta: { id: number } } interface T2 { meta: { tag: string }; k: number } const j = (a: T1, b: T2): T1 & T2 => ({ ...a, ...b, meta: { ...a.meta, ...b.meta } }); console.log(j({ meta: { id: 1 } }, { meta: { tag: "t" }, k: 2 })); }
{ const tee = <T,>(f: (x: T) => void) => (x: T): T => { f(x); return x; }; console.log([1, 2].map(tee(console.log)).length, [[3, 1], [2]].map((x) => Math.max(...x)), ["a", "b"].map((x) => [x].concat("z"))); }
{ const xs = ["ab", "c"].map((w) => [w[0]!, w] as const); const ys: (readonly [string, string])[] = xs; console.log(new Map(xs), ys.length); }
{ const f = (g: (l: string) => (readonly [string, string])[]) => new Map(g("a b")); console.log(f((l) => l.split(" ").map((w) => [w, w + "!"] as const))); }
{ const f = (g: (l: string) => Iterable<readonly [string, string]>) => new Map(g("a b")); console.log(f((l) => l.split(" ").map((w) => [w, w + "!"] as const))); }
{ const f = <K extends string, V>(g: (l: string) => Iterable<readonly [K, V]>) => new Map(g("a b")); console.log(f((l) => l.split(" ").map((w) => [w, w + "!"] as const))); }
{ const f = async <K extends string, V>(g: (l: string) => Iterable<readonly [K, V]>, r: (a: V, b: V) => V) => { const m = new Map<K, V>(); for (const [k, v] of g("a b a")) { const o = m.get(k); m.set(k, o === undefined ? v : r(o, v)); } return m; }; console.log(await f((l) => l.split(" ").map((w) => [w, w + "!"] as const), (a: string, b: string) => a + b)); }
{ const f = async <I, K extends string, V>(xs: I[], g: (l: I) => Iterable<readonly [K, V]>, r: (a: V, b: V) => V) => { const m = new Map<K, V>(); for (const x of xs) for (const [k, v] of g(x)) { const o = m.get(k); m.set(k, o === undefined ? v : r(o, v)); } return m; }; console.log(await f(["a b a"], (l) => l.split(" ").map((w) => [w, w.length] as const), (a, b) => a + b)); }
{ console.log(["a", "b"].flatMap((x) => [x, x + "!"] as const)); }
{ const f = (n: number) => { if (n > 1) return ["big", "n"] as const; return ["small", "m"] as const; }; const [a, b] = f(2); console.log(a, b, f(0), f(1).length, f(1).join("-")); }
{ type A = { next?: A; a: number }; type B = { next?: B; b: string }; const f = (x: A & B) => x.a + x.b; console.log(f({ a: 1, b: "x" })); }
{ type A = { o?: { a: number } }; type B = { o?: { b: string } }; const v: A & B = { o: { a: 1, b: "z" } }; const w: A & B = {}; console.log(v.o?.a, v.o?.b, w.o?.a); }
{ type P = { css: { color: string; size?: number } } & { css: { size: number } } & { css: { bold?: boolean } }; const p: P = { css: { color: "red", size: 2 } }; p.css.bold = true; console.log(p, p.css.size + 1); }
{ const apply = <T, U>(x: T, f: (x: T) => U) => f(x); console.log(apply("7", Number) + 1, apply("a b", encodeURIComponent), apply("12", parseInt), apply(0, isNaN)); }
{ const pipe = (...fs: ((s: string) => string)[]) => (s: string) => fs.reduce((x, f) => f(x), s); console.log(pipe(encodeURIComponent, btoa, (s) => s + "!", atob.name ? String : String)("é a")); }
{ class C { parse = Number; enc: (s: string) => string = encodeURI; run(s: string) { return this.parse(s) + this.enc("a b"); } } console.log(new C().run("3")); }
{ const pick = Math.random() > 2 ? parseFloat : parseInt; console.log(pick("3.7")); let g: ((s: string) => number) | null = null; g = parseFloat; console.log(g("3.7")); }
{ const Number2 = (s: string) => s.length; { const parseInt = (s: string) => s + "?"; console.log(["1"].map(parseInt), [parseInt][0]!("2"), Number2("abc")); } }
{ const es = Object.entries({ a: 1, b: 2 }).map(([k, v]) => [v, k] as const); console.log(es, new Map(es).get(2), Object.fromEntries(es.map(([v, k]) => [k, v] as const))); }
{ const r = [3, 1, 2].map((x, i) => [x, i] as const).sort(([a], [b]) => a - b).map(([, i]) => i); console.log(r); const t: readonly string[] = ((s: string) => [s, s] as const)("q"); console.log(t.length); }
{ const a: unknown[] = Array.from({ length: 2 }, (_, i) => ({ i })); console.log(a); const b: (number | string)[] = Array.from([1, 2]); b.push("x"); console.log(b); const c: { i: number }[] = Array.from({ length: 2 }, (_, i) => ({ i, j: 1 })); console.log(c); }
{ const f = (xs: unknown[]) => { xs.push(1); return xs.length; }; console.log(f(Array.from("ab")), f(Array.of(1, 2))); let u: unknown[] = []; u = Array.from("xy", (c) => c + c); console.log(u); const r = (): unknown[] => Array.from("q"); console.log(r()); }
export {};
