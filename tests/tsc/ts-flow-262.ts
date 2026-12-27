// Numbers and strings past the end of an array with `!`, built-in functions as defaults, casts of functions, and declarations of several constants.
{
  const xs = [1, 2]; const f = (i: number) => xs[i]! - 1; console.log(f(5));
}
{
  const xs = [1, 2]; const f = (i: number) => xs[i]! - 1 || 0; console.log(f(5));
}
{
  const xs = [1, 2]; const f = (i: number) => xs[i + 1]! - xs[i]!; console.log(f(1));
}
{
  const xs = [1.5, 2]; const f = (i: number) => xs[i]! + (xs[i + 1]! - xs[i]! || 0) * 2; console.log(f(1));
}
{
  const xs = [1.5, 2]; const f = (i: number) => (xs[i + 1]! - xs[i]! || 0) * 2; console.log(f(1));
}
{
  const xs = [1.5, 2]; const f = (i: number) => { const at = i; return (xs[at + 1]! - xs[at]!) * 2; }; console.log([0, 1].map(f));
}
{
  const xs = [1, 2]; const f = (i: number) => xs[i] - 1; console.log(f(5));
}
{
  const xs = [1, 2]; function f(i: number) { return xs[i] - 1; } console.log(f(5));
}
{
  const xs = [1, 2]; function f(i: number) { return xs[i]! - 1; } console.log(f(5));
}
{
  const xs = [1, 2]; const f = (i: number) => xs[i] * 1.5; console.log(f(5));
}
{
  const xs = [1.5, 2]; const f = (i: number) => xs[i] < 1; console.log(f(5));
}
{
  const xs = ["a"]; const f = (i: number) => "<" + xs[i]! + ">"; console.log(f(5));
}
{
  const xs = [1]; const f = (i: number) => "<" + xs[i]! + ">"; console.log(f(5), `${xs[3]!}`);
}
{
  const xs = [1, 2]; console.log([1, 2].includes(xs[5]!), [1].indexOf(xs[5]!), new Set([1]).has(xs[4]!));
}
{
  const g = <K>(k: K, same: (k: K) => string = String) => same(k); console.log(g(1), g("a"), g(true));
}
{
  function g(k: number, same: (k: number) => string = String) { return same(k); } console.log(g(1));
}
{
  function g<K>(k: K, same: (k: K) => string = String) { return same(k); } console.log(g(1), g("a"), g({ a: 1 }, k => k.a + "!"));
}
{
  function g<K>(k: K, same: (k: K) => boolean = Boolean) { return same(k); } console.log(g(1), g(""));
}
{
  function g(k: string, n: (k: string) => number = Number) { return n(k); } console.log(g("4") + 1);
}
{
  const s: (n: number) => string = String; const o: { f: (x: unknown) => string } = { f: String }; console.log(s(3), o.f(4));
}
{
  const oneOf = <const A extends readonly string[]>(...all: A) => (s: string) => all.includes(s); console.log(oneOf("a", "b")("a"));
}
{
  function oneOf<const A extends readonly string[]>(...all: A) { return (s: string) => all.includes(s); } console.log(oneOf("a", "b")("a"));
}
{
  function oneOf<A extends readonly string[]>(...all: A): (s: string) => A[number] { return s => { if (!all.includes(s)) throw new Error(all.join()); return s as A[number]; }; } console.log(oneOf("a", "b")("a"));
}
{
  type P<T> = (s: string) => T; const oneOf = <const A extends readonly string[]>(...all: A): P<A[number]> => s => { if (!all.includes(s)) throw new Error(all.join()); return s as A[number]; }; const c = { a: oneOf("x", "y") }; console.log(c.a("x"));
}
{
  function f<T>(v?: T) { const get = () => v; return get as () => T; } console.log(f(3)() + 1, f("a")().length);
}
{
  const get: () => number | undefined = () => 4; const g = get as () => number; console.log(g() + 1);
}
{
  const get: (k: string) => string | undefined = k => k; const g = get as (k: string) => string; console.log(g("ab").length);
}
{
  type T1 = { a: number }; const get: () => T1[] | undefined = () => [{ a: 1 }]; const g = get as () => T1[]; console.log(g().length, g()[0]!.a);
}
{
  const get: () => string | null = () => null; const g = get as () => string; console.log(g() === null);
}
{
  type P<T> = (s: string) => T; type Cs = Record<string, P<unknown>>; const oneOf = <const A extends readonly string[]>(...all: A): P<A[number]> => s => { if (!all.includes(s)) throw new Error(all.join()); return s as A[number]; }; function f<C extends Cs>(c: C) { return Object.keys(c); } console.log(f({ a: oneOf("x", "y") }));
}
{
  type P<T> = (s: string) => T; const oneOf = <const A extends readonly string[]>(...all: A): P<A[number]> => s => { if (!all.includes(s)) throw new Error(all.join()); return s as A[number]; }; const c: P<unknown> = oneOf("x", "y"); console.log(c("x"));
}
{
  type P<T> = (s: string) => T; const oneOf = <const A extends readonly string[]>(...all: A): P<A[number]> => s => { if (!all.includes(s)) throw new RangeError(`${s} is none of ${all.join("/")}`); return s as A[number]; }; console.log(oneOf("north")("north"));
}
{
  interface N { readonly name: string } abstract class B implements N { abstract readonly name: string; toString() { return this.name; } } class P extends B { readonly name: string; constructor(n = "p") { super(); this.name = n; } } console.log(`${new P()}`);
}
{
  abstract class B { abstract readonly name: string; toString() { return this.name; } } class C extends B { readonly name = "c"; } class P extends B { readonly name: string; constructor(n = "p") { super(); this.name = n; } } console.log(`${new P()}${new C()}`);
}
{
  abstract class B { abstract name: string; } class C extends B { name = "c"; } class P extends B { name: string; constructor(n = "p") { super(); this.name = n; } } console.log(new P().name, new C().name);
}
{
  function f(...[a, b = 2]: [number, number?]) { return a + b; } console.log(f(1), f(1, 5));
}
{
  class Q { add(...[a, b = 2]: [number, number?]) { return a + b; } } console.log(new Q().add(1), new Q().add(1, 5));
}
{
  const f = (...[a, ...bs]: number[]) => `${a} ${bs.length}`; console.log(f(1, 2, 3));
}
{
  const a = 1, id = <T>(x: T) => x; console.log(id(a) + 1, id("x").length);
}
{
  function g() { const a = 1, id = <T>(x: T) => x; return id(a) + id("x").length; } console.log(g());
}
{
  const s = "ab"; let i = 0; function a() { const c = s[i++]!; if ("*+".includes(c)) return null; return { test: (x: string) => x === c, show: c }; } console.log(a()?.show);
}
{
  const s = "ab"; let i = 0; function a() { const c = s[i++]!; const g = (x: string) => x === c; if ("*+".includes(c)) return null; return g; } console.log(a()?.("a"));
}
{
  const s = "ab"; let i = 0; function a(k: number) { if (k) { const c = s[i++]!; const f = [(x: string) => x < c][k] ?? ((x: string) => x === c); return f; } const c = s[i++]!; if ("*+".includes(c)) return null; return (x: string) => x === c; } console.log(a(0)?.("a"));
}
{
  const s = "ab"; let i = 0; function a(k: number) { if (k) { const c = s[i++]!; return (x: string) => x === c; } const c = s[i++]!; if ("*+".includes(c)) return null; return (x: string) => x === c; } console.log(a(0)?.("a"));
}
{
  const s = "ab"; let i = 0; function a(k: number) { if (k) { const c = s[i++]!; const known: Record<string, (x: string) => boolean> = {}; return known[c] ?? null; } const c = s[i++]!; if ("*+".includes(c)) return null; return (x: string) => x === c; } console.log(a(0)?.("a"));
}
{
  const s = "ab"; let i = 0; function a(k: number) { if (k) { const c = s[i++]!; const known: Record<string, (x: string) => boolean> = {}; return known[c] ?? ((x: string) => x === "a"); } const c = s[i++]!; if ("*+".includes(c)) return null; return (x: string) => x === "b"; } console.log(a(0)?.("a"));
}
export {};
