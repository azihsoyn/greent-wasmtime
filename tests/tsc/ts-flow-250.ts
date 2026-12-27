// Classes and functions without types, and functions that call themselves.
await (async () => { function sum(...ns) { return ns.reduce((a, b) => a + b, 0); } console.log(sum(1, 2, 3)); })();
await (async () => { class Stack { items = []; push(x: number) { this.items.push(x); return this; } get top() { return this.items[this.items.length - 1]; } } console.log(new Stack().push(1).push(4).top); })();
await (async () => { class Reg { handlers = {}; on(k: string, f: (x: number) => void) { (this.handlers[k] ||= []).push(f); } fire(k: string, x: number) { for (const f of this.handlers[k] || []) f(x); } } const r = new Reg(); r.on("a", x => console.log(x)); r.fire("a", 3); r.fire("b", 1); })();
await (async () => { function f(o, k) { return o[k]; } console.log(f({ a: 1 }, "a"), f([1, 2], 1)); })();
await (async () => { class P { x; y; constructor(x, y) { this.x = x; this.y = y; } add(o) { return new P(this.x + o.x, this.y + o.y); } } console.log(new P(1, 2).add(new P(3, 4))); })();
await (async () => { class P { items = []; add(x) { this.items.push(x); return this; } } console.log(new P().add(1).add("a").items); })();
await (async () => { function each(xs, f) { for (let i = 0; i < xs.length; i++) f(xs[i], i); } each(["a", "b"], (x, i) => console.log(i, x)); })();
await (async () => { function make(n) { let c = 0; return { next: () => (c += n), reset() { c = 0; } }; } const m = make(2); m.next(); console.log(m.next()); m.reset(); console.log(m.next()); })();
await (async () => { function show({ name, tags = [] }) { return name + tags.length; } console.log(show({ name: "a" }), show({ name: "b", tags: [1] })); })();
await (async () => { function depth(t: any) { return t ? 1 + Math.max(depth(t.l), depth(t.r)) : 0; } console.log(depth({ l: { l: null, r: null }, r: null })); })();
await (async () => { function g(t: any) { const v = t ? g(t.l) : 0; return v; } console.log(g({ l: null })); })();
await (async () => { function run(i: number) { const next = i > 2 ? [i, 0] : run(i + 1); return [next[0], next[1] + 1]; } console.log(run(0)); })();
await (async () => { function hanoi(n: number, a: string, b: string, c: string) { if (n === 0) return 0; return hanoi(n - 1, a, c, b) + 1 + hanoi(n - 1, c, b, a); } console.log(hanoi(5, "a", "b", "c")); })();
await (async () => { class T { v: number; kids: T[] = []; constructor(v: number) { this.v = v; } sum() { return this.v + this.kids.reduce((n, k) => n + k.sum(), 0); } } const t = new T(1); t.kids.push(new T(2), new T(3)); console.log(t.sum()); })();
await (async () => { function f(xs: number[]) { const go = (i: number) => i >= xs.length ? "" : xs[i] + "," + go(i + 1); return go(0); } console.log(f([1, 2])); })();
export {};
