class $Name extends __BigTyped {
  constructor(from?: number | ArrayBuffer | __BigInt[] | __Iterable<__BigInt>, byteOffset?: number, length?: number) {
    super();
    if (from instanceof ArrayBuffer) {
      const off = byteOffset ?? 0;
      if (off % 8 !== 0) throw new RangeError("start offset of $Name should be a multiple of 8");
      let n = 0;
      if (length === undefined) {
        if (from.byteLength % 8 !== 0) throw new RangeError("byte length of $Name should be a multiple of 8");
        if (off > from.byteLength) throw new RangeError("Start offset " + off + " is outside the bounds of the buffer");
        n = (from.byteLength - off) / 8;
      } else {
        n = length;
        if (off + n * 8 > from.byteLength) throw new RangeError("Invalid typed array length: " + n);
      }
      from.use(8);
      this.made = from;
      this.length = n | 0;
      this.start = (off / 8) | 0;
    } else if (typeof from === "number") this.room(from);
    else if (from === undefined) this.room(0);
    else {
      const list = from instanceof __Iterable ? [...from] : from;
      this.room(list.length);
      for (let i = 0; i < list.length; i++) this.__put(i, list[i]);
    }
  }
  // An element of two words.
  __of(low: number, high: number): __BigInt { return __bigOfWords(low, $High); }
  subarray(start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    return new $Name(this.buffer, (this.start + a) * 8, z - a);
  }
  slice(start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    const out = new $Name(z - a);
    for (let i = a; i < z; i++) out.copy(i - a, this, i);
    return out;
  }
  fill(value: __BigInt, start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = __index(end ?? n, n);
    for (let i = a; i < z; i++) this.__put(i, value);
    return this;
  }
  copyWithin(target: number, start?: number, end?: number): $Name {
    const n = this.length, t = __index(target ?? 0, n), a = __index(start ?? 0, n), z = __index(end ?? n, n);
    const k = Math.min(z - a, n - t);
    if (t < a) for (let i = 0; i < k; i++) this.copy(t + i, this, a + i);
    else for (let i = k - 1; i >= 0; i--) this.copy(t + i, this, a + i);
    return this;
  }
  reverse(): $Name {
    const all = this.__items();
    for (let i = 0; i < all.length; i++) this.__put(i, all[all.length - 1 - i]);
    return this;
  }
  sort(compare?: (a: __BigInt, b: __BigInt) => unknown): $Name {
    const all = this.__items();
    if (compare) all.sort((a: __BigInt, b: __BigInt): number => { const r = compare(a, b); return r instanceof __BigInt ? r.__n : __valueToNumber(r); });
    else all.sort((a: __BigInt, b: __BigInt): number => __bigOrder(a, b));
    for (let i = 0; i < all.length; i++) this.__put(i, all[i]);
    return this;
  }
  toSorted(compare?: (a: __BigInt, b: __BigInt) => unknown): $Name { return this.slice().sort(compare); }
  toReversed(): $Name { return this.slice().reverse(); }
  with(i: number, value: __BigInt): $Name {
    const k = i < 0 ? i + this.length : i;
    if (!(k >= 0 && k < this.length)) throw new RangeError("Invalid typed array index");
    const out = this.slice();
    out.__put(k, value);
    return out;
  }
  map(f: (x: __BigInt, i: number, all: $Name) => __BigInt): $Name {
    const n = this.length, out = new $Name(n);
    for (let i = 0; i < n; i++) out.__put(i, f(this.__big(i), i, this));
    return out;
  }
  filter(f: (x: __BigInt, i: number, all: $Name) => unknown): $Name {
    const out: __BigInt[] = [];
    for (let i = 0; i < this.length; i++) { const x = this.__big(i); if (f(x, i, this)) out.push(x); }
    return new $Name(out);
  }
  forEach(f: (x: __BigInt, i: number, all: $Name) => void): void {
    for (let i = 0; i < this.length; i++) f(this.__big(i), i, this);
  }
  reduce<A>(f: (sum: A, x: __BigInt, i: number, all: $Name) => A, first: A): A {
    let sum = first;
    for (let i = 0; i < this.length; i++) sum = f(sum, this.__big(i), i, this);
    return sum;
  }
  reduce1(f: (sum: __BigInt, x: __BigInt, i: number, all: $Name) => __BigInt): __BigInt {
    if (this.length === 0) throw new TypeError("Reduce of empty array with no initial value");
    let sum = this.__big(0);
    for (let i = 1; i < this.length; i++) sum = f(sum, this.__big(i), i, this);
    return sum;
  }
  some(f: (x: __BigInt, i: number, all: $Name) => unknown): boolean { return this.findIndex(f) >= 0; }
  every(f: (x: __BigInt, i: number, all: $Name) => unknown): boolean {
    for (let i = 0; i < this.length; i++) if (!f(this.__big(i), i, this)) return false;
    return true;
  }
  find(f: (x: __BigInt, i: number, all: $Name) => unknown): __BigInt | undefined {
    const i = this.findIndex(f);
    return i < 0 ? undefined : this.__big(i);
  }
  findIndex(f: (x: __BigInt, i: number, all: $Name) => unknown): number {
    for (let i = 0; i < this.length; i++) if (f(this.__big(i), i, this)) return i;
    return -1;
  }
  static from(from: __BigInt[] | __Iterable<__BigInt>): $Name { return new $Name(from); }
  static of(...xs: __BigInt[]): $Name { return new $Name(xs); }
}
