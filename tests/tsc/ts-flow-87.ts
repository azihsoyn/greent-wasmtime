// Closures after the last assignment keep the type; the others do not.
const out: (() => unknown)[] = [];
let list: string | undefined; for (const x of ["a", "b"]) { if (list === undefined) list = x; else list = list + x; } const last = list ?? "none"; out.push(() => last);
const each = (xs: (string | undefined)[]) => { const fs: (() => number)[] = []; for (const x of xs) { let y = x; if (y === undefined) y = "none"; fs.push(() => y.length); } return fs.map((f) => f()); }; console.log(each(["abc", undefined]));
const outer = (xs: (string | undefined)[]) => { const fs: (() => string)[] = []; let y: string | undefined; for (const x of xs) { y = x; if (y !== undefined) fs.push(() => y ?? "gone"); } y = undefined; return fs.map((f) => f()); }; console.log(outer(["p", "q"]));
const later = (s: string | null) => { const f = () => (s === null ? "null" : s.toUpperCase()); if (s !== null) { const g = () => s ?? "null"; s = null; return [f(), g()]; } return [f()]; }; console.log(later("x"), later(null));
const inner = (s?: string) => { if (s === undefined) s = "d"; const reset = () => { s = undefined; }; const get = () => s?.length ?? -1; const a = get(); reset(); return [a, get()]; }; console.log(inner("abc"), inner());
type Node = { v: number; next?: Node }; const chain = (n: Node | undefined) => { const fs: (() => number)[] = []; while (n) { const m = n; fs.push(() => m.v); n = n.next; } return fs.map((f) => f()); }; console.log(chain({ v: 1, next: { v: 2 } }), out.map((f) => f()));
const lazy = () => { let c: Map<string, number> | undefined; const get = () => { if (!c) c = new Map([["a", 1]]); return c; }; return () => get().get("a"); }; console.log(lazy()());
