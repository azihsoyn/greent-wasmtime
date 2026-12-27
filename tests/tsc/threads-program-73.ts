// Exact arithmetic and puzzles: rationals on BigInt, polynomials, symbolic derivatives, matrices, a Sudoku solver, the game of life on typed arrays and a permutation group, split over threads.
import { go } from "greent:threads";

const gcd = (a: bigint, b: bigint): bigint => (b === 0n ? (a < 0n ? -a : a) : gcd(b, a % b));
class Rational {
  static readonly ZERO = new Rational(0n);
  static readonly ONE = new Rational(1n);
  readonly n: bigint;
  readonly d: bigint;
  constructor(n: bigint | number, d: bigint | number = 1n) {
    const [a, b] = [BigInt(n), BigInt(d)];
    if (!b) throw new RangeError("division by zero");
    const g = gcd(a, b) * (b < 0n ? -1n : 1n);
    this.n = a / g;
    this.d = b / g;
  }
  static of(x: Rational | number | string): Rational {
    if (x instanceof Rational) return x;
    if (typeof x === "number") return Number.isInteger(x) ? new Rational(x) : Rational.of(String(x));
    const m = /^(-?\d+)(?:\/(\d+)|\.(\d+))?$/.exec(x);
    if (!m) throw new SyntaxError(`${x} is no number`);
    const [, whole, below, part] = m;
    return part !== undefined ? new Rational(BigInt(whole! + part), 10n ** BigInt(part.length)) : new Rational(BigInt(whole!), BigInt(below ?? 1));
  }
  plus(o: Rational) { return new Rational(this.n * o.d + o.n * this.d, this.d * o.d); }
  minus(o: Rational) { return this.plus(o.times(-1)); }
  times(o: Rational | number) { const r = Rational.of(o); return new Rational(this.n * r.n, this.d * r.d); }
  over(o: Rational) { return new Rational(this.n * o.d, this.d * o.n); }
  pow(k: number): Rational { return k < 0 ? Rational.ONE.over(this.pow(-k)) : new Rational(this.n ** BigInt(k), this.d ** BigInt(k)); }
  equals(o: Rational) { return this.n === o.n && this.d === o.d; }
  compare(o: Rational) { const x = this.n * o.d - o.n * this.d; return x < 0n ? -1 : x > 0n ? 1 : 0; }
  valueOf() { return Number(this.n) / Number(this.d); }
  toString() { return this.d === 1n ? `${this.n}` : `${this.n}/${this.d}`; }
  toJSON() { return this.toString(); }
  [Symbol.toPrimitive](hint: "number" | "string" | "default") { return hint === "number" ? this.valueOf() : this.toString(); }
}
const q = (s: TemplateStringsArray, ...xs: (number | bigint)[]) => Rational.of(String.raw(s, ...xs));
console.log(`${q`1/3`.plus(q`1/6`)}`, +q`-7/${2}`, q`0.125`.toString(), JSON.stringify({ x: q`4/8` }), [q`1/2`, q`1/3`, q`3/4`].sort((a, b) => a.compare(b)).join(" "), q`2/3`.pow(-3) + "");
const bernoulli = (n: number): Rational => {
  const a: Rational[] = [];
  for (let m = 0; m <= n; m++) { a[m] = new Rational(1, m + 1); for (let j = m; j >= 1; j--) a[j - 1] = a[j - 1]!.minus(a[j]!).times(j); }
  return a[0]!;
};
console.log([0, 1, 2, 4, 6, 8, 10, 12].map((n) => bernoulli(n).toString()));

