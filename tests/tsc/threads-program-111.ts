// Classes that functions make, in tasks on all cores: each has static fields
// of its own that change, and one that is declared after the first instance.
// Each task also uses a field of `bigint`s as one of `any`.
import { go, Mutex } from "greent:threads";

interface Ring<T> { ZERO: T; ONE: T; mul(a: T, b: T): T; invert: (list: T[]) => T[]; is0(x: T): boolean }

function ring(p: bigint): Ring<bigint> {
  const pow = (x: bigint): bigint => { let r = 1n, e = p - 2n; while (e > 0n) { if (e & 1n) r = (r * x) % p; x = (x * x) % p; e >>= 1n; } return r; };
  return { ZERO: 0n, ONE: 1n, mul: (a, b) => (a * b) % p, invert: (list) => list.map((x) => pow(x)), is0: (x) => x === 0n };
}

function made(p: bigint) {
  const R = ring(p);
  class P {
    static readonly BASE = new P(2n);
    static readonly ZERO = new P(R.ZERO);
    static count = 0;
    static names: string[] = [];
    readonly x: bigint;
    constructor(x: bigint) { this.x = x; }
    next(): P { P.count++; return new P(R.mul(this.x, P.BASE.x)); }
    is0(): boolean { return this.x === P.ZERO.x; }
    static of(x: number): P { P.names.push("n" + x); return new P(BigInt(x) % p); }
  }
  return P;
}

// The product of a list with its inverses, of any ring.
function check(R: Ring<any>, list: any[]): boolean {
  const inverses = R.invert(list);
  return list.every((x, i) => R.is0(x) || R.mul(x, inverses[i]) === R.ONE);
}

const primes = [101n, 103n, 107n, 109n, 113n, 127n, 131n, 137n];
const shared = made(139n);
const lock = new Mutex();
const lines: string[] = new Array(8).fill("");

function work(id: number): void {
  const A = made(primes[id]), B = made(primes[7 - id]);
  let a = A.of(id + 3), b = B.of(id + 4);
  for (let i = 0; i < 3000 + id; i++) a = a.next();
  for (let i = 0; i < 1000 + id; i++) b = b.next();
  for (let i = 0; i < 500; i++) lock.run(() => { shared.count += 1; });
  lock.run(() => { shared.of(id); });
  const right = check(ring(primes[id]), Array.from({ length: 200 }, (_, i) => BigInt(i) % primes[id]));
  lines[id] = [id, a.x, b.x, A.count, B.count, A.names.join(), A.BASE.is0(), A.ZERO.is0(), a instanceof A, a instanceof B, right].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log(shared.count, shared.names.sort().join(" "));
