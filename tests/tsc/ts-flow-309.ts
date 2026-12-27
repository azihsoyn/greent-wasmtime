// Functions typed by `satisfies` and by patterns, literals frozen or taken apart, `void` as a type argument, and keys that tell a type.
{
  const L = [["||"], ["&&"], ["==", "<"]] as const;
  type B = (typeof L)[number][number];
  const f = (b: B) => b; console.log(f("=="), L[2][1]);
}
{
  const L = [["||"], ["&&"], ["==", "<"]] as const;
  type B = (typeof L)[2][number];
  const f = (b: B) => b; console.log(f("=="));
}
{
  const L = [{ id: "a", opts: ["x", "y"] }, { id: "b", opts: ["z"] }] as const;
  type O = (typeof L)[number]["opts"][number];
  const f = (b: O) => b; console.log(f("z"));
}
{
  const L = { a: ["x", "y"], b: ["z"] } as const;
  type O = (typeof L)[keyof typeof L][number];
  const f: Record<O, number> = { x: 1, y: 2, z: 3 }; console.log(f.x, f);
}
{
  const L = ["a", "b"] as const satisfies readonly string[];
  type O = (typeof L)[number];
  const f: Record<O, number> = { a: 1, b: 2 }; console.log(f);
}
{
  class E extends Error { readonly code; constructor(n: number) { super("m"); this.code = `x${n}` as const; } } console.log(new E(1).code);
}
{
  class E { code; n; constructor(n: number) { this.code = "x" + n; this.n = n; } } console.log(new E(1).code, new E(2));
}
{
  abstract class B { abstract readonly code: string; } class E extends B { readonly code; constructor(n: "a" | "b") { super(); this.code = `x/${n}` as const; } } console.log(new E("a").code);
}
{
  abstract class B { abstract readonly code: string; } class E extends B { readonly code: string; constructor(n: string) { super(); this.code = "x" + n; } } console.log(new E("a").code);
}
{
  abstract class B { abstract readonly code: string; } class E extends B { readonly code = "x"; } console.log(new E().code);
}
{
  abstract class B { abstract code: string; } class E extends B { code; constructor(n: string) { super(); this.code = "x" + n; } } console.log(new E("a").code);
}
{
  const OPS = { a: (x, y) => x || y } satisfies Record<string, (a: boolean, b: boolean) => boolean>; console.log(OPS.a(true, false));
}
{
  const OPS = { a: (x, y) => x || y } as const satisfies Record<string, (a: boolean, b: boolean) => boolean>; console.log(OPS.a(true, false));
}
{
  type O = "a" | "b" | "c";
  const OPS = { a: (x, y) => x || y } satisfies Partial<Record<O, (a: boolean, b: boolean) => boolean>>; console.log(OPS.a(true, false));
}
{
  type O = "a" | "b" | "c";
  const OPS = { a: (x, y) => x || y } satisfies { [K in O]?: (a: boolean, b: boolean) => boolean }; console.log(OPS.a(true, false));
}
{
  type O = "a" | "b" | "c";
  const OPS = { a: (x, y) => x || y } as const satisfies Partial<Record<O, (a: boolean, b: boolean) => boolean>>;
  const l = (o: O): o is keyof typeof OPS => o in OPS;
  const f = (o: O) => l(o) ? OPS[o](true, false) : o; console.log(f("a"), f("b"));
}
{
  type O = "a" | "b" | "c";
  const OPS = { a: (x: boolean) => !x };
  const M: { [K in Exclude<O, keyof typeof OPS>]: (a: number, b: number) => number | boolean } = { b: (x, y) => x + y, c: (x, y) => x < y }; console.log(M.b(1, 2), M.c(1, 2));
  const o: O = JSON.parse('"c"'); if (!(o === "a")) console.log(M[o](3, 2));
}
{
  type S = { h: ReadonlyMap<string, number>; k: "a" | "b" };
  const s: S = Object.freeze({ h: new Map(), k: "a" }); console.log(s);
}
{
  type S = { h: ReadonlyMap<string, number>; k: "a" | "b"; xs: string[] };
  const s: Readonly<S> = Object.freeze({ h: new Map(), k: "a", xs: [] });
  const t = Object.freeze<S>({ h: new Map([["a", 1]]), k: "b", xs: [] }); console.log(s, t);
}
{
  type R = { ok: true; v: number; n: number } | { ok: false; e: string; n: number };
  const f = (b: boolean): R => b ? { ok: true, v: 1, n: 2 } : { ok: false, e: "x", n: 3 };
  for (const b of [true, false]) { const { n, ...r } = f(b); console.log(n, r, r.ok ? r.v : r.e); }
}
{
  type R = { t: "a"; v: number } | { t: "b"; e: string };
  const g = ({ t, ...r }: R) => JSON.stringify(r); console.log(g({ t: "a", v: 1 }), g({ t: "b", e: "x" }));
}
{
  type R = { t: "a"; v: number; id: number } | { t: "b"; e: string; id: number } | null;
  const f = (r: R) => { if (!r) return null;
  const { id, ...rest } = r; return { ...rest, id: id + 1 }; }; console.log(f({ t: "a", v: 1, id: 1 }), f(null));
}
{
  const C = Object.freeze({ a: 1, b: ["x"] });
  const D: readonly (string | number)[] = Object.freeze(["a", 1]); console.log(C, D, Object.isFrozen(C));
}
{
  const f = (o: { a?: number; b: string }) => o.b + (o.a ?? 0); console.log(f(Object.freeze({ b: "x" })), f(Object.freeze({ a: 1, b: "x" })));
}
{
  type R = ({ ok: true; t: string } | { ok: false; s: "x" | "y"; m?: string }) & { n: number };
  const f = (b: boolean): R => b ? { ok: true, t: "T", n: 1 } : { ok: false, s: "x", n: 2 };
  for (const b of [true, false]) { const { n, ...r } = f(b);
  const k: string = r.ok ? r.t : r.s; console.log(n, k, r);
  const kept: { ok: true; t: string } | { ok: false; s: "x" | "y" } = r; console.log(kept.ok); }
}
{
  class S<T> { eq: (a: T, b: T) => boolean; constructor(v: T, { equal = Object.is }: { equal?: (a: T, b: T) => boolean } = {}) { this.eq = equal; } } console.log(new S(1).eq(1, 1), new S("a", { equal: () => false }).eq("a", "a"));
}
{
  const f = ({ log = console.log, now = Date.now }: { log?: (s: string) => void; now?: () => number } = {}) => { log("x"); return now() > 0; }; console.log(f(), f({ now: () => -1 }));
}
{
  const f = ({ eq = Object.is }: { eq?: (a: number, b: number) => boolean }) => eq(1, NaN); console.log(f({}));
}
{
  class S<T> { eq: (a: T, b: T) => boolean; constructor(v: T, { equal = (a, b) => a === b }: { equal?: (a: T, b: T) => boolean } = {}) { this.eq = equal; } } console.log(new S(1).eq(1, 1), new S("a", { equal: () => false }).eq("a", "a"));
}
{
  const f = ({ equal = (a, b) => a === b }: { equal?: (a: number, b: number) => boolean } = {}) => equal(1, 1); console.log(f(), f({ equal: () => false }));
}
{
  function f<T>(v: T, { equal = (a, b) => a === b, n = 2 }: { equal?: (a: T, b: T) => boolean; n?: number } = {}) { return equal(v, v) ? n : 0; } console.log(f(1), f("a", { equal: () => false }));
}
{
  type Eq<T> = (a: T, b: T) => boolean;
  class S<T> { #v: T; #eq: Eq<T>; constructor(v: T, eq: Eq<T> = Object.is) { this.#v = v; this.#eq = eq; } set(v: T) { const same = this.#eq(this.#v, v); this.#v = v; return !same; } } const s = new S(NaN); console.log(s.set(NaN), s.set(0), s.set(-0), new S({ a: 1 }).set({ a: 1 }));
}
{
  console.log([[1, 1], [0, -0], [NaN, NaN]].map(([a, b]) => Object.is(a, b)), typeof Object.is);
  const is: (a: unknown, b: unknown) => boolean = Object.is; console.log(is("a", "a"), is(null, undefined));
}
{
  type O = { eq?: (a: number, b: number) => boolean };
  const o: O = {};
  const { eq = (a, b) => a === b }: O = o; console.log(eq(1, 1));
}
{
  type O = { eq?: (a: number, b: number) => boolean };
  const o: O = {};
  const { eq = (a, b) => a === b } = o; console.log(eq(1, 1));
}
{
  type O = { eq?: (a: number, b: number) => boolean };
  const o: O = {};
  const eq = o.eq ?? ((a, b) => a === b); console.log(eq(1, 1));
}
{
  type O = { eq?: (a: number, b: number) => boolean };
  const f = ({ eq = (a, b) => a === b }: O) => eq(1, 1); console.log(f({}));
}
{
  type O = { eq?: (a: number) => boolean };
  const f = ({ eq = (a) => a > 0 }: O) => eq(1); console.log(f({}));
}
{
  abstract class A<T> { protected c!: T; get value(): T { return this.c; } } class B<T> extends A<T> { constructor(f: () => T) { super(); this.c = f(); } override get value(): T { return super.value; } } const b = new B(() => { console.log("x"); }); b.value; console.log(new B(() => 1).value);
}
{
  abstract class A<T> { protected c!: T; value(): T { return this.c; } } class B<T> extends A<T> { constructor(f: () => T) { super(); this.c = f(); } override value(): T { return super.value(); } } const b = new B(() => { console.log("x"); }); b.value(); console.log(new B(() => 1).value());
}
{
  abstract class A<T> { protected c!: T; get value(): T { return this.c; } } class B<T> extends A<T> { constructor(f: () => T) { super(); this.c = f(); } override get value(): T { return super.value; } } console.log(new B(() => 1).value, new B(() => "a").value);
}
{
  class B<T> { c: T; constructor(f: () => T) { this.c = f(); } get value(): T { return this.c; } } const b = new B(() => { console.log("x"); }); b.value; console.log(b.value);
}
{
  class B<T> { c: T; constructor(f: () => T) { this.c = f(); } get value(): T { return this.c; } } const s = new Set<B<any>>();
  const b = new B(() => 1); s.add(b);
  const e = new B(() => { console.log("x"); }); s.add(e);
  for (const x of s) console.log(x.value);
}
{
  class B<T> { f: () => T; constructor(f: () => T) { this.f = f; } get value(): T { return this.f(); } } const b = new B<void>(() => { console.log("x"); }); b.value; console.log(b.value);
}
{
  class B<T> { c: T; constructor(c: T) { this.c = c; } } const b = new B<undefined>(undefined); console.log(b.c, b);
}
{
  class B<T> { c: T; constructor(f: () => T) { this.c = f(); } } const b = new B<undefined>(() => { console.log("x"); return undefined; }); console.log(b.c, b);
}
{
  const f = (g: () => undefined) => g(); console.log(f(() => { console.log("x"); }));
}
{
  class E<T> { fs: ((x: T) => void)[] = []; on(f: (x: T) => void) { this.fs.push(f); } emit(x: T) { for (const f of this.fs) f(x); } } const e = new E<void>(); e.on(() => console.log("got")); e.emit(); e.emit(undefined);
}
{
  class S<T> { #v: T; constructor(v: T) { this.#v = v; } map<U>(f: (v: T) => U): S<U> { return new S(f(this.#v)); } get() { return this.#v; } } console.log(new S(1).map((v) => { console.log(v); }).get());
}
{
  const f = (o: object | null | undefined) => o ? Object.keys(o).length : 0;
  const x: any = { a: 1 }; console.log(f(x));
}
{
  const f = (o?: object | null) => o ? Object.keys(o).length : 0;
  const g = <P>(p: P) => f(p as any); console.log(g({ a: 1 }), g(null));
}
{
  const f = (o: object) => Object.keys(o).length;
  const x: any = { a: 1 }; console.log(f(x));
}
{
  const f = <S extends string>(c: { states: Record<S, { on?: string }> }) => Object.keys(c.states); console.log(f({ states: { a: {}, b: { on: "a" } } }));
}
{
  interface C<S extends string> { states: Record<S, { on?: S }> } const f = <S extends string>(c: C<S>) => Object.keys(c.states); console.log(f({ states: { a: {}, b: { on: "a" } } }));
}
{
  interface C<S extends string> { initial: NoInfer<S>; states: Record<S, { on?: NoInfer<S> }> } const f = <const S extends string>(c: C<S>): S => c.initial;
  const s: "a" | "b" = f({ initial: "a", states: { a: {}, b: { on: "a" } } }); console.log(s);
}
{
  interface C<S extends string> { readonly states: Readonly<Record<S, { on?: S }>> } const f = <S extends string>(c: C<S>) => Object.keys(c.states); console.log(f({ states: { a: {}, b: { on: "a" } } }));
}
{
  interface C<X, S extends string> { context: X; states: Readonly<Record<S, { on?: (x: X) => S }>> } const f = <X extends object, S extends string>(c: C<X, S>) => { const s = Object.keys(c.states) as S[]; return s.map((k) => c.states[k].on?.(c.context) ?? k); }; console.log(f({ context: { n: 1 }, states: { a: {}, b: { on: ({ n }) => n > 0 ? "a" : "b" } } }));
}
{
  interface C<X, S extends string> { context: X; states: Readonly<Record<S, { on?: (x: X) => S }>> } class M<X extends object, S extends string> { c: C<X, S>; constructor(c: C<X, S>) { this.c = c; } } const mk = <E>() => <X extends object, const S extends string>(c: C<X, S>) => ({ start: () => new M(c), c });
  const m = mk<number>()({ context: { n: 1 }, states: { a: {}, b: { on: ({ n }) => n > 0 ? "a" : "b" } } }); console.log(m.start().c.states.b.on?.({ n: 0 }));
}
export {};
