
// --- `BigInt64Array` and `BigUint64Array`, one class for each, made from
// `big_array.ts`. The elements are in an `ArrayBuffer`, as two words each.
abstract class __BigTyped extends __Iterable<__BigInt> {
  length: number = 0;
  start: number = 0;
  made: ArrayBuffer | null = null;
  room(n: number): void {
    if (!(n >= 0 && n <= 268435455)) throw new RangeError("Invalid typed array length: " + n);
    n = Math.trunc(n);
    this.made = new ArrayBuffer(n * 8);
    this.made.use(8);
    this.length = n | 0;
  }
  __of(low: number, high: number): __BigInt { throw new Error("no elements"); }
  __big(i: number): __BigInt {
    const b = this.buffer, w = (this.start + i) * 2;
    return this.__of(b.word(w), b.word(w + 1));
  }
  __item(i: number): __BigInt | undefined { return i >= 0 && i < this.length && Math.floor(i) === i ? this.__big(i) : undefined; }
  __put(i: number, x: __BigInt): __BigInt {
    if (i >= 0 && i < this.length && Math.floor(i) === i) {
      const b = this.buffer, w = (this.start + i) * 2;
      b.setWord(w, __bigLow(x));
      b.setWord(w + 1, __bigHigh(x));
    }
    return x;
  }
  copy(to: number, from: __BigTyped, at: number): void {
    const b = this.buffer, c = from.buffer, w = (this.start + to) * 2, v = (from.start + at) * 2;
    const low = c.word(v), high = c.word(v + 1);
    b.setWord(w, low);
    b.setWord(w + 1, high);
  }
  __items(): __BigInt[] {
    const all: __BigInt[] = [];
    for (let i = 0; i < this.length; i++) all.push(this.__big(i));
    return all;
  }
  get BYTES_PER_ELEMENT(): number { return 8; }
  get byteLength(): number { return this.length * 8; }
  get byteOffset(): number { return this.start * 8; }
  get buffer(): ArrayBuffer {
    const b = this.made;
    if (b === null) throw new Error("no buffer");
    return b;
  }
  set(from: __BigInt[] | __Iterable<__BigInt>, offset?: number): void {
    const to = offset ?? 0, list = from instanceof __Iterable ? [...from] : from;
    if (to < 0 || to + list.length > this.length) throw new RangeError("offset is out of bounds");
    for (let i = 0; i < list.length; i++) this.__put(to + i, list[i]);
  }
  at(i: number): __BigInt | undefined {
    i = Math.trunc(i) || 0;
    return this.__item(i < 0 ? i + this.length : i);
  }
  indexOf(x: __BigInt, from?: number): number {
    const n = this.length;
    for (let i = __index(from ?? 0, n); i < n; i++) if (__bigSame(this.__big(i), x)) return i;
    return -1;
  }
  lastIndexOf(x: __BigInt): number {
    for (let i = this.length - 1; i >= 0; i--) if (__bigSame(this.__big(i), x)) return i;
    return -1;
  }
  includes(x: __BigInt, from?: number): boolean { return this.indexOf(x, from) >= 0; }
  join(sep?: string): string { return this.__items().map((x) => __bigText(x, 10)).join(sep ?? ","); }
  toString(): string { return this.join(); }
  [Symbol.iterator](): __Iterator<__BigInt> { return new __BigTypedValues(this); }
  values(): __Iterator<__BigInt> { return new __BigTypedValues(this); }
  keys(): __Iterator<number> { return new __ArrayKeys<__BigInt>(this.__items()); }
  entries(): __Iterator<[number, __BigInt]> { return new __ArrayEntries<__BigInt>(this.__items()); }
}
class __BigTypedValues extends __Iterator<__BigInt> {
  list: __BigTyped;
  at: number = -1;
  constructor(list: __BigTyped) { super(); this.list = list; }
  __more(): boolean { this.at++; return this.at < this.list.length; }
  __value(): __BigInt { return this.list.__big(this.at); }
}
// What JavaScript stores in them has to be a BigInt.
function __bigOnly(x: unknown): __BigInt {
  if (typeof x === "number" || x === null || x === undefined) throw new TypeError("Cannot convert " + __text(x) + " to a BigInt");
  return __bigFrom(x);
}

// `Atomics` on them, all with the lock. For `op`, see `__atomically`.
function __bigAtomically(a: __BigTyped, i: number, op: number, x: __BigInt, y: __BigInt): __BigInt {
  i = Math.trunc(i) || 0;
  if (!(i >= 0 && i < a.length)) throw new RangeError("Invalid atomic access index");
  const v = a.__of(__bigLow(x), __bigHigh(x));
  __lock(220);
  const old = a.__big(i);
  if (op === 1) a.__put(i, v);
  else if (op === 2) a.__put(i, __bigAdd(old, v));
  else if (op === 3) a.__put(i, __bigSub(old, v));
  else if (op === 4) a.__put(i, __bigAnd(old, v));
  else if (op === 5) a.__put(i, __bigOr(old, v));
  else if (op === 6) a.__put(i, __bigXor(old, v));
  else if (op === 7 && __bigSame(old, v)) a.__put(i, y);
  __unlock(220);
  return old;
}
function __Atomics_load_big(a: __BigTyped, i: number): __BigInt { return __bigAtomically(a, i, 0, __bigSmall(0), __bigSmall(0)); }
function __Atomics_store_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { __bigAtomically(a, i, 1, x, x); return x; }
function __Atomics_add_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 2, x, x); }
function __Atomics_sub_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 3, x, x); }
function __Atomics_and_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 4, x, x); }
function __Atomics_or_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 5, x, x); }
function __Atomics_xor_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 6, x, x); }
function __Atomics_exchange_big(a: __BigTyped, i: number, x: __BigInt): __BigInt { return __bigAtomically(a, i, 1, x, x); }
function __Atomics_compareExchange_big(a: __BigTyped, i: number, old: __BigInt, x: __BigInt): __BigInt { return __bigAtomically(a, i, 7, old, x); }
