// Functions that use a constant declared after them.
{ const f = () => g(); const g = () => 1; console.log(f()); }
{ const f = async (): Promise<unknown> => g(); const g = async () => 1; console.log(await f()); }
{ const main = () => { const even = (n: number): boolean => n === 0 || odd(n - 1); const odd = (n: number): boolean => n !== 0 && even(n - 1); return even(10); }; console.log(main()); }
{ const main = () => { const show = () => fmt("a"); const fmt = (s: string) => s + "!"; return show(); }; console.log(main()); }
{ const main = () => { const f = () => total * 2; const total = 4; return f(); }; console.log(main()); }
{ const main = () => { const f = () => cfg.a; const cfg = { a: 1 }; return f(); }; console.log(main()); }
{ function f() { return g(); } const g = () => 2; console.log(f()); }
{ const main = () => { const f = () => { if (seen.size < 2) { seen.add(seen.size); f(); } }; const seen = new Set<number>(); f(); return seen.size; }; console.log(main()); }
{ const s = null as unknown as string; console.log(JSON.stringify({ s }), `${s}`, [s]); }
{ const main = () => { const on = (n: number) => { if (n > 0) log(`n ${n}`); else done.push(n); }; const log = (s: string) => lines.push(s); const lines: string[] = []; const done = [0]; on(1); on(-1); return [lines, done]; }; console.log(main()); }
{ const make = (n: number) => { const api = { get: () => state.v, inc: () => step(1) }; const step = (by: number) => { state.v += by; return state.v; }; const state = { v: n }; return api; }; const m = make(3); m.inc(); console.log(m.inc(), m.get()); }
{ class A { run() { const go = () => table.get("a")?.(2); const table = new Map([["a", (n: number) => n * 3]]); return go(); } } console.log(new A().run()); }
