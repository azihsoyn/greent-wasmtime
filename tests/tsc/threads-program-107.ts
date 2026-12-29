import { go, Mutex } from "greent:threads";

// Each call makes another class, which knows its own modulus.
function field(p: number) {
  return class Fp {
    static readonly ORDER = p;
    static readonly ONE = new Fp(1);
    static from(n: number) { return new Fp(n); }
    readonly v: number;
    constructor(v: number) { this.v = ((v % p) + p) % p; }
    mul(o: Fp) { return new Fp(this.v * o.v); }
    pow(n: number) {
      let r: Fp = Fp.ONE, b: Fp = this;
      while (n > 0) { if (n & 1) r = r.mul(b); b = b.mul(b); n >>= 1; }
      return r;
    }
    inv() { return this.pow(p - 2); }
  };
}

function counter(label: string) {
  let n = 0;
  return class { step(by: number) { n += by; return `${label}${n}`; } };
}

const fail = (name: string) => class extends Error { constructor(m: string) { super(m); this.name = name; } };
const Odd = fail("Odd"), Even = fail("Even");

const F101 = field(101);
const lock = new Mutex();
const Shared = counter("s");
const lines: string[] = new Array(8).fill("");

function work(id: number): void {
  const Own = field([7, 11, 13, 17][id % 4]);
  const Mine = counter("m");
  let ones = 0, own = 0, odd = 0, even = 0, last = "";
  for (let i = 1; i <= 1500; i++) {
    const a = F101.from(i);
    if (a.v !== 0 && a.mul(a.inv()).v === F101.ONE.v) ones++;
    const b = new Own(i);
    if (b instanceof Own && b.pow(Own.ORDER).v === b.v) own++;
    last = new Mine().step(i % 3);
    try {
      throw i % 2 ? new Odd("o" + i) : new Even("e" + i);
    } catch (e) {
      if (e instanceof Odd) odd++;
      else if (e instanceof Even && e.name === "Even") even++;
    }
    if (i % 100 === 0) lock.run(() => { new Shared().step(1); });
  }
  lines[id] = [id, ones, own, last, odd, even].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log(new Shared().step(0));
