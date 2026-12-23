type L = (...args: any[]) => any;
type N = (...xs: number[]) => number;
type M = (s: string, ...xs: number[]) => string;
class E { f: L; constructor(f: L) { this.f = f; } }
const es: E[] = [new E((a) => a), new E((a, b) => [a, b]), new E(() => 0), new E((...r) => r.length), new E(function (a, b, c) { return c; })];
for (const e of es) console.log(e.f(1, "x"));
const named = (x: any): any => x === undefined ? "none" : x;
const two = (a: number, b: number): number => a * b;
const pre = (s: string, a: number): string => s + a;
console.log(new E(named).f(), new E(named).f(7));
function call(f: N, ...xs: number[]): number { return f(...xs); }
console.log(call(two, 3, 4), call((a, b) => a - b, 9, 2), call((...q) => q.length, 1, 2, 3), call((...q) => Math.max(...q), 4, 8));
const all = (...xs: any[]): any => xs.length;
console.log([5, 6].map(all));
const w = (a: number) => a + 1, mk = () => w;
console.log(mk()(1), [1, 2].map(mk()));
function text(f: M): string { return f("n", 5, 6); }
console.log(text(pre), text((s, a, b) => s + a + b), text((s) => s), text((s, ...r) => s + r.length));
