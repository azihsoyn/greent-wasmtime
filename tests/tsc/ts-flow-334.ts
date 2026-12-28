// Functions that getters give, methods with constant names, promises of any value, and small programs.
{ const p = new Proxy({ a: 1, b: 2 }, { get(t, k) { return k in t ? t[k as "a"] : 0; } }); console.log(p.a, p.b); }
{ const log: string[] = []; const o = new Proxy<{ x: number }>({ x: 1 }, { set(t, k, v) { log.push(`${String(k)}=${v}`); (t as any)[k] = v; return true; } }); o.x = 5; console.log(o.x, log); }
{ type A = { t: "a"; v: number } | { t: "b"; w: string }; const mk = (k: string): A => k === "a" ? { t: "a", v: 1 } : { t: "b", w: "x" }; const xs = ["a", "b"].map(mk); console.log(xs.filter((x): x is Extract<A, { t: "a" }> => x.t === "a").map((x) => x.v)); }
class M1 { static #n = 0; static next() { return ++M1.#n; } static { M1.next(); } id = M1.next(); } console.log(new M1().id, new M1().id);
{ const f = function fact(n: number): number { return n <= 1 ? 1 : n * fact(n - 1); }; console.log(f(5), f.name, f.length); }
{ class Temp { #c = 0; get f() { return this.#c * 9 / 5 + 32; } set f(v) { this.#c = (v - 32) * 5 / 9; } static from(c: number) { const t = new Temp(); t.#c = c; return t; } toString() { return `${this.#c}C`; } [Symbol.toPrimitive](h: string) { return h === "number" ? this.#c : this.toString(); } } const t = Temp.from(100); console.log(t.f, `${t}`, +t); t.f = 32; console.log(String(t)); }
{ label: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j === 1) continue label; if (i === 2) break label; console.log(i, j); } } }
{ const { a, ...rest } = { a: 1, b: 2, c: { d: 3 } }; const { c: { d = 9 } = {} } = rest; console.log(a, rest, d); }
{ const e = new Error("a", { cause: new TypeError("b") }); console.log((e.cause as Error).message, e instanceof Error, Object.prototype.toString.call([]), Object.prototype.toString.call(null)); }
{ type Fn<A extends unknown[], R> = (...a: A) => R; const compose = <A extends unknown[], B, C>(f: Fn<A, B>, g: (b: B) => C): Fn<A, C> => (...a) => g(f(...a)); console.log(compose((a: number, b: number) => a + b, (n) => `=${n}`)(1, 2)); }
{ const d = new Date(Date.UTC(2024, 1, 29, 12)); d.setUTCFullYear(2025); console.log(d.toISOString(), d.getUTCDay(), JSON.stringify({ d })); }
{ console.log([3, 1, 2].toSorted((a, b) => b - a), [1, 2, 3].with(1, 9), [1, 2, 3, 4].findLast((x) => x % 2 === 1), Object.groupBy([1, 2, 3], (x) => x % 2 ? "odd" : "even"), structuredClone(new Map([[1, { a: [1] }]]))); }
{ const t: [string, string] = ["x", "y"]; const ys: string[] = [...t]; console.log(ys.length); }
{ const t: [string, string] = ["x", "y"]; const f = (a: readonly string[]) => a.join(); console.log(f(t)); }
{ const t: [number, string] = [1, "y"]; const f = (a: readonly (number | string)[]) => a.join(); console.log(f(t)); }
{ const t = ["x", "y"] as [string, string]; const f = (a: readonly string[]) => a.join(); console.log(f(t)); }
{ type P = { at: [number, number] }; const p: P = { at: [1, 2] }; const f = (a: number[]) => a.reduce((x, y) => x + y, 0); console.log(f(p.at)); }
{ const { c: { d = 9 } = {} } = { c: { d: 3 } } as { c?: { d?: number } }; console.log(d); }
{ const f = ({ c: { d } = { d: 1 } }: { c?: { d: number } }) => d; console.log(f({}), f({ c: { d: 4 } })); }
{ const o = { a: 1, ["a" + "b"]() { return 3; } }; console.log((o as any).ab()); }
{ const k = "go"; const o = { [k]() { return 3; }, x: 1 }; console.log(o.go(), o.x); }
{ const o = { get add() { return (a: number, b: number) => a + b; } }; console.log(o.add(1, 2)); }
{ interface Api { add(a: number, b: number): number } const p: Api = { get add() { return (a: number, b: number) => a + b; } }; console.log(p.add(1, 2)); }
{ type Api = { add: (a: number, b: number) => number }; const p: Api = { get add() { return (a: number, b: number) => a + b; } }; console.log(p.add(1, 2)); }
{ type Api = { add: (a: number, b: number) => number }; const p: Api = { get add() { return (a: number, b: number) => a + b; } }; const f = p.add; console.log(f(1, 2)); }
{ class C { get add() { return (a: number, b: number) => a + b; } } console.log(new C().add(1, 2)); }
{ const k = "go"; const o = { [k]: 3, x: "a" }; console.log(o.go + 1, o.x); }
{ const k = "go"; const o = { [k]: () => 3, x: 1 }; console.log(o.go(), o.x); }
{ const k = "go"; const o = { [k]() { return this.x; }, x: 1 }; console.log(o.go(), o.x); }
{ const g: any = async (...a: unknown[]) => { return a.length > 1 ? 1 : "n"; }; const f = g as () => Promise<string>; console.log(await f()); }
{ const g: any = async (...a: unknown[]) => { return a.length > 1 ? 1 : "n"; }; const f = g as (a: number, b: number) => Promise<number>; console.log(await f(1, 2)); }
{ const g: any = async () => "n"; const f = g as () => Promise<string>; console.log(await f()); }
{ const mk = (b: boolean): any => async (...a: unknown[]) => b ? 1 : "n"; const f = mk(true) as () => Promise<number>; console.log(await f()); }
{ const p: any = Promise.resolve(Math.random() < 2 ? 1 : "n"); const q = p as Promise<number>; console.log(await q); }
{ const p = Promise.resolve(Math.random() < 2 ? 1 : "n"); const q = p as Promise<number>; console.log(await q); }
{ const p: any = Promise.reject(new Error("no")); const q = p as Promise<number>; try { await q; } catch (e) { console.log((e as Error).message); } }
{ const load = (n: number): Promise<unknown> => new Promise((r) => setTimeout(() => r({ id: n }), 1)); const q = load(3) as Promise<{ id: number }>; q.then((v) => console.log(v.id + 1)); console.log("first"); }
{ type H = { set?: (k: string) => boolean }; const h: H = { set() { throw new Error("x"); } }; try { h.set!("a"); } catch (e) { console.log((e as Error).message); } }
{ type H = { set: (k: string) => boolean }; const h: H = { set() { throw new Error("x"); } }; try { h.set("a"); } catch (e) { console.log((e as Error).message); } }
{ interface H { set?(k: string): boolean } const h: H = { set() { throw new Error("x"); } }; try { h.set!("a"); } catch (e) { console.log((e as Error).message); } }
{ interface H<T> { set?(t: T, k: string): boolean } const go = <T extends object>(t: T, h: H<T>) => { try { return h.set!(t, "a"); } catch (e) { return (e as Error).message; } }; console.log(go({ x: 1 }, { set() { throw new Error("x"); } })); }
{ const f: (n: number) => boolean = () => { throw new Error("x"); }; try { f(1); } catch (e) { console.log((e as Error).message); } }
{ interface H { set?(k: string): boolean } const go = (h: H) => { try { return h.set!("a"); } catch (e) { return (e as Error).message; } }; console.log(go({ set: () => { throw new Error("x"); } })); }
{ const f: (n: number) => boolean = function () { throw new Error("x"); }; try { f(1); } catch (e) { console.log((e as Error).message); } }
{ type H = { set: (k: string) => boolean }; const h: H = { set: function () { throw new Error("x"); } }; try { h.set("a"); } catch (e) { console.log((e as Error).message); } }
{ type H = { set: (k: string) => boolean }; const h: H = { set(k) { throw new Error(k); } }; try { h.set("a"); } catch (e) { console.log((e as Error).message); } }
{ const { a, ...rest } = { a: 1, b: 2, c: { d: 3 } }; const { c: { d = 9 } = {} } = rest; console.log(d); }
{ const { c: { d = 9 } = {} } = { c: { d: 3 } }; console.log(d); }
{ const f = ({ o: { x = 1, y = 2 } = {} }: { o?: { x?: number; y?: number } } = {}) => x + y; console.log(f(), f({ o: { x: 5 } })); }
{ class Stack<T> { #xs: T[] = []; push(...x: T[]) { this.#xs.push(...x); return this; } *[Symbol.iterator]() { yield* this.#xs; } get size() { return this.#xs.length; } static of<U>(...x: U[]) { return new Stack<U>().push(...x); } } console.log([...Stack.of(1, 2)], Stack.of("a").size); }
{ class E1 extends Map<string, number> { inc(k: string) { this.set(k, (this.get(k) ?? 0) + 1); return this; } } const m = new E1(); m.inc("a").inc("a"); console.log(m.get("a"), m.size, m); }
{ class S1 extends Set<string> { addAll(xs: string[]) { for (const x of xs) this.add(x); return this; } } console.log(new S1().addAll(["a", "a", "b"]).size); }
export {};
