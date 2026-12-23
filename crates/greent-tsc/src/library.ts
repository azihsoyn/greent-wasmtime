// The parts of JavaScript's library that are written in TypeScript. They are
// joined to every program; only what it uses is compiled. `a.map(f)` on an
// array calls `__array_map(a, f)`.

class Error {
  message: string;
  constructor(message: string) {
    this.message = message;
  }
}

function __array_forEach<T>(a: T[], f: (x: T, i: number, a: T[]) => void): void {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) f(a[i], i, a);
}

function __array_map<T, U>(a: T[], f: (x: T, i: number, a: T[]) => U): U[] {
  const n = a.length;
  const out = new Array<U>(n);
  for (let i = 0; i < n; i++) out[i] = f(a[i], i, a);
  return out;
}

function __array_filter<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): T[] {
  const out: T[] = [];
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) {
    const x = a[i];
    if (f(x, i, a)) out.push(x);
  }
  return out;
}

function __array_reduce<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A, init: A): A {
  let acc = init;
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_reduce1<T>(a: T[], f: (acc: T, x: T, i: number, a: T[]) => T): T {
  if (a.length === 0) throw new Error("Reduce of empty array with no initial value");
  let acc = a[0];
  const n = a.length;
  for (let i = 1; i < n && i < a.length; i++) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_reduceRight<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A, init: A): A {
  let acc = init;
  for (let i = a.length - 1; i >= 0; i--) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_some<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): boolean {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (f(a[i], i, a)) return true;
  return false;
}

function __array_every<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): boolean {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (!f(a[i], i, a)) return false;
  return true;
}

function __array_find<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): T | undefined {
  for (let i = 0; i < a.length; i++) {
    const x = a[i];
    if (f(x, i, a)) return x;
  }
  return undefined;
}

function __array_findIndex<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): number {
  for (let i = 0; i < a.length; i++) if (f(a[i], i, a)) return i;
  return -1;
}

function __array_findLast<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): T | undefined {
  for (let i = a.length - 1; i >= 0; i--) {
    const x = a[i];
    if (f(x, i, a)) return x;
  }
  return undefined;
}

function __array_findLastIndex<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): number {
  for (let i = a.length - 1; i >= 0; i--) if (f(a[i], i, a)) return i;
  return -1;
}

// An index as `slice` and the like take it: an integer from 0 to `n`,
// counted from the end when negative.
function __index(i: number, n: number): number {
  const k = i !== i ? 0 : Math.trunc(i);
  if (k < 0) return Math.max(n + k, 0);
  return Math.min(k, n);
}

function __array_indexOf<T>(a: T[], v: T, from: number = 0): number {
  for (let i = __index(from, a.length); i < a.length; i++) if (a[i] === v) return i;
  return -1;
}

function __array_lastIndexOf<T>(a: T[], v: T): number {
  for (let i = a.length - 1; i >= 0; i--) if (a[i] === v) return i;
  return -1;
}

function __array_includes<T>(a: T[], v: T, from: number = 0): boolean {
  for (let i = __index(from, a.length); i < a.length; i++) {
    const x = a[i];
    if (x === v || (x !== x && v !== v)) return true;
  }
  return false;
}

function __array_at<T>(a: T[], i: number): T | undefined {
  let k = i !== i ? 0 : Math.trunc(i);
  if (k < 0) k += a.length;
  if (k < 0 || k >= a.length) return undefined;
  return a[k];
}

function __array_join<T>(a: T[], sep: string = ","): string {
  let s = "";
  for (let i = 0; i < a.length; i++) {
    if (i > 0) s += sep;
    const x = a[i];
    if (x !== undefined && x !== null) s += `${x}`;
  }
  return s;
}

function __array_slice<T>(a: T[], start: number = 0, end: number = 1 / 0): T[] {
  const from = __index(start, a.length);
  const n = Math.max(__index(end, a.length) - from, 0);
  const out = new Array<T>(n);
  for (let i = 0; i < n; i++) out[i] = a[from + i];
  return out;
}

function __array_concat<T>(a: T[], b: T[]): T[] {
  const n = a.length;
  const m = b.length;
  const out = new Array<T>(n + m);
  for (let i = 0; i < n; i++) out[i] = a[i];
  for (let i = 0; i < m; i++) out[n + i] = b[i];
  return out;
}

