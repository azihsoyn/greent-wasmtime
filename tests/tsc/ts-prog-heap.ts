// A priority queue, Dijkstra, a grid and a bitset.
class Heap<T> {
  readonly #xs: T[] = [];
  constructor(private_: (a: T, b: T) => number) { this.#less = private_; }
  readonly #less: (a: T, b: T) => number;
  get size(): number { return this.#xs.length; }
  push(...vs: T[]): number { for (const v of vs) { this.#xs.push(v); this.#up(this.#xs.length - 1); } return this.size; }
  pop(): T | undefined {
    const [top] = this.#xs;
    const last = this.#xs.pop();
    if (this.#xs.length > 0 && last !== undefined) { this.#xs[0] = last; this.#down(0); }
    return top;
  }
  #up(i: number) { while (i > 0) { const p = (i - 1) >> 1; if (this.#less(this.#xs[i], this.#xs[p]) >= 0) break; [this.#xs[i], this.#xs[p]] = [this.#xs[p], this.#xs[i]]; i = p; } }
  #down(i: number) {
    const n = this.#xs.length;
    for (;;) {
      let m = i;
      for (const c of [2 * i + 1, 2 * i + 2]) if (c < n && this.#less(this.#xs[c], this.#xs[m]) < 0) m = c;
      if (m === i) return;
      [this.#xs[i], this.#xs[m]] = [this.#xs[m], this.#xs[i]];
      i = m;
    }
  }
}
type Graph = Record<string, Partial<Record<string, number>>>;
const g: Graph = { a: { b: 7, c: 3 }, b: { d: 2 }, c: { b: 1, d: 8 }, d: {} };
function dijkstra(graph: Graph, from: string): Map<string, { dist: number; via?: string }> {
  const out = new Map<string, { dist: number; via?: string }>();
  const q = new Heap<[number, string, string?]>((a, b) => a[0] - b[0]);
  q.push([0, from]);
  while (q.size) {
    const [dist, at, via] = q.pop()!;
    if (out.has(at)) continue;
    out.set(at, via === undefined ? { dist } : { dist, via });
    for (const [to, w] of Object.entries(graph[at])) if (!out.has(to)) q.push([dist + w!, to, at]);
  }
  return out;
}
console.log(dijkstra(g, "a"));
const grid = ["#..", ".#.", "..#"].map((r) => [...r]);
const dirs = [[0, 1], [1, 0], [0, -1], [-1, 0]] as const;
const flood = (r: number, c: number): number => { if (grid[r]?.[c] !== ".") return 0; grid[r][c] = "x"; return dirs.reduce((n, [dr, dc]) => n + flood(r + dr, c + dc), 1); };
console.log(flood(0, 1), grid.map((r) => r.join("")).join("/"));
class Bits { private w: Uint32Array; constructor(n: number) { this.w = new Uint32Array(Math.ceil(n / 32)); } set(i: number) { this.w[i >>> 5] |= 1 << (i & 31); return this; } has(i: number) { return (this.w[i >>> 5] & (1 << (i & 31))) !== 0; } get count() { let n = 0; for (let v of this.w) { while (v) { v &= v - 1; n++; } } return n; } }
const b = new Bits(100).set(3).set(31).set(99); console.log(b.has(31), b.has(32), b.count);
const h = new Heap<string>((a, b) => a.localeCompare(b)); console.log(h.push("b", "c", "a"), h.pop(), h.pop(), h.pop(), h.pop());
