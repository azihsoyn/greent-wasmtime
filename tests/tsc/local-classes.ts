function box<T>(x: T): string { class In { v: number; constructor(v: number) { this.v = v; } twice(): number { return this.v * 2; } } const i = new In(4); return `${i.twice()} ${i.v} ${x}`; }
console.log(box("a"), box(1));
function t2(): void { interface P { a: number } class Q implements P { a = 1; static readonly K = 7; } const q: Q = new Q(); const l: Q[] = [q, new Q()]; console.log(l.length, q, Q.K, q instanceof Q); }
t2();
const add = (a: number, b: number): number => a + b;
function sub(a: number, b = 1): number { return a - b; }
const table: { [k: string]: (a: number, b: number) => number } = { add, sub, mul(a, b) { return a * b; } };
console.log(add.name, add.length, sub.name, sub.length, table);
const any: unknown = add; console.log(any, [sub]);