// ---- Symbols
type Op = "+" | "*" | "^";
type Sym = number | "x" | readonly [op: Op, l: Sym, r: Sym] | { readonly fn: "sin" | "cos" | "exp" | "ln"; readonly of: Sym };
const isPair = (e: Sym): e is readonly [Op, Sym, Sym] => Array.isArray(e);
const same = (a: Sym, b: Sym): boolean => a === b || (isPair(a) && isPair(b) ? a.every((x, i) => (i ? same(x as Sym, b[i] as Sym) : x === b[0])) : typeof a === "object" && typeof b === "object" && !isPair(a) && !isPair(b) && a.fn === b.fn && same(a.of, b.of));
function tidy(e: Sym): Sym {
  if (typeof e !== "object") return e;
  if (!isPair(e)) { const of = tidy(e.of); return e.fn === "exp" && of === 0 ? 1 : e.fn === "ln" && of === 1 ? 0 : { fn: e.fn, of }; }
  const [op, l, r] = [e[0], tidy(e[1]), tidy(e[2])] as const;
  if (typeof l === "number" && typeof r === "number") return op === "+" ? l + r : op === "*" ? l * r : l ** r;
  switch (op) {
    case "+": return l === 0 ? r : r === 0 ? l : same(l, r) ? tidy(["*", 2, l]) : [op, l, r];
    case "*": return l === 0 || r === 0 ? 0 : l === 1 ? r : r === 1 ? l : typeof r === "number" ? [op, r, l] : [op, l, r];
    case "^": return r === 0 ? 1 : r === 1 ? l : [op, l, r];
  }
}
const derive = (e: Sym): Sym => {
  if (e === "x") return 1;
  if (typeof e === "number") return 0;
  if (isPair(e)) {
    const [op, l, r] = e;
    if (op === "+") return [op, derive(l), derive(r)];
    if (op === "*") return ["+", ["*", derive(l), r], ["*", l, derive(r)]];
    return typeof r === "number" ? ["*", ["*", r, ["^", l, r - 1]], derive(l)] : ["*", e, ["+", ["*", derive(r), { fn: "ln", of: l }], ["*", r, ["*", derive(l), ["^", l, -1]]]]];
  }
  const outer: Record<typeof e.fn, Sym> = { sin: { fn: "cos", of: e.of }, cos: ["*", -1, { fn: "sin", of: e.of }], exp: e, ln: ["^", e.of, -1] };
  return ["*", outer[e.fn], derive(e.of)];
};
const PRECEDENCE = { "+": 1, "*": 2, "^": 3 } as const satisfies Record<Op, number>;
const show = (e: Sym, around = 0): string => {
  if (typeof e !== "object") return `${e}`;
  if (!isPair(e)) return `${e.fn}(${show(e.of)})`;
  const own = PRECEDENCE[e[0]], s = `${show(e[1], own)}${e[0] === "+" ? " + " : e[0]}${show(e[2], own)}`;
  return own < around ? `(${s})` : s;
};
const value = (e: Sym, x: number): number => (e === "x" ? x : typeof e === "number" ? e : isPair(e) ? { "+": (a: number, b: number) => a + b, "*": (a: number, b: number) => a * b, "^": Math.pow }[e[0]](value(e[1], x), value(e[2], x)) : { sin: Math.sin, cos: Math.cos, exp: Math.exp, ln: Math.log }[e.fn](value(e.of, x)));
for (const e of [["^", "x", 3], ["*", "x", { fn: "sin", of: ["*", 2, "x"] }], { fn: "exp", of: ["^", "x", 2] }, ["^", "x", "x"], ["+", "x", ["*", 1, "x"]]] as Sym[]) {
  const d = tidy(derive(e)), h = 1e-5, x = 1.3, slope = (value(e, x + h) - value(e, x - h)) / (2 * h);
  console.log(show(tidy(e)), "->", show(d), Math.abs(value(d, x) - slope) < 1e-6);
}

