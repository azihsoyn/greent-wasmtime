// Lists of pairs that begin empty, tests of `d?.kind`, spreads that overwrite, and generic functions in objects.
{
  const m = new Map([["a", []], ["b", ["x"]]]); m.get("a")!.push("z"); console.log(m);
}
{
  const xs = []; xs.push(["a", 1]); xs.push(["b", 2]); console.log(Object.fromEntries(xs));
}
{
  const pairs = []; for (const k of ["a", "b"]) pairs.push([k, k.length]); console.log(new Map(pairs).get("b"));
}
{
  const xs = []; for (const [k, v] of Object.entries({ a: 1, b: 2 })) xs.push([k, v * 2]); const m = new Map(xs); console.log(m.get("a")! + 1, xs.length, xs, JSON.stringify(xs));
}
{
  function inv(o: Record<string, number>) { const out = []; for (const k in o) out.push([o[k], k]); return new Map(out); } console.log(inv({ a: 1 }).get(1));
}
{
  type D = { kind: "p"; value: number } | { kind: "f"; value: number }; const f = ({ d }: { d?: D }) => { switch (d?.kind) { case "p": return 1 - d.value; case "f": return d.value; case undefined: return 0; } }; console.log(f({ d: { kind: "p", value: 3 } }), f({}), f({ d: { kind: "f", value: 3 } }));
}
{
  type C = number & { readonly __c: true }; type D = { kind: "p"; value: number } | { kind: "f"; value: C }; const f = ({ d }: { d?: D }) => { switch (d?.kind) { case "p": return 1 - d.value; case "f": return d.value; case undefined: return 0; } }; console.log(f({ d: { kind: "p", value: 3 } }), f({}));
}
{
  type D = { kind: "p"; value: number } | { kind: "f"; other: string }; function f(d?: D | null) { switch (d?.kind) { case "p": return d.value; case "f": return d.other; default: return "none"; } } console.log(f({ kind: "p", value: 3 }), f(), f(null), f({ kind: "f", other: "o" }));
}
{
  type I = { id: string; at: Date; n?: number }; function f(x: unknown): I { return { ...(x as I), at: new Date((x as { at: string }).at) }; } console.log(f(JSON.parse('{"id":"a","at":"2026-01-01"}')));
}
{
  const xs = [1, 2]; xs[0]! += 5; xs[1]!++; console.log(xs);
}
{
  const mk = (n: number) => ({ map: <U>(f: (x: number) => U) => f(n), n }); console.log(mk(2).map(x => x + "!"), mk(3).map(x => x * 2));
}
{
  function g(xs: number[]) { return { agg: <A extends Record<string, (rs: number[]) => number>>(a: A) => Object.keys(a).map(k => a[k]!(xs)) }; } console.log(g([1, 2]).agg({ n: r => r.length, s: r => r[0]! + r[1]! }));
}
export {};
