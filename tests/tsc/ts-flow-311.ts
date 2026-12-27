// Fields without types, `this` in static members, values that are nothing, and text of objects without a type.
{ class S { readonly #a; constructor(a: number) { this.#a = a; } get() { return this.#a; } } console.log(new S(1).get()); }
{ class S { readonly #a; readonly #m; constructor(a: number, m: Map<string, number>) { this.#a = a; this.#m = m; } get() { return this.#a + this.#m.size; } } console.log(new S(1, new Map()).get()); }
{ interface P { go(n: number): Promise<number> } class S { readonly #p; constructor(p: P) { this.#p = p; } run() { return this.#p.go(2); } } console.log(await new S({ go: async (n) => n + 1 }).run()); }
{ const r = [[1, 2], [3, 4]] as [number, number][]; console.log(Object.fromEntries(r)); const o: Record<string, number> = Object.fromEntries(r); console.log(o["1"]); }
{ const r = await Promise.all([10, 20].map(async (n) => [n, n + 1] as const)); console.log(Object.fromEntries(r), new Map(r)); }
{ const m = new Map([[1, "a"], [2, "b"]]); console.log(Object.fromEntries(m), Object.fromEntries([...m].map(([k, v]) => [k, v + k]))); }
{ const b: unknown = Buffer.from("abc"); console.log(String(b), `${b}`, "" + (b as any)); }
{ const b = Buffer.from("abc"); console.log(String(b), `${b}`, "" + b); }
{ class P { x = 1; toString() { return "P" + this.x; } } const a: any = new P(); const u: unknown = a; console.log(String(a), `${a}`, a + "!", String(u), [a, u].join()); }
{ const a: any = new Uint8Array([1, 2]); console.log(String(a), `${a}`, a + "!"); const d: any = new Map(); console.log(String(d), `${new Set()}`, String([1, [2, 3]] as any), String(null as any)); }
{ class D extends Error { constructor(m: string) { super(m); } } D.prototype.name = "D"; const d = new D("x"); console.log(d.name, String(d)); }
class D1 extends Error { static { this.prototype.name = "Declined"; } readonly retry: boolean; constructor(m: string, retry: boolean) { super(m); this.retry = retry; } } const d1 = new D1("x", true); console.log(d1.name, String(d1), d1.retry);
class R2 { static all: string[] = []; static add(n: string) { this.all.push(n); return this; } static { this.add("a").add("b"); } } console.log(R2.all, R2.add("c") === R2);
class R3 { static readonly made = new Map<string, R3>(); static { for (const n of ["a", "b"]) { const r = new this(n); this.made.set(n, r); } } readonly n: string; constructor(n: string) { this.n = n; } } console.log([...R3.made.keys()], R3.made.get("b")?.n);
{ class T { r = 10; toString(radix = this.r, up?: boolean) { const s = (255).toString(radix); return up ? s.toUpperCase() : s; } } const u: unknown = new T(); console.log(`${u}`, String(u), [u, new T()].join("-"), new T().toString(16, true)); }
class R4 { static n = 0; static bump() { this.n++; return this; } } console.log(R4.bump().bump() === R4, R4.n);
class R5 { static n = 0; static make() { const f = () => new this(1); return f(); } readonly k: number; constructor(k: number) { this.k = k; } } console.log(R5.make().k);
class R6 { static n = 0; static add(k = 1): typeof R6 { this.n += k; return this; } static z = 3; } R6.add().add(5).add(); console.log(R6.n, R6.add().z);
class B7 { static n = 0; static make() { return new this(); } who() { return "B"; } } class K7 extends B7 { who() { return "K"; } } console.log(B7.make().who(), K7.make().who());
{ class D extends Error {} D.prototype.name = "Dee"; try { throw new D("x"); } catch (e) { console.log(String(e), (e as Error).name, e instanceof D); } }
{ class R { x = 1; } const C = R; console.log(C === R, new C().x); }
{ class R { x = 1; static add() { return R; } } console.log(R.add() === R, new (R.add())().x); }
class R8 { static n = 0; static add() { R8.n++; return R8; } static z = 3; } R8.add().add(); console.log(R8.n, R8.add().z);
class R9 { static n = 0; static add(): typeof R9 { R9.n++; return R9; } static z = 3; } R9.add().add(); console.log(R9.n, R9.add().z);
{ [1, 0].forEach((v, i) => v && console.log(i)); }
{ const f = (i: number) => { console.log(i); }; [1, 0].forEach((v, i) => v && f(i)); }
{ const f = (i: number) => { console.log(i); }; Uint8Array.from([1, 0]).forEach((v, i) => v && f(i)); }
{ const f = (i: number) => { console.log(i); }; [1, 0].forEach((v, i) => (v ? f(i) : undefined)); [1, 0].forEach((v, i) => v ? f(i) : 0); new Map([[1, 2]]).forEach((v, k) => v === 2 && f(k)); }
{ const f = (i: number) => { console.log(i); }; const g = (x: number) => x > 1 && f(x); g(1); g(2); console.log(g(1), g(3)); }
{ const f = (i: number): void => { console.log(i); }; const g = (x?: number) => { x === undefined || f(x); x && f(x); return x ?? f(9); }; console.log(g(), g(2)); }
class R10 { static all: string[] = []; static add(n: string) { this.all.push(n); return this; } } R10.add("a"); console.log(R10.add("c") === R10);
class R11 { static all: string[] = []; static add(n: string) { this.all.push(n); return this; } static { this.add("a"); } } console.log(R11.all);
class R12 { static all: string[] = []; static add(n: string) { this.all.push(n); return R12; } static { R12.add("a"); } } console.log(R12.all);
class R13 { static all: string[] = []; static add(n: string) { this.all.push(n); return this; } static { this.add("a").add("b"); } } console.log(R13.all);
class R14 { static all: string[] = []; static add(n: string) { this.all.push(n); return this; } } console.log(R14.all, R14.add("c") === R14);
class R15 { static all: unknown[] = []; static { this.all.push(this); } } console.log(R15.all[0] === R15, R15.all.length);
export {};
