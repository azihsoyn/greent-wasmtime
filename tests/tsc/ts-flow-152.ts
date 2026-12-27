{ function f() { const o = { n: 1, inc() { o.n++; } }; o.inc(); return o.n; } console.log(f()); }
{ function f() { const o = { n: 1, inc: () => { o.n++; } }; o.inc(); return o; } console.log(f().n); }
{ function f() { const o = { n: 1, get twice() { return o.n * 2; }, set(n: number) { o.n = n; } }; o.set(4); return o.twice; } console.log(f()); }
{ const o = { n: 1, inc() { o.n++; }, both: () => o.n + 1 }; o.inc(); console.log(o.n, o.both(), o); }
{ function f() { const api = { log: [] as string[], a(x: number): number { api.log.push("a"); return x > 0 ? api.b(x - 1) : 0; }, b(x: number): number { api.log.push("b"); return api.a(x) + 1; } }; const n = api.a(3); return [n, api.log]; } console.log(f()); }
{ const store = { items: new Map<string, number>(), add(k: string, n = 1) { store.items.set(k, (store.items.get(k) ?? 0) + n); }, total: () => [...store.items.values()].reduce((a, b) => a + b, 0) }; store.add("a"); store.add("a", 3); console.log(store.total()); }
{ const visitor = { depth: 0, max: 0, visit(t: { kids: unknown[] }) { visitor.depth++; visitor.max = Math.max(visitor.max, visitor.depth); for (const k of t.kids) visitor.visit(k as { kids: unknown[] }); visitor.depth--; } }; visitor.visit({ kids: [{ kids: [] }, { kids: [{ kids: [] }] }] }); console.log(visitor.max); }
{ const main = async () => { const q = { n: 0, async step() { await null; q.n++; if (q.n < 3) await q.step(); } }; await q.step(); return q.n; }; console.log(await main()); }
{ const c = { v: 1, next: (o: number) => o + 1, name: "c", show: () => `${c.name}:${c.v}` }; const { show } = c; console.log(show(), Object.keys(c), JSON.stringify(c)); const same = (c: { v: number }) => c.v; console.log(same(c)); }
{ const c = { v: 1, show: () => `${c.v}` }; console.log(c.show()); const same = (x: { v: number }) => x.v; console.log(same(c)); }
{ const main = async () => { const q = { n: 0, async step() { await null; q.n++; } }; await q.step(); return q.n; }; console.log(await main()); }
{ const q = { n: 0, step() { q.n++; if (q.n < 3) q.step(); } }; q.step(); console.log(q.n); }