function __array_reverse<T>(a: T[]): T[] {
  let i = 0;
  let j = a.length - 1;
  while (i < j) {
    const x = a[i];
    a[i++] = a[j];
    a[j--] = x;
  }
  return a;
}

function __array_fill<T>(a: T[], v: T, start: number = 0, end: number = 1 / 0): T[] {
  const to = __index(end, a.length);
  for (let i = __index(start, a.length); i < to; i++) a[i] = v;
  return a;
}

function __array_shift<T>(a: T[]): T | undefined {
  const n = a.length;
  if (n === 0) return undefined;
  const x = a[0];
  for (let i = 1; i < n; i++) a[i - 1] = a[i];
  a.pop();
  return x;
}

function __array_unshift<T>(a: T[], items: T[]): number {
  __array_splice(a, 0, 0, items);
  return a.length;
}

function __array_splice<T>(a: T[], start: number, count: number, items: T[]): T[] {
  const n = a.length;
  const from = __index(start, n);
  const del = count !== count ? 0 : Math.trunc(Math.min(Math.max(count, 0), n - from));
  const out = __array_slice(a, from, from + del);
  const more = items.length - del;
  if (more > 0) {
    // Room at the end first; what is pushed is written over below.
    for (let i = 0; i < more; i++) a.push(items[0]);
    for (let i = n - 1; i >= from + del; i--) a[i + more] = a[i];
  } else if (more < 0) {
    for (let i = from + del; i < n; i++) a[i + more] = a[i];
    for (let i = more; i < 0; i++) a.pop();
  }
  for (let i = 0; i < items.length; i++) a[from + i] = items[i];
  return out;
}

function __array_setLength<T>(a: T[], n: number): void {
  if (n > a.length) throw new Error("greent-tsc: an array's length can only be made smaller");
  while (a.length > n) a.pop();
}

function __array_flat<T>(a: T[][]): T[] {
  const out: T[] = [];
  for (const xs of a) for (const x of xs) out.push(x);
  return out;
}

function __array_flatMap<T, U>(a: T[], f: (x: T, i: number, a: T[]) => U[]): U[] {
  const out: U[] = [];
  for (let i = 0; i < a.length; i++) for (const x of f(a[i], i, a)) out.push(x);
  return out;
}

// A merge sort, which keeps the order of equal elements: runs of 8 by
// insertion, then merged back and forth between two arrays.
function __array_sort<T>(a: T[], cmp: (x: T, y: T) => number): T[] {
  const n = a.length;
  for (let from = 0; from < n; from += 8) {
    const to = Math.min(from + 8, n);
    for (let i = from + 1; i < to; i++) {
      const x = a[i];
      let j = i - 1;
      while (j >= from && cmp(a[j], x) > 0) {
        a[j + 1] = a[j];
        j--;
      }
      a[j + 1] = x;
    }
  }
  if (n <= 8) return a;
  let src = a;
  let dst = __array_slice(a);
  for (let w = 8; w < n; w *= 2) {
    for (let lo = 0; lo < n; lo += 2 * w) {
      const mid = Math.min(lo + w, n);
      const hi = Math.min(mid + w, n);
      let i = lo;
      let j = mid;
      for (let k = lo; k < hi; k++) {
        if (j >= hi || (i < mid && cmp(src[i], src[j]) <= 0)) dst[k] = src[i++];
        else dst[k] = src[j++];
      }
    }
    const t = src;
    src = dst;
    dst = t;
  }
  if (src !== a) for (let i = 0; i < n; i++) a[i] = src[i];
  return a;
}

function __array_sort0<T>(a: T[]): T[] {
  return __array_sort(a, (x, y) => {
    if (x === undefined) return y === undefined ? 0 : 1;
    if (y === undefined) return -1;
    const s = `${x}`;
    const t = `${y}`;
    return s < t ? -1 : s > t ? 1 : 0;
  });
}

function __array_make<T>(n: number, f: (x: undefined, i: number) => T): T[] {
  const out = new Array<T>(n);
  for (let i = 0; i < n; i++) out[i] = f(undefined, i);
  return out;
}

