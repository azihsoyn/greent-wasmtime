// Types that name themselves, as syntax trees and JSON do.
type Expr<T> = { k: "lit"; v: T } | { k: "add"; parts: Expr<T>[] } | { k: "if"; test: { of: Expr<T>; not?: boolean }; then: Expr<T> } | null;
function count<T>(e: Expr<T>): number { if (e === null) return 0; switch (e.k) { case "lit": return 1; case "add": { let n = 0; for (const p of e.parts) n += count(p); return n; } case "if": return count(e.test.of) + count(e.then); } }
const e: Expr<number> = { k: "add", parts: [{ k: "lit", v: 1 }, { k: "if", test: { of: { k: "lit", v: 2 } }, then: null }] };
console.log(count(e), e, JSON.stringify(e));
type A = { b: B | null; n: number } | string; type B = { a: A };
const a: A = { b: { a: { b: null, n: 2 } }, n: 1 }; console.log(a, typeof a === "string" ? 0 : a.b?.a);
type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
function depth(j: Json): number { if (Array.isArray(j)) { let d = 0; for (const x of j) d = Math.max(d, depth(x)); return d + 1; } if (typeof j === "object" && j !== null) { let d = 0; for (const k of Object.keys(j)) d = Math.max(d, depth(j[k])); return d + 1; } return 0; }
const j: Json = { a: [1, "x", null, { b: true }], c: 2 }; console.log(depth(j), JSON.stringify(j)); const q = JSON.parse('{"x":[[1]]}') as Json; console.log(depth(q));
type Nested = (number | Nested)[]; function flat(n: Nested): number[] { const out: number[] = []; for (const x of n) if (typeof x === "number") out.push(x); else out.push(...flat(x)); return out; } console.log(flat([1, [2, [3, 4]], 5]));
type List = { v: number; next: List } | null; let l: List = null; for (let i = 0; i < 3; i++) l = { v: i, next: l }; let s = 0; for (let p: List = l; p; p = p.next) s += p.v; console.log(s, l);
type Shape2 = { k: "dot" } | { k: "group"; of: Shape2[] };
function dots(s: Shape2): number { switch (s.k) { case "dot": return 1; case "group": return s.of.reduce((n, x) => n + dots(x), 0); default: { const rest: never = s; return rest; } } }
console.log(dots({ k: "group", of: [{ k: "dot" }, { k: "group", of: [{ k: "dot" }] }] }));
