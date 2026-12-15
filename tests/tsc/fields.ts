// Number fields: those that only ever hold int32s are i32s, the rest f64s.

const BIG = 0x40000000;

class Flags {
  bits: number = 0;
  count: number = 0;
  neg: number;
  constructor() {
    this.neg = 0;
  }
  set(b: number): void {
    this.bits = this.bits | b;
  }
  clear(b: number): void {
    this.bits = this.bits & ~b;
  }
  bump(): void {
    this.count++;
  }
}

class Base {
  v: number = 1;
  w: number = 7;
}

class Half extends Base {
  halve(): void {
    this.v = this.v / 2;
  }
  shift(): void {
    this.w = this.w << 1;
  }
}

// Reads an i32 field in a pure function: the integer version overflows and
// falls back to the f64 one.
function twice(f: Flags): number {
  return f.bits + f.bits;
}

const f = new Flags();
f.set(BIG);
f.set(BIG >> 1);
console.log(f.bits, f.bits + f.bits, twice(f), f.bits * 4, -f.bits);
f.clear(BIG);
console.log(f.bits, f.bits > 1, f.bits == BIG >> 1);
// -0 from an i32 field that holds 0.
console.log(1 / -f.neg);
for (let i = 0; i < 3; i++) f.bump();
f.count = 2147483647;
f.bump();
console.log(f.count);
const h = new Half();
h.halve();
h.halve();
for (let i = 0; i < 31; i++) h.shift();
console.log(h.v, h.w, h.v + h.w);
const g = h.w > 0 ? h.w : 0.5;
console.log(g);
