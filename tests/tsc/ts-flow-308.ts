// Types that refer to themselves through an intersection, loops that change a variable, and names from paths.
{
  type E = { pos: number } & { l?: E; n: number };
  const e: E = { pos: 1, l: { pos: 2, n: 3 }, n: 4 }; console.log(e.l?.pos, e);
}
{
  type B = { pos: number };
  type E = B & ({ t: "a"; l: E; r: E } | { t: "b"; n: number });
  const sum = (e: E): number => e.t === "a" ? sum(e.l) + sum(e.r) + e.pos : e.n;
  const b = (n: number): E => ({ t: "b", n, pos: 0 }); console.log(sum({ t: "a", l: b(1), r: b(2), pos: 10 }));
}
{
  interface B { pos: number } type A = { t: "a"; l: E; r: E };
  type C = { t: "b"; es: E[] };
  type E = (A | C) & B;
  const n = (e: E): number => e.t === "a" ? n(e.l) + n(e.r) : e.es.reduce((s, x) => s + n(x), e.pos); console.log(n({ t: "a", l: { t: "b", es: [], pos: 1 }, r: { t: "b", es: [{ t: "b", es: [], pos: 5 }], pos: 1 }, pos: 0 }));
}
{
  type E = { pos: number } & ({ t: "a"; l: E; r: E } | { t: "b"; n: number });
  const e: E = { t: "b", n: 1, pos: 2 }; console.log(e);
}
{
  type E = { pos: number } & ({ t: "a"; l: E; r: E } | { t: "b"; n: number });
  type O<T extends E["t"]> = Extract<E, { t: T }>;
  const e: O<"b"> = { t: "b", n: 1, pos: 2 }; console.log(e.n);
}
{
  type E = { pos: number } & ({ t: "a"; l: E; r: E } | { t: "r"; fs: [string, E][] } | { t: "b"; n: number });
  const e: E = { t: "b", n: 1, pos: 2 }; console.log(e);
}
{
  type P = Readonly<{ line: number }>;
  type E = { pos: P } & ({ t: "a"; l: E; r: E } | { t: "b"; n: number });
  const e: E = { t: "b", n: 1, pos: { line: 2 } }; console.log(e);
}
{
  type E = Readonly<{ pos: number }> & ({ t: "a"; l: E; r: E } | { t: "b"; n: number });
  const n = (e: E): number => e.t === "a" ? n(e.l) + n(e.r) : e.n + e.pos; console.log(n({ t: "a", l: { t: "b", n: 1, pos: 2 }, r: { t: "b", n: 5, pos: 2 }, pos: 0 }));
}
{
  type Meta<T> = { meta: T };
  type E = Meta<string> & ({ t: "a"; es: E[] } | { t: "b"; n: number });
  const n = (e: E): string => e.t === "a" ? e.es.map(n).join() : e.meta + e.n; console.log(n({ t: "a", meta: "", es: [{ t: "b", n: 1, meta: "m" }] }));
}
{
  interface B { id: number } interface N extends B { kids: (N | L)[] } type L = B & { text: string };
  type T = N | L;
  const f = (t: T): string => "kids" in t ? `(${t.kids.map(f).join(" ")})` : t.text; console.log(f({ id: 1, kids: [{ id: 2, text: "a" }, { id: 3, kids: [] }] }));
}
{
  type Tree<T> = { v: T } & { kids: Tree<T>[] };
  const s = <T>(t: Tree<T>): T[] => [t.v, ...t.kids.flatMap((k) => s(k))]; console.log(s({ v: 1, kids: [{ v: 2, kids: [] }] }));
}
{
  type Pair<A, B> = { a: A; b: B };
  type T = { id: number } & (Pair<T | null, string> | Pair<number, T[]>);
  const x: T = { id: 1, a: { id: 2, a: null, b: "x" }, b: "y" }; console.log(x.id, x.b, x);
}
{
  type N = { v: number; n?: N };
  let k = 0;
  const next = (): N | undefined => k++ < 3 ? { v: k } : undefined;
  let s: N = { v: 0 };
  for (let a; (a = next()); ) s = { v: s.v + a.v, n: a }; console.log(s);
}
{
  type N = { v: number; n?: N };
  let k = 0;
  const next = (): N | undefined => k++ < 3 ? { v: k } : undefined;
  const xs: N[] = [];
  for (let a: N | undefined; (a = next()); ) xs.push(a); console.log(xs);
}
{
  type N = { v: number; n: N | null };
  let k = 0;
  const next = (): N | undefined => k++ < 3 ? { v: k, n: null } : undefined;
  let s: N = { v: 0, n: null };
  for (let a; (a = next()); ) s = { v: 1, n: a }; console.log(s);
}
{
  type N = { v: number; n: N | null };
  let k = 0;
  const next = (): N | undefined => k++ < 3 ? { v: k, n: null } : undefined;
  let s: N = { v: 0, n: null };
  let a; while ((a = next())) s = { v: 1, n: a }; console.log(s);
}
{
  class P { k = 0; #next(): { t: "a" } | { t: "b" } | undefined { return this.k++ < 2 ? { t: "a" } : undefined; } run() { let r: { t: "a" } | { t: "b" } = { t: "b" };
  for (let a; (a = this.#next()); ) r = a; return r; } } console.log(new P().run());
}
{
  type E = { p: number } & ({ t: "a" } | { t: "app"; f: E; x: E });
  class P { k = 0; #next(): E | undefined { return this.k++ < 3 ? { t: "a", p: this.k } : undefined; } run() { let f = this.#next(); if (!f) throw new Error("no");
  for (let a; (a = this.#next()); ) f = { t: "app", f, x: a, p: f.p }; return f; } } console.log(JSON.stringify(new P().run()));
}
{
  type E = { p: number } & ({ t: "a" } | { t: "app"; f: E; x: E });
  class P { k = 0; #next(): E | undefined { return this.k++ < 3 ? { t: "a", p: this.k } : undefined; } run(): E { let f: E = this.#next()!;
  for (let a; (a = this.#next()); ) f = { t: "app", f, x: a, p: 1 }; return f; } } console.log(JSON.stringify(new P().run()));
}
{
  type N = { v: number; n: N | null };
  const f = (n: N | null, k: number) => { if (!n) return 0;
  let s = 0;
  for (let i = 0; i < k; i++) { s += n.v; n = { v: s, n }; } return n.v + s; }; console.log(f({ v: 1, n: null }, 4), f(null, 1));
}
{
  type A = { t: "a"; v: number } | { t: "b"; s: string } | null;
  const g = (): A => ({ t: "a", v: 1 });
  let a = g(); if (!a) throw 1;
  for (const i of [1, 2, 3]) { console.log(a.t === "a" ? a.v : a.s); a = i === 2 ? { t: "a", v: i } : { t: "b", s: "s" + i }; } console.log(a);
}
{
  let p: { v: number } | null = { v: 1 };
  for (let i = 0; i < 3; i++) { if (p) { console.log(p.v); p = i ? null : { v: 2 }; } else console.log("none"); }
}
{
  type ParamsOf<S extends string> = S extends `${infer A}/${infer R}` ? ParamsOf<A> & ParamsOf<R> : S extends `:${infer N}` ? { [K in N]: string } : {};
  const p: ParamsOf<"/users/:name/posts/:post"> = { name: "a", post: "b" };
  const s: string = p.post; console.log(s.length, p.name.length);
}
{
  type ParamsOf<S extends string> = S extends `${infer A}/${infer R}` ? ParamsOf<A> & ParamsOf<R> : S extends `:${infer N}` ? { [K in N]: string } : {};
  const route = <const S extends string>(p: S, f: (x: ParamsOf<S>) => string) => f({ name: "a", post: "b" } as unknown as ParamsOf<S>); console.log(route("/users/:name/posts/:post", ({ name, post }) => { const s: string = post; return s + name.length; }));
}
{
  type C<P extends object = {}> = (p: P & { children?: string[] }, n: number) => string;
  type ParamsOf<S extends string> = S extends `${infer A}/${infer R}` ? ParamsOf<A> & ParamsOf<R> : S extends `:${infer N}` ? { [K in N]: string } : {};
  const route = <const S extends string>(p: S, f: C<ParamsOf<S>>) => (f as C<any>)({ name: "a", post: "b" }, 1); console.log(route("/users/:name/posts/:post", ({ name, post }) => { const s: string = post; return s + name.length; }));
}
{
  type C<P extends object = {}> = (p: P & { children?: string[] }, n: number) => string;
  type ParamsOf<S extends string> = S extends `${infer A}/${infer R}` ? ParamsOf<A> & ParamsOf<R> : S extends `:${infer N}` ? { [K in N]: string } : {};
  const route = <const S extends string>(p: S, f: C<ParamsOf<S>>) => (f as C<any>)({ name: "a", post: "b" }, 1); console.log([route("/", () => "home"), route("/u/:name", ({ name }) => name), route("/users/:name/posts/:post", ({ name, post }) => { const s: string = post; return s + name.length; })]);
}
{
  type P = Record<string, string> & { children?: string[]; n?: number };
  const f = (p: P) => { const { a, children, n } = p;
  const s: string = a; return [s.length, children?.length, n, p["b"] ?? "none", p.c === undefined]; }; console.log(f({ a: "xx", children: ["1"], n: 2 }), f({ a: "", b: "B" }));
}
export {};
