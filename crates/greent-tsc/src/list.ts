
// --- What `class L extends Array` extends in JavaScript (`lists.rs`). Each
// such class has a `__made` that gives an empty one of its own.
function __flatList(xs: unknown[], depth: number): unknown[] {
  const out: unknown[] = [];
  for (const x of xs) {
    if (depth >= 1 && Array.isArray(x)) for (const y of __flatList(__itemsOf(x), depth - 1)) out.push(y);
    else out.push(x);
  }
  return out;
}
class __List extends __Iterable<unknown> {
  __l: unknown[];
  constructor(...xs: unknown[]) {
    super();
    const n = xs.length === 1 ? xs[0] : undefined;
    if (typeof n === "number") {
      if (n < 0 || n > 4294967295 || n % 1 !== 0) throw new RangeError("Invalid array length");
      const made: unknown[] = [];
      for (let i = 0; i < n; i++) made.push(undefined);
      this.__l = made;
    } else this.__l = xs;
  }
  __made(): any { return new __List(); }
  __fill(xs: unknown[]): any { this.__l = xs; return this; }
  __take(x: any, f?: any): any {
    const xs: unknown[] = Array.from(x);
    if (f !== undefined) for (let i = 0; i < xs.length; i++) xs[i] = f(xs[i], i);
    this.__l = xs;
    return this;
  }
  __other(xs: unknown[]): any { return this.__made().__fill(xs); }
  __items(): unknown { return this.__l; }
  toJSON(): unknown { return this.__l; }
  __put(key: string, v: unknown): unknown {
    if (!__isIndex(key)) throw new TypeError("cannot add property " + key + ": the object has only those of its type");
    const i = __small(key), l = this.__l;
    while (l.length < i) l.push(undefined);
    if (i === l.length) l.push(v); else l[i] = v;
    return v;
  }
  [Symbol.iterator](): __Iterator<unknown> { return new __ArrayValues<unknown>(this.__l); }
  get length(): number { return this.__l.length; }
  set length(n: number) { while (this.__l.length < n) this.__l.push(undefined); this.__l.length = n; }
  push(...xs: unknown[]): any { for (const x of xs) this.__l.push(x); return this.__l.length; }
  pop(): any { return this.__l.pop(); }
  shift(): any { return this.__l.shift(); }
  unshift(...xs: unknown[]): any { this.__l = xs.concat(this.__l); return this.__l.length; }
  at(i: number): any { return this.__l.at(i); }
  slice(from?: number, to?: number): any { return this.__other(this.__l.slice(from ?? 0, to ?? this.__l.length)); }
  splice(from: number, n?: number, ...xs: unknown[]): any { return this.__other(this.__l.splice(from, n ?? this.__l.length, ...xs)); }
  concat(...xs: any[]): any {
    const out = this.__l.slice();
    for (const x of xs) if (Array.isArray(x)) for (const y of x) out.push(y); else out.push(x);
    return this.__other(out);
  }
  map(f: any): any { return this.__other(this.__l.map((x, i) => f(x, i, this))); }
  filter(f: any): any { return this.__other(this.__l.filter((x, i) => __truthy(f(x, i, this)))); }
  flatMap(f: any): any { return this.__other(__flatList(this.__l.map((x, i) => f(x, i, this)), 1)); }
  flat(n?: number): any { return this.__other(__flatList(this.__l, n ?? 1)); }
  forEach(f: any): void { for (let i = 0; i < this.__l.length; i++) f(this.__l[i], i, this); }
  some(f: any): any { return this.__l.some((x, i) => __truthy(f(x, i, this))); }
  every(f: any): any { return this.__l.every((x, i) => __truthy(f(x, i, this))); }
  find(f: any): any { return this.__l.find((x, i) => __truthy(f(x, i, this))); }
  findIndex(f: any): any { return this.__l.findIndex((x, i) => __truthy(f(x, i, this))); }
  findLast(f: any): any { return this.__l.findLast((x, i) => __truthy(f(x, i, this))); }
  findLastIndex(f: any): any { return this.__l.findLastIndex((x, i) => __truthy(f(x, i, this))); }
  reduce(f: any, ...first: any[]): any {
    const l = this.__l;
    let i = 0, v: any = first.length > 0 ? first[0] : undefined;
    if (first.length === 0) {
      if (l.length === 0) throw new TypeError("Reduce of empty array with no initial value");
      v = l[i++];
    }
    for (; i < l.length; i++) v = f(v, l[i], i, this);
    return v;
  }
  reduceRight(f: any, ...first: any[]): any {
    const l = this.__l;
    let i = l.length - 1, v: any = first.length > 0 ? first[0] : undefined;
    if (first.length === 0) {
      if (l.length === 0) throw new TypeError("Reduce of empty array with no initial value");
      v = l[i--];
    }
    for (; i >= 0; i--) v = f(v, l[i], i, this);
    return v;
  }
  includes(x: any): any { const l: any = this.__l; return l.includes(x); }
  indexOf(x: any): any { const l: any = this.__l; return l.indexOf(x); }
  lastIndexOf(x: any): any { const l: any = this.__l; return l.lastIndexOf(x); }
  join(by?: any): any { const l: any = this.__l; return by === undefined ? l.join() : l.join(by); }
  toString(): string { return this.join(); }
  reverse(): any { this.__l.reverse(); return this; }
  sort(f?: any): any { const l: any = this.__l; if (f === undefined) l.sort(); else l.sort(f); return this; }
  fill(v: unknown, from?: number, to?: number): any { this.__l.fill(v, from ?? 0, to ?? this.__l.length); return this; }
  toSorted(f?: any): any { const l: any = this.__l.slice(); if (f === undefined) l.sort(); else l.sort(f); return l; }
  toReversed(): any { return this.__l.slice().reverse(); }
  with(i: number, v: unknown): any { return this.__l.with(i, v); }
  keys(): any { return this.__l.keys(); }
  values(): any { return new __ArrayValues<unknown>(this.__l); }
  entries(): any { return this.__l.entries(); }
}