function __math_max(a: number[]): number {
  let m = -1 / 0;
  for (let i = 0; i < a.length; i++) m = Math.max(m, a[i]);
  return m;
}

function __math_min(a: number[]): number {
  let m = 1 / 0;
  for (let i = 0; i < a.length; i++) m = Math.min(m, a[i]);
  return m;
}

// An element that may not be there, for `[a = 1] = xs`.
function __element<T>(a: T[], i: number): T | undefined {
  return i < a.length ? a[i] : undefined;
}

// `E[value]` for enum `E`.
function __enum_name(values: number[], names: string[], value: number): string {
  return names[values.indexOf(value)];
}

// What `for...of`, spreads and `Array.from` go through. The compiler calls
// `__iterate` of what they are given.
class __Iterator<T> {
  __more(): boolean { return false; }
  __value(): T { throw new Error("no value"); }
  __iterate(): __Iterator<T> { return this; }
  next(): IteratorResult<T> {
    if (this.__more()) return { done: false, value: this.__value() };
    return { done: true, value: undefined };
  }
}

type IteratorResult<T> = { done: false; value: T } | { done: true; value: undefined };

function __collect<T>(it: __Iterator<T>): T[] {
  const out: T[] = [];
  while (it.__more()) out.push(it.__value());
  return out;
}

// The keys of a Map or Set in the order they were added, and a hash index
// into them. A removed key stays, with hash -1, until the table is replaced
// by one without holes; iterators then follow `next`.
class __Table<K> {
  keys: K[] = [];
  hashes: number[] = [];
  index: number[];
  mask: number;
  size: number = 0;
  next: __Table<K> | null = null;
  cleared: boolean = false;
  constructor(capacity: number) {
    this.index = new Array<number>(capacity);
    this.mask = capacity - 1;
  }
  find(key: K, hash: number): number {
    const index = this.index, hashes = this.hashes, keys = this.keys, mask = this.mask;
    let i = hash & mask;
    while (true) {
      const e = index[i] - 1;
      if (e < 0) return -1;
      if (hashes[e] === hash) {
        const k = keys[e];
        if (k === key || (k !== k && key !== key)) return e;
      }
      i = (i + 1) & mask;
    }
  }
  add(key: K, hash: number): void {
    const index = this.index, mask = this.mask;
    this.keys.push(key);
    this.hashes.push(hash);
    let i = hash & mask;
    while (index[i] !== 0) i = (i + 1) & mask;
    index[i] = this.keys.length;
    this.size++;
  }
  full(): boolean { return this.keys.length * 2 >= this.index.length; }
  // A table with room for more, without the holes.
  packed(): __Table<K> {
    let capacity = 8;
    while (capacity < this.size * 4) capacity *= 2;
    const to = new __Table<K>(capacity);
    const keys = this.keys, hashes = this.hashes;
    for (let i = 0; i < keys.length; i++) if (hashes[i] >= 0) to.add(keys[i], hashes[i]);
    this.next = to;
    return to;
  }
}

class __TableIterator<K, T> extends __Iterator<T> {
  table: __Table<K>;
  at: number = 0;
  constructor(table: __Table<K>) {
    super();
    this.table = table;
  }
  // Moves to the next key that is there; it is number `at - 1`.
  __more(): boolean {
    let t = this.table;
    while (true) {
      const n = t.next;
      if (n === null) break;
      let at = 0;
      if (!t.cleared) for (let i = 0; i < this.at; i++) if (t.hashes[i] >= 0) at++;
      this.at = at;
      this.table = n;
      t = n;
    }
    const hashes = t.hashes;
    let i = this.at;
    while (i < hashes.length && hashes[i] < 0) i++;
    if (i >= hashes.length) { this.at = i; return false; }
    this.at = i + 1;
    return true;
  }
}

class __Keys<K> extends __TableIterator<K, K> {
  __value(): K { return this.table.keys[this.at - 1]; }
}

class __KeyPairs<K> extends __TableIterator<K, [K, K]> {
  __value(): [K, K] { const k = this.table.keys[this.at - 1]; return [k, k]; }
}

