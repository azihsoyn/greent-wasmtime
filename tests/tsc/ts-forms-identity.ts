// Objects shared by reference, identity and mutation through copies.
interface Node2 { id: number; next: Node2 | null; tags: string[] }
const a: Node2 = { id: 1, next: null, tags: ["x"] };
const b: Node2 = { ...a, id: 2, next: a };
b.tags.push("y");
console.log(a.tags.length, b.next === a, a === { ...a }, b.next?.id);
const handlers: Record<string, (this: void, n: number) => number> = { dbl: (n) => n * 2, neg: (n) => -n };
for (const [k, f] of Object.entries(handlers)) console.log(k, f(3));
const counter = { n: 0, inc() { this.n += 1; }, get value() { return this.n; } };
counter.inc(); counter.inc(); console.log(counter.value, counter.n);
const { n, ...others } = { n: 1, p: "q", r: [1] };
console.log(n, others);
const { inc } = counter;
console.log(typeof inc);
const nested = { inner: { v: 1, up() { this.v++; return this.v; } } };
const shallow = { ...nested };
shallow.inner.up();
console.log(nested.inner.v, shallow.inner === nested.inner);
