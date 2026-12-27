// Matrices, complex numbers, a fast Fourier transform and statistics.
type Vec<N extends number> = number[] & { length: N };
class Complex {
  static readonly ZERO = new Complex(0, 0);
  readonly re: number; readonly im: number;
  constructor(re: number, im = 0) { this.re = re; this.im = im; }
  static polar(r: number, a: number) { return new Complex(r * Math.cos(a), r * Math.sin(a)); }
  add({ re, im }: Complex) { return new Complex(this.re + re, this.im + im); }
  sub(o: Complex) { return new Complex(this.re - o.re, this.im - o.im); }
  mul(o: Complex | number) { return typeof o === "number" ? new Complex(this.re * o, this.im * o) : new Complex(this.re * o.re - this.im * o.im, this.re * o.im + this.im * o.re); }
  get abs() { return Math.hypot(this.re, this.im); }
  toString() { const f = (n: number) => String(+n.toFixed(3)); return this.im === 0 ? f(this.re) : `${f(this.re)}${this.im < 0 ? "-" : "+"}${f(Math.abs(this.im))}i`; }
  [Symbol.toPrimitive](hint: "number" | "string" | "default") { return hint === "number" ? this.abs : this.toString(); }
}
function fft(xs: readonly Complex[], sign: 1 | -1 = -1): Complex[] {
  const n = xs.length; if (n === 1) return [...xs]; if (n & 1) throw new RangeError("not a power of two");
  const [even, odd] = [0, 1].map((k) => fft(xs.filter((_, i) => i % 2 === k), sign));
  const out = new Array<Complex>(n);
  for (let k = 0; k < n / 2; k++) { const t = Complex.polar(1, (sign * 2 * Math.PI * k) / n).mul(odd[k]); out[k] = even[k].add(t); out[k + n / 2] = even[k].sub(t); }
  return out;
}
class Matrix {
  readonly rows: number; readonly cols: number; readonly data: Float64Array;
  constructor(rows: number, cols: number, f: ((r: number, c: number) => number) | ArrayLike<number> = () => 0) { this.rows = rows; this.cols = cols; this.data = typeof f === "function" ? Float64Array.from({ length: rows * cols }, (_, i) => f(Math.floor(i / cols), i % cols)) : Float64Array.from(f); }
  static identity(n: number) { return new Matrix(n, n, (r, c) => +(r === c)); }
  at(r: number, c: number) { return this.data[r * this.cols + c]; }
  times(o: Matrix) { if (this.cols !== o.rows) throw new TypeError(`${this.rows}x${this.cols} * ${o.rows}x${o.cols}`); return new Matrix(this.rows, o.cols, (r, c) => { let s = 0; for (let k = 0; k < this.cols; k++) s += this.at(r, k) * o.at(k, c); return s; }); }
  get T() { return new Matrix(this.cols, this.rows, (r, c) => this.at(c, r)); }
  pow(n: number): Matrix { return n === 0 ? Matrix.identity(this.rows) : n % 2 ? this.times(this.pow(n - 1)) : ((h) => h.times(h))(this.pow(n / 2)); }
  det(): number { const a = [...this], n = this.rows; let d = 1; for (let i = 0; i < n; i++) { const p = a.findIndex((r, j) => j >= i && Math.abs(r[i]) > 1e-12); if (p < 0) return 0; if (p !== i) { [a[i], a[p]] = [a[p], a[i]]; d = -d; } d *= a[i][i]; for (let j = i + 1; j < n; j++) { const f = a[j][i] / a[i][i]; a[j] = a[j].map((x, k) => x - f * a[i][k]); } } return d; }
  *[Symbol.iterator]() { for (let r = 0; r < this.rows; r++) yield Array.from(this.data.subarray(r * this.cols, (r + 1) * this.cols)); }
  toString() { const cells = [...this].map((r) => r.map((x) => String(+x.toFixed(2)))); const w = Math.max(...cells.flat().map((s) => s.length)); return cells.map((r) => r.map((s) => s.padStart(w)).join(" ")).join("\n"); }
}
const signal = Array.from({ length: 8 }, (_, i) => new Complex(Math.sin((2 * Math.PI * i) / 8) + 0.5));
const spectrum = fft(signal);
console.log(spectrum.map(String).join(" | "), spectrum.map((c) => +c.abs.toFixed(2)));
console.log(fft(spectrum, 1).map((c) => c.mul(1 / 8)).map((c, i) => Math.abs(+c.sub(signal[i])) < 1e-9).every(Boolean));
const fib = new Matrix(2, 2, [1, 1, 1, 0]); console.log(String(fib.pow(30)), fib.pow(30).at(0, 1));
const m = new Matrix(3, 3, [2, -1, 0, -1, 2, -1, 0, -1, 2]); console.log(`${m.times(m.T)}`, m.det().toFixed(3), new Matrix(2, 3).T.rows);
try { m.times(fib); } catch (e) { console.log(e instanceof TypeError, (e as Error).message); }
const stats = (xs: readonly number[]) => { const n = xs.length, mean = xs.reduce((a, b) => a + b, 0) / n, s = [...xs].sort((a, b) => a - b); const q = (p: number) => { const i = (n - 1) * p, l = Math.floor(i); return s[l] + (s[Math.min(l + 1, n - 1)] - s[l]) * (i - l); }; return { mean, sd: Math.sqrt(xs.reduce((a, x) => a + (x - mean) ** 2, 0) / (n - 1)), quartiles: [0.25, 0.5, 0.75].map(q) as [number, number, number] }; };
const v: Vec<3> = [3, 1, 2] as Vec<3>; const { mean, sd, quartiles: [q1, med, q3] } = stats([...v, 10, 4]); console.log(mean, sd.toFixed(4), q1, med, q3, `${new Complex(3, 4)}`, +new Complex(3, 4), new Complex(1, -2) + "!");