class __Values<K, V> extends __TableIterator<K, V> {
  map: Map<K, V>;
  constructor(map: Map<K, V>) { super(map.table); this.map = map; }
  __value(): V { return this.map.items[this.at - 1]; }
}

class __Entries<K, V> extends __TableIterator<K, [K, V]> {
  map: Map<K, V>;
  constructor(map: Map<K, V>) { super(map.table); this.map = map; }
  __value(): [K, V] { return [this.table.keys[this.at - 1], this.map.items[this.at - 1]]; }
}

class Map<K, V> {
  table: __Table<K> = new __Table<K>(8);
  items: V[] = [];
  constructor(entries?: [K, V][] | null) {
    if (entries) for (const [k, v] of entries) this.set(k, v);
  }
  get size(): number { return this.table.size; }
  get(key: K): V | undefined {
    const e = this.table.find(key, __hash(key));
    return e < 0 ? undefined : this.items[e];
  }
  has(key: K): boolean { return this.table.find(key, __hash(key)) >= 0; }
  set(key: K, value: V): Map<K, V> {
    const hash = __hash(key);
    const e = this.table.find(key, hash);
    if (e >= 0) { this.items[e] = value; return this; }
    if (this.table.full()) this.pack();
    this.table.add(key, hash);
    this.items.push(value);
    return this;
  }
  delete(key: K): boolean {
    const e = this.table.find(key, __hash(key));
    if (e < 0) return false;
    this.table.hashes[e] = -1;
    this.table.size--;
    if (this.items.length > this.table.size * 4 + 32) this.pack();
    return true;
  }
  clear(): void {
    const t = this.table;
    t.cleared = true;
    t.next = this.table = new __Table<K>(8);
    this.items = [];
  }
  pack(): void {
    const from = this.table, old = this.items;
    this.table = from.packed();
    const items: V[] = [];
    for (let i = 0; i < old.length; i++) if (from.hashes[i] >= 0) items.push(old[i]);
    this.items = items;
  }
  forEach(f: (value: V, key: K, map: Map<K, V>) => void): void {
    const it = new __Keys<K>(this.table);
    while (it.__more()) f(this.items[it.at - 1], it.__value(), this);
  }
  keys(): __Iterator<K> { return new __Keys<K>(this.table); }
  values(): __Iterator<V> { return new __Values<K, V>(this); }
  entries(): __Iterator<[K, V]> { return new __Entries<K, V>(this); }
  __iterate(): __Iterator<[K, V]> { return new __Entries<K, V>(this); }
}

class Set<T> {
  table: __Table<T> = new __Table<T>(8);
  constructor(values?: T[] | null) {
    if (values) for (const v of values) this.add(v);
  }
  get size(): number { return this.table.size; }
  has(value: T): boolean { return this.table.find(value, __hash(value)) >= 0; }
  add(value: T): Set<T> {
    const hash = __hash(value);
    if (this.table.find(value, hash) >= 0) return this;
    if (this.table.full()) this.table = this.table.packed();
    this.table.add(value, hash);
    return this;
  }
  delete(value: T): boolean {
    const t = this.table;
    const e = t.find(value, __hash(value));
    if (e < 0) return false;
    t.hashes[e] = -1;
    t.size--;
    if (t.keys.length > t.size * 4 + 32) this.table = t.packed();
    return true;
  }
  clear(): void {
    const t = this.table;
    t.cleared = true;
    t.next = this.table = new __Table<T>(8);
  }
  forEach(f: (value: T, key: T, set: Set<T>) => void): void {
    const it = new __Keys<T>(this.table);
    while (it.__more()) { const v = it.__value(); f(v, v, this); }
  }
  keys(): __Iterator<T> { return new __Keys<T>(this.table); }
  values(): __Iterator<T> { return new __Keys<T>(this.table); }
  entries(): __Iterator<[T, T]> { return new __KeyPairs<T>(this.table); }
  __iterate(): __Iterator<T> { return new __Keys<T>(this.table); }
}

type ReadonlyMap<K, V> = Map<K, V>;
type ReadonlySet<T> = Set<T>;
type IterableIterator<T> = __Iterator<T>;
type MapIterator<T> = __Iterator<T>;
type SetIterator<T> = __Iterator<T>;
