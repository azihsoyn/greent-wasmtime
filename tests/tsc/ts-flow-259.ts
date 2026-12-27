// `"value" in p`, also where `value` can be `undefined`, and containers whose functions use the container.
{
  class Token<T> { declare readonly _: T; readonly name: string; constructor(name: string) { this.name = name; } } type Provider<T> = { value: T } | { make: (c: Container) => T; once?: boolean }; class Container { m = new Map<Token<unknown>, Provider<unknown>>(); bind<T>(t: Token<T>, p: Provider<T>): this { this.m.set(t, p); return this; } get<T>(t: Token<T>): T { const p = this.m.get(t) as Provider<T> | undefined; if (!p) throw new Error("no"); if ("value" in p) return p.value; return p.make(this); } } interface Lo { log(s: string): void; lines: string[] } const L = new Token<Lo>("l"), D = new Token<{ query(q: string): number }>("d"), A = new Token<number>("a"), U = new Token<string>("u"); const c = new Container().bind(U, { value: "x" }).bind(L, { once: true, make: () => { const lines: string[] = []; return { lines, log: s => { lines.push(s); } }; } }).bind(D, { make: c => ({ query: q => q.length + c.get(U).length }) }).bind(A, { make: c => 1 }); console.log(c.get(D).query("a"), c.get(A)); for (const f of [() => c.get(A), () => c.get(new Token<number>("z"))]) try { f(); } catch (e) { console.log((e as Error).message); }
}
{
  class Token<T> { declare readonly _: T; readonly name: string; constructor(name: string) { this.name = name; } } type Provider<T> = { value: T } | { make: (c: Container) => T; once?: boolean }; class Container { m = new Map<Token<unknown>, Provider<unknown>>(); bind<T>(t: Token<T>, p: Provider<T>): this { this.m.set(t, p); return this; } get<T>(t: Token<T>): T { const p = this.m.get(t) as Provider<T> | undefined; if (!p) throw new Error("no"); if ("value" in p) return p.value; return p.make(this); } } const A = new Token<number>("a"), B = new Token<number>("b"); const c = new Container().bind(A, { make: () => c.get(B) + 1 }).bind(B, { make: () => 4 }); console.log(c.get(A));
}
{
  class Token<T> { declare readonly _: T; readonly name: string; constructor(name: string) { this.name = name; } } type Provider<T> = { value: T } | { make: (c: Container) => T; once?: boolean }; class Container { m = new Map<Token<unknown>, Provider<unknown>>(); bind<T>(t: Token<T>, p: Provider<T>): this { this.m.set(t, p); return this; } get<T>(t: Token<T>): T { const p = this.m.get(t) as Provider<T> | undefined; if (!p) throw new Error("no"); if ("value" in p) return p.value; return p.make(this); } } const A = new Token<number>("a"), B = new Token<number>("b"); let c; c = new Container().bind(A, { make: () => 3 }).bind(B, { make: () => 4 }); console.log(c.get(A));
}
{
  type P = { value: unknown } | { make: () => unknown; once?: boolean }; function get(p: P): unknown { if ("value" in p) return p.value; return p.make(); } const c = get({ make: () => 3 }); console.log(c);
}
{
  type P = { value: unknown } | { make: () => unknown }; function get(p: P): unknown { if ("value" in p) return p.value; return p.make(); } const c = get({ make: () => 3 }); console.log(c);
}
{
  type P = { value: string | undefined; a?: number } | { make: () => unknown }; function get(p: P): unknown { if ("a" in p) return p.a; return "no a"; } const j = JSON.parse('{"value":"q"}') as P; console.log(get(j), get({ value: "x", a: 1 }), get({ value: "y" }), get({ make: () => 1 }));
}
{
  interface A { v: number | undefined } interface B { w: string } const f = (x: A | B) => "v" in x ? `v${x.v}` : x.w; console.log(f({ v: undefined }), f({ w: "q" }), f(JSON.parse('{"w":"z"}') as B));
}
export {};
