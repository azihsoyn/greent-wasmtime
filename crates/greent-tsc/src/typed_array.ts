
class $Name extends __Typed {
  // The elements, of which the first is `start`. There are `direct` of them, or
  // none if the buffer holds elements of another size.
  data: $Store | null = null;
  start: number = 0;
  direct: number = 0;
  made: ArrayBuffer | null = null;
  constructor(from?: number | ArrayBuffer | number[] | __Iterable<number>, byteOffset?: number, length?: number) {
    super();
    if (from instanceof ArrayBuffer) {
      const off = byteOffset ?? 0;
      if (off % $Bytes !== 0) throw new RangeError("start offset of $Name should be a multiple of $Bytes");
      let n = 0;
      if (length === undefined) {
        if (from.byteLength % $Bytes !== 0) throw new RangeError("byte length of $Name should be a multiple of $Bytes");
        if (off > from.byteLength) throw new RangeError("Start offset " + off + " is outside the bounds of the buffer");
        n = (from.byteLength - off) / $Bytes;
      } else {
        n = length;
        if (off + n * $Bytes > from.byteLength) throw new RangeError("Invalid typed array length: " + n);
      }
      from.use($Kind);
      this.made = from;
      this.length = n | 0;
      this.start = (off / $Bytes) | 0;
      if (from.kind === $Kind) {
        this.data = from.$Part;
        this.direct = n | 0;
      }
    } else if (typeof from === "number") this.room(from);
    else if (from === undefined) this.room(0);
    else if (from instanceof __Typed) {
      this.room(from.length);
      this.take(from, 0);
    } else {
      const list = from instanceof __Iterable ? [...from] : from;
      this.room(list.length);
      for (let i = 0; i < list.length; i++) this[i] = list[i];
    }
  }
  room(n: number): void {
    if (!(n >= 0 && n <= 2147483640 / $Bytes)) throw new RangeError("Invalid typed array length: " + n);
    n = Math.trunc(n);
    this.data = $Store((n + $Round) & ~$Round);
    this.length = n | 0;
    this.direct = n | 0;
  }
  // Copies the elements of `from` to those from `to`.
  take(from: __Typed, to: number): void {
    const n = from.length;
    if (from instanceof $Name && from.direct === n && this.direct === this.length) {
      __copy(this.data, this.start + to, from.data, from.start, n);
      return;
    }
    if (from.buffer === this.buffer) {
      const all: number[] = [];
      for (let i = 0; i < n; i++) all.push(from.__num(i));
      for (let i = 0; i < n; i++) this[to + i] = all[i];
      return;
    }
    for (let i = 0; i < n; i++) this[to + i] = from.__num(i);
  }
  __called(): string { return "$Name"; }
  __num(i: number): number { return this[i]; }
$Atomic  // An element, if the buffer holds elements of another size.
  __get(i: number): number {
    const b = this.made, p = (this.start + i) * $Bytes;
    return $Load;
  }
  __put(i: number, v: number): void {
    if (i < 0 || i >= this.length) return;
    const b = this.made, p = (this.start + i) * $Bytes;
    $Save;
  }
  __items(): number[] {
    const all: number[] = [];
    for (let i = 0; i < this.length; i++) all.push(this[i]);
    return all;
  }
  get BYTES_PER_ELEMENT(): number { return $Bytes; }
  get byteLength(): number { return this.length * $Bytes; }
  get byteOffset(): number { return this.start * $Bytes; }
  get buffer(): ArrayBuffer {
    let b = this.made;
    if (b === null) {
      b = new ArrayBuffer(this.length * $Bytes);
      b.kind = $Kind;
      b.$Part = this.data;
      this.made = b;
    }
    return b;
  }
  set(from: number[] | __Iterable<number>, offset?: number): void {
    const to = offset ?? 0;
    if (from instanceof __Typed) {
      if (to < 0 || to + from.length > this.length) throw new RangeError("offset is out of bounds");
      this.take(from, to);
      return;
    }
    const list = from instanceof __Iterable ? [...from] : from;
    if (to < 0 || to + list.length > this.length) throw new RangeError("offset is out of bounds");
    for (let i = 0; i < list.length; i++) this[to + i] = list[i];
  }
  subarray(start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    return new $Name(this.buffer, (this.start + a) * $Bytes, z - a);
  }
  slice(start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    const out = new $Name(z - a);
    if (this.direct === n) __copy(out.data, 0, this.data, this.start + a, z - a);
    else for (let i = a; i < z; i++) out[i - a] = this[i];
    return out;
  }
  fill(value: number, start?: number, end?: number): $Name {
    const n = this.length, a = __index(start ?? 0, n), z = __index(end ?? n, n);
    if (a >= z) return this;
    this[a] = value;
    if (this.direct === n) __fill(this.data, this.start + a, this.data[this.start + a], z - a);
    else for (let i = a + 1; i < z; i++) this[i] = value;
    return this;
  }
  copyWithin(target: number, start?: number, end?: number): $Name {
    const n = this.length, t = __index(target ?? 0, n), a = __index(start ?? 0, n), z = __index(end ?? n, n);
    const k = Math.min(z - a, n - t);
    if (k <= 0) return this;
    if (this.direct === n) __copy(this.data, this.start + t, this.data, this.start + a, k);
    else if (t < a) for (let i = 0; i < k; i++) this[t + i] = this[a + i];
    else for (let i = k - 1; i >= 0; i--) this[t + i] = this[a + i];
    return this;
  }
  at(i: number): number | undefined {
    i = Math.trunc(i);
    if (i < 0) i += this.length;
    return i >= 0 && i < this.length ? this[i] : undefined;
  }
  indexOf(x: number, from?: number): number {
    const n = this.length;
    for (let i = __index(from ?? 0, n); i < n; i++) if (this[i] === x) return i;
    return -1;
  }
  lastIndexOf(x: number): number {
    for (let i = this.length - 1; i >= 0; i--) if (this[i] === x) return i;
    return -1;
  }
  includes(x: number, from?: number): boolean {
    const n = this.length;
    for (let i = __index(from ?? 0, n); i < n; i++) if (this[i] === x || (x !== x && this[i] !== this[i])) return true;
    return false;
  }
  join(sep?: string): string { return this.__items().join(sep ?? ","); }
  toString(): string { return this.__items().join(","); }
  reverse(): $Name {
    for (let i = 0, j = this.length - 1; i < j; i++, j--) {
      const x = this[i];
      this[i] = this[j];
      this[j] = x;
    }
    return this;
  }
  sort(compare?: (a: number, b: number) => number): $Name {
    const all = compare ? this.__items().sort(compare) : __sorted(this.__items());
    for (let i = 0; i < all.length; i++) this[i] = all[i];
    return this;
  }
  toSorted(compare?: (a: number, b: number) => number): $Name { return this.slice().sort(compare); }
  toReversed(): $Name { return this.slice().reverse(); }
  with(i: number, value: number): $Name {
    const k = i < 0 ? i + this.length : i;
    if (!(k >= 0 && k < this.length)) throw new RangeError("Invalid typed array index");
    const out = this.slice();
    out[k] = value;
    return out;
  }
  map(f: (x: number, i: number, all: $Name) => number): $Name {
    const n = this.length, out = new $Name(n);
    for (let i = 0; i < n; i++) out[i] = f(this[i], i, this);
    return out;
  }
  filter(f: (x: number, i: number, all: $Name) => unknown): $Name {
    const out: number[] = [];
    for (let i = 0; i < this.length; i++) { const x = this[i]; if (f(x, i, this)) out.push(x); }
    return new $Name(out);
  }
  forEach(f: (x: number, i: number, all: $Name) => void): void {
    for (let i = 0; i < this.length; i++) f(this[i], i, this);
  }
  reduce<A>(f: (sum: A, x: number, i: number, all: $Name) => A, first: A): A {
    let sum = first;
    for (let i = 0; i < this.length; i++) sum = f(sum, this[i], i, this);
    return sum;
  }
  reduce1(f: (sum: number, x: number, i: number, all: $Name) => number): number {
    if (this.length === 0) throw new TypeError("Reduce of empty array with no initial value");
    let sum = this[0];
    for (let i = 1; i < this.length; i++) sum = f(sum, this[i], i, this);
    return sum;
  }
  reduceRight<A>(f: (sum: A, x: number, i: number, all: $Name) => A, first: A): A {
    let sum = first;
    for (let i = this.length - 1; i >= 0; i--) sum = f(sum, this[i], i, this);
    return sum;
  }
  some(f: (x: number, i: number, all: $Name) => unknown): boolean { return this.findIndex(f) >= 0; }
  every(f: (x: number, i: number, all: $Name) => unknown): boolean {
    for (let i = 0; i < this.length; i++) if (!f(this[i], i, this)) return false;
    return true;
  }
  find(f: (x: number, i: number, all: $Name) => unknown): number | undefined {
    const i = this.findIndex(f);
    return i < 0 ? undefined : this[i];
  }
  findIndex(f: (x: number, i: number, all: $Name) => unknown): number {
    for (let i = 0; i < this.length; i++) if (f(this[i], i, this)) return i;
    return -1;
  }
  findLast(f: (x: number, i: number, all: $Name) => unknown): number | undefined {
    const i = this.findLastIndex(f);
    return i < 0 ? undefined : this[i];
  }
  findLastIndex(f: (x: number, i: number, all: $Name) => unknown): number {
    for (let i = this.length - 1; i >= 0; i--) if (f(this[i], i, this)) return i;
    return -1;
  }
  [Symbol.iterator](): __Iterator<number> { return new __TypedValues(this); }
  values(): __Iterator<number> { return new __TypedValues(this); }
  keys(): __Iterator<number> { return new __ArrayKeys<number>(this.__items()); }
  entries(): __Iterator<[number, number]> { return new __ArrayEntries<number>(this.__items()); }
  static from(from: number[] | __Iterable<number>, f?: (x: number, i: number) => number): $Name {
    if (!f) return new $Name(from);
    const list = from instanceof __Iterable ? [...from] : from, out = new $Name(list.length);
    for (let i = 0; i < list.length; i++) out[i] = f(list[i], i);
    return out;
  }
  static of(...xs: number[]): $Name { return new $Name(xs); }
}