// ---- Matrices of anything with a ring
interface Ring<T> { zero: T; one: T; add(a: T, b: T): T; mul(a: T, b: T): T }
const RATIONALS: Ring<Rational> = { zero: Rational.ZERO, one: Rational.ONE, add: (a, b) => a.plus(b), mul: (a, b) => a.times(b) };
const modulo = (m: number): Ring<number> => ({ zero: 0, one: 1, add: (a, b) => (a + b) % m, mul: (a, b) => (a * b) % m });
class Matrix<T> implements Iterable<readonly T[]> {
  readonly rows: readonly (readonly T[])[];
  readonly #ring: Ring<T>;
  constructor(ring: Ring<T>, rows: readonly (readonly T[])[]) { this.#ring = ring; this.rows = rows; }
  static identity<T>(ring: Ring<T>, n: number) { return new Matrix(ring, Array.from({ length: n }, (_, i) => Array.from({ length: n }, (_, j) => (i === j ? ring.one : ring.zero)))); }
  times(o: Matrix<T>): Matrix<T> { const { add, mul, zero } = this.#ring; return new Matrix(this.#ring, this.rows.map((r) => o.rows[0]!.map((_, j) => r.reduce((sum, v, k) => add(sum, mul(v, o.rows[k]![j]!)), zero)))); }
  power(k: number): Matrix<T> { let out = Matrix.identity(this.#ring, this.rows.length), b: Matrix<T> = this; for (; k; k >>= 1) { if (k & 1) out = out.times(b); b = b.times(b); } return out; }
  *[Symbol.iterator]() { yield* this.rows; }
}
const third = new Matrix(RATIONALS, [[q`1/2`, q`1/3`], [q`1/4`, q`1/5`]]).power(3);
console.log([...third].map(([a, b]) => `${a} ${b}`), new Matrix(modulo(1_000_007), [[1, 1], [1, 0]]).power(1000).rows[0]);

// ---- Sudoku with bit sets
const solve = (puzzle: string): { grid: string; steps: number } | null => {
  const cells = Uint8Array.from(puzzle, (c) => (c === "." ? 0 : +c)), rows = new Uint16Array(9), cols = new Uint16Array(9), boxes = new Uint16Array(9);
  const box = (i: number) => ((i / 27) | 0) * 3 + (((i % 9) / 3) | 0);
  const flip = (i: number, v: number) => { const bit = 1 << v; rows[(i / 9) | 0]! ^= bit; cols[i % 9]! ^= bit; boxes[box(i)]! ^= bit; };
  cells.forEach((v, i) => v && flip(i, v));
  let steps = 0;
  const next = (): boolean => {
    steps++;
    let best = -1, left = 0, fewest = 10;
    for (let i = 0; i < 81; i++) {
      if (cells[i]) continue;
      const free = ~(rows[(i / 9) | 0]! | cols[i % 9]! | boxes[box(i)]!) & 0x3fe;
      let n = 0;
      for (let b = free; b; b &= b - 1) n++;
      if (n < fewest) [best, left, fewest] = [i, free, n];
    }
    if (best < 0) return true;
    for (let v = 1; v <= 9; v++) {
      if (!(left & (1 << v))) continue;
      flip(best, v); cells[best] = v;
      if (next()) return true;
      flip(best, v); cells[best] = 0;
    }
    return false;
  };
  return next() ? { grid: cells.join(""), steps } : null;
};
const PUZZLES = ["53..7....6..195....98....6.8...6...34..8.3..17...2...6.6....28....419..5....8..79", "8..........36......7..9.2...5...7.......457.....1...3...1....68..85...1..9....4..", "11......................................................................." + "........"];
console.log(await Promise.all(PUZZLES.map((p, i) => go(() => (i === 2 ? null : solve(p))))));

// ---- Life
class Life {
  #now: Uint8Array;
  readonly #w: number;
  constructor(w: number, on: readonly (readonly [number, number])[]) { this.#w = w; this.#now = new Uint8Array(w * w); for (const [x, y] of on) this.#now[y * w + x] = 1; }
  step(): this {
    const w = this.#w, now = this.#now, next = new Uint8Array(w * w);
    for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) {
      let n = -now[y * w + x]!;
      for (const dy of [w - 1, 0, 1]) for (const dx of [w - 1, 0, 1]) n += now[((y + dy) % w) * w + ((x + dx) % w)]!;
      next[y * w + x] = Number(n === 3 || (n === 2 && now[y * w + x] === 1));
    }
    this.#now = next;
    return this;
  }
  get alive() { return this.#now.reduce((n, v) => n + v, 0); }
  toString() { return Array.from({ length: this.#w }, (_, y) => [...this.#now.subarray(y * this.#w, (y + 1) * this.#w)].map((v) => " #"[v]).join("").trimEnd()).join("\n").replace(/^\n+|\n+$/g, ""); }
}
const glider = [[1, 0], [2, 1], [0, 2], [1, 2], [2, 2]] as const;
console.log(String(new Life(8, glider).step().step()));
const runs = await Promise.all([10, 20, 30, 40].map((n) => go(() => { const l = new Life(24, [...glider, [10, 10], [11, 10], [12, 10], [11, 11]]); for (let i = 0; i < n; i++) l.step(); return [n, l.alive] as const; })));
console.log(Object.fromEntries(runs), new Map(runs));

// ---- Permutations
type Perm = readonly number[];
const compose = (a: Perm, b: Perm): Perm => b.map((i) => a[i]!);
const cycles = (p: Perm): string => { const seen = new Set<number>(); let out = ""; for (const [i] of p.entries()) { if (seen.has(i)) continue; const c: number[] = []; for (let j = i; !seen.has(j); j = p[j]!) { seen.add(j); c.push(j); } if (c.length > 1) out += `(${c.join(" ")})`; } return out || "()"; };
const generate = (...gens: Perm[]): Map<string, Perm> => { const all = new Map<string, Perm>([[gens[0]!.map((_, i) => i).join(), gens[0]!.map((_, i) => i)]]); for (const p of all.values()) for (const g of gens) { const n = compose(g, p), k = n.join(); if (!all.has(k)) all.set(k, n); } return all; };
const d4 = generate([1, 2, 3, 0], [3, 2, 1, 0]);
console.log(d4.size, [...d4.values()].map(cycles).sort(), generate([1, 2, 3, 4, 0], [1, 0, 2, 3, 4]).size);
