import { go, Mutex, Channel } from "greent:threads";

// A map-reduce word count, a parallel merge sort and a pipeline with
// back pressure, each with its own way to share data.

type Pair<K, V> = readonly [K, V];

class Sharded<K extends string, V> {
  readonly #maps: { lock: Mutex; map: Map<K, V> }[];
  constructor(n: number) { this.#maps = Array.from({ length: n }, () => ({ lock: new Mutex(), map: new Map<K, V>() })); }
  #of(k: K) { let h = 0; for (let i = 0; i < k.length; i++) h = (h * 31 + k.charCodeAt(i)) >>> 0; return this.#maps[h % this.#maps.length]!; }
  async update(k: K, f: (old: V | undefined) => V): Promise<V> {
    const s = this.#of(k);
    return s.lock.run(async () => { const v = f(s.map.get(k)); s.map.set(k, v); return v; });
  }
  entries(): Pair<K, V>[] { return this.#maps.flatMap((s) => [...s.map]); }
}

const mapReduce = async <I, K extends string, V>(items: I[], map: (x: I) => Iterable<Pair<K, V>>, reduce: (a: V, b: V) => V, workers = 4): Promise<Map<K, V>> => {
  const out = new Sharded<K, V>(8);
  const todo = new Channel<I>(16);
  const all = Array.from({ length: workers }, () => go(async () => {
    let n = 0;
    for (let r = await todo.recv(); !r.done; r = await todo.recv()) {
      for (const [k, v] of map(r.value)) await out.update(k, (old) => (old === undefined ? v : reduce(old, v)));
      n++;
    }
    return n;
  }));
  for (const i of items) await todo.send(i);
  todo.close();
  const done = await Promise.all(all);
  console.log("items", done.reduce((a, b) => a + b, 0));
  return new Map(out.entries().sort(([a], [b]) => (a < b ? -1 : 1)));
};

const text = ["the cat and the dog", "a dog, a cat; the end", "and the cat"];
const words = await mapReduce(text, function* (line) { for (const w of line.match(/\w+/g) ?? []) yield [w, 1] as const; }, (a: number, b: number) => a + b);
console.log(words);
const longest = await mapReduce(text, (l) => l.split(/\W+/).map((w) => [w[0]!, w] as const), (a: string, b: string) => (b.length > a.length ? b : a), 2);
console.log([...longest.keys()].join(""), longest.get("e"));

const sort = async <T>(xs: T[], less: (a: T, b: T) => boolean, depth = 0): Promise<T[]> => {
  if (xs.length < 2) return xs.slice();
  const mid = xs.length >> 1;
  const half = (part: T[]) => (depth < 2 ? go(() => sort(part, less, depth + 1)) : sort(part, less, depth + 1));
  const [a, b] = await Promise.all([half(xs.slice(0, mid)), half(xs.slice(mid))]);
  const out: T[] = [];
  let i = 0, j = 0;
  while (i < a.length && j < b.length) out.push(less(b[j]!, a[i]!) ? b[j++]! : a[i++]!);
  return out.concat(a.slice(i), b.slice(j));
};
const nums = Array.from({ length: 200 }, (_, i) => (i * 7919) % 1009);
const sorted = await sort(nums, (a, b) => a < b);
console.log(sorted.slice(0, 5), sorted.every((x, i) => i === 0 || sorted[i - 1]! <= x));
console.log((await sort(["pear", "fig", "apple"], (a, b) => a.length < b.length)).join());

interface Stage<A, B> { name: string; run(a: A): B | Promise<B>; workers?: number }
const stage = <A, B>(input: Channel<A>, s: Stage<A, B>): Channel<B> => {
  const out = new Channel<B>(2);
  const ws = Array.from({ length: s.workers ?? 1 }, () => go(async () => {
    for (;;) { const r = await input.recv(); if (r.done) return; await out.send(await s.run(r.value)); }
  }));
  void Promise.all(ws).then(() => out.close());
  return out;
};
const source = new Channel<number>(1);
go(async () => { for (let i = 1; i <= 10; i++) await source.send(i); source.close(); });
const squared = stage(source, { name: "square", run: (n) => ({ n, sq: n * n }), workers: 3 });
const shown = stage(squared, { name: "show", run: async ({ n, sq }) => `${n}^2=${sq}` });
const lines: string[] = [];
for (let r = await shown.recv(); !r.done; r = await shown.recv()) lines.push(r.value);
console.log(lines.length, lines.sort((a, b) => parseInt(a) - parseInt(b)).join(" "));

const failed = await Promise.allSettled([go(async () => { throw new RangeError("worker"); }), go(() => 5)]);
for (const f of failed) console.log(f.status, f.status === "rejected" ? `${f.reason}` : f.value);
