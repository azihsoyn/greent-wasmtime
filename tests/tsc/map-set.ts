const m = new Map<string, number>();
m.set("one", 1).set("two", 2).set("three", 3);
console.log(m.size, m.get("two"), m.get("four"), m.has("one"), m.has("x"));
m.set("two", 22);
m.delete("one");
m.set("one", 11);
for (const [k, v] of m) console.log(k, v);
m.forEach((v, k) => console.log(k + "=" + v));
console.log([...m.keys()].join(","), Array.from(m.values()).join(","));
console.log(m.delete("nope"), m.delete("two"), m.size);
m.clear();
console.log(m.size, m.get("one"));

const counts = new Map<number, number>();
for (let i = 0; i < 1000; i++) counts.set(i % 37, (counts.get(i % 37) ?? 0) + 1);
console.log(counts.size, counts.get(0), counts.get(36));
const odd = new Map([[0.5, "half"], [-0, "zero"], [NaN, "nan"]]);
console.log(odd.get(0), odd.get(NaN), odd.get(0.5), odd.get(1));

class Node1 { id: number; constructor(id: number) { this.id = id; } }
const a = new Node1(1), b = new Node1(1);
const names = new Map<Node1, string>([[a, "a"], [b, "b"]]);
console.log(names.get(a), names.get(b), names.get(new Node1(1)));
const seen = new Set<Node1>();
seen.add(a).add(a).add(b);
console.log(seen.size, seen.has(a), seen.has(new Node1(2)));

const s = new Set([3, 1, 3, 2, 1]);
console.log(s.size, [...s].join(" "));
const letters = new Set("hello");
console.log([...letters].join(""));
const mixed = new Set<string | number>([1, "1", 1, "1"]);
console.log(mixed.size, mixed.has(1), mixed.has("1"), mixed.has(2));
console.log(new Set([...s].filter((x) => x > 1)).size, new Set(s).size, new Map(counts).size);

// Changes while iterating.
const q = new Set<number>([1, 2, 3]);
let sum = 0;
for (const x of q) {
  sum += x;
  if (x < 50) q.add(x + 3);
  q.delete(x);
}
console.log(sum, q.size);
const c = new Set<number>([1, 2, 3]);
for (const x of c) { console.log(x); if (x === 2) { c.clear(); c.add(9); } }
const big = new Set<number>();
for (let i = 0; i < 100; i++) big.add(i);
let seenBig = 0;
for (const x of big) { seenBig++; if (x === 50) for (let i = 0; i < 90; i++) big.delete(i); }
console.log(seenBig, big.size);

const it = m.set("z", 26).entries();
let step = it.next();
while (!step.done) { console.log(step.value[0], step.value[1]); step = it.next(); }
console.log(new Set([1, 2]).values().next().value);

const pair: [string, number] = ["p", 1];
pair[1] += 4;
const [pn, pv] = pair;
console.log(pn, pv, pair[0].length);
const pairs: [string, number][] = [["b", 2], ["a", 1]];
pairs.sort((x, y) => x[1] - y[1]);
for (const [n, v] of pairs) console.log(n, v);
function minmax(xs: number[]): [number, number] { return [Math.min(...xs), Math.max(...xs)]; }
const [lo, hi] = minmax([3, 1, 2]);
console.log(lo, hi);

class Temp {
  private c = 0;
  get f(): number { return this.c * 9 / 5 + 32; }
  set f(v: number) { this.c = (v - 32) * 5 / 9; }
  get celsius(): number { return this.c; }
}
const t = new Temp();
t.f = 212;
t.f += 18;
console.log(t.celsius, t.f);
outer: for (const x of s) { for (const y of s) { if (y === 1) continue outer; if (x === 2) break outer; console.log(x, y); } }
