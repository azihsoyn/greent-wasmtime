import * as a from "./imports/hidden.ts"; import { x, x as y } from "./imports/hidden.ts"; import type { T } from "./imports/hidden.ts";
function g(x: number): number { return x * 100 + y; }
function h(a: T): number { const f = (): number => a.v; return f(); }
const k = (n: number): number => { if (n > 1) { const x = n * 2; return x; } return x; };
function o(): { x: number } { return { x }; }
{ const x = "in"; console.log(x, { x }); }
for (const x of [1, 2]) console.log(x);
try { throw new Error("e"); } catch (x) { console.log((x as Error).message); }
console.log(g(1), h({ v: 3 }), a.x, k(1), k(4), o(), x);
function q(n: number): number { switch (n) { case x: { return 1; } default: return x; } }
function r(): number { for (let x = 0; x < 3; x++) if (x === 2) return x + y; return x; }
function s(xs: number[]): number { let t = 0; for (const v of xs) { t += v * x; } { const x = 1; t += x; } return t + x; }
function id<T>(v: T): T { return v; }
const u = ({ x }: { x: number }): number => x + 1;
const w = (x = 9): number => x;
function z(): number { const x = y + 1; return x; }
console.log(q(5), q(6), r(), s([1, 2]), id<T>({ v: 1 }), u({ x: 1 }), w(), w(x), z());
