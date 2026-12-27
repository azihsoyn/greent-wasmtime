// An LRU cache, a trie, a heap and a union-find behind small interfaces.
interface Collection<T> extends Iterable<T> { readonly size: number; add(x: T): this; has(x: T): boolean }
abstract class Base<T> implements Collection<T> {
  abstract readonly size: number; abstract add(x: T): this; abstract has(x: T): boolean; abstract [Symbol.iterator](): Iterator<T>;
  addAll(...xs: Iterable<T>[]): this { for (const i of xs) for (const x of i) this.add(x); return this; }
  toArray(): T[] { return Array.from(this); }
  toString() { return `${this.constructor.name}(${[...this].join(", ")})`; }
}
class Heap<T> extends Base<T> {
  #xs: T[] = [];
  private readonly less: (a: T, b: T) => boolean;
  constructor(less: (a: T, b: T) => boolean = (a, b) => a < b) { super(); this.less = less; }
  get size() { return this.#xs.length; }
  has(x: T) { return this.#xs.includes(x); }
  add(x: T) { const h = this.#xs; let i = h.push(x) - 1; while (i > 0) { const p = (i - 1) >> 1; if (!this.less(h[i], h[p])) break; [h[i], h[p]] = [h[p], h[i]]; i = p; } return this; }
  pop(): T | undefined {
    const h = this.#xs, top = h[0], last = h.pop();
    if (h.length && last !== undefined) { h[0] = last; for (let i = 0; ;) { let m = i; for (const c of [2 * i + 1, 2 * i + 2]) if (c < h.length && this.less(h[c], h[m])) m = c; if (m === i) break; [h[i], h[m]] = [h[m], h[i]]; i = m; } }
    return top;
  }
  *[Symbol.iterator]() { const c = new Heap<T>(this.less); c.#xs = [...this.#xs]; for (let x = c.pop(); x !== undefined; x = c.pop()) yield x; }
}
class Trie extends Base<string> {
  private root: TrieNode = { next: {}, end: false }; size = 0;
  add(w: string) { let n = this.root; for (const c of w) n = n.next[c] ??= { next: {}, end: false }; if (!n.end) { n.end = true; this.size++; } return this; }
  private at(p: string) { let n: TrieNode | undefined = this.root; for (const c of p) if (!(n = n.next[c])) return; return n; }
  has(w: string) { return this.at(w)?.end ?? false; }
  *startingWith(p: string): Generator<string> { const n = this.at(p); if (n) yield* Trie.walk(n, p); }
  private static *walk(n: TrieNode, p: string): Generator<string> { if (n.end) yield p; for (const c of Object.keys(n.next).sort()) yield* Trie.walk(n.next[c]!, p + c); }
  [Symbol.iterator]() { return this.startingWith(""); }
}
interface TrieNode { next: { [c: string]: TrieNode | undefined }; end: boolean }
class LRU<K, V> {
  private m = new Map<K, V>(); hits = 0; misses = 0;
  readonly max: number; private onEvict?: (k: K, v: V) => void;
  constructor(max: number, onEvict?: (k: K, v: V) => void) { this.max = max; this.onEvict = onEvict; }
  get(k: K, make: (k: K) => V): V { if (this.m.has(k)) { const v = this.m.get(k)!; this.m.delete(k); this.m.set(k, v); this.hits++; return v; } this.misses++; const v = make(k); this.m.set(k, v); if (this.m.size > this.max) { const [old] = this.m.keys(); const ov = this.m.get(old)!; this.m.delete(old); this.onEvict?.(old, ov); } return v; }
  get stats() { const { hits, misses } = this; return { hits, misses, rate: +(hits / (hits + misses || 1)).toFixed(2) }; }
}
class DisjointSet<T> { #p = new Map<T, T>(); find(x: T): T { const p = this.#p.get(x) ?? x; if (p === x) { this.#p.set(x, x); return x; } const r = this.find(p); this.#p.set(x, r); return r; } union(a: T, b: T) { this.#p.set(this.find(a), this.find(b)); return this; } groups() { const g = new Map<T, T[]>(); for (const x of this.#p.keys()) { const r = this.find(x); g.set(r, [...(g.get(r) ?? []), x]); } return [...g.values()]; } }
const h = new Heap<number>().addAll([5, 3, 8], new Set([1, 9]));
console.log(String(h), h.size, h.pop(), h.toArray(), h.has(9));
const byLen = new Heap<string>((a, b) => a.length < b.length).addAll(["ccc", "a", "bb"]);
console.log(`${byLen}`, [...byLen].map((s) => s.length));
const t = new Trie().addAll("to tea ten i in inn".split(" "));
console.log(t.size, [...t], [...t.startingWith("te")], t.has("te"), t.has("ten"), Math.max(...[...t].map((w) => w.length)));
const evicted: [string, number][] = [];
const c = new LRU<string, number>(2, (k, v) => evicted.push([k, v]));
for (const k of "abacabd") c.get(k, (k) => k.charCodeAt(0));
console.log(c.stats, evicted);
console.log(new DisjointSet<string>().union("a", "b").union("c", "d").union("b", "c").union("x", "y").groups());
const sizes = <T,>(c: Collection<T>, x: T) => [c.size, c.add(x).size, c.has(x), [...c].length]; console.log(sizes(h, 4), sizes(t, "zoo"), h instanceof Base);
