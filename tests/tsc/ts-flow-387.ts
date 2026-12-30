// The two functions of `then` give values of different types, and `||=`,
// `&&=` and `??=` of accessors store only what there is to store.
const f = (n: number): Promise<string> => (n ? Promise.resolve("a") : Promise.reject(new Error("b")));
await f(0).then((s) => s.length, (e) => String(e)).then((v) => console.log("then", v));
await f(1).then((s) => s.length, (e) => String(e)).then((v) => console.log("then", v));
await f(0).then((s) => s, () => undefined).then((v) => console.log("then", v));
await f(1).then(async (s) => s + 1, async () => 5).then((v) => console.log("then", v));
await f(1).then((s) => f(1), () => 5).then((v) => console.log("then", v));
await f(0).then((s) => f(1), () => f(1)).then((v) => console.log("then", v.length));
await f(0).then(null, () => 7).then((v) => console.log(v));
await f(1).then<number | string>((s) => 1, (e) => "x").then((v) => console.log(v));
await f(1).then<number, string>((s) => 1, (e) => "x").then((v) => console.log(v));
{
  class C { s = 0; v: number | undefined = 1; get f(): number | undefined { return this.v; } set f(x: number | undefined) { this.s++; this.v = x; } } const c = new C(); c.f ||= 5; console.log(c.s, c.f); c.f = 0; c.f ||= 5; console.log(c.s, c.f); c.f ??= 7; c.f = undefined; c.f ??= 7; console.log(c.s, c.f); c.f &&= 9; console.log(c.s, c.f, (c.f ||= 3), (c.f &&= 4), c.s);
}
{
  class P { #a?: number[]; n = 0; get #l(): number[] | undefined { return this.#a; } set #l(x) { this.n++; this.#a = x; } add(x: number) { (this.#l ??= []).push(x); return this; } get size() { return this.#a!.length; } } const p = new P().add(1).add(2).add(3); console.log(p.size, p.n);
}
export {};
