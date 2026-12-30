// Classes as values with their static members, in tasks on all cores. Each
// task makes its own class in a function and shares one that is at the top.
import { go, Mutex } from "greent:threads";

interface Point { readonly x: bigint; readonly y: bigint; add(o: Point): Point; double(): Point; equals(o: Point): boolean }
interface Curve { new (x: bigint, y: bigint): Point; readonly ZERO: Point; readonly BASE: Point; readonly order: number; label(): string }

class Table<P extends Point, C extends { ZERO: P; BASE: P }> {
  readonly c: C;
  readonly seen = new Map<number, P>();
  constructor(c: C) { this.c = c; }
  times(p: P, n: number, add: (a: P, b: P) => P): P {
    let r = this.c.ZERO, d = p;
    while (n > 0) { if (n & 1) r = add(r, d); d = add(d, d); n >>= 1; }
    this.seen.set(n, r);
    return r;
  }
}

// Points on a line modulo p: enough for a group.
function line(p: bigint, slope: bigint): Curve {
  const mod = (a: bigint): bigint => ((a % p) + p) % p;
  function check(o: unknown): void { if (!(o instanceof P)) throw new TypeError("a point of another line"); }
  class P implements Point {
    static readonly ZERO = new P(0n, 0n);
    static readonly BASE = new P(1n, slope);
    static readonly order: number = Number(p);
    static label(): string { return "line " + p + " with " + table.c.BASE.y; }
    readonly x: bigint;
    readonly y: bigint;
    constructor(x: bigint, y: bigint) { this.x = mod(x); this.y = mod(y); }
    add(o: Point): P { check(o); return new P(this.x + o.x, this.y + o.y); }
    double(): P { return table.times(this, 2, (a, b) => a.add(b)); }
    equals(o: Point): boolean { check(o); return this.x === o.x && this.y === o.y; }
  }
  const table = new Table<P, { ZERO: P; BASE: P }>(P);
  return P;
}

const shared = line(1009n, 7n);
const lock = new Mutex();
const counts = new Map<string, number>();
const lines: string[] = new Array(8).fill("");

function walk(c: Curve, n: number): Point {
  let at = c.ZERO;
  for (let i = 0; i < n; i++) at = i % 5 === 0 ? at.double() : at.add(c.BASE);
  return at;
}

function work(id: number): void {
  const own = line(BigInt(97 + 2 * id), BigInt(id + 2));
  const a = walk(own, 2000 + id), b = walk(shared, 1500 + id);
  let mixed = "";
  try { a.add(b); } catch (e) { mixed = (e as Error).message; }
  for (const c of [own, shared]) {
    const at = new c(5n, 6n);
    lock.run(() => { counts.set(c.label(), (counts.get(c.label()) ?? 0) + Number(at.x) + c.order); });
    if (!(at instanceof c)) throw new Error("not its own");
  }
  lines[id] = [id, a.x, a.y, b.x, b.y, b.equals(walk(shared, 1500 + id)), a instanceof shared, mixed].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log([...counts].sort((a, b) => (a[0] < b[0] ? -1 : 1)).map((e) => e.join(": ")).join("\n"));
