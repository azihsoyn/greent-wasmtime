// Matrices, statistics, a regression, a random generator with a seed, and a small neural network, with plain arrays and typed ones.
const rng = (seed: number) => () => { seed |= 0; seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
class Matrix {
  readonly rows: number; readonly cols: number; readonly data: Float64Array;
  constructor(rows: number, cols: number, data?: ArrayLike<number>) { this.rows = rows; this.cols = cols; this.data = data ? Float64Array.from(data) : new Float64Array(rows * cols); }
  static of(xs: readonly (readonly number[])[]) { return new Matrix(xs.length, xs[0]?.length ?? 0, xs.flat()); }
  static random(r: number, c: number, next: () => number) { return new Matrix(r, c).map(() => next() * 2 - 1); }
  at(i: number, j: number) { return this.data[i * this.cols + j]!; }
  map(f: (x: number, i: number, j: number) => number) { const m = new Matrix(this.rows, this.cols); for (let k = 0; k < this.data.length; k++) m.data[k] = f(this.data[k]!, Math.floor(k / this.cols), k % this.cols); return m; }
  zip(o: Matrix, f: (a: number, b: number) => number) { if (o.rows !== this.rows || o.cols !== this.cols) throw new RangeError(`${this} and ${o} differ`); return this.map((x, i, j) => f(x, o.at(i, j))); }
  mul(o: Matrix) { if (this.cols !== o.rows) throw new RangeError(`cannot multiply ${this} by ${o}`); const m = new Matrix(this.rows, o.cols); for (let i = 0; i < this.rows; i++) for (let k = 0; k < this.cols; k++) { const a = this.at(i, k); for (let j = 0; j < o.cols; j++) m.data[i * o.cols + j]! += a * o.at(k, j); } return m; }
  get t() { const m = new Matrix(this.cols, this.rows); for (let i = 0; i < this.rows; i++) for (let j = 0; j < this.cols; j++) m.data[j * this.rows + i] = this.at(i, j); return m; }
  solve(b: Matrix) { const n = this.rows, a = Array.from({ length: n }, (_, i) => [...Array.from({ length: n }, (_, j) => this.at(i, j)), b.at(i, 0)]); for (let c = 0; c < n; c++) { let p = c; for (let r = c + 1; r < n; r++) if (Math.abs(a[r]![c]!) > Math.abs(a[p]![c]!)) p = r; [a[c], a[p]] = [a[p]!, a[c]!]; if (!a[c]![c]) throw new Error("singular"); for (let r = 0; r < n; r++) if (r !== c) { const f = a[r]![c]! / a[c]![c]!; for (let k = c; k <= n; k++) a[r]![k]! -= f * a[c]![k]!; } } return a.map((r, i) => r[n]! / r[i]!); }
  toString() { return `Matrix(${this.rows}x${this.cols})`; }
  toArray() { return Array.from({ length: this.rows }, (_, i) => [...this.data.subarray(i * this.cols, (i + 1) * this.cols)]); }
}
const a = Matrix.of([[2, 1], [1, 3]]); console.log(a.mul(a.t).toArray(), a.solve(Matrix.of([[3], [5]])).map(x => +x.toFixed(6)), `${a}`); try { a.mul(new Matrix(3, 1)); } catch (e) { console.log(`${e}`); }
const stats = (xs: number[]) => { const n = xs.length, mean = xs.reduce((a, b) => a + b, 0) / n, s = xs.toSorted((a, b) => a - b), q = (p: number) => { const i = (n - 1) * p, lo = Math.floor(i); return s[lo]! + ((s[lo + 1] ?? s[lo]!) - s[lo]!) * (i - lo); }; return { n, mean, sd: Math.sqrt(xs.reduce((t, x) => t + (x - mean) ** 2, 0) / (n - 1)), min: s[0]!, median: q(0.5), p90: q(0.9), max: s.at(-1)! }; };
const next = rng(42); const xs = Array.from({ length: 200 }, () => next()), st = stats(xs); console.log(Object.fromEntries(Object.entries(st).map(([k, v]) => [k, Math.round(v * 1e6) / 1e6])));
const ys = xs.map(x => 3 * x - 1 + (next() - 0.5) / 10), X = Matrix.of(xs.map(x => [1, x])), Y = new Matrix(ys.length, 1, ys); console.log(X.t.mul(X).solve(X.t.mul(Y)).map(x => x.toFixed(2)));
const sig = (x: number) => 1 / (1 + Math.exp(-x)); let w1 = Matrix.random(3, 8, next), w2 = Matrix.random(8, 1, next); const inp = Matrix.of([[0, 0, 1], [0, 1, 1], [1, 0, 1], [1, 1, 1]]), out = Matrix.of([[0], [1], [1], [0]]);
for (let e = 0; e < 4000; e++) { const h = inp.mul(w1).map(sig), o = h.mul(w2).map(sig), dO = out.zip(o, (y, p) => y - p).zip(o, (e, p) => e * p * (1 - p)), dH = dO.mul(w2.t).zip(h, (e, p) => e * p * (1 - p)); w2 = w2.zip(h.t.mul(dO), (w, d) => w + d); w1 = w1.zip(inp.t.mul(dH), (w, d) => w + d); }
console.log([...inp.mul(w1).map(sig).mul(w2).map(sig).data].map(x => Math.round(x)), w1.data.length + w2.data.length);
const hist = new Uint32Array(5); for (const x of xs) hist[Math.min(4, Math.floor(x * 5))]!++; console.log(hist, hist.reduce((a, b) => a + b));
export {};
