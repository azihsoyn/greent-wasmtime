// The parts of JavaScript's library that are written in TypeScript. They are
// joined to every program; only what it uses is compiled. `a.map(f)` on an
// array calls `__array_map(a, f)`.

// --- The names of records (`__Record`), which are made first of all.

// Where the names were that a program reads, by a number for each name: most
// objects with a name have it in the same place.
// Name 0 stands for all that have no number of their own.
const __near: __I32 = __I32(4096);
// The names of a record, in their order. Records that got the same names in
// the same order share one that never changes. One without a number belongs to
// one record, which changes it.
class __Shape {
  names: string[];
  __id: number = 0;
  // The shapes with one name more: first a few, then by name.
  keys: string[] = [];
  to: __Shape[] = [];
  more: Map<string, __Shape> | null = null;
  // Where each name is, if there are many and one was looked for.
  places: Map<string, number> | null = null;
  // What it was made from, for `__shapeNear`.
  from: __Shape | null = null;
  constructor(names: string[]) { this.names = names; }
}
function __placeOf(s: __Shape, key: string): number {
  let places = s.places;
  if (places === null) {
    places = new Map<string, number>();
    for (let i = 0; i < s.names.length; i++) places.set(s.names[i], i);
    s.places = places;
  }
  return places.get(key) ?? -1;
}
let __shapes = 1;
function __noNames(): __Shape { const s = new __Shape([]); s.__id = 1; return s; }
const __rootShape: __Shape = __noNames();
// `s` with the name `key`, which it does not have. Programs that use records as
// dictionaries make too many: those records have names of their own.
function __shapeWith(s: __Shape, key: string): __Shape {
  if (s.__id === 0) { s.names.push(key); return s; }
  //%o if (true) { const all = s.names.slice(); all.push(key); return new __Shape(all); }
  const keys = s.keys;
  for (let i = 0; i < keys.length; i++) if (keys[i] === key) return s.to[i];
  const more = s.more;
  if (more !== null) { const known = more.get(key); if (known !== undefined) return known; }
  const names = s.names.slice();
  names.push(key);
  const out = new __Shape(names);
  if (__shapes >= 16383 || (more !== null && more.size >= (s.__id === 1 ? 1024 : 64))) return out;
  __shapes++;
  out.__id = __shapes | 0;
  out.from = s;
  if (keys.length < 6) { s.to.push(out); keys.push(key); return out; }
  if (more === null) { const m = new Map<string, __Shape>(); m.set(key, out); s.more = m; } else more.set(key, out);
  return out;
}
//%5 // The same for a name with a number, which remembers what it found.
//%5 const __nexts: __Shape[] = [];
//%5 function __shapeNear(s: __Shape, key: string, name: number): __Shape {
//%5   if (__nexts.length === 0) for (let i = 0; i < 1024; i++) __nexts.push(__rootShape);
//%5   const slot = ((s.__id * 7) ^ name) & 1023, known = __nexts[slot], names = known.names;
//%5   if (known.from === s && names[names.length - 1] === key) return known;
//%5   const out = __shapeWith(s, key);
//%5   if (out.from === s) __nexts[slot] = out;
//%5   return out;
//%5 }
// The shape of records that have their names in a map.
const __mapShape: __Shape = new __Shape([]);
//%5 // What reading a name of an object with a shape finds; see `quick.rs`.
//%5 class __Cell {
//%5   __c_shape: __Shape;
//%5   __c_name: number;
//%5   // Where it is in the object; or -1, and `__c_value` is what a prototype has,
//%5   // or undefined if none has it; or -2, and that is the function of a getter;
//%5   // or -3, and that is what the object `__c_under` itself has.
//%5   __c_at: number;
//%5   __c_under: unknown;
//%5   __c_epoch: number;
//%5   __c_value: unknown;
//%5   constructor(shape: __Shape, name: number, at: number, under: unknown, value: unknown) { this.__c_shape = shape; this.__c_name = name | 0; this.__c_at = at | 0; this.__c_under = under; this.__c_epoch = __epoch | 0; this.__c_value = value; }
//%5 }
//%5 // Goes up with each change of an object that a cell was made from, other
//%5 // than the one that has the shape.
//%5 let __epoch = 0;
//%5 const __cells: __Cell[] = new Array<__Cell>(4096).fill(new __Cell(new __Shape([]), 0, 0, undefined, undefined));
//%5 function __keepCell(s: __Shape, name: number, at: number, under: unknown, value: unknown): void {
//%5   if (s.__id === 0 || name === 0) return;
//%5   __cells[((s.__id * 37 + name) | 0) & 4095] = new __Cell(s, name, at, under, value);
//%5 }
//%5 // The shapes of the literals in the program, by their numbers.
//%5 const __kinds: (__Shape | null)[] = [];
//%5 function __recordOf(kind: number, names: string, items: unknown[]): Record<string, unknown> {
//%5   while (__kinds.length <= kind) __kinds.push(null);
//%5   let s = __kinds[kind];
//%5   if (s === null) {
//%5     s = __rootShape;
//%5     for (const n of names.split("\n")) s = __shapeWith(s, n);
//%5     if (s.__id !== 0) __kinds[kind] = s;
//%5   }
//%5   const o: Record<string, unknown> = {};
//%5   o.__shape = s;
//%5   o.__items = items;
//%5   return o;
//%5 }
//%5 function __keepAbove(r: unknown, name: number, v: unknown): void {
//%5   const o = r as Record<string, unknown>;
//%5   if (!(v instanceof __Defined)) __keepCell(o.__shape, name, -1, o.__under, v);
//%5   else if (!v.__accessor()) __keepCell(o.__shape, name, -1, o.__under, v.__v);
//%5   //%6 else if (true) return;
//%5   else if (__kind(v.__get) === 5) __keepCell(o.__shape, name, -2, o.__under, v.__get);
//%5 }
// Where the names of shapes are, by the numbers of both: one number that has
// the shape, the name, and the place plus 1, where 0 is that it has no such
// name.
const __found: __I32 = __I32(8192);
function __placeIn(s: __Shape, key: string, name: number): number {
  const id = s.__id | 0, n = name | 0, want = (id << 12) | n, slot = (want ^ (id << 5)) & 8191;
  if (id !== 0 && n !== 0) {
    const e = __found[slot] | 0;
    if (e >> 5 === want) return (e & 31) - 1;
  }
  const names = s.names;
  let at = -1;
  for (let i = 0; i < names.length; i++) if (names[i] === key) { at = i; break; }
  if (id !== 0 && n !== 0 && at < 31) __found[slot] = (want << 5) | (at + 1);
  return at;
}

class Error {
  name: string = "Error";
  message: string;
  cause?: unknown;
  // What the program stores in errors (`untyped::on_errors`).
  constructor(message?: string, options?: { cause?: unknown }) {
    this.message = message ?? "";
    if (options !== undefined) this.cause = options.cause;
  }
  toString(): string {
    //%6 { const of: any = this, name = __text(__property(of, "name")), text = __text(__property(of, "message")); return text === "" ? name : name + ": " + text; }
    //%5 if (__above(this, "name") || __above(this, "message")) return __errorLine(__property(this, "name"), __property(this, "message"));
    return this.message === "" ? this.name : this.name + ": " + this.message;
  }
  // Where it was made is not known.
  //%B __stack: string | undefined = undefined;
  //%B set stack(s: string) { this.__stack = s; }
  //%B get stack(): string { return this.__stack ?? this.__ownStack(); }
  get stack(): string { return this.toString() + "\n    at <anonymous>"; }
}

class TypeError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "TypeError"; }
}

class RangeError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "RangeError"; }
}

class SyntaxError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "SyntaxError"; }
}

class ReferenceError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "ReferenceError"; }
}

function __array_forEach<T>(a: T[], f: (x: T, i: number, a: T[]) => void): void {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (!__isHole(a[i])) f(a[i], i, a);
}

function __array_map<T, U>(a: T[], f: (x: T, i: number, a: T[]) => U): U[] {
  const n = a.length;
  const out = new Array<U>(n);
  for (let i = 0; i < n; i++) if (__isHole(a[i])) __makeHole(out, i); else out[i] = f(a[i], i, a);
  return out;
}

function __array_filter<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): T[] {
  const out: T[] = [];
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) {
    const x = a[i];
    if (!__isHole(x) && f(x, i, a)) out.push(x);
  }
  return out;
}

function __array_reduce<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A, init: A): A {
  let acc = init;
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}

// The first element that is no hole, and the last.
function __firstOf<T>(a: T[]): number {
  for (let i = 0; i < a.length; i++) if (!__isHole(a[i])) return i;
  throw new TypeError("Reduce of empty array with no initial value");
}
function __lastOf<T>(a: T[]): number {
  for (let i = a.length - 1; i >= 0; i--) if (!__isHole(a[i])) return i;
  throw new TypeError("Reduce of empty array with no initial value");
}
function __array_reduce1<T>(a: T[], f: (acc: T, x: T, i: number, a: T[]) => T): T {
  if (a.length === 0) throw new TypeError("Reduce of empty array with no initial value");
  const from = __firstOf(a);
  let acc = a[from];
  const n = a.length;
  for (let i = from + 1; i < n && i < a.length; i++) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_toString<T>(a: T[]): string { return a.join(","); }
function __array_copyWithin<T>(a: T[], to: number, from: number = 0, end: number = a.length): T[] {
  const n = a.length, at = (i: number): number => (i < 0 ? Math.max(n + i, 0) : Math.min(i, n));
  const part = a.slice(from, end), start = at(to);
  for (let i = 0; i < part.length && start + i < n; i++) a[start + i] = part[i];
  return a;
}

function __array_reduceAs<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A): A {
  if (a.length === 0) throw new TypeError("Reduce of empty array with no initial value");
  const from = __firstOf(a);
  let acc = a[from] as unknown as A;
  const n = a.length;
  for (let i = from + 1; i < n && i < a.length; i++) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_reduceRight1<T>(a: T[], f: (acc: T, x: T, i: number, a: T[]) => T): T {
  if (a.length === 0) throw new TypeError("Reduce of empty array with no initial value");
  const from = __lastOf(a);
  let acc = a[from];
  for (let i = from - 1; i >= 0; i--) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}
function __array_reduceRightAs<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A): A {
  if (a.length === 0) throw new TypeError("Reduce of empty array with no initial value");
  const from = __lastOf(a);
  let acc = a[from] as unknown as A;
  for (let i = from - 1; i >= 0; i--) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}
function __array_reduceRight<T, A>(a: T[], f: (acc: A, x: T, i: number, a: T[]) => A, init: A): A {
  let acc = init;
  for (let i = a.length - 1; i >= 0; i--) if (!__isHole(a[i])) acc = f(acc, a[i], i, a);
  return acc;
}

function __array_some<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): boolean {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (!__isHole(a[i]) && f(a[i], i, a)) return true;
  return false;
}

function __array_every<T, B>(a: T[], f: (x: T, i: number, a: T[]) => B): boolean {
  const n = a.length;
  for (let i = 0; i < n && i < a.length; i++) if (!__isHole(a[i]) && !f(a[i], i, a)) return false;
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
  for (let i = __index(from, a.length); i < a.length; i++) if (a[i] === v && !__isHole(a[i])) return i;
  return -1;
}

function __array_lastIndexOf<T>(a: T[], v: T, from: number = Infinity): number {
  const n = a.length, k = from !== from ? 0 : Math.trunc(from);
  for (let i = k < 0 ? n + k : Math.min(k, n - 1); i >= 0; i--) if (a[i] === v && !__isHole(a[i])) return i;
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

// The elements, which are all of type `U`.
function __array_filterAs<T, U>(a: T[]): U[] {
  const n = a.length, out = new Array<U>(n);
  for (let i = 0; i < n; i++) out[i] = a[i] as unknown as U;
  return out;
}

// `Object.values(a)` and `Object.entries(a)`.
function __array_valuesList<T>(a: T[]): T[] { return __array_filter(a, () => true); }
function __array_entriesList<T>(a: T[]): [string, T][] {
  const n = a.length, out: [string, T][] = [];
  for (let i = 0; i < n; i = (i + 1) | 0) if (!__isHole(a[i])) out.push(__pair(String(i), a[i]));
  return out;
}

function __array_sortBy<T>(a: T[], cmp: unknown): T[] {
  if (cmp === undefined) return __array_sort0(a);
  if (__kind(cmp) !== 5) throw new TypeError("The comparison function must be either a function or undefined: " + __text(cmp));
  return __array_sort(a, (x, y) => __valueToNumber(__call(cmp, [x, y])));
}
function __array_toSortedBy<T>(a: T[], cmp: unknown): T[] { return __array_sortBy(__solid(a), cmp); }
function __array_toSorted<T>(a: T[], cmp: (x: T, y: T) => number): T[] { return __array_sort(__solid(a), cmp); }
function __array_toSorted0<T>(a: T[]): T[] { return __array_sort0(__solid(a)); }
function __array_toReversed<T>(a: T[]): T[] { return __array_reverse(__solid(a)); }
// A copy with `undefined` for each hole.
function __solid<T>(a: T[]): T[] {
  const out = __array_slice(a);
  for (let i = 0; i < out.length; i++) if (__isHole(out[i])) __emptyAt(out, i);
  return out;
}

function __array_with<T>(a: T[], i: number, v: T): T[] {
  const n = a.length, at = Math.trunc(i) || 0, k = at < 0 ? at + n : at;
  if (k < 0 || k >= n) throw new RangeError("Invalid index : " + i);
  const out = __solid(a);
  out[k] = v;
  return out;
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

function __array_toSpliced<T>(a: T[], start: number, count: number, items: T[]): T[] {
  const out = __solid(a);
  __array_splice(out, start, count, items);
  return out;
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

// `n` of `new Array(n)`.
function __arrayLength(n: number): number {
  if (n !== n >>> 0) throw new RangeError("Invalid array length");
  return n;
}

function __arrayOfOne(x: unknown): any[] {
  if (typeof x !== "number") return [x];
  const out: any[] = [];
  __array_setLength(out, x, true);
  return out;
}

// Only an array whose elements can be undefined has `holes`.
function __array_setLength<T>(a: T[], n: number, holes: boolean): void {
  if (n !== n >>> 0) throw new RangeError("Invalid array length");
  if (n > a.length && !holes) throw new Error("greent-tsc: this array's length can only be made smaller, as its elements cannot be undefined");
  while (a.length > n) a.pop();
  while (a.length < n) { a.push(undefined as unknown as T); __makeHole(a, a.length - 1); }
}

function __array_flat<T>(a: T[][]): T[] {
  const out: T[] = [];
  for (let i = 0; i < a.length; i++) {
    if (__isHole(a[i])) continue;
    const xs = a[i];
    for (let k = 0; k < xs.length; k++) if (!__isHole(xs[k])) out.push(xs[k]);
  }
  return out;
}

// The elements of a tuple without those at its end that were left out.
function __trimmed<T>(a: T[], least: number): T[] {
  let n = a.length;
  while (n > least && a[n - 1] === undefined) n--;
  return n === a.length ? a : a.slice(0, n);
}

// `xs.flat(depth)`, and that of arrays with other values between them.
function __array_flatAs<T, U>(a: T[], depth: number): U[] {
  const out: U[] = [];
  for (let i = 0; i < a.length; i++) if (!__isHole(a[i])) __flatInto<U>(a[i], depth - 1, out);
  return out;
}

function __flatInto<U>(v: unknown, depth: number, out: U[]): void {
  if (depth >= 0 && Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) if (!__isHole(v[i])) __flatInto<U>(v[i], depth - 1, out);
  } else {
    out.push(v as U);
  }
}

function __array_flatMap<T, U>(a: T[], f: (x: T, i: number, a: T[]) => U[]): U[] {
  const out: U[] = [];
  for (let i = 0; i < a.length; i++) if (!__isHole(a[i])) for (const x of f(a[i], i, a)) if (!__isHole(x)) out.push(x);
  return out;
}

// A merge sort, which keeps the order of equal elements: runs of 8 by
// insertion, then merged back and forth between two arrays.
function __array_sort<T>(a: T[], cmp: (x: T, y: T) => number): T[] {
  // Each `undefined` goes to the end, without a call, and holes after them.
  let n = 0, holes = 0;
  for (let i = 0; i < a.length; i++) if (a[i] === undefined) { if (__isHole(a[i])) holes++; } else { if (n < i) a[n] = a[i]; n++; }
  for (let i = n; i < a.length; i++) if (i >= a.length - holes) __makeHole(a, i); else __emptyAt(a, i);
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
// `[Symbol.iterator]` of what they are given.
class __Iterable<T> {
  [Symbol.iterator](): __Iterator<T> { throw new Error("no iterator"); }
  //%N __given(): unknown { return this; }
}
class __Iterator<T> extends __Iterable<T> {
  __more(): boolean { return false; }
  __value(): T { throw new Error("no value"); }
  [Symbol.iterator](): __Iterator<T> { return this; }
  __close(): void {}
  // `it.return`, which only some have.
  __ends(): ((v?: any) => any) | undefined { return undefined; }
  next(): IteratorResult<T> {
    if (this.__more()) return { value: this.__value(), done: false };
    return { value: undefined, done: true };
  }
}

function __set_union<T>(a: Set<T>, b: Set<T>): Set<T> {
  const out = new Set<T>();
  a.forEach((v) => { out.add(v); });
  b.forEach((v) => { out.add(v); });
  return out;
}
function __set_intersection<T>(a: Set<T>, b: Set<T>): Set<T> {
  const out = new Set<T>(), less = a.size <= b.size;
  const of = less ? a : b, by = less ? b : a;
  of.forEach((v) => { if (by.has(v)) out.add(v); });
  return out;
}
function __set_difference<T>(a: Set<T>, b: Set<T>): Set<T> {
  const out = new Set<T>();
  a.forEach((v) => { if (!b.has(v)) out.add(v); });
  return out;
}
function __set_symmetricDifference<T>(a: Set<T>, b: Set<T>): Set<T> {
  const out = __set_difference(a, b);
  b.forEach((v) => { if (!a.has(v)) out.add(v); });
  return out;
}
function __set_isSubsetOf<T>(a: Set<T>, b: Set<T>): boolean { return __set_difference(a, b).size === 0; }
function __set_isSupersetOf<T>(a: Set<T>, b: Set<T>): boolean { return __set_difference(b, a).size === 0; }
function __set_isDisjointFrom<T>(a: Set<T>, b: Set<T>): boolean { return __set_intersection(a, b).size === 0; }

// The methods of iterators that not every program needs.
function __iter_toArray<T>(it: __Iterator<T>): T[] {
  const out: T[] = [];
  while (it.__more()) out.push(it.__value());
  return out;
}
function __iter_forEach<T>(it: __Iterator<T>, f: (x: T, i: number) => void): void {
  for (let i = 0; it.__more(); i++) f(it.__value(), i);
}
function __iter_some<T, B>(it: __Iterator<T>, f: (x: T, i: number) => B): boolean {
  for (let i = 0; it.__more(); i++) if (f(it.__value(), i)) { it.__close(); return true; }
  return false;
}
function __iter_every<T, B>(it: __Iterator<T>, f: (x: T, i: number) => B): boolean {
  for (let i = 0; it.__more(); i++) if (!f(it.__value(), i)) { it.__close(); return false; }
  return true;
}
function __iter_find<T, B>(it: __Iterator<T>, f: (x: T, i: number) => B): T | undefined {
  for (let i = 0; it.__more(); i++) { const x: T = it.__value(); if (f(x, i)) { it.__close(); return x; } }
  return undefined;
}
function __iter_reduce<T, A>(it: __Iterator<T>, f: (a: A, x: T, i: number) => A, first: A): A {
  let a: A = first;
  for (let i = 0; it.__more(); i++) a = f(a, it.__value(), i);
  return a;
}
function __iter_reduce1<T>(it: __Iterator<T>, f: (a: T, x: T, i: number) => T): T {
  if (!it.__more()) throw new TypeError("Reduce of a done iterator with no initial value");
  let a: T = it.__value();
  for (let i = 1; it.__more(); i++) a = f(a, it.__value(), i);
  return a;
}
function __iter_map<T, U>(it: __Iterator<T>, f: (x: T, i: number) => U): __Iterator<U> { return new __Mapped<T, U>(it, f); }
function __iter_flatMap<T, U>(it: __Iterator<T>, f: (x: T, i: number) => U[]): __Iterator<U> { return new __Flattened<T, U>(it, f); }
function __iter_filter<T, B>(it: __Iterator<T>, f: (x: T, i: number) => B): __Iterator<T> { return new __Filtered<T, B>(it, f); }
function __iter_take<T>(it: __Iterator<T>, n: number): __Iterator<T> { return new __Part<T>(it, 0, n); }
function __iter_drop<T>(it: __Iterator<T>, n: number): __Iterator<T> { return new __Part<T>(it, n, Infinity); }

// What `map` and the others of an iterator give.
class __Mapped<T, U> extends __Iterator<U> {
  from: __Iterator<T>;
  f: (x: T, i: number) => U;
  at: number = 0;
  constructor(from: __Iterator<T>, f: (x: T, i: number) => U) { super(); this.from = from; this.f = f; }
  __more(): boolean { return this.from.__more(); }
  __value(): U { const f = this.f; return f(this.from.__value(), this.at++); }
  __close(): void { this.from.__close(); }
}
class __Flattened<T, U> extends __Iterator<U> {
  from: __Iterator<T>;
  f: (x: T, i: number) => U[];
  at: number = 0;
  part: U[] = [];
  next_: number = 0;
  constructor(from: __Iterator<T>, f: (x: T, i: number) => U[]) { super(); this.from = from; this.f = f; }
  __more(): boolean {
    const f = this.f;
    while (this.next_ >= this.part.length) {
      if (!this.from.__more()) return false;
      this.part = f(this.from.__value(), this.at++);
      this.next_ = 0;
    }
    return true;
  }
  __value(): U { return this.part[this.next_++]; }
  __close(): void { this.from.__close(); }
}
class __Filtered<T, B> extends __Iterator<T> {
  from: __Iterator<T>;
  f: (x: T, i: number) => B;
  at: number = 0;
  found: T[] = [];
  constructor(from: __Iterator<T>, f: (x: T, i: number) => B) { super(); this.from = from; this.f = f; }
  __more(): boolean {
    const f = this.f;
    while (this.from.__more()) {
      const x: T = this.from.__value();
      if (f(x, this.at++)) { this.found = [x]; return true; }
    }
    return false;
  }
  __value(): T { return this.found[0]; }
  __close(): void { this.from.__close(); }
}
class __Part<T> extends __Iterator<T> {
  from: __Iterator<T>;
  skip: number;
  left: number;
  constructor(from: __Iterator<T>, skip: number, left: number) { super(); this.from = from; this.skip = skip; this.left = left; }
  __more(): boolean {
    while (this.skip > 0) {
      if (!this.from.__more()) return false;
      this.from.__value();
      this.skip--;
    }
    if (this.left <= 0) { this.from.__close(); return false; }
    this.left--;
    return this.from.__more();
  }
  __value(): T { return this.from.__value(); }
  __close(): void { this.from.__close(); }
}

type IteratorResult<T, R = any> = { value: T; done: false } | __Done<R>;
// To a program `value` is an `R` (`Compiler::member`). After the end it is
// undefined.
interface __Done<R> { value: R | undefined; done: true; }

// What a `function*` gives. Its body is a closure that returns true when it
// has got to a `yield` (resume.rs).
class Generator<T, R = any, N = any> extends __Iterator<T> {
  body: (() => boolean) | null = null;
  item!: T;
  result!: R | undefined;
  input: N | undefined = undefined;
  error: unknown = undefined;
  // How the body goes on: 0 with a value, 1 with a throw, 2 with a return.
  how: number = 0;
  started: boolean = false;
  done: boolean = false;

  __start(body: () => boolean): void { this.body = body; }
  __more(): boolean {
    const body = this.body;
    if (this.done || body === null) return false;
    // So a throw leaves it, and it cannot run itself.
    this.done = true;
    this.started = true;
    __toNext = undefined;
    const more = body();
    if (more) this.done = false; else { this.body = null; __ended = this.result; }
    return more;
  }
  __value(): T { return this.item; }
  __yielded(x: T): void { this.item = x; }
  __returned(x: R): void { this.result = x; }
  __delegated(): R { return this.result as R; }
  __left(): unknown { return this.result; }
  __passedOn(): void { this.how = 0; }
  // What is sent to a generator goes on to the one that it is in a `yield*` of.
  __take(how: number, error: unknown, input: unknown): void { this.how = how; this.error = error; this.input = input as N | undefined; }
  __stopped(): boolean { return this.how === 2; }
  __sent(): N {
    if (this.how === 1) { this.how = 0; throw this.error; }
    return this.input as N;
  }
  __close(): void {
    if (this.done) return;
    if (!this.started) { this.done = true; return; }
    this.how = 2;
    this.__more();
    this.how = 0;
  }
  __next(): IteratorResult<T, R> {
    if (this.__more()) return { value: this.item, done: false };
    const r: R | undefined = this.result;
    this.result = undefined;
    return { value: r, done: true };
  }
  // `next` in a program (`method_call`): it takes a value here.
  __resume(x?: N): IteratorResult<T, R> { this.input = x; return this.__next(); }
  return(x?: R): IteratorResult<T, R> {
    if (this.done || !this.started) { this.done = true; return { value: x, done: true }; }
    this.result = x;
    this.how = 2;
    const r = this.__next();
    this.how = 0;
    return r;
  }
  __ends(): ((v?: any) => any) | undefined { return (v?: any): any => this.return(v as R | undefined); }
  throw(e: unknown): IteratorResult<T, R> {
    if (this.done || !this.started) { this.done = true; throw e; }
    this.error = e;
    this.how = 1;
    return this.__next();
  }
}

// An object with the methods of an iterator, and one that gives such objects.
interface __IteratorLike<T> {
  next(): IteratorResult<T>;
  return?(v?: any): any;
}
class __Protocol<T, R> extends __Iterator<T> {
  step: () => R;
  // Its `return`, for a loop that is left early.
  closer: ((v?: any) => any) | null;
  open: boolean = false;
  item!: T;
  constructor(step: () => R, closer: ((v?: any) => any) | null) { super(); this.step = step; this.closer = closer; }
  __more(): boolean {
    const step = this.step;
    // One that throws or has ended is not closed.
    this.open = false;
    const r = step();
    __toNext = undefined;
    if (r.done) { __ended = r.value; return false; }
    this.open = true;
    this.item = r.value as T;
    return true;
  }
  __value(): T { return this.item; }
  __close(): void {
    const f = this.closer;
    if (!this.open || f === null) return;
    this.open = false;
    f();
  }
  __ends(): ((v?: any) => any) | undefined { return this.closer ?? undefined; }
}
function __protocol<T, R>(step: () => R, closer: ((v?: any) => any) | null): __Iterator<T> { return new __Protocol<T, R>(step, closer); }
function __protocol_like<T>(from: __IteratorLike<T>): __Iterator<T> {
  return new __Protocol<T, IteratorResult<T>>(() => from.next(), from.return ? (v?: any): any => from.return!(v) : null);
}
class __Iterates<T> extends __Iterable<T> {
  make: () => __Iterator<T>;
  //%N of: unknown = undefined;
  constructor(make: () => __Iterator<T>) { super(); this.make = make; }
  [Symbol.iterator](): __Iterator<T> { return this.make(); }
  //%N __given(): unknown { return this.of ?? this; }
}
function __iterable<T>(make: () => __Iterator<T>): __Iterable<T> { return new __Iterates<T>(make); }
//%N function __iterable_of<T>(make: () => __Iterator<T>, of: unknown): __Iterable<T> { const i = new __Iterates<T>(make); i.of = of; return i; }
//%N // What was given where an `Iterable` was expected.
//%N function __original<T>(x: __Iterable<T>): unknown { return x.__given(); }
function __array_iterable<T>(a: T[]): __Iterable<T> {
  //%N if (true) return __iterable_of<T>(() => new __ArrayValues<T>(a), a);
  return new __Iterates<T>(() => new __ArrayValues<T>(a));
}
function __array_unknowns<T>(a: T[]): __Iterable<unknown> { const all: unknown[] = []; for (const x of a) all.push(x); return __array_iterable<unknown>(all); }
function __str_iterable<T>(s: string): __Iterable<string> { const all = [...s]; return new __Iterates<string>(() => new __ArrayValues<string>(all)); }
// Of a pattern `[a, b]`, whose iterator is closed; all for `n` = -1.
function __iter_firsts<T>(xs: __Iterable<T>, n: number): T[] {
  const out: T[] = [];
  if (n === 0) return out;
  for (const x of xs) { out.push(x); if (out.length === n) break; }
  return out;
}
function __collect<T>(it: __Iterator<T>): T[] {
  const out: T[] = [];
  while (it.__more()) out.push(it.__value());
  return out;
}

// The keys of a Map or Set in the order they were added, and a hash index
// into them. A removed key stays, with hash -1, until the table is replaced
// by one without holes; iterators then follow `next`.
// `__Inspector` and others read `keys`, `hashes` and `size` by their places.
class __Table<K> {
  keys: K[] = [];
  // The hashes of the keys, or -1 for one that was deleted.
  hashes: __I32;
  // How many keys there are, with the deleted ones.
  used: number = 0;
  // The numbers of the keys, from 1, by their hashes; none for a table with
  // so few that looking at all hashes is faster.
  index: __I32 | null = null;
  size: number = 0;
  mask: number;
  next: __Table<K> | null = null;
  cleared: boolean = false;
  // The first bits of a hash, which has 30, are the place in `index`. This
  // leaves as many as that needs.
  shift: number;
  // The hashes of integers are spread evenly if the integers follow each
  // other, but some distances between them put many in few places. Once a
  // key is far from its place, the hashes are mixed.
  mixes: boolean = false;
  // `room`: a power of two, for that many keys.
  constructor(room: number) {
    this.hashes = __I32(room);
    this.mask = (room * 2 - 1) | 0;
    this.shift = (Math.clz32(room * 2 - 1) - 2) | 0;
    if (room > 8) this.index = __I32(room * 2);
  }
  find(key: K, hash: number): number {
    const index = this.index, hashes = this.hashes, keys = this.keys, h = hash | 0;
    if (index === null) {
      const n = this.used;
      for (let e = 0; e < n; e++) {
        if (hashes[e] === h) {
          const k = keys[e];
          if (k === key || (k !== k && key !== key)) return e;
        }
      }
      return -1;
    }
    const mask = this.mask;
    let i = (h >>> this.shift) | 0;
    if (this.mixes) i = ((Math.imul(h ^ (h >>> 15), -1640531535) >>> 2) >>> this.shift) | 0;
    while (true) {
      const e = (index[i] - 1) | 0;
      if (e < 0) return -1;
      if (hashes[e] === h) {
        const k = keys[e];
        if (k === key || (k !== k && key !== key)) return e;
      }
      i = (i + 1) & mask;
    }
  }
  add(key: K, hash: number): void {
    const index = this.index, at = this.used;
    this.keys.push(key);
    this.hashes[at] = hash;
    this.used = (at + 1) | 0;
    this.size++;
    if (index === null) return;
    const mask = this.mask, h = hash | 0;
    let place = (h >>> this.shift) | 0;
    if (this.mixes) place = ((Math.imul(h ^ (h >>> 15), -1640531535) >>> 2) >>> this.shift) | 0;
    let i = place;
    while (index[i] !== 0) i = (i + 1) & mask;
    index[i] = at + 1;
    if (((i - place) & mask) > 64 && !this.mixes) this.mix();
  }
  // Makes the index again, with mixed hashes.
  mix(): void {
    const mask = this.mask, hashes = this.hashes, n = this.used, index = __I32(mask + 1);
    for (let e = 0; e < n; e++) {
      const h = hashes[e] | 0;
      // Not for a deleted key, which nobody looks for.
      if (h < 0) continue;
      let i = ((Math.imul(h ^ (h >>> 15), -1640531535) >>> 2) >>> this.shift) | 0;
      while (index[i] !== 0) i = (i + 1) & mask;
      index[i] = e + 1;
    }
    this.mixes = true;
    this.index = index;
  }
  full(): boolean { return this.used === this.hashes.length; }
  // A table with room for more, without the holes.
  packed(): __Table<K> {
    let room = 8;
    while (room < this.size * 2) room *= 2;
    const to = new __Table<K>(room);
    const keys = this.keys, hashes = this.hashes, n = this.used;
    for (let i = 0; i < n; i++) if (hashes[i] >= 0) to.add(keys[i], hashes[i]);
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
    const hashes = t.hashes, n = t.used;
    let i = this.at;
    while (i < n && hashes[i] < 0) i++;
    if (i >= n) { this.at = i; return false; }
    this.at = i + 1;
    return true;
  }
}

class __Keys<K> extends __TableIterator<K, K> {
  __value(): K { return this.table.keys[this.at - 1]; }
}

// Those of a set.
class __Members<K> extends __Keys<K> {}

class __KeyPairs<K> extends __TableIterator<K, [K, K]> {
  __value(): [K, K] { const k = this.table.keys[this.at - 1]; return [k, k]; }
}

class __Values<K, V> extends __TableIterator<K, V> {
  map: Map<K, V>;
  constructor(map: Map<K, V>) { super(map.__table); this.map = map; }
  __value(): V { return this.map.__items[this.at - 1]; }
}

class __Entries<K, V> extends __TableIterator<K, [K, V]> {
  map: Map<K, V>;
  constructor(map: Map<K, V>) { super(map.__table); this.map = map; }
  __value(): [K, V] { return [this.table.keys[this.at - 1], this.map.__items[this.at - 1]]; }
}

class Map<K, V> extends __Iterable<[K, V]> {
  __table: __Table<K> = new __Table<K>(8);
  __items: V[] = [];
  constructor(entries?: [K, V][] | null) {
    super();
    if (entries) for (const [k, v] of entries) this.set(k, v);
  }
  get size(): number { return this.__table.size; }
  get(key: K): V | undefined {
    const e = this.__table.find(key, __hash(key));
    return e < 0 ? undefined : this.__items[e];
  }
  has(key: K): boolean { return this.__table.find(key, __hash(key)) >= 0; }
  set(key: K, value: V): Map<K, V> {
    const hash = __hash(key);
    const e = this.__table.find(key, hash);
    if (e >= 0) { this.__items[e] = value; return this; }
    if (this.__table.full()) this.__pack();
    this.__table.add(key, hash);
    this.__items.push(value);
    return this;
  }
  delete(key: K): boolean {
    const e = this.__table.find(key, __hash(key));
    if (e < 0) return false;
    this.__table.hashes[e] = -1;
    this.__table.size--;
    if (this.__items.length > this.__table.size * 4 + 32) this.__pack();
    return true;
  }
  clear(): void {
    const t = this.__table;
    t.cleared = true;
    t.next = this.__table = new __Table<K>(8);
    this.__items = [];
  }
  __pack(): void {
    const from = this.__table, old = this.__items;
    this.__table = from.packed();
    const items: V[] = [];
    for (let i = 0; i < old.length; i++) if (from.hashes[i] >= 0) items.push(old[i]);
    this.__items = items;
  }
  forEach(f: (value: V, key: K, map: Map<K, V>) => void): void {
    const it = new __Keys<K>(this.__table);
    while (it.__more()) f(this.__items[it.at - 1], it.__value(), this);
  }
  keys(): __Iterator<K> { return new __Keys<K>(this.__table); }
  values(): __Iterator<V> { return new __Values<K, V>(this); }
  entries(): __Iterator<[K, V]> { return new __Entries<K, V>(this); }
  [Symbol.iterator](): __Iterator<[K, V]> { return new __Entries<K, V>(this); }
}

// `m.get(key)`, without a box for the number.
function __numberIn(m: Map<number, number>, key: number): __Opt {
  const t = m.__table, index = t.index, x = key | 0;
  // `__Table.find` for an integer, with `$hash_num` in library.rs.
  if (x === key && index !== null) {
    const keys = t.keys, mask = t.mask, h = (Math.imul(x, -1640531535) >>> 2) | 0;
    let i = (h >>> t.shift) | 0;
    if (t.mixes) i = ((Math.imul(h ^ (h >>> 15), -1640531535) >>> 2) >>> t.shift) | 0;
    while (true) {
      const e = (index[i] - 1) | 0;
      if (e < 0) return undefined;
      if (keys[e] === key && t.hashes[e] >= 0) return m.__items[e];
      i = (i + 1) & mask;
    }
  }
  const e = t.find(key, __hash(key));
  return e < 0 ? undefined : m.__items[e];
}
function __textNumberIn(m: Map<string, number>, key: string): __Opt {
  const e = m.__table.find(key, __hash(key));
  return e < 0 ? undefined : m.__items[e];
}

class Set<T> extends __Iterable<T> {
  __table: __Table<T> = new __Table<T>(8);
  constructor(values?: T[] | null) {
    super();
    if (values) for (const v of values) this.add(v);
  }
  get size(): number { return this.__table.size; }
  has(value: T): boolean { return this.__table.find(value, __hash(value)) >= 0; }
  add(value: T): Set<T> {
    const hash = __hash(value);
    if (this.__table.find(value, hash) >= 0) return this;
    if (this.__table.full()) this.__table = this.__table.packed();
    this.__table.add(value, hash);
    return this;
  }
  delete(value: T): boolean {
    const t = this.__table;
    const e = t.find(value, __hash(value));
    if (e < 0) return false;
    t.hashes[e] = -1;
    t.size--;
    if (t.keys.length > t.size * 4 + 32) this.__table = t.packed();
    return true;
  }
  clear(): void {
    const t = this.__table;
    t.cleared = true;
    t.next = this.__table = new __Table<T>(8);
  }
  forEach(f: (value: T, key: T, set: Set<T>) => void): void {
    const it = new __Keys<T>(this.__table);
    while (it.__more()) { const v = it.__value(); f(v, v, this); }
  }
  keys(): __Iterator<T> { return new __Members<T>(this.__table); }
  values(): __Iterator<T> { return new __Members<T>(this.__table); }
  entries(): __Iterator<[T, T]> { return new __KeyPairs<T>(this.__table); }
  [Symbol.iterator](): __Iterator<T> { return new __Members<T>(this.__table); }
}

type ReadonlyMap<K, V> = Map<K, V>;
type BufferEncoding = "ascii" | "utf8" | "utf-8" | "utf16le" | "utf-16le" | "ucs2" | "ucs-2" | "base64" | "base64url" | "latin1" | "binary" | "hex";
interface ProxyHandler<T> {
  get?(target: T, key: string | symbol, receiver: any): any;
  set?(target: T, key: string | symbol, value: any, receiver: any): boolean;
  apply?(target: T, self: any, args: any[]): any;
  has?(target: T, key: string | symbol): boolean;
  deleteProperty?(target: T, key: string | symbol): boolean;
  ownKeys?(target: T): any;
  construct?(target: T, args: any[], made: any): any;
  defineProperty?(target: T, key: string | symbol, about: any): boolean;
  getOwnPropertyDescriptor?(target: T, key: string | symbol): any;
  getPrototypeOf?(target: T): any;
}
// What each proxy stands for, for `console.log` (`typed_proxies.rs`).
//%y const __targets: WeakMap<object, unknown> = new WeakMap<object, unknown>();
//%y function __proxied(p: unknown, t: unknown): void { __targets.set(p as object, t); }
function __proxyRefused(key: string): void { throw new TypeError("'set' on proxy: trap returned falsish for property '" + key + "'"); }
function __proxyTraps(): void { throw new TypeError("this trap of a Proxy is not supported yet"); }
function __reflectSet(x: any, key: any, v: any): boolean { x[key] = v; return true; }
function __reflectDelete(x: any, key: any): boolean { return delete x[key]; }
interface Console { log(...a: unknown[]): void; info(...a: unknown[]): void; debug(...a: unknown[]): void; warn(...a: unknown[]): void; error(...a: unknown[]): void; }
type ReadonlySet<T> = Set<T>;
type Iterable<T, R = any, N = any> = __Iterable<T>;
type Iterator<T, R = any, N = any> = __Iterator<T>;
type IteratorObject<T, R = any, N = any> = __Iterator<T>;
type ArrayIterator<T> = __Iterator<T>;
type IterableIterator<T, R = any, N = any> = __Iterator<T>;
type MapIterator<T> = __Iterator<T>;
type SetIterator<T> = __Iterator<T>;

// --- Numbers and strings. `x.m(...)` calls `__num_m` or `__str_m`, and
// `Number.f(...)` calls `__Number_f`.

function __isNaN(x: number): boolean { return x !== x; }
function __isFinite(x: number): boolean { return x - x === 0; }
function __Number_isNaN(x: number): boolean { return x !== x; }
function __Number_isFinite(x: number): boolean { return x - x === 0; }
function __Number_isInteger(x: number): boolean { return x - x === 0 && Math.trunc(x) === x; }
function __Number_isSafeInteger(x: number): boolean {
  return x - x === 0 && Math.trunc(x) === x && Math.abs(x) <= 9007199254740991;
}
// What `Math.max(...xs)` takes from any `xs`.
function __numbers(xs: any): number[] {
  const out: number[] = [];
  for (const x of xs) out.push(__valueToNumber(x));
  return out;
}

// `Number.isNaN(x)` and the others for any `x`.
function __numberIs(x: unknown, what: string): boolean {
  if (typeof x !== "number") return false;
  if (what === "NaN") return x !== x;
  if (what === "Finite") return x - x === 0;
  return what === "Integer" ? __Number_isInteger(x) : __Number_isSafeInteger(x);
}
function __Number_parseFloat(s: string): number { return __parseFloat(s); }
function __Number_parseInt(s: string, radix: number = 0): number { return __parseInt(s, radix); }

// The digits of m * 2^e, or of (m + 1/2) * 2^e with `half`: an integer m and
// the exact value, as limbs of 7 digits, the lowest first. Below the decimal
// point are `-e` digits (one more with `half`) if that is not negative.
function __limbs(m: number, e: number, half: boolean): number[] {
  const out: number[] = [];
  while (m > 0) { const q = Math.floor(m / 10000000); out.push(m - q * 10000000); m = q; }
  if (half) { __times(out, 2, 1); e--; }
  while (e >= 20) { __times(out, 1048576, 0); e -= 20; }
  while (e > 0) { __times(out, 2, 0); e--; }
  while (e <= -10) { __times(out, 9765625, 0); e += 10; }
  while (e < 0) { __times(out, 5, 0); e++; }
  return out;
}

function __times(a: number[], by: number, add: number): void {
  let carry = add;
  for (let i = 0; i < a.length; i++) {
    const v = a[i] * by + carry;
    carry = Math.floor(v / 10000000);
    a[i] = v - carry * 10000000;
  }
  while (carry > 0) { const q = Math.floor(carry / 10000000); a.push(carry - q * 10000000); carry = q; }
}

function __digits(limbs: number[]): string {
  if (limbs.length === 0) return "0";
  let s = "" + limbs[limbs.length - 1];
  for (let i = limbs.length - 2; i >= 0; i--) s += __str_padStart("" + limbs[i], 7, "0");
  return s;
}

// A finite x >= 0 as an integer times 2^e: the integer. `__exponent` is e.
function __mantissa(x: number): number {
  const hi = __hi(x), top = hi & 0xFFFFF;
  return (hi >>> 20 === 0 ? top : top + 0x100000) * 4294967296 + __lo(x);
}

function __exponent(x: number): number {
  const e = __hi(x) >>> 20;
  return (e === 0 ? 1 : e) - 1075;
}

// `digits` (a number without its point) rounded to its first `keep` digits,
// halves up. It may get one digit more.
function __rounded(digits: string, keep: number): string {
  if (keep >= digits.length) return digits + "0".repeat(keep - digits.length);
  if (keep < 0) return "";
  const up = digits.charCodeAt(keep) >= 53;
  if (!up) return digits.slice(0, keep);
  let i = keep - 1;
  while (i >= 0 && digits.charCodeAt(i) === 57) i--;
  const zeros = "0".repeat(keep - 1 - i);
  if (i < 0) return "1" + zeros;
  return digits.slice(0, i) + String.fromCharCode(digits.charCodeAt(i) + 1) + zeros;
}

// As in en-US, the only locale there is.
function __num_toLocaleString(x: number, locale?: string): string {
  if (locale !== undefined && locale !== "en-US" && locale !== "en") throw new RangeError("the locale " + locale + " is not supported");
  if (x !== x) return "NaN";
  const a = Math.abs(x), sign = x < 0 || 1 / x < 0 ? "-" : "";
  if (a === Infinity) return sign + "\u221e";
  const text = "" + a;
  if (text.includes("e")) return a < 1 ? sign + "0" : "" + x;
  const point = text.indexOf(".");
  let whole = point < 0 ? text : text.slice(0, point), part = point < 0 ? "" : text.slice(point + 1);
  if (part.length > 3) {
    let n = Number(part.slice(0, 3)) + (part.charCodeAt(3) >= 53 ? 1 : 0);
    if (n === 1000) { n = 0; whole = "" + (Number(whole) + 1); }
    part = __str_padStart("" + n, 3, "0");
    while (part.endsWith("0")) part = part.slice(0, part.length - 1);
  }
  let out = "";
  for (let i = 0; i < whole.length; i++) {
    if (i > 0 && (whole.length - i) % 3 === 0) out += ",";
    out += whole.charAt(i);
  }
  return sign + out + (part === "" ? "" : "." + part);
}

class URIError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "URIError"; }
}

class EvalError extends Error {
  constructor(message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "EvalError"; }
}

function __percent(byte: number): string {
  const digits = "0123456789ABCDEF";
  return "%" + digits.charAt(byte >> 4) + digits.charAt(byte & 15);
}
// All but letters, digits and `keep` as the bytes of UTF-8.
function __encodeWith(s: string, keep: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 128) {
      const plain = (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || keep.includes(s.charAt(i));
      out += plain ? s.charAt(i) : __percent(c);
      continue;
    }
    if (c < 0x800) { out += __percent(0xc0 | (c >> 6)) + __percent(0x80 | (c & 63)); continue; }
    if (c < 0xd800 || c > 0xdfff) { out += __percent(0xe0 | (c >> 12)) + __percent(0x80 | ((c >> 6) & 63)) + __percent(0x80 | (c & 63)); continue; }
    const low = i + 1 < s.length ? s.charCodeAt(i + 1) : 0;
    if (c > 0xdbff || low < 0xdc00 || low > 0xdfff) throw new URIError("URI malformed");
    const all = 0x10000 + ((c & 0x3ff) << 10) + (low & 0x3ff);
    out += __percent(0xf0 | (all >> 18)) + __percent(0x80 | ((all >> 12) & 63)) + __percent(0x80 | ((all >> 6) & 63)) + __percent(0x80 | (all & 63));
    i++;
  }
  return out;
}
function __encodeURIComponent(s: string): string { return __encodeWith(s, "-_.!~*'()"); }
function __encodeURI(s: string): string { return __encodeWith(s, "-_.!~*'();/?:@&=+$,#"); }
function __hexAt(s: string, i: number): number {
  const c = i < s.length ? s.charCodeAt(i) : 0;
  const v = c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : -1;
  if (v < 0) throw new URIError("URI malformed");
  return v;
}
function __decodeWith(s: string, leave: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    if (s.charAt(i) !== "%") { out += s.charAt(i); continue; }
    const from = i, byte = __hexAt(s, i + 1) * 16 + __hexAt(s, i + 2);
    i += 2;
    if (byte < 128) {
      const c = String.fromCharCode(byte);
      out += leave.includes(c) ? s.slice(from, i + 1) : c;
      continue;
    }
    const more = byte >= 0xc2 && byte < 0xe0 ? 1 : byte >= 0xe0 && byte < 0xf0 ? 2 : byte >= 0xf0 && byte < 0xf5 ? 3 : 0;
    let code = byte & (63 >> more);
    for (let k = 0; k < more; k++) {
      if (i + 1 >= s.length || s.charAt(i + 1) !== "%") throw new URIError("URI malformed");
      const next = __hexAt(s, i + 2) * 16 + __hexAt(s, i + 3);
      if ((next & 0xc0) !== 0x80) throw new URIError("URI malformed");
      code = code * 64 + (next & 63);
      i += 3;
    }
    const least = more === 1 ? 0x80 : more === 2 ? 0x800 : 0x10000;
    if (more === 0 || code < least || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) throw new URIError("URI malformed");
    out += String.fromCodePoint(code);
  }
  return out;
}
function __decodeURIComponent(s: string): string { return __decodeWith(s, ""); }
function __decodeURI(s: string): string { return __decodeWith(s, ";/?:@&=+$,#"); }

function __notDefined(of: unknown, name: string): unknown { throw new ReferenceError(name + " is not defined"); }
function __escape(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || "@*_+-./".includes(s.charAt(i))) out += s.charAt(i);
    else out += c < 256 ? __percent(c) : "%u" + __percent(c >> 8).slice(1) + __percent(c & 255).slice(1);
  }
  return out;
}
function __unescape(s: string): string {
  const code = (at: number, n: number): number => {
    let v = at + n > s.length ? -1 : 0;
    for (let k = at; k < at + n && v >= 0; k++) {
      const d = "0123456789abcdef".indexOf(s.charAt(k).toLowerCase());
      v = d < 0 ? -1 : v * 16 + d;
    }
    return v;
  };
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const wide = s.charAt(i) === "%" && s.charAt(i + 1) === "u";
    const c = s.charAt(i) !== "%" ? -1 : wide ? code(i + 2, 4) : code(i + 1, 2);
    if (c < 0) { out += s.charAt(i); continue; }
    out += String.fromCharCode(c);
    i += wide ? 5 : 2;
  }
  return out;
}

function __Object_is(a: unknown, b: unknown): boolean {
  if (typeof a === "number" && typeof b === "number") return a === b ? a !== 0 || 1 / a === 1 / b : a !== a && b !== b;
  return a === b;
}

function __num_toFixed(x: number, places: number = 0): string {
  if (places < 0 || places > 100) throw new RangeError("toFixed() digits argument must be between 0 and 100");
  if (!(Math.abs(x) < 1e21)) return "" + x;
  const f = Math.trunc(places), a = Math.abs(x);
  if (f <= 15 && a < 4503599627370496) {
    // The fraction in units of the last place, unless it is so near to a half
    // that its rounding may decide.
    let whole = Math.floor(a);
    const units = __power10(f), p = (a - whole) * units;
    let n = Math.floor(p);
    const d = p - n;
    if (Math.abs(d - 0.5) > p * 3e-16 && d !== 0.5) {
      if (d > 0.5) n++;
      if (n === units) { n = 0; whole++; }
      const s = f === 0 ? "" + whole : whole + "." + __str_padStart("" + n, f, "0");
      return x < 0 ? "-" + s : s;
    }
  }
  const e = __exponent(a), below = e < 0 ? -e : 0;
  let digits = __digits(__limbs(__mantissa(a), e, false));
  digits = __str_padStart(digits, below + 1, "0");
  let s = __rounded(digits, digits.length - below + f);
  s = __str_padStart(s, f + 1, "0");
  if (f > 0) s = s.slice(0, s.length - f) + "." + s.slice(s.length - f);
  return x < 0 ? "-" + s : s;
}

// The first `n` digits of a finite x > 0, and its decimal exponent after them.
function __scientific(x: number, n: number): string {
  const e = __exponent(x), below = e < 0 ? -e : 0;
  const digits = __digits(__limbs(__mantissa(x), e, false));
  let exp = digits.length - 1 - below;
  let s = __rounded(digits, n);
  if (s.length > n) { s = s.slice(0, n); exp++; }
  return s + "e" + exp;
}

function __exponential(digits: string, exp: string): string {
  const e = exp.charCodeAt(0) === 45 ? exp : "+" + exp;
  return (digits.length > 1 ? digits.charAt(0) + "." + digits.slice(1) : digits) + "e" + e;
}

function __num_toExponential(x: number, places: number = -1): string {
  if (x - x !== 0) return "" + x;
  if (places > 100 || places < -1) throw new RangeError("toExponential() argument must be between 0 and 100");
  const sign = x < 0 ? "-" : "", a = Math.abs(x);
  if (a === 0) return sign + __exponential("0" + "0".repeat(Math.max(places, 0)), "0");
  if (places < 0) {
    // As many digits as tell it from other numbers: those of `"" + a`.
    let s = "" + a, exp = 0;
    const at = s.indexOf("e");
    if (at >= 0) { exp = __toNumber(s.slice(at + 1)); s = s.slice(0, at); }
    const dot = s.indexOf(".");
    if (dot >= 0) { exp += dot - 1; s = s.slice(0, dot) + s.slice(dot + 1); } else exp += s.length - 1;
    let from = 0, to = s.length;
    while (s.charCodeAt(from) === 48) { from++; exp--; }
    while (to > from + 1 && s.charCodeAt(to - 1) === 48) to--;
    return sign + __exponential(s.slice(from, to), "" + exp);
  }
  const s = __scientific(a, Math.trunc(places) + 1), at = s.indexOf("e");
  return sign + __exponential(s.slice(0, at), s.slice(at + 1));
}

function __num_toPrecision(x: number, precision: number = -1): string {
  if (precision === -1 || x - x !== 0) return "" + x;
  if (precision < 1 || precision > 100) throw new RangeError("toPrecision() argument must be between 1 and 100");
  const p = Math.trunc(precision), sign = x < 0 ? "-" : "", a = Math.abs(x);
  if (a === 0) return sign + (p > 1 ? "0." + "0".repeat(p - 1) : "0");
  const s = __scientific(a, p), at = s.indexOf("e"), digits = s.slice(0, at), exp = __toNumber(s.slice(at + 1));
  if (exp < -6 || exp >= p) return sign + __exponential(digits, "" + exp);
  if (exp === p - 1) return sign + digits;
  if (exp >= 0) return sign + digits.slice(0, exp + 1) + "." + digits.slice(exp + 1);
  return sign + "0." + "0".repeat(-exp - 1) + digits;
}

// Writes the hexadecimal digits of the 32 bits `v` before `at`, at least
// `least` of them. Gives where they start.
function __hexDigits(v: number, all: __I16, at: number, least: number): number {
  let rest = v | 0, i = at | 0;
  const to = i - least;
  while (rest !== 0 || i > to) {
    const d = rest & 15;
    i--;
    all[i] = d < 10 ? 48 + d : 87 + d;
    rest = (rest >>> 4) | 0;
  }
  return i;
}

function __num_toString(x: number, radix: number = 10): string {
  if (radix < 2 || radix > 36) throw new RangeError("toString() radix argument must be between 2 and 36");
  if (radix === 10 || x - x !== 0) return "" + x;
  const chars = "0123456789abcdefghijklmnopqrstuvwxyz", a = Math.abs(x);
  let whole = Math.floor(a), part = a - whole;
  if (part === 0 && a <= 2147483647) {
    // At most 31 digits and a sign.
    const all = __I16(32), one = 1 / radix;
    let at = 32, rest = a | 0;
    if (radix === 16) { at = __hexDigits(rest, all, at, 1); rest = -1; }
    while (rest >= 0) {
      let next = (rest * one) | 0, d = rest - next * radix;
      if (d >= radix) { next++; d -= radix; }
      at--;
      all[at] = d < 10 ? 48 + d : 87 + d;
      rest = next > 0 ? next : -1;
    }
    if (x < 0) { at--; all[at] = 45; }
    const out = __I16(32 - at);
    __copy(out, 0, all, at, 32 - at);
    return __ofUnits(out);
  }
  if (part === 0 && a <= 9007199254740991) {
    let s = "";
    do {
      const rest = Math.floor(whole / radix);
      s = chars.charAt(whole - rest * radix) + s;
      whole = rest;
    } while (whole > 0);
    return x < 0 ? "-" + s : s;
  }
  // Digits of the fraction until they tell the number from its neighbours.
  let delta = Math.max(0.5 * (__next(a, 1) - a), 5e-324);
  const digits: number[] = [];
  if (part >= delta) {
    while (true) {
      part *= radix;
      delta *= radix;
      const d = Math.trunc(part);
      digits.push(d);
      part -= d;
      if (part > 0.5 || (part === 0.5 && (d & 1) === 1)) {
        if (part + delta > 1) {
          // Rounds up, with a carry.
          while (true) {
            if (digits.length === 0) { whole += 1; break; }
            const last = digits.pop()!;
            if (last + 1 < radix) { digits.push(last + 1); break; }
          }
          break;
        }
      }
      if (part < delta) break;
    }
  }
  let s = "";
  while (__exponent(whole / radix) > 0) { whole /= radix; s = "0" + s; }
  do {
    const d = whole % radix;
    s = chars.charAt(d) + s;
    whole = (whole - d) / radix;
  } while (whole > 0);
  if (digits.length > 0) s += "." + digits.map((d) => chars.charAt(d)).join("");
  return x < 0 ? "-" + s : s;
}

// The number `by` places from x >= 0 in the order of the numbers.
function __next(x: number, by: number): number {
  let hi = __hi(x), lo = __lo(x) + by;
  if (lo > 4294967295) { lo -= 4294967296; hi++; } else if (lo < 0) { lo += 4294967296; hi--; }
  return __fromBits(hi, lo);
}

// 0.d1d2d3... * 10^point, for digits without zeros at either end: the nearest
// number, an even one if two are.
function __nearest(digits: string, point: number): number {
  const n = digits.length;
  if (n === 0) return 0;
  if (n <= 15) {
    // Both are exact, so one operation rounds right.
    const m = __small(digits), e = point - n;
    if (e >= 0 && e <= 22) return m * __power10(e);
    if (e < 0 && e >= -22) return m / __power10(-e);
  }
  if (point > 309) return Infinity;
  if (point < -324) return 0;
  const k = Math.min(n, 15);
  let x = __small(digits.slice(0, k)), e = point - k;
  while (e > 0) { const s = Math.min(e, 22); x *= __power10(s); e -= s; }
  while (e < 0) { const s = Math.min(-e, 22); x /= __power10(s); e += s; }
  if (x === Infinity) x = Number.MAX_VALUE;
  // Moves until the value is between the halves around x.
  while (true) {
    const above = __compare(digits, point, x);
    if (above > 0 || (above === 0 && (__lo(x) & 1) === 1)) {
      if (x === Number.MAX_VALUE) return Infinity;
      x = __next(x, 1);
      if (above === 0) return x;
      continue;
    }
    if (x === 0) return 0;
    const below = __next(x, -1);
    const c = __compare(digits, point, below);
    if (c < 0 || (c === 0 && (__lo(x) & 1) === 1)) { x = below; if (c === 0) return x; continue; }
    return x;
  }
}

// Whether 0.digits * 10^point is above (1), at (0) or below (-1) the half
// between x and the next number.
function __compare(digits: string, point: number, x: number): number {
  const e = __exponent(x) - 1, below = e < 0 ? -e : 0;
  let half = __digits(__limbs(__mantissa(x), __exponent(x), true));
  const at = half.length - below;
  if (point !== at) return point > at ? 1 : -1;
  let to = half.length;
  while (to > 0 && half.charCodeAt(to - 1) === 48) to--;
  half = half.slice(0, to);
  return digits === half ? 0 : digits > half ? 1 : -1;
}

function __small(digits: string): number {
  let m = 0;
  for (let i = 0; i < digits.length; i++) m = m * 10 + (digits.charCodeAt(i) - 48);
  return m;
}

function __power10(e: number): number {
  let p = 1;
  for (let i = 0; i < e; i++) p *= 10;
  return p;
}

// How far a decimal number goes from the start of `s`; 0 if there is none.
function __decimalEnd(s: string): number {
  let i = 0;
  const n = s.length;
  const digits = (): boolean => {
    const from = i;
    while (i < n && s.charCodeAt(i) >= 48 && s.charCodeAt(i) <= 57) i++;
    return i > from;
  };
  if (i < n && (s.charCodeAt(i) === 43 || s.charCodeAt(i) === 45)) i++;
  if (s.startsWith("Infinity", i)) return i + 8;
  let any = digits();
  if (i < n && s.charCodeAt(i) === 46) { i++; if (digits()) any = true; else if (!any) return 0; }
  if (!any) return 0;
  const end = i;
  if (i < n && (s.charCodeAt(i) === 101 || s.charCodeAt(i) === 69)) {
    i++;
    if (i < n && (s.charCodeAt(i) === 43 || s.charCodeAt(i) === 45)) i++;
    if (digits()) return i;
  }
  return end;
}

// The value of a decimal number.
function __decimal(s: string): number {
  const quick = __readNumber(s, 0, s.length);
  if (quick === quick) return quick;
  let i = 0, minus = false;
  if (s.charCodeAt(0) === 45) { minus = true; i = 1; } else if (s.charCodeAt(0) === 43) i = 1;
  if (s.startsWith("Infinity", i)) return minus ? -Infinity : Infinity;
  let digits = "", point = 0, seen = false, from = i;
  while (i < s.length) {
    const c = s.charCodeAt(i);
    if (c === 46) { digits = s.slice(from, i); seen = true; point = digits.length; from = i + 1; }
    else if (c < 48 || c > 57) break;
    i++;
  }
  digits += s.slice(from, i);
  if (!seen) point = digits.length;
  if (i < s.length) {
    let e = 0, down = false;
    i++;
    if (s.charCodeAt(i) === 45) { down = true; i++; } else if (s.charCodeAt(i) === 43) i++;
    while (i < s.length) { e = Math.min(e * 10 + (s.charCodeAt(i) - 48), 100000); i++; }
    point += down ? -e : e;
  }
  let lead = 0, to = digits.length;
  while (lead < to && digits.charCodeAt(lead) === 48) lead++;
  while (to > lead && digits.charCodeAt(to - 1) === 48) to--;
  const x = __nearest(digits.slice(lead, to), point - lead);
  return minus ? -x : x;
}

// Digits, and a point if any: the number, or -1 if there is anything else.
// Up to 15 digits, so that both the digits and the power are exact.
function __plain(s: string): number {
  const n = s.length;
  if (n === 0 || n > 16) return -1;
  let m = 0, dot = -1;
  for (let i = 0; i < n; i++) {
    const c = s.charCodeAt(i);
    if (c >= 48 && c <= 57) m = m * 10 + (c - 48);
    else if (c === 46 && dot < 0 && n > 1) dot = i;
    else return -1;
  }
  if (dot < 0) return n === 16 ? -1 : m;
  return m / __power10(n - 1 - dot);
}

function __toNumber(text: string): number {
  const plain = __plain(text);
  if (plain >= 0) return plain;
  const s = text.trim();
  if (s === "") return 0;
  if (s.length > 2 && s.charCodeAt(0) === 48) {
    const c = s.charCodeAt(1) | 32, radix = c === 120 ? 16 : c === 111 ? 8 : c === 98 ? 2 : 0;
    if (radix > 0) return __digitsEnd(s, 2, radix) === s.length ? __inRadix(s, 2, s.length, radix) : NaN;
  }
  return __decimalEnd(s) === s.length ? __decimal(s) : NaN;
}

function __anyToNumber(x: number | string | boolean | null | undefined): number {
  if (typeof x === "number") return x;
  if (typeof x === "string") return __toNumber(x);
  if (typeof x === "boolean") return x ? 1 : 0;
  return x === null ? 0 : NaN;
}

// The operators on an `any`. An object counts as its text, or a `Date` as
// its time where a number is asked for.
function __valueToNumber(x: unknown): number {
  if (typeof x === "number") return x;
  if (typeof x === "string") return __toNumber(x);
  if (typeof x === "boolean") return x ? 1 : 0;
  const kind = __kind(x);
  if (kind < 5) return kind === 0 ? 0 : NaN;
  //%n if (x instanceof __BigInt) throw new TypeError("Cannot convert a BigInt value to a number");
  //% const p = __primitive(x, "number"); if (__kind(x) === 7 && p !== x) return __valueToNumber(p);
  if (__typeName(x) === "Date") return __valueToNumber(__valueAt(x, 0));
  if (__typeName(x) === "__Symbol") throw new TypeError("Cannot convert a Symbol value to a number");
  return __toNumber(__text(x));
}

function __plus(a: unknown, b: unknown): unknown {
  if (typeof a === "number" && typeof b === "number") return a + b;
  if (typeof a === "string" && typeof b === "string") return a + b;
  //% const p = __primitive(a, "default"), q = __primitive(b, "default"); if (__kind(a) === 7 && p !== a || __kind(b) === 7 && q !== b) return __plus(p, q);
  //%n if (a instanceof __BigInt || b instanceof __BigInt) return typeof a === "string" || typeof b === "string" || __joins(a) || __joins(b) ? __text(a) + __text(b) : __bigBinary(a, b, 0);
  if (typeof a === "string" || typeof b === "string" || __kind(a) >= 5 || __kind(b) >= 5) {
    const mark = "__Symbol", s = __typeName(a) === mark ? a : __typeName(b) === mark ? b : null;
    if (s !== null && typeof a !== "string" && typeof b !== "string" && (__kind(a) < 5 || __kind(b) < 5)) return __valueToNumber(s);
    return __text(a) + __text(b);
  }
  return __valueToNumber(a) + __valueToNumber(b);
}

// `op`: 0 `<`, 1 `<=`, 2 `>`, 3 `>=`.
function __compared(a: unknown, b: unknown, op: number): boolean {
  if (typeof a !== "number" || typeof b !== "number") {
    //% const p = __primitive(a, "number"), q = __primitive(b, "number"); if (__kind(a) === 7 && p !== a || __kind(b) === 7 && q !== b) return __compared(p, q, op);
    //%n if (a instanceof __BigInt || b instanceof __BigInt) return __bigCompared(a, b, op);
    const text = (x: unknown): boolean => typeof x === "string" || (__kind(x) >= 5 && __typeName(x) !== "Date" && !__typeName(x).startsWith("Date$b"));
    if (text(a) && text(b)) {
      const s = __text(a), t = __text(b);
      return op === 0 ? s < t : op === 1 ? s <= t : op === 2 ? s > t : s >= t;
    }
  }
  const x = __valueToNumber(a), y = __valueToNumber(b);
  return op === 0 ? x < y : op === 1 ? x <= y : op === 2 ? x > y : x >= y;
}

function __looseEqual(a: unknown, b: unknown): boolean {
  const k = __kind(a), l = __kind(b);
  if (k < 2 || l < 2) return k < 2 && l < 2;
  if (k === 7 && __typeName(a) === "__Symbol" || l === 7 && __typeName(b) === "__Symbol") return a === b;
  //%n if (a instanceof __BigInt) return __bigAgainst(a, b) === 0;
  //%n if (b instanceof __BigInt) return __bigAgainst(b, a) === 0;
  if (k === l || (k >= 5 && l >= 5)) return a === b;
  //% const p = __primitive(a, "default"), q = __primitive(b, "default"); if (__kind(a) === 7 && p !== a || __kind(b) === 7 && q !== b) return __looseEqual(p, q);
  if (k >= 5) return __looseEqual(__text(a), b);
  if (l >= 5) return __looseEqual(a, __text(b));
  return __valueToNumber(a) === __valueToNumber(b);
}

function __parseFloat(text: string): number {
  const plain = __plain(text);
  if (plain >= 0) return plain;
  const s = text.trimStart(), end = __decimalEnd(s);
  return end === 0 ? NaN : __decimal(s.slice(0, end));
}

function __digitOf(c: number): number {
  if (c >= 48 && c <= 57) return c - 48;
  const l = c | 32;
  return l >= 97 && l <= 122 && c < 128 ? l - 87 : 99;
}

function __digitsEnd(s: string, from: number, radix: number): number {
  let i = from;
  while (i < s.length && __digitOf(s.charCodeAt(i)) < radix) i++;
  return i;
}

function __inRadix(s: string, from: number, to: number, radix: number): number {
  let x = 0;
  for (let i = from; i < to; i++) x = x * radix + __digitOf(s.charCodeAt(i));
  return x;
}

function __radix(x: unknown): number { return x === undefined ? 0 : Number(x) | 0; }
function __parseInt(text: string, radix: number = 0): number {
  if (radix === 0 || radix === 10) {
    const plain = __plain(text);
    if (plain >= 0 && text.charCodeAt(0) !== 46) return Math.floor(plain);
  }
  const s = text.trimStart();
  let i = 0, minus = false, r = radix | 0;
  if (s.length > 0 && (s.charCodeAt(0) === 45 || s.charCodeAt(0) === 43)) { minus = s.charCodeAt(0) === 45; i = 1; }
  if ((r === 0 || r === 16) && i + 1 < s.length && s.charCodeAt(i) === 48 && (s.charCodeAt(i + 1) | 32) === 120) { i += 2; r = 16; }
  if (r === 0) r = 10;
  if (r < 2 || r > 36) return NaN;
  const end = __digitsEnd(s, i, r);
  if (end === i) return NaN;
  const x = r === 10 ? __decimal(s.slice(i, end)) : __inRadix(s, i, end, r);
  return minus ? -x : x;
}

function __str_padStart(s: string, length: number, fill: string = " "): string {
  const n = length - s.length;
  if (!(n >= 1) || fill === "") return s;
  return fill.repeat(Math.ceil(n / fill.length)).slice(0, n) + s;
}

function __str_padEnd(s: string, length: number, fill: string = " "): string {
  const n = length - s.length;
  if (!(n >= 1) || fill === "") return s;
  return s + fill.repeat(Math.ceil(n / fill.length)).slice(0, n);
}

function __str_at(s: string, i: number): string | undefined {
  const n = Math.trunc(i), k = n < 0 ? s.length + n : n;
  return k >= 0 && k < s.length ? s.charAt(k) : undefined;
}

function __str_substr(s: string, from: number, length: number = Infinity): string {
  const start = from < 0 ? Math.max(s.length + from, 0) : from;
  return length <= 0 ? "" : s.slice(start, start + length);
}

function __str_trimLeft(s: string): string { return s.trimStart(); }
function __str_trimRight(s: string): string { return s.trimEnd(); }
// Whether no half of a pair stands alone.
function __str_isWellFormed(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0xd800 || c > 0xdfff) continue;
    const next = i + 1 < s.length ? s.charCodeAt(i + 1) : 0;
    if (c > 0xdbff || next < 0xdc00 || next > 0xdfff) return false;
    i++;
  }
  return true;
}
function __str_toWellFormed(s: string): string {
  if (__str_isWellFormed(s)) return s;
  let out = "";
  for (const c of s) out += c.length === 1 && c >= "\ud800" && c <= "\udfff" ? "\ufffd" : c;
  return out;
}

function __str_codePointAt(s: string, i: number = 0): number | undefined {
  const c = s.charCodeAt(i);
  if (!(c >= 0xD800 && c <= 0xDBFF)) return c === c ? c : undefined;
  const d = s.charCodeAt((Math.trunc(i) || 0) + 1);
  return d >= 0xDC00 && d <= 0xDFFF ? (c - 0xD800) * 1024 + d - 0xDC00 + 65536 : c;
}

function __functionName(f: unknown): string {
  //%p f = __behind(f);
  //%q const own = __ownOf(f);
  //%q if (own !== null && own.__has("name")) return __text(own.__get("name"));
  for (const n of __natives) if (n[1] === f) return n[0];
  //%5 if (__fnName(f) === "%bound") return __askBound(f, 0);
  return __fnName(f);
}
// Whether a function has a property that the program did not give it.
function __functionHas(f: unknown, key: string): boolean {
  if (key === "name" || key === "length") return true;
  const n = __classNumber(f);
  if (key !== "prototype") return n >= 0 && __classMember(n, key) !== undefined;
  if (n >= 0 || (__fnKind(f) & 524288) !== 0) return true;
  for (const k of __natives) if (k[1] === f) return k[0] >= "A" && k[0] < "[";
  return false;
}
function __functionKind(f: unknown): string {
  const kind = (__fnKind(f) >> 16) & 3;
  return kind === 0 ? "Function" : kind === 1 ? "AsyncFunction" : kind === 2 ? "GeneratorFunction" : "AsyncGeneratorFunction";
}
// The number of a class that is a value (`class_values.rs`), or -1. That file
// gives programs with such classes their own versions of the three below.
function __classNumber(f: unknown): number { return (__fnKind(f) >> 20) - 1; }
function __classIs(n: number, x: any, f: any): boolean { return false; }
function __classMember(n: number, key: string): any { return undefined; }
function __classOf(x: any): any { return undefined; }
function __classStore(n: number, key: string, v: any): boolean { return false; }
function __construct(f: unknown, a: unknown[]): any {
  //%p const p = __asProxy(f);
  //%p if (p instanceof __Proxy) return __constructFor(p, a, f);
  if (__kind(f) !== 5) throw new TypeError((__siteText() || __show(f)) + " is not a constructor");
  //%5 if (__opens(f)) return __constructOpen(f, a);
  return __call(f, a);
}
function __plainObject(): unknown { const o: Record<string, unknown> = {}; return o; }
// Whether `assert.throws` asks if `e` is an instance of `f`, and does not call it.
function __isExpected(f: unknown, e: unknown): boolean {
  //%5 if (__opens(f)) return __madeByClass.has(f as object) || __isInstance(e, f);
  return __classNumber(f) >= 0;
}
// The `prototype` that the program gave `f`.
function __givenPrototype(f: unknown): unknown {
  //%q const own = __ownOf(f);
  //%q if (own !== null && own.__has("prototype")) return own.__get("prototype");
  //%5 if (__opens(f)) return __ownProto(f);
  throw new TypeError("the prototype of a function that is no class is not supported yet");
}
function __isInstance(x: unknown, f: unknown): boolean {
  //%5 if (__isRecord(x)) {
  //%5   const p = __plainProto(f);
  //%5   if (p !== null) {
  //%5     let up: unknown = (x as Record<string, unknown>).__under;
  //%5     while (__isRecord(up)) { if (up === p) return true; up = (up as Record<string, unknown>).__under; }
  //%5     if (up === undefined || up === null) return false;
  //%5   }
  //%5 }
  const n = __classNumber(f);
  if (n < 0 && __kind(f) !== 5) throw new TypeError("Right-hand side of 'instanceof' is not callable");
  //%p x = __unproxied(x);
  //%p //%q // `f.prototype = C.prototype`
  //%p //%q const own = n < 0 ? __ownOf(f) : null, p = own === null ? undefined : own.__get("prototype");
  //%p //%q const c: any = p instanceof __Prototype ? p.__of : p === undefined || p === null ? undefined : __property(p, "constructor");
  //%p //%q if (c !== f && __kind(c) === 5 && __prototype(c) === p) return __isInstance(x, c);
  //%5 if (__opens(f)) return __isOpen(x, f);
  //%5 if (__plains.has(f) && __isRecord(x)) { for (let up: unknown = __underOf(x); up !== undefined && up !== null; up = __underOf(up)) if (up === __plains.get(f)) return true; return false; }
  //%5 // `x instanceof y.constructor`, where the program does not name the class.
  //%5 if (n < 0) for (const k of __natives) if (k[1] === f) return __isOfNative(x, k[0]);
  //%z x = __endOfChain(x);
  return __classIs(n, x, f);
}
//%5 function __isOfNative(x: unknown, name: string): boolean {
//%5   const kind = __kind(x);
//%5   if (kind < 5) return false;
//%5   if (name === "Object") return !__endsBare(x);
//%5   return name === "Function" ? kind === 5 : name === "Array" ? kind === 6 : __typeName(x) === name;
//%5 }
//%5 // `Object.create(Error.prototype) instanceof Error`
//%5 function __isBelow(x: unknown, f: unknown): boolean {
//%5   if (!__isRecord(x) || __underOf(x) === undefined) return false;
//%5   const p = __prototype(f);
//%5   for (let up: unknown = __underOf(x); __kind(up) >= 5; up = __protoOf(up, __constructorOf(up))) if (up === p || (__protoTitle(up) !== "" && __protoTitle(up) === __protoTitle(p))) return true;
//%5   return false;
//%5 }
//%5 // Whether `p` is the prototype, as an object with methods
//%5 // (`builtin_protos.rs`), of a class of errors below `Error`.
//%5 function __errorAbove(p: unknown): boolean {
//%5   const t = __protoTitle(p);
//%5   return t.length > 5 && t.endsWith("Error");
//%5 }
//%5 function __protoTitle(p: unknown): string {
//%5   if (p instanceof __Proxy && p.__made) { const c: unknown = __property(p.__t, "constructor"); return __kind(c) === 5 && __prototype(c) === p ? __functionName(c) : ""; }
//%5   if (__isRecord(p)) {
//%5     const c: unknown = (p as Record<string, unknown>).__has("constructor") ? (p as Record<string, unknown>).__get("constructor") : undefined;
//%5     return __kind(c) === 5 && !__opens(c) && __functionName(c).endsWith("Error") && __prototype(c) === p ? __functionName(c) : "";
//%5   }
//%5   if (!(p instanceof __Prototype)) return "";
//%5   const of: unknown = p.__of;
//%5   return typeof of !== "string" ? __functionName(of) : of.startsWith("of ") ? of.slice(3) : of.startsWith("above") ? of.slice(5) : of;
//%5 }
//%5 // Whether the chain of prototypes of a table has an error.
//%5 function __belowError(x: unknown): boolean {
//%5   let up: unknown = x;
//%5   while (__isRecord(up) && __protoTitle(up) === "") up = __underOf(up);
//%5   return up instanceof Error || __protoTitle(up).endsWith("Error") || (up instanceof __Prototype && __typeNamed(up.__of).endsWith("Error"));
//%5 }
//%5 // Whether the program stored a `name` in this instance of a bridge.
//%5 function __hasOwnName(x: Error): boolean {
//%5   const of = __typeName(x), at = of.indexOf("$b"), more = at > 0 ? __moreOf(x) : undefined;
//%5   return more !== undefined && more.__above !== undefined && x.name !== of.slice(0, at);
//%5 }
//%5 // What every object has from `Object.prototype`. `base.rs` reads these names
//%5 // here, so that there is one way to the end of a chain of prototypes.
//%5 function __tabled(x: unknown): boolean { return __isRecord(x); }
//%5 function __tabledOrList(x: unknown): boolean { return __isRecord(x) || Array.isArray(x); }
//%5 // Whether the chain of `x` ends before `Object.prototype`.
//%5 function __endsBare(x: unknown): boolean {
//%5   for (let up: unknown = x; __isRecord(up); up = __underOf(up)) {
//%5     if (__valueAt(up, 3) === true || __underOf(up) === null) return true;
//%5     if (__underOf(up) === undefined) return false;
//%5   }
//%5   return false;
//%5 }
//%5 const __commons: Map<string, unknown> = new Map<string, unknown>();
//%5 function __ofAll(key: string): any {
//%5   const known = __commons.get(key);
//%5   if (known !== undefined) return known;
//%5   let f: any;
//%5   if (key === "toString") f = (): any => { const t: any = __takeThis(); return __tag(t); };
//%5   else if (key === "toLocaleString") f = (): any => { const t: any = __takeThis(); return __text(t); };
//%5   else if (key === "valueOf") f = (): any => { const t: any = __takeThis(); return t; };
//%5   else if (key === "hasOwnProperty") f = (k: any): any => { const t: any = __takeThis(); return __ownHas(t, k); };
//%5   else if (key === "propertyIsEnumerable") f = (k: any): any => { const t: any = __takeThis(); return __ownHas(t, k) && Object.keys(t).includes(__keyText(k)); };
//%5   else if (key === "isPrototypeOf") f = (v: any): any => { const t: any = __takeThis(); return __standsAbove(t, v); };
//%5   else return undefined;
//%5   __titled(f, key);
//%5   __commons.set(key, f);
//%5   return f;
//%5 }
//%5 function __standsAbove(t: unknown, v: unknown): boolean {
//%5   if (__kind(v) < 5) return false;
//%5   for (let up: unknown = __protoOf(v, __constructorOf(v)); __kind(up) >= 5; up = __protoOf(up, __constructorOf(up))) if (up === t) return true;
//%5   return false;
//%5 }
//%5 // `Error.prototype.toString`
//%5 function __ofErrors(): any {
//%5   const known = __commons.get("of Error");
//%5   if (known !== undefined) return known;
//%5   const f: any = (): any => { const t: any = __takeThis(); return __errorLine(__property(t, "name"), __property(t, "message")); };
//%5   __titled(f, "toString");
//%5   __commons.set("of Error", f);
//%5   return f;
//%5 }
//%5 // `C = x` in a class `C`.
//%5 function __noStore(x: unknown): any { throw new TypeError("Assignment to constant variable."); }
//%5 // `x.toString()` of a plain object whose prototype is that of an error.
//%5 function __errorsText(x: unknown): unknown {
//%5   return __isRecord(x) && __belowError(x) && !__hasBelow(x, "toString") ? __errorLine(__property(x, "name"), __property(x, "message")) : undefined;
//%5 }
//%5 // Whether a table, or one in its chain that the program made, has `key`.
//%5 function __hasBelow(x: unknown, key: string): boolean {
//%5   for (let up: unknown = x; __isRecord(up) && __protoTitle(up) === ""; up = __underOf(up)) if ((up as Record<string, unknown>).__has(key)) return true;
//%5   return false;
//%5 }
//%5 function __sharedBy(x: any, key: string): any {
//%5   if (__kind(x) < 2) return __property(x, key);
//%5   if (key === "constructor") return __constructorOf(x);
//%5   if (!__isRecord(x)) return key === "isPrototypeOf" || Array.isArray(x) && (key === "valueOf" || key === "hasOwnProperty" || key === "propertyIsEnumerable") ? __ofAll(key) : __property(x, key);
//%5   // What `Map.prototype` and the like have is not asked.
//%5   if (key === "toString" && __belowError(x) && !__hasBelow(x, key)) return __ofErrors();
//%5   let at: unknown = x;
//%5   while (__isRecord(at) && !(at as Record<string, unknown>).__has(key)) at = __underOf(at);
//%5   if (at instanceof __Prototype && !__typeNamed(at.__of).endsWith("Error")) return __ofAll(key);
//%5   const v: unknown = (x as Record<string, unknown>).__get(key);
//%5   return v !== undefined || __endsBare(x) || __hasIn(x, key) && !__ofObject(key) ? v : __ofAll(key);
//%5 }
//%5 // `open_functions.rs`: a function that `new` makes a plain object for.
//%5 function __opens(f: unknown): boolean { return __classNumber(f) < 0 && (__fnKind(f) & 524288) !== 0; }
//%5 function __ownProto(f: unknown): any {
//%5   if (!__opens(f)) return __givenPrototype(f);
//%5   const own = __ownOf(f);
//%5   if (own !== null) {
//%5     // `dynamic.rs` gives this name the number 1.
//%5     const i = own.__map === null ? __placeIn(own.__shape, "prototype", 1) : -1;
//%5     if (i >= 0 && !own.__special) return own.__items[i];
//%5     if (own.__has("prototype")) return own.__get("prototype");
//%5   }
//%5   const p: Record<string, unknown> = {};
//%5   p.__define("constructor", new __Defined(f, undefined, undefined, false, true, true));
//%5   return __giveProto(f, p);
//%5 }
//%5 function __giveProto(f: unknown, p: unknown): any {
//%5   if (__ownOf(f) === null) { const t: Record<string, unknown> = {}; __setFnTable(f, t); }
//%5   const own = __ownOf(f);
//%5   if (own !== null) own.__define("prototype", new __Defined(p, undefined, undefined, false, false, true));
//%5   return p;
//%5 }
//%5 function __constructOpen(f: unknown, a: unknown[]): any { return __constructFrom(f, a, f); }
//%5 // Keeps what the function `f` itself has as `key` in a cell.
//%5 function __ownSeen(f: unknown, key: string, name: number): void {
//%5   const t = __isFnProxy(f) ? null : __ownOf(f);
//%5   if (t === null || t.__map !== null) return;
//%5   //%w if (t.__behind !== null || t.__late !== null) return;
//%5   const i = __placeIn(t.__shape, key, name);
//%5   if (i < 0) return;
//%5   const v = t.__items[i];
//%5   if (!(v instanceof __Defined)) __keepCell(t.__shape, name, i, undefined, undefined);
//%5   else if (!v.__accessor()) { t.__isUnder = true; __keepCell(t.__shape, name, -3, t, v.__v); }
//%5 }
//%5 // The prototype of `f` if `new f` makes a plain object with it, and `f` does
//%5 // not say itself what its instances are; or null. Kept in a cell with a
//%5 // name of its own.
//%5 function __plainProto(f: unknown): unknown {
//%5   const own = __kind(f) === 5 ? __ownOf(f) : null;
//%5   if (own === null) return null;
//%5   const s = own.__shape, c = __cells[((s.__id * 37 + 5000) | 0) & 4095];
//%5   if (c.__c_shape === s && c.__c_name === 5000 && c.__c_under === own && c.__c_epoch === __epoch) return c.__c_value;
//%5   if (!__opens(f) || __isFnProxy(f)) return null;
//%5   for (let g: unknown = f; __kind(g) === 5;) { const t = __ownOf(g); if (t === null) break; t.__isUnder = true; if (t.__has("@@:Symbol.hasInstance")) return null; g = t.__under; }
//%5   const p: unknown = __ownProto(f);
//%5   if (!__isRecord(p) || (__bases.size > 0 && __nativeAbove(p) !== undefined)) return null;
//%5   __keepCell(own.__shape, 5000, -3, own, p);
//%5   return p;
//%5 }
//%5 // `new f(...)`: the new object, if it is a plain one, as the `this` of the
//%5 // next function; or undefined.
//%5 function __newBegun(f: unknown): any {
//%5   const p = __plainProto(f);
//%5   if (p === null) return undefined;
//%5   const o: Record<string, unknown> = {};
//%5   o.__under = p;
//%5   __giveThis(f, o);
//%5   __target = f;
//%5   return o;
//%5 }
//%5 function __newEnded(o: unknown, r: unknown): any { __target = undefined; return r === undefined || __kind(r) < 5 ? o : r; }
//%5 function __new0(f: any): any { const o: any = __newBegun(f); if (o === undefined) return __construct(f, []); return __newEnded(o, f()); }
//%5 function __new1(f: any, a: any): any { const o: any = __newBegun(f); if (o === undefined) return __construct(f, [a]); return __newEnded(o, f(a)); }
//%5 function __new2(f: any, a: any, b: any): any { const o: any = __newBegun(f); if (o === undefined) return __construct(f, [a, b]); return __newEnded(o, f(a, b)); }
//%5 function __new3(f: any, a: any, b: any, c: any): any { const o: any = __newBegun(f); if (o === undefined) return __construct(f, [a, b, c]); return __newEnded(o, f(a, b, c)); }
//%5 function __new4(f: any, a: any, b: any, c: any, d: any): any { const o: any = __newBegun(f); if (o === undefined) return __construct(f, [a, b, c, d]); return __newEnded(o, f(a, b, c, d)); }
//%5 function __constructFrom(f: unknown, a: unknown[], made: unknown): any {
//%5   const p: unknown = __ownProto(made), native = __bases.size === 0 ? undefined : __nativeAbove(p);
//%5   const o: any = native === undefined ? __plainObject() : __construct(native, []);
//%5   if (native !== undefined) __putProto(o, p);
//%5   else if (__isRecord(p)) (o as Record<string, unknown>).__under = p;
//%5   else if (__kind(p) === 0 || __kind(p) >= 5) __setProto(o, p);
//%5   __target = made;
//%5   const r: unknown = __callThis(f, o, a);
//%5   __target = undefined;
//%5   return __kind(r) >= 5 ? r : o;
//%5 }
//%5 // `base.rs`: classes of JavaScript as the specification has them.
//%5 let __target: unknown = undefined;
//%5 function __takeTarget(): any { const t = __target; __target = undefined; return t; }
//%5 function __protoOfParent(p: unknown): any { return __plains.has(p) ? __plains.get(p) : __opens(p) ? __ownProto(p) : __prototype(p); }
//%5 // The functions that were classes.
//%5 const __madeByClass: WeakMap<object, boolean> = new WeakMap<object, boolean>();
//%5 // `[class A extends B]`, or nothing for another function.
//%5 function __classTitle(c: any): string {
//%5   if (!__madeByClass.has(c)) return "";
//%5   const own = __functionName(c), up: unknown = __underOf(c), above = up === undefined ? "" : up === null ? "null" : __kind(up) === 5 ? __functionName(up) : "";
//%5   return "[class " + (own === "" ? "(anonymous)" : own) + (above === "" ? "" : " extends " + above) + "]";
//%5 }
//%5 // The name that an instance of a bridge shows.
//%5 function __bridgedName(x: unknown, name: string): string {
//%5   if (!name.includes("$b")) return name;
//%5   const c: unknown = __above(x, "constructor") ? __overRead(x, "constructor") : undefined;
//%5   return __kind(c) === 5 ? __functionName(c) : name.slice(0, name.indexOf("$b"));
//%5 }
//%5 // `C.from(x)` and `C.of(x)` of a class that extends `Array`.
//%5 function __makesLists(c: any): void {
//%5   const from = (x: any, f?: any, t?: any): any => { const of: any = __takeThis(); return __filledList(of, f === undefined ? Array.from(x) : Array.from(x, (v: any, i: number): any => __callThis(f, t, [v, i]))); };
//%5   const made = (...a: any[]): any => { const of: any = __takeThis(); return __filledList(of, a); };
//%5   __define(c, "from", { value: from, writable: true, enumerable: false, configurable: true });
//%5   __define(c, "of", { value: made, writable: true, enumerable: false, configurable: true });
//%5 }
//%5 function __filledList(c: any, items: any): any {
//%5   if (__kind(c) !== 5) return items;
//%5   const out: any = __construct(c, []);
//%5   for (let i = 0; i < items.length; i++) out[i] = items[i];
//%5   return out;
//%5 }
//%5 // What a method of the list `x` made, as a list of the class of `x`.
//%5 function __isNativeList(c: any): boolean { return c === __nativeNamed("Array"); }
//%5 function __alike(x: any, items: any): any {
//%5   const more = __moreFor(x);
//%5   if (more === undefined || more.__above === undefined) return items;
//%5   const c: any = __overRead(x, "constructor"), species: any = __property(c, "@@:Symbol.species"), of: any = species === undefined ? c : species;
//%5   return of === null || __isNativeList(of) ? items : __filledList(of, items);
//%5 }
//%5 // The functions that settle a promise of the class `c` of the program.
//%5 class __Capability {
//%5   promise: any = undefined;
//%5   resolve: any = undefined;
//%5   reject: any = undefined;
//%5   constructor(c: any) {
//%5     const run = (a: any, b: any): void => {
//%5       if (this.resolve !== undefined || this.reject !== undefined) throw new TypeError("Promise executor has already been invoked with non-undefined arguments");
//%5       this.resolve = a;
//%5       this.reject = b;
//%5     };
//%5     this.promise = __construct(c, [run]);
//%5     if (__kind(this.resolve) !== 5 || __kind(this.reject) !== 5) throw new TypeError("Promise resolve or reject function is not callable");
//%5   }
//%5 }
//%5 function __isNativePromise(c: any): boolean { return c === __nativeNamed("Promise"); }
//%5 // The class of what `then` of `x` makes.
//%5 function __promiseClass(x: any): any {
//%5   const c: any = __above(x, "constructor") ? __overRead(x, "constructor") : undefined, species: any = c === undefined ? undefined : __property(c, "@@:Symbol.species");
//%5   return species === undefined || species === null ? c === undefined || species === null ? __nativeNamed("Promise") : c : species;
//%5 }
//%5 function __thenAs(x: any, f: any, g: any, then: (a: any, b: any) => any): any {
//%5   const c: any = __promiseClass(x), ok: any = __kind(f) === 5 ? f : undefined, bad: any = __kind(g) === 5 ? g : undefined;
//%5   if (__isNativePromise(c)) return then(ok, bad);
//%5   const to = new __Capability(c);
//%5   then((v: any): void => {
//%5     let got: any = v;
//%5     try { if (ok !== undefined) got = ok(v); } catch (e) { to.reject(e); return; }
//%5     to.resolve(got);
//%5   }, (e: any): void => {
//%5     if (bad === undefined) { to.reject(e); return; }
//%5     let got: any = undefined;
//%5     try { got = bad(e); } catch (again) { to.reject(again); return; }
//%5     to.resolve(got);
//%5   });
//%5   return to.promise;
//%5 }
//%5 function __resolvedAs(c: any, x: any): any {
//%5   if (x instanceof __Awaited && (__above(x, "constructor") ? __overRead(x, "constructor") : __nativeNamed("Promise")) === c) return x;
//%5   if (__isNativePromise(c)) return Promise.resolve(x);
//%5   const to = new __Capability(c);
//%5   to.resolve(x);
//%5   return to.promise;
//%5 }
//%5 function __callThen(x: any, a: any, b: any): any { return __above(x, "then") ? __overCall(x, "then", [a, b]) : x.then(a, b); }
//%5 function __finallyAs(x: any, f: any): any {
//%5   if (__kind(f) !== 5) return __callThen(x, f, f);
//%5   const c: any = __promiseClass(x);
//%5   const ok = (v: any): any => { const p: any = __resolvedAs(c, f()); return p.then((): any => v); };
//%5   const bad = (e: any): any => { const p: any = __resolvedAs(c, f()); return p.then((): any => { throw e; }); };
//%5   return __callThen(x, ok, bad);
//%5 }
//%5 // `C.resolve(x)` and the like of a class that extends `Promise`. `how` is 0
//%5 // for `all`, 1 for `allSettled`, 2 for `any` and 3 for `race`.
//%5 function __manyAs(c: any, all: any, how: number): any {
//%5   const to = new __Capability(c), out: any[] = [];
//%5   let left = 1;
//%5   const done = (): void => {
//%5     left--;
//%5     if (left > 0) return;
//%5     if (how === 2) to.reject(new AggregateError(out, "All promises were rejected")); else if (how < 2) to.resolve(out);
//%5   };
//%5   try {
//%5     const resolve: any = __property(c, "resolve");
//%5     if (__kind(resolve) !== 5) throw new TypeError("Promise resolve or reject function is not callable");
//%5     let i = 0;
//%5     for (const x of all) {
//%5       const at = i++, p: any = __callThis(resolve, c, [x]);
//%5       let once = false;
//%5       left++;
//%5       const put = (v: any): void => { if (once) return; once = true; out[at] = v; done(); };
//%5       if (how < 3) out.push(undefined);
//%5       const ok: any = how === 0 ? put : how === 1 ? (v: any): void => { const o: any = { status: "fulfilled", value: v }; put(o); } : to.resolve;
//%5       const bad: any = how === 2 ? put : how === 1 ? (e: any): void => { const o: any = { status: "rejected", reason: e }; put(o); } : to.reject;
//%5       p.then(ok, bad);
//%5     }
//%5     done();
//%5   } catch (e) { to.reject(e); }
//%5   return to.promise;
//%5 }
//%5 function __makesPromises(c: any): void {
//%5   const own = (name: string, f: any): void => { __titled(f, name); __define(c, name, { value: f, writable: true, enumerable: false, configurable: true }); };
//%5   own("resolve", (x: any): any => { const of: any = __takeThis(); return __resolvedAs(of, x); });
//%5   own("reject", (e: any): any => { const of: any = __takeThis(); const to = new __Capability(of); to.reject(e); return to.promise; });
//%5   own("all", (x: any): any => { const of: any = __takeThis(); return __manyAs(of, x, 0); });
//%5   own("allSettled", (x: any): any => { const of: any = __takeThis(); return __manyAs(of, x, 1); });
//%5   own("any", (x: any): any => { const of: any = __takeThis(); return __manyAs(of, x, 2); });
//%5   own("race", (x: any): any => { const of: any = __takeThis(); return __manyAs(of, x, 3); });
//%5   own("withResolvers", (): any => { const of: any = __takeThis(); const to = new __Capability(of); const o: any = { promise: to.promise, resolve: to.resolve, reject: to.reject }; return o; });
//%5   own("try", (f: any, ...a: any[]): any => { const of: any = __takeThis(); const to = new __Capability(of); try { to.resolve(f(...a)); } catch (e) { to.reject(e); } return to.promise; });
//%5 }
//%5 function __classLink(c: any, derived: boolean, parent: any, name: string): any {
//%5   const p: any = __ownProto(c);
//%5   __madeByClass.set(c, true);
//%5   __titled(c, name);
//%5   if (derived) {
//%5     if (parent === null) __setProto(p, null);
//%5     else {
//%5       if (__kind(parent) !== 5) throw new TypeError("Class extends value " + __show(parent) + " is not a constructor or null");
//%5       __setProto(p, __protoOfParent(parent));
//%5       __setProto(c, parent);
//%5       if (__functionName(parent) === "Array" && __isNative(parent)) __makesLists(c);
//%5       if (__functionName(parent) === "Promise" && __isNative(parent)) __makesPromises(c);
//%5     }
//%5   }
//%5   return p;
//%5 }
//%5 function __titled(f: any, name: string): void {
//%5   if (__functionName(f) !== name) __define(f, "name", { value: name, writable: false, enumerable: false, configurable: true });
//%5 }
//%5 // 0: a method, 1: a getter, 2: a setter, 3: a private field, 4: a field.
//%5 function __member(o: any, k: any, kind: number, v: any): void {
//%5   if (kind < 3 && __functionName(v) === "") __titled(v, typeof k === "symbol" ? "[" + k.description + "]" : __keyText(k));
//%5   if (kind === 1 || kind === 2) {
//%5     const old: any = __describe(o, k);
//%5     __define(o, k, { get: kind === 1 ? v : old === undefined ? undefined : old.get, set: kind === 2 ? v : old === undefined ? undefined : old.set, enumerable: false, configurable: true });
//%5   } else __define(o, k, { value: v, writable: true, configurable: true, enumerable: kind === 4 });
//%5 }
//%5 function __superNew(c: any, nt: any, a: unknown[]): any { return __constructAs(__underOf(c), a, nt); }
//%5 function __itself(x: any): any { return x; }
//%5 // `Reflect.construct`
//%5 function __reflectConstruct(f: any, a: any, nt?: any): any {
//%5   if (__kind(f) !== 5) throw new TypeError(__show(f) + " is not a constructor");
//%5   const all: unknown[] = [], n: any = a.length;
//%5   for (let i = 0; i < n; i++) all.push(a[i]);
//%5   return nt === undefined || nt === f ? __construct(f, all) : __constructAs(f, all, nt);
//%5 }
//%5 function __constructAs(p: any, a: unknown[], nt: any): any {
//%5   if (__opens(p)) return __constructFrom(p, a, nt);
//%5   if (__kind(p) !== 5) throw new TypeError("Super constructor " + __show(p) + " of anonymous class is not a constructor");
//%5   const b = __bases.get(p), r: any = __construct(b === undefined ? p : b, a);
//%5   if (!__putProto(r, __ownProto(nt))) __setProto(r, __ownProto(nt));
//%5   return r;
//%5 }
//%5 // `C.prototype = new Error()`, which gets more properties.
//%5 function __bridged(p: any, a: unknown[]): any { const b = __bases.get(p); return __construct(b === undefined ? p : b, a); }
//%5 // A method of `Writable.prototype` and the like.
//%5 function __ofStreams(of: string, key: string): any {
//%5   const known = __commons.get(of + " " + key);
//%5   if (known !== undefined) return known;
//%5   const f: any = (...a: any[]): any => { const t: any = __takeThis(); if (key !== "pipe") return __callThis(__readFor(t, key, t), t, a); __plainly = true; const r: any = t.pipe(...a); __plainly = false; return r; };
//%5   __titled(f, key);
//%5   __commons.set(of + " " + key, f);
//%5   return f;
//%5 }
//%5 // `x.pipe` that is not called, given what it is: the same for all streams.
//%5 function __streamRead(x: any, key: string, v: any): any {
//%5   if (typeof v !== "function" || __kind(x) !== 7 || __isRecord(x) || __above(x, key)) return v;
//%5   let name = __typeName(x);
//%5   if (name.endsWith("$b")) name = name.slice(0, name.length - 2);
//%5   return " Writable Readable Duplex Transform PassThrough ".includes(" " + name + " ") ? __ofStreams(name === "Writable" ? name : "Readable", key) : v;
//%5 }
//%5 // A method of `Map.prototype` or `Set.prototype`.
//%5 function __ofCollection(key: string): any {
//%5   const known = __commons.get("of " + key);
//%5   if (known !== undefined) return known;
//%5   const f: any = (...a: any[]): any => {
//%5     const t: any = __takeThis();
//%5     if (key === "get") return t.get(a[0]);
//%5     if (key === "set") return t.set(a[0], a[1]);
//%5     if (key === "add") return t.add(a[0]);
//%5     if (key === "has") return t.has(a[0]);
//%5     if (key === "delete") return t.delete(a[0]);
//%5     if (key === "clear") return t.clear();
//%5     if (key === "forEach") return t.forEach(a[0], a[1]);
//%5     if (key === "keys") return t.keys();
//%5     if (key === "values") return t.values();
//%5     if (key === "entries") return t.entries();
//%5     throw new TypeError("`" + key + "` of the prototype of a collection is not supported yet");
//%5   };
//%5   __titled(f, key);
//%5   __commons.set("of " + key, f);
//%5   return f;
//%5 }
//%5 function __superGet(home: any, k: any, of: any): any {
//%5   const up = __underOf(home);
//%5   // The size of the `Map` itself.
//%5   if (k === "size" && __kind(of) === 7 && !__isRecord(of)) {
//%5     let at: unknown = up;
//%5     while (__isRecord(at) && !(at as Record<string, unknown>).__has("size")) at = (at as Record<string, unknown>).__under;
//%5     const table: unknown = __isRecord(at) || __collection(of) === "" ? undefined : __valueAt(of, 0);
//%5     if (table !== undefined) return __valueAt(table, 4);
//%5   }
//%5   return up === null || up === undefined ? __property(__objectProto(), __keyText(k)) : __readFor(up, __keyText(k), of);
//%5 }
//%5 // `super.x = v`, which asks the setters above the class.
//%5 function __superSet(home: any, k: any, of: any, v: any): any {
//%5   const key = __keyText(k);
//%5   if (__inheritedSet(__underOf(home), key, of, v)) return v;
//%5   let own = false;
//%5   for (let up: unknown = __underOf(of); __isRecord(up); up = __underOf(up)) if ((up as Record<string, unknown>).__has(key)) { own = true; break; }
//%5   if (own) __define(of, key, { value: v, writable: true, enumerable: true, configurable: true }); else of[key] = v;
//%5   return v;
//%5 }
//%5 function __madeThis(t: any): any { if (t === undefined) throw new ReferenceError("Must call super constructor in derived class before accessing 'this' or returning from derived constructor"); return t; }
//%5 function __givenBack(r: any, t: any): any { return __kind(r) >= 5 ? r : __madeThis(t); }
//%5 function __deriveFrom(c: any, p: any): void {
//%5   if (typeof p !== "function" && p !== null) throw new TypeError("Class extends value " + String(p) + " is not a constructor or null");
//%5   __setProto(c, p);
//%5   const proto: any = __create(p === null ? null : __protoOfParent(p), undefined);
//%5   if (p !== null) proto.constructor = c;
//%5   __giveProtoTo(c, proto);
//%5 }
//%5 function __inheritsFrom(c: any, p: any): void {
//%5   c.super_ = p;
//%5   __setProto(__opens(c) ? __ownProto(c) : c.prototype, __protoOfParent(p));
//%5 }
//%5 // An instance of a class of the language or of Node that has a prototype of
//%5 // the program: its table of further properties keeps that prototype.
//%5 const __bases: Map<unknown, unknown> = new Map<unknown, unknown>();
//%5 function __baseOf(c: unknown, b: unknown, plain?: unknown): void {
//%5   __protosAt++;
//%5   __epoch = (__epoch + 1) | 0;
//%5   __bases.set(c, b);
//%5   if (__isNative(c) && !__functionName(c).endsWith("Error") && !__functionName(c).startsWith("Event")) __exotic.add(__prototype(c));
//%5   if (plain !== undefined) __plains.set(c, plain);
//%5   __bases.set(plain === undefined ? __prototype(c) : plain, b);
//%5 }
//%5 // `function A() {}` with such a prototype makes ordinary objects.
//%5 const __none: any = undefined;
//%5 const __exotic: Set<unknown> = new Set<unknown>();
//%5 // `EventEmitter.prototype` for all objects (`emitters.rs`).
//%5 const __plains: Map<unknown, unknown> = new Map<unknown, unknown>();
//%5 // Whether some array has a prototype of the program.
//%5 let __raised = false;
//%5 function __moreFor(x: unknown): Record<string, unknown> | undefined {
//%5   //%r if (__kind(x) === 6) return __raised ? __onLists.get(x) as Record<string, unknown> | undefined : undefined;
//%5   return __moreOf(x);
//%5 }
//%5 function __putProto(x: unknown, p: unknown): boolean {
//%5   //%r if (__kind(x) === 6) {
//%5   //%r   let t = __onLists.get(x);
//%5   //%r   if (t === undefined) { const o: Record<string, unknown> = {}; t = o; __onLists.set(x, o); }
//%5   //%r   (t as Record<string, unknown>).__above = p;
//%5   //%r   __raised = true;
//%5   //%r   return true;
//%5   //%r }
//%5   if (__kind(x) !== 7 || __isRecord(x)) return false;
//%5   const n = __size(x);
//%5   let table = -1;
//%5   for (let i = 0; i < n; i++) if (__slotAt(x, i) === "__more") table = i;
//%5   if (table < 0) return false;
//%5   if (__valueAt(x, table) === undefined) __putAt(x, table, new __Record<unknown>());
//%5   (__valueAt(x, table) as Record<string, unknown>).__above = p;
//%5   return true;
//%5 }
//%5 // The class of the language or of Node whose prototype ends the chain of `p`.
//%5 function __nativeAbove(p: unknown): unknown {
//%5   const first = p;
//%5   if (__isRecord(p) && (p as Record<string, unknown>).__plainAt === __protosAt) return undefined;
//%5   while (!__bases.has(p)) {
//%5     if (__isRecord(p)) p = (p as Record<string, unknown>).__under;
//%5     else {
//%5       // `function F() {} F.prototype = EventEmitter.prototype; C.prototype = new F()`.
//%5       // What `new EventEmitter()` is has listeners, which all would share.
//%5       const more = __plains.size > 0 && __kind(p) === 7 ? __moreFor(p) : undefined;
//%5       if (more === undefined || more.__above === undefined) break;
//%5       p = more.__above;
//%5     }
//%5   }
//%5   const out = __exotic.has(p) ? undefined : __bases.get(p);
//%5   if (out === undefined) for (let at: unknown = first; __isRecord(at); at = (at as Record<string, unknown>).__under) (at as Record<string, unknown>).__plainAt = __protosAt;
//%5   return out;
//%5 }
//%5 // `C.call(x, ...a)` of such a class: `x` gets what a new `C` has.
//%5 function __initOf(c: any, x: unknown, a: unknown[]): any {
//%5   const b = __opens(c) ? undefined : __bases.get(c);
//%5   if (b === undefined) return __callThis(c, x, a);
//%5   // It makes another error.
//%5   if (__functionName(c).endsWith("Error")) return __construct(b, a);
//%5   if (__isRecord(x) && __plains.has(c)) { const o: any = x; o._events = __create(null, undefined); o._eventsCount = 0; o._maxListeners = undefined; return undefined; }
//%5   if (__kind(x) !== 7 || __isRecord(x)) return __construct(c, a);
//%5   const made: any = __construct(b, a), n = Math.min(__size(x), __size(made));
//%5   for (let i = 0; i < n; i++) { const k = __slotAt(x, i); if (k !== "__more" && k === __slotAt(made, i) && !(__valueAt(made, i) === null && __valueAt(x, i) === null)) __putAt(x, i, __valueAt(made, i)); }
//%5   return undefined;
//%5 }
//%5 // The next look-up in an instance is for the method of its class.
//%5 let __plainly = false;
//%5 function __superCall(home: any, key: any, x: any, a: any, own: (x: any, a: any) => any): any {
//%5   if (__kind(x) === 7 && !__isRecord(x)) {
//%5     let at: unknown = __underOf(home);
//%5     while (__isRecord(at) && !__bases.has(at) && !(at as Record<string, unknown>).__has(key)) at = (at as Record<string, unknown>).__under;
//%5     if (!__isRecord(at) || __bases.has(at)) { __plainly = true; const r: any = own(x, a); __plainly = false; return r; }
//%5   }
//%5   const f = __superGet(home, key, x);
//%5   if (typeof f !== "function") throw new TypeError("(intermediate value)." + __text(key) + " is not a function");
//%5   return __callThis(f, x, a);
//%5 }
//%5 // `asked_patterns.rs`
//%5 function __patterned(s: any, how: string, x: any, y?: any): any {
//%5   if (typeof s === "string" && __kind(x) === 7 && !(x instanceof RegExp)) {
//%5     const f: any = __property(x, "@@:Symbol." + (how === "replaceAll" ? "replace" : how));
//%5     if (f !== undefined && f !== null) return __callThis(f, x, how === "replace" || how === "replaceAll" || how === "split" ? [s, y] : [s]);
//%5   }
//%5   if (how === "split") return s.split(x, y);
//%5   if (how === "replace") return s.replace(x, y);
//%5   if (how === "replaceAll") return s.replaceAll(x, y);
//%5   return how === "match" ? s.match(x) : how === "matchAll" ? s.matchAll(x) : s.search(x);
//%5 }
//%5 function __concatenated(x: any): any {
//%5   if (__kind(x) < 6) return x;
//%5   const spreads: any = __kind(x) === 6 ? undefined : __property(x, "@@:Symbol.isConcatSpreadable");
//%5   if (!spreads) return x;
//%5   const out: any[] = [], n: any = __property(x, "length");
//%5   for (let i = 0; i < n; i++) out.push(__property(x, "" + i));
//%5   return out;
//%5 }
//%5 function __callNamed(x: any, key: string, a: any): any {
//%5   const f: any = __property(x, key);
//%5   if (typeof f !== "function") throw new TypeError("(intermediate value)." + key + " is not a function");
//%5   return __callThis(f, x, a);
//%5 }
//%5 // `C.prototype.on.call(x, ...a)`
//%5 function __protoCall(c: any, key: any, x: any, a: any, own: (x: any, a: any) => any): any {
//%5   const p: unknown = __protoIn(c);
//%5   if (__kind(x) === 7 && !__isRecord(x)) {
//%5     let at: unknown = p;
//%5     while (__isRecord(at) && !__bases.has(at) && !(at as Record<string, unknown>).__has(key)) at = (at as Record<string, unknown>).__under;
//%5     if (!__isRecord(at) || __bases.has(at)) { __plainly = true; const r: any = own(x, a); __plainly = false; return r; }
//%5   }
//%5   const f: any = __property(p, key);
//%5   if (typeof f !== "function") throw new TypeError("Cannot read properties of undefined (reading 'call')");
//%5   return __callThis(f, x, a);
//%5 }
//%5 function __overHere(x: unknown, key: string): boolean {
//%5   // A list has no `push$own`, and is asked again.
//%5   if (__plainly && key.endsWith("$own") && Array.isArray(x)) return false;
//%5   if (__plainly) { __plainly = false; return false; }
//%5   return __above(x, key);
//%5 }
//%5 // Whether the program's prototype of such an instance has that.
//%5 function __ownErrorName(name: string): boolean { return " Error TypeError RangeError SyntaxError ReferenceError EvalError URIError AggregateError ".includes(" " + name + " "); }
//%5 function __above(x: unknown, key: string): boolean {
//%5   if (__kind(x) === 5) { const own = __ownOf(x); return own !== null && own.__has(key); }
//%5   if (__kind(x) < 6 || __isRecord(x)) return false;
//%5   const more = __moreFor(x);
//%5   // What the program stored in it comes first.
//%5   if (more === undefined) return false;
//%5   if (more.__has(key)) return true;
//%5   if (more.__above === undefined) return false;
//%5   // And what it stored in a field that errors have here.
//%5   if (x instanceof Error && (key === "message" ? x.message !== "" : key === "name" ? !__ownErrorName(x.name) : key !== "stack" && __fieldOf(x, key) !== undefined)) return false;
//%5   for (let at: unknown = more.__above; !__bases.has(at);) {
//%5     if (__isRecord(at)) {
//%5       if ((at as Record<string, unknown>).__has(key)) return true;
//%5       at = (at as Record<string, unknown>).__under;
//%5     } else {
//%5       // `C.prototype = new Error()`
//%5       if (__kind(at) === 7 && key !== "name" && key !== "message" && __fieldOf(at, key) !== undefined) return true;
//%5       const own = __kind(at) < 6 ? undefined : __moreFor(at);
//%5       if (own === undefined) return false;
//%5       if (own.__has(key)) return true;
//%5       at = own.__above;
//%5     }
//%5   }
//%5   return false;
//%5 }
//%5 // Whether a setter there took `v`.
//%5 function __overSet(x: unknown, key: string, v: unknown): boolean {
//%5   if (__kind(x) !== 7 || __isRecord(x)) return false;
//%5   const more = __moreFor(x);
//%5   if (more === undefined || more.__above === undefined || more.__has(key) || __hasOwnKey(x as any, key)) return false;
//%5   return __inheritedSet(more.__above, key, x, v);
//%5 }
//%5 function __overRead(x: unknown, key: string): any {
//%5   if (__kind(x) === 5) return __ownOf(x)!.__read(key, x);
//%5   const more = __moreFor(x);
//%5   if (more !== undefined && more.__has(key)) return __readFor(more, key, x);
//%5   return __readFor(more!.__above, key, x);
//%5 }
//%5 function __overCall(x: unknown, key: string, a: any): any {
//%5   const f = __overRead(x, key);
//%5   if (typeof f !== "function") throw new TypeError("x." + key + " is not a function");
//%5   return __callThis(f, x, a);
//%5 }
//%5 function __isOpen(x: unknown, f: unknown): boolean {
//%5   const own = __ownOf(f), has: unknown = own === null ? undefined : own.__get("@@:Symbol.hasInstance");
//%5   if (__kind(has) === 5) return !!__callThis(has, f, [x]);
//%5   if (__kind(x) < 5) return false;
//%5   const p: unknown = __ownProto(f);
//%5   for (let up: unknown = __protoOf(x, __constructorOf(x)); __kind(up) >= 5; up = __protoOf(up, __constructorOf(up))) if (up === p) return true;
//%5   return false;
//%5 }
function __constructorOf(x: unknown): any {
  //%p if (x instanceof __Proxy && x.__made && __isRecord(x.__t) && (x.__t as Record<string, unknown>).__has("constructor")) return (x.__t as Record<string, unknown>).__get("constructor");
  //%p if (x instanceof __Proxy) return x.__made && __kind(x.__h) === 0 ? undefined : __constructorOf(x.__made ? x.__h : x.__t);
  //%p if (x instanceof __Prototype) return typeof x.__of === "string" && x.__of.startsWith("of ") ? __nativeNamed(x.__of.slice(3)) : x.__of;
  //%5 if (__above(x, "constructor")) return __overRead(x, "constructor");
  if (__isRecord(x)) {
    if ((x as Record<string, unknown>).__has("constructor")) return (x as Record<string, unknown>).__get("constructor");
    //%5 const under = __underOf(x);
    //%5 if (under !== undefined) return under === null ? undefined : __constructorOf(under);
    if (!__recordInherits(x, "constructor")) return undefined;
  }
  const c = __classOf(x);
  //%5 if (c !== undefined && __functionName(c).endsWith("$b")) for (const b of __bases) if (b[1] === c && __kind(b[0]) === 5) return b[0];
  return c === undefined ? __nativeClass(x) : c;
}
// `util.inherits` as a value. Only the common base (`base.rs`) has one.
let __inheritsToo: boolean = false;
function __inheritsNow(c: any, p: any): void {
  //%5 __inheritsToo = true;
  //%5 __inheritsFrom(c, p);
  if (!__inheritsToo) throw new Error("util.inherits is only supported as a statement with the names of two classes");
}
// The class of `x` where the program does not name it: a function that is the
// same for all of that class, and that makes nothing.
const __natives: [string, any][] = [];
function __nativeClass(x: unknown): any {
  if (x === undefined || x === null) return undefined;
  const name = __kind(x) === 7 && !__isPlain(x) ? __className(x) : __kind(x) === 5 ? __functionKind(x) : __tag(x).slice(8, -1);
  return __nativeNamed(name);
}
function __nativeNamed(name: string): any {
  for (const n of __natives) if (n[0] === name || "__" + n[0] === name) return n[1];
  const made: any = (...a: any[]): any => { throw new TypeError("`" + name + "` as the `constructor` of a value is not supported here"); };
  __natives.push([name === "__BigInt" || name === "__Symbol" ? name.slice(2) : name, made]);
  return made;
}
function __noFunctionMade(): any { throw new TypeError("functions cannot be made from text"); }
// `typeof x.constructor`.
function __typeofConstructor(x: unknown): string {
  if (x === undefined || x === null) throw new TypeError("Cannot read properties of " + String(x) + " (reading 'constructor')");
  if (__isRecord(x)) {
    if ((x as Record<string, unknown>).__has("constructor")) return typeof (x as Record<string, unknown>).__get("constructor");
    if (!__recordInherits(x, "constructor")) return "undefined";
  }
  return "function";
}
//%q // The properties that the program gave a function, or null.
//%q function __ownOf(f: unknown): Record<string, unknown> | null { const t = __fnTable(f); return t === null ? null : t as Record<string, unknown>; }
//%q // Without the private ones of a class (`private.rs`).
//%q function __shownOwn(f: unknown): Record<string, unknown> | null {
//%q   const own = __ownOf(f);
//%q   let plain = own === null || !own.__keys().some(k => k.startsWith("%#"));
//%z   if (own !== null && own.__under !== undefined) plain = false;
//%q   if (plain || own === null) return own;
//%q   const t: Record<string, unknown> = {};
//%q   for (const k of own.__keys()) if (!k.startsWith("%#")) t.__put(k, own.__get(k));
//%q   return t;
//%q }
//%q function __giveOwn(f: unknown, key: string, v: unknown): void {
//%q   if (__ownOf(f) === null) { const t: Record<string, unknown> = {}; __setFnTable(f, t); }
//%q   const t = __ownOf(f);
//%q   if (t !== null) t.__put(key, v);
//%q }
//%q // The same for a name in the program, with its number; undefined or false if
//%q // the property has to be looked for in another way.
//%q function __ownNear(f: unknown, key: string, name: number): unknown {
//%q   const own = __ownOf(f);
//%q   if (own === null) return undefined;
//%z   if (own.__under !== undefined || own.__special) return undefined;
//%q   return own.__getNear(key, name);
//%q }
//%q function __ownPutNear(f: unknown, key: string, name: number, v: unknown): boolean {
//%q   const own = __ownOf(f);
//%q   return own !== null && own.__putNear(key, name, v);
//%q }
//%Q // `bases.rs`: whether `f` is the class with this name, what its constructor
//%Q // takes besides its own arguments, and what a class cannot extend.
//%Q function __isBase(f: unknown, name: string): boolean { const n = __classNumber(f); return n >= 0 && __classMember(n, "%name") === name; }
function __lostThis(): any { throw new TypeError("`this` in a static method of a class in a function is not supported here yet"); }
//%Q function __giveEnv(f: unknown, env: unknown[]): void {
//%Q   if (__ownOf(f) === null) { const t: Record<string, unknown> = {}; __setFnTable(f, t); }
//%Q   const own = __ownOf(f);
//%Q   if (own !== null) own.__env = env;
//%Q }
//%Q function __giveUp(f: unknown, up: unknown): void {
//%Q   if (__ownOf(f) === null) { const t: Record<string, unknown> = {}; __setFnTable(f, t); }
//%Q   const own = __ownOf(f);
//%Q   if (own !== null) own.__up = up;
//%Q }
//%Q function __envOf(f: unknown, i: number): any {
//%Q   const own = __ownOf(f), env = own === null ? null : own.__env;
//%Q   if (env === null) throw new TypeError("a class that uses variables of a function is not supported here");
//%Q   return env[i];
//%Q }
//%Q function __noBase(f: unknown): any {
//%Q   if (__kind(f) !== 5) throw new TypeError("Class extends value " + __show(f) + " is not a constructor or null");
//%Q   throw new TypeError("a class that extends `" + __functionName(f) + "`, which is known only as the program runs, is not supported yet");
//%Q }
function __functionLength(f: unknown): number {
  //%q const own = __ownOf(f);
  //%q if (own !== null && own.__has("length")) return __valueToNumber(own.__get("length"));
  //%5 if (__fnName(f) === "%bound") return __askBound(f, 1);
  return __fnLength(f);
}

// An argument of a function of the language that is given a list.
function __nthOf(all: any[], i: number): any { return i < all.length ? all[i] : undefined; }
// The same for `String(...all)` and `Number(...all)`.
function __firstOr(all: any[], of: string): any { return all.length > 0 ? all[0] : of === "String" ? "" : 0; }

// `Error.stackTraceLimit`
let __stackLimit: any = 10;
function __stackTraceLimit(): any { return __stackLimit; }
function __setStackTraceLimit(v: any): any { __stackLimit = v; return v; }

// What the function that is called next has as `this`; see `this.rs`.
let __this: unknown = undefined;
function __takeThis(): any {
  const t = __this;
  __this = undefined;
  return t;
}
function __noOwnMethod(x: unknown, key: string): void { throw new TypeError("`" + key + "` of one " + (__kind(x) === 6 ? "Array" : __typeName(x)) + " cannot be replaced yet"); }
function __giveThis(f: unknown, t: unknown): void {
  //%p if (__isFnProxy(f)) { __this = t; return; }
  if (__kind(f) === 5 && (__fnKind(f) & 262144) !== 0) __this = t;
}
// Method `name`, which reads `this[key]`, is called with a `this` of no such class.
// A proxy stands for its target there.
function __otherThis(t: unknown, name: string, key: string): unknown {
  //%p if (t instanceof __Proxy) return t.__t;
  if (t === undefined || t === null) throw new TypeError("Cannot read properties of " + t + " (reading '" + key + "')");
  throw new TypeError("calling the method `" + name + "` with another `this` is not supported yet");
}
function __callThis(f: unknown, t: unknown, a: unknown[]): any {
  __giveThis(f, t);
  return __call(f, a);
}
function __bindThis(f: unknown, t: unknown, first: unknown[]): (...a: any[]) => any {
  return (...a: any[]): any => {
    //%5 if (a.length === 2 && a[0] === __boundAsk) return a[1] === 0 ? "bound " + __functionName(f) : Math.max(0, __functionLength(f) - first.length);
    return __callThis(f, t, [...first, ...a]);
  };
}
// A function that `bind` made tells its name if it is called with this and 0,
// and its length with this and 1. The name that the compiler knows for it is
// `%bound`; see `names.rs`.
//%5 const __boundAsk: unknown[] = [];
//%5 function __askBound(f: unknown, what: number): any { return __call(f, [__boundAsk, what]); }
//%5 // `xs.map(f, t)`, where a class of the program has a `map`, too.
//%5 function __hasEach(o: unknown): boolean { const n = __kind(o) === 7 && !__isRecord(o) ? __typeName(o) : ""; return Array.isArray(o) || n === "Map" || n === "Set" || n.endsWith("Array"); }
//%5 function __each_forEach(o: any, f: any, t: any): any { return __hasEach(o) ? o.forEach(__bindThis(f, t, [])) : o.forEach(f, t); }
//%5 function __each_map(o: any, f: any, t: any): any { return __hasEach(o) ? o.map(__bindThis(f, t, [])) : o.map(f, t); }
//%5 function __each_filter(o: any, f: any, t: any): any { return __hasEach(o) ? o.filter(__bindThis(f, t, [])) : o.filter(f, t); }
//%5 function __each_some(o: any, f: any, t: any): any { return __hasEach(o) ? o.some(__bindThis(f, t, [])) : o.some(f, t); }
//%5 function __each_every(o: any, f: any, t: any): any { return __hasEach(o) ? o.every(__bindThis(f, t, [])) : o.every(f, t); }
//%5 function __each_find(o: any, f: any, t: any): any { return __hasEach(o) ? o.find(__bindThis(f, t, [])) : o.find(f, t); }
//%5 function __each_findIndex(o: any, f: any, t: any): any { return __hasEach(o) ? o.findIndex(__bindThis(f, t, [])) : o.findIndex(f, t); }
//%5 function __each_flatMap(o: any, f: any, t: any): any { return __hasEach(o) ? o.flatMap(__bindThis(f, t, [])) : o.flatMap(f, t); }
// Object.prototype.toString.call(x)
function __tag(x: unknown): string {
  let of = "Object";
  //%t if (__tagOf(x) !== "") return "[object " + __tagOf(x) + "]";
  if (x === null) of = "Null";
  else if (x === undefined) of = "Undefined";
  else if (typeof x === "number") of = "Number";
  else if (typeof x === "string") of = "String";
  else if (typeof x === "boolean") of = "Boolean";
  else if (typeof x === "symbol") of = "Symbol";
  else if (typeof x === "bigint") of = "BigInt";
  else if (typeof x === "function") of = __functionKind(x);
  //%R else if (__isArguments(x)) of = "Arguments";
  else if (Array.isArray(x)) of = "Array";
  //%W else if (x instanceof __Wrapped) return __tag(x.__v);
  else if (x instanceof Error) of = "Error";
  else if (x instanceof Date) of = "Date";
  else if (x instanceof RegExp) of = "RegExp";
  else if (x instanceof Map) of = "Map";
  else if (x instanceof Set) of = "Set";
  else if (x instanceof Promise) of = "Promise";
  else {
    // The classes of the language and of the web that have a tag.
    const name = __typeName(x);
    if (name === "Buffer") of = "Uint8Array";
    else if (name === "__ArrayValues" || name === "__ArrayEntries" || name === "__ArrayKeys" || name === "__TypedValues") of = "Array Iterator";
    else if (name === "__Keys" || name === "__Values" || name === "__Entries") of = "Map Iterator";
    else if (name === "__Members" || name === "__KeyPairs") of = "Set Iterator";
    else if (name === "__Letters") of = "String Iterator";
    else if (name === "__Matches") of = "RegExp String Iterator";
    else if (name === "__Mapped" || name === "__Filtered" || name === "__Part" || name === "__Flat") of = "Iterator Helper";
    else if (name !== "" && " Generator AsyncGenerator ArrayBuffer DataView Uint8Array Uint8ClampedArray Uint16Array Uint32Array Int8Array Int16Array Int32Array Float32Array Float64Array BigInt64Array BigUint64Array WeakMap WeakSet WeakRef URL URLSearchParams TextEncoder TextDecoder AbortController AbortSignal ".includes(" " + name + " ")) of = name;
  }
  return "[object " + of + "]";
}
function __fromCharCodes(...codes: number[]): string {
  let s = "";
  for (const c of codes) s += String.fromCharCode(c);
  return s;
}
function __String_fromCodePoint(...codes: number[]): string {
  let s = "";
  for (const c of codes) {
    if (!(c >= 0 && c <= 1114111) || c !== Math.trunc(c)) throw new RangeError("Invalid code point " + c);
    s += c < 65536 ? String.fromCharCode(c) : String.fromCharCode(Math.floor((c - 65536) / 1024) + 0xD800, (c - 65536) % 1024 + 0xDC00);
  }
  return s;
}

// `$$`, `$&`, "$`" and `$'` in a replacement.
function __expand(by: string, s: string, at: number, what: string): string {
  if (by.indexOf("$") < 0) return by;
  let out = "", i = 0;
  while (i < by.length) {
    const c = by.charAt(i), d = i + 1 < by.length ? by.charAt(i + 1) : "";
    if (c === "$" && (d === "$" || d === "&" || d === "`" || d === "'")) {
      out += d === "$" ? "$" : d === "&" ? what : d === "`" ? s.slice(0, at) : s.slice(at + what.length);
      i += 2;
    } else { out += c; i++; }
  }
  return out;
}

function __str_replace(s: string, what: string, by: string | ((what: string, at: number, s: string) => string)): string {
  const at = s.indexOf(what);
  if (at < 0) return s;
  const to = typeof by === "string" ? __expand(by, s, at, what) : by(what, at, s);
  return s.slice(0, at) + to + s.slice(at + what.length);
}

function __str_replaceAll(s: string, what: string, by: string | ((what: string, at: number, s: string) => string)): string {
  let out = "", from = 0, at = s.indexOf(what);
  while (at >= 0) {
    out += s.slice(from, at) + (typeof by === "string" ? __expand(by, s, at, what) : by(what, at, s));
    from = at + what.length;
    if (what === "") { if (at >= s.length) return out; out += s.charAt(at); from = at + 1; at = from; } else at = s.indexOf(what, from);
  }
  return out + s.slice(from);
}

function __str_toUpperCase(s: string): string { return __changeCase(s, true); }
function __str_toLowerCase(s: string): string { return __changeCase(s, false); }
function __str_toLocaleUpperCase(s: string): string { return __changeCase(s, true); }
function __str_toLocaleLowerCase(s: string): string { return __changeCase(s, false); }

function __changeCase(s: string, upper: boolean): string {
  const low = upper ? 97 : 65, high = (low + 25) | 0, by = upper ? -32 : 32, u = __units(s), n = s.length | 0;
  let i = 0;
  while (i < n) {
    const c = u[i] & 0xffff;
    if (c >= low && (c <= high || c >= 128)) break;
    i = (i + 1) | 0;
  }
  if (i === n) return s;
  const out = __I16(n);
  __copy(out, 0, u, 0, i);
  while (i < n) {
    const c = u[i] & 0xffff;
    if (c >= 128) return __ofUnits(out).slice(0, i) + __otherCase(s, i, upper);
    out[i] = c >= low && c <= high ? (c + by) | 0 : c;
    i = (i + 1) | 0;
  }
  return __ofUnits(out);
}

// From `at` on, by the table of all characters that have another case.
class __Cases {
  from: number[] = [];
  to: string[];
  constructor(from: string, to: string) {
    for (const c of from) this.from.push(c.codePointAt(0)!);
    this.to = to.split(",");
  }
}
const __casesMade: (__Cases | null)[] = [null, null];

function __cases(upper: boolean): __Cases {
  const i = upper ? 1 : 0, made = __casesMade[i];
  if (made !== null) return made;
  const all = upper ? new __Cases(__upperFrom(), __upperTo()) : new __Cases(__lowerFrom(), __lowerTo());
  __casesMade[i] = all;
  return all;
}

function __otherCase(s: string, at: number, upper: boolean): string {
  const cases = __cases(upper), from = cases.from, to = cases.to, low = upper ? 97 : 65, high = (low + 25) | 0, by = upper ? -32 : 32;
  const u = __units(s), n = s.length | 0, first = at | 0;
  // No character becomes more than three.
  const out = __I16((n - first) * 3);
  let i = first, k = 0;
  while (i < n) {
    let c = u[i] & 0xffff;
    if (c < 128) {
      out[k] = c >= low && c <= high ? (c + by) | 0 : c;
      k = (k + 1) | 0;
      i = (i + 1) | 0;
      continue;
    }
    let size = 1;
    if ((c & 0xfc00) === 0xd800 && i + 1 < n && (u[(i + 1) | 0] & 0xfc00) === 0xdc00) {
      size = 2;
      c = 65536 + ((c & 0x3ff) << 10) + (u[(i + 1) | 0] & 0x3ff);
    }
    let lo = 0, hi = from.length;
    while (lo < hi) { const mid = (lo + hi) >> 1; if (from[mid] < c) lo = mid + 1; else hi = mid; }
    if (lo < from.length && from[lo] === c) {
      const t = !upper && c === 0x3A3 ? (__finalSigma(s, i) ? "ς" : "σ") : to[lo];
      for (let j = 0; j < t.length; j++) { out[k] = t.charCodeAt(j); k = (k + 1) | 0; }
    } else for (let j = 0; j < size; j++) { out[k] = u[(i + j) | 0]; k = (k + 1) | 0; }
    i = (i + size) | 0;
  }
  const all = __I16(k);
  __copy(all, 0, out, 0, k);
  return __ofUnits(all);
}

// Whether the sigma at `i` ends a word: a letter before it and none after.
function __finalSigma(s: string, i: number): boolean {
  const letter = (k: number): boolean => k >= 0 && k < s.length && (__digitOf(s.charCodeAt(k)) < 36 || s.charCodeAt(k) >= 0xC0);
  return letter(i - 1) && !letter(i + 1);
}

class __Normal {
  parts: Map<number, string> = new Map<number, string>();
  // With those that are not canonical.
  more: Map<number, string> = new Map<number, string>();
  // By 2097152 times the first and the second of a pair.
  whole: Map<number, number> = new Map<number, number>();
  marks: Map<number, number> = new Map<number, number>();
  constructor() {
    const add = (from: string, to: string[], into: Map<number, string>): void => { let i = 0; for (const c of from) into.set(c.codePointAt(0)!, to[i++]); };
    add(__normalFrom(), __normalTo().split(","), this.parts);
    add(__normalFromK(), __normalToK().split("\uFFFF"), this.more);
    const pairs = [...__normalPairs()], made = [...__normalMade()], marks = [...__normalMarks()], orders = __normalOrders();
    for (let i = 0; i < made.length; i++) this.whole.set(pairs[2 * i].codePointAt(0)! * 2097152 + pairs[2 * i + 1].codePointAt(0)!, made[i].codePointAt(0)!);
    for (let i = 0; i < marks.length; i++) this.marks.set(marks[i].codePointAt(0)!, orders.charCodeAt(i) - 256);
  }
  split(s: string, compatible: boolean): number[] {
    const out: number[] = [];
    for (const ch of s) {
      const c = ch.codePointAt(0)!, h = c - 0xAC00;
      if (h >= 0 && h < 11172) {
        out.push(0x1100 + Math.floor(h / 588), 0x1161 + Math.floor(h % 588 / 28));
        if (h % 28 > 0) out.push(0x11A7 + h % 28);
        continue;
      }
      const d = (compatible ? this.more.get(c) : undefined) ?? this.parts.get(c) ?? ch;
      for (const p of d) out.push(p.codePointAt(0)!);
    }
    // Marks in the order of their classes.
    for (let i = 1; i < out.length; i++) {
      const c = out[i], of = this.marks.get(c) ?? 0;
      if (of === 0) continue;
      let k = i;
      for (; k > 0 && (this.marks.get(out[k - 1]) ?? 0) > of; k--) out[k] = out[k - 1];
      out[k] = c;
    }
    return out;
  }
  pair(a: number, b: number): number {
    if (a >= 0x1100 && a < 0x1113 && b >= 0x1161 && b < 0x1176) return 0xAC00 + ((a - 0x1100) * 21 + b - 0x1161) * 28;
    if (a >= 0xAC00 && a < 0xD7A4 && (a - 0xAC00) % 28 === 0 && b > 0x11A7 && b < 0x11C3) return a + b - 0x11A7;
    return this.whole.get(a * 2097152 + b) ?? -1;
  }
  join(all: number[]): number[] {
    const out: number[] = [];
    let first = -1, last = 0;
    for (const c of all) {
      const of = this.marks.get(c) ?? 0;
      if (first >= 0 && (last < of || (last === 0 && first === out.length - 1))) {
        const one = this.pair(out[first], c);
        if (one >= 0) { out[first] = one; continue; }
      }
      if (of === 0) first = out.length;
      last = of;
      out.push(c);
    }
    return out;
  }
}
let __normalMaker: __Normal | null = null;
function __str_normalize(s: string, form: string = "NFC"): string {
  if (!["NFC", "NFD", "NFKC", "NFKD"].includes(form)) throw new RangeError("The normalization form should be one of NFC, NFD, NFKC, NFKD.");
  let plain = true;
  for (let i = 0; i < s.length && plain; i++) plain = s.charCodeAt(i) < 128;
  if (plain) return s;
  const n = __normalMaker ?? new __Normal();
  __normalMaker = n;
  const all = n.split(s, form.length === 4), out = form.endsWith("C") ? n.join(all) : all;
  let text = "";
  for (const c of out) text += __String_fromCodePoint(c);
  return text;
}

// What letters from U+00C0 to U+017F are for a dictionary: the plain letter,
// and which accent it has.
const __PLAIN: string = "abaaadaiagaf  ckebeaedegibiaidigdmnioboaodoiog  omubuaudugya    abaaadaiagaf  ckebeaedegibiaidigdmnioboaodoiog  omubuaudugya  ygananacacalalcacacdcdcjcjcecedededmdmenenececejejeleleeeegdgdgcgcgjgjgkgkhdhdhmhmiiiiininicicililij      jdjdkkkk  lalalklklelelololmlmnananknknene      ononococohoh    rararkrkreresasasdsdsksksesetktktete    uiuiununucucufufuhuhululwdwdydydygzazazjzjzezesm";
// The accents from U+0300 to U+0328.
const __ACCENTS: string = "badin cjg fhe                          kl";
// The order of a character of ASCII: signs, digits, then letters.
function __asciiRank(c: number): number {
  const at = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz".indexOf(String.fromCharCode(c >= 65 && c <= 90 ? c + 32 : c));
  return at < 0 ? c - 200 : at;
}
// Three numbers for each letter of a text: which one it is, its accent, and
// its form (small, large and so on). The first that differs decides, but a
// later letter comes before an accent.
class __Collated {
  letters: number[] = [];
  accents: number[] = [];
  forms: number[] = [];
  constructor(s: string) {
    for (let i = 0; i < s.length; i++) this.one(s.charCodeAt(i));
  }
  add(letter: number, accent: number, form: number): void {
    this.letters.push(letter);
    this.accents.push(accent);
    this.forms.push(form);
  }
  one(c: number): void {
    if (c < 128) { this.add(__asciiRank(c), 0, c >= 65 && c <= 90 ? 2 : 0); return; }
    if (c >= 0xff01 && c <= 0xff5e) { const a = c - 0xfee0; this.add(__asciiRank(a), 0, a >= 65 && a <= 90 ? 3 : 1); return; }
    if (c >= 0x300 && c <= 0x328 && this.accents.length > 0) {
      const at = __ACCENTS.charCodeAt(c - 0x300) - 96;
      if (at > 0) { const last = this.accents.length - 1; this.accents[last] = this.accents[last] * 32 + at; return; }
    }
    if (c >= 0xc0 && c < 0x180) { this.latin(c); return; }
    if (c >= 0x391 && c <= 0x3a9) { this.add(1000 + c + 32, 0, 2); return; }
    if (c >= 0x400 && c <= 0x42f) { this.one(c < 0x410 ? c + 80 : c + 32); this.forms[this.forms.length - 1] = 2; return; }
    if (c === 0x451) { this.add(1000 + 0x435, 7, 0); return; }
    if (c >= 0x3041 && c <= 0x3096) { this.kana(c, 0); return; }
    if (c >= 0x30a1 && c <= 0x30f6) { this.kana(c - 0x60, 2); return; }
    if (c >= 0xac00 && c <= 0xd7a3) { this.add(1000 + 0x2f00 + (c - 0xac00) / 65536, 0, 0); return; }
    this.add(1000 + c, 0, 0);
  }
  latin(c: number): void {
    const at = (c - 0xc0) * 2, plain = __PLAIN.charCodeAt(at);
    const large = c < 0xdf || (c >= 0x100 && (c >= 0x139 && c <= 0x148 || c >= 0x179 ? c % 2 === 1 : c === 0x178 || (c % 2 === 0 && c !== 0x138)));
    if (plain !== 32) { this.add(__asciiRank(plain), c === 0x17f ? 0 : __PLAIN.charCodeAt(at + 1) - 96, c === 0x17f ? 3 : large ? 2 : 0); return; }
    const two = c === 0xc6 || c === 0xe6 ? "ae" : c === 0xdf ? "ss" : c === 0x132 || c === 0x133 ? "ij" : c === 0x152 || c === 0x153 ? "oe" : "";
    if (two !== "") {
      this.add(__asciiRank(two.charCodeAt(0)), c === 0xc6 || c === 0xe6 || c === 0x152 || c === 0x153 ? 15 : 0, large ? 2 : 1);
      this.add(__asciiRank(two.charCodeAt(1)), 0, large ? 2 : 1);
      return;
    }
    if (c === 0x149) { this.add(__asciiRank(122) + 0.7, 0, 0); this.add(__asciiRank(110), 0, 0); return; }
    const after = c === 0xde || c === 0xfe ? 122 : c === 0x131 ? 105 : c === 0x138 ? 113 : c === 0x14a || c === 0x14b ? 110 : c === 0x166 || c === 0x167 ? 116 : 0;
    if (after > 0) this.add(__asciiRank(after) + 0.5, 0, large ? 2 : 0);
    else this.add(__asciiRank(36) + 0.5, c, 0);
  }
  // Hiragana, or katakana with the form 2.
  kana(c: number, form: number): void {
    const small = "\u3041\u3043\u3045\u3047\u3049\u3063\u3083\u3085\u3087\u308e".includes(String.fromCharCode(c));
    let at = small ? c + 1 : c, voiced = 0;
    if (c === 0x3095) at = 0x304b;
    else if (c === 0x3096) at = 0x3051;
    else if (c === 0x3094) { at = 0x3046; voiced = 1; }
    else if (at >= 0x304b && at <= 0x3062) voiced = (at - 0x304b) % 2;
    else if (at >= 0x3064 && at <= 0x3069) voiced = (at - 0x3064) % 2;
    else if (at >= 0x306f && at <= 0x307d) voiced = (at - 0x306f) % 3;
    this.add(1000 + at - (c === 0x3094 ? 0 : voiced), voiced, form + (small || c >= 0x3095 ? 0 : 1));
  }
}
function __firstOther(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  return a.length === b.length ? 0 : a.length < b.length ? -1 : 1;
}
// The order of a dictionary: small letters come first where nothing else
// differs.
function __str_localeCompare(a: string, b: string): number {
  const n = Math.min(a.length, b.length);
  let i = 0, form = 0;
  for (; i < n; i++) {
    const c = a.charCodeAt(i), d = b.charCodeAt(i);
    if (c >= 128 || d >= 128) break;
    if (c === d) continue;
    const x = __asciiRank(c), y = __asciiRank(d);
    if (x !== y) return x < y ? -1 : 1;
    if (form === 0) form = c > d ? -1 : 1;
  }
  // Only what is not of ASCII can be an accent.
  if (i === n && (i === a.length || a.charCodeAt(i) < 128) && (i === b.length || b.charCodeAt(i) < 128)) {
    return a.length !== b.length ? (a.length < b.length ? -1 : 1) : form;
  }
  const x = new __Collated(a), y = new __Collated(b);
  return __firstOther(x.letters, y.letters) || __firstOther(x.accents, y.accents) || __firstOther(x.forms, y.forms);
}

class __ArrayEntries<T> extends __Iterator<[number, T]> {
  list: T[];
  at: number = -1;
  constructor(list: T[]) { super(); this.list = list; }
  __more(): boolean { this.at++; return this.at < this.list.length; }
  __value(): [number, T] { return [this.at, __unhole(this.list[this.at])]; }
}

class __ArrayKeys<T> extends __Iterator<number> {
  list: T[];
  at: number = -1;
  constructor(list: T[]) { super(); this.list = list; }
  __more(): boolean { this.at++; return this.at < this.list.length; }
  __value(): number { return this.at; }
}

class __ArrayValues<T> extends __Iterator<T> {
  list: T[];
  at: number = -1;
  constructor(list: T[]) { super(); this.list = list; }
  __more(): boolean { this.at++; return this.at < this.list.length; }
  __value(): T { return this.list[this.at]; }
}

function __array_entries<T>(a: T[]): __Iterator<[number, T]> { return new __ArrayEntries<T>(a); }
function __array_keys<T>(a: T[]): __Iterator<number> { return new __ArrayKeys<T>(a); }
class __Letters extends __ArrayValues<string> {}
function __str_values(s: string) { return new __Letters([...s]); }
function __array_values<T>(a: T[]): __Iterator<T> { return new __ArrayValues<T>(a); }
function __Array_of<T>(...xs: T[]): T[] { return xs; }

// --- Math. The functions of fdlibm, which V8 uses too:
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Permission to use, copy, modify, and distribute this software is freely
// granted, provided that this notice is preserved.

function __Math_sign(x: number): number { return x > 0 ? 1 : x < 0 ? -1 : x; }

function __Math_hypot(...xs: number[]): number {
  let max = 0, nan = false;
  for (const x of xs) { const a = Math.abs(x); if (a === Infinity) return Infinity; if (a !== a) nan = true; else if (a > max) max = a; }
  if (nan) return NaN;
  if (max === 0) return 0;
  let sum = 0, lost = 0;
  for (const x of xs) { const n = Math.abs(x) / max, y = n * n - lost, t = sum + y; lost = t - sum - y; sum = t; }
  return Math.sqrt(sum) * max;
}

function __withHi(x: number, hi: number): number { return __fromBits(hi >>> 0, __lo(x)); }

function __Math_exp(x: number): number {
  const hx = __hi(x) & 0x7fffffff, minus = x < 0;
  if (hx >= 0x40862E42) {
    if (x !== x) return x;
    if (x === Infinity) return x;
    if (x === -Infinity) return 0;
    if (x > 7.09782712893383973096e+02) return Infinity;
    if (x < -7.45133219101941108420e+02) return 0;
  }
  let hi = 0, lo = 0, k = 0;
  if (hx > 0x3fd62e42) {
    if (hx < 0x3FF0A2B2) {
      if (x === 1) return 2.718281828459045235360;
      hi = x - (minus ? -6.93147180369123816490e-01 : 6.93147180369123816490e-01);
      lo = minus ? -1.90821492927058770002e-10 : 1.90821492927058770002e-10;
      k = minus ? -1 : 1;
    } else {
      k = Math.trunc(1.44269504088896338700e+00 * x + (minus ? -0.5 : 0.5));
      hi = x - k * 6.93147180369123816490e-01;
      lo = k * 1.90821492927058770002e-10;
    }
    x = hi - lo;
  } else if (hx < 0x3e300000) {
    return 1 + x;
  }
  const t = x * x;
  const twopk = k >= -1021 ? __fromBits(0x3ff00000 + k * 1048576, 0) : __fromBits(0x3ff00000 + (k + 1000) * 1048576, 0);
  const c = x - t * (1.66666666666666019037e-01 + t * (-2.77777777770155933842e-03 + t * (6.61375632143793436117e-05 + t * (-1.65339022054652515390e-06 + t * 4.13813679705723846039e-08))));
  if (k === 0) return 1 - ((x * c) / (c - 2) - x);
  const y = 1 - ((lo - (x * c) / (2 - c)) - hi);
  if (k >= -1021) return k === 1024 ? y * 2 * 8.98846567431158e307 : y * twopk;
  return y * twopk * 9.33263618503218878990e-302;
}

function __Math_log(x: number): number {
  let hx = __hi(x) | 0, k = 0;
  if (hx < 0x00100000) {
    if (x === 0) return -Infinity;
    if (x < 0) return NaN;
    if (x !== x) return x;
    k -= 54;
    x *= 1.80143985094819840000e+16;
    hx = __hi(x) | 0;
  }
  if (hx >= 0x7ff00000) return x + x;
  k += (hx >> 20) - 1023;
  hx &= 0x000fffff;
  const i = (hx + 0x95f64) & 0x100000;
  x = __withHi(x, hx | (i ^ 0x3ff00000));
  k += i >> 20;
  const f = x - 1;
  const ln2hi = 6.93147180369123816490e-01, ln2lo = 1.90821492927058770002e-10;
  if ((0x000fffff & (2 + hx)) < 3) {
    if (f === 0) return k === 0 ? 0 : k * ln2hi + k * ln2lo;
    const R = f * f * (0.5 - 0.33333333333333333 * f);
    return k === 0 ? f - R : k * ln2hi - ((R - k * ln2lo) - f);
  }
  const s = f / (2 + f), z = s * s, w = z * z;
  const t1 = w * (3.999999999940941908e-01 + w * (2.222219843214978396e-01 + w * 1.531383769920937332e-01));
  const t2 = z * (6.666666666666735130e-01 + w * (2.857142874366239149e-01 + w * (1.818357216161805012e-01 + w * 1.479819860511658591e-01)));
  const R = t2 + t1;
  if (((hx - 0x6147a) | (0x6b851 - hx)) > 0) {
    const hfsq = 0.5 * f * f;
    return k === 0 ? f - (hfsq - s * (hfsq + R)) : k * ln2hi - ((hfsq - (s * (hfsq + R) + k * ln2lo)) - f);
  }
  return k === 0 ? f - s * (f - R) : k * ln2hi - ((s * (f - R) - k * ln2lo) - f);
}

// The kernels of sin, cos and tan for |x| <= pi/4, x being the sum x + y.
function __sinKernel(x: number, y: number, whole: boolean): number {
  const ix = __hi(x) & 0x7fffffff;
  if (ix < 0x3e400000 && Math.trunc(x) === 0) return x;
  const z = x * x, v = z * x;
  const r = 8.33333333332248946124e-03 + z * (-1.98412698298579493134e-04 + z * (2.75573137070700676789e-06 + z * (-2.50507602534068634195e-08 + z * 1.58969099521155010221e-10)));
  if (whole) return x + v * (-1.66666666666666324348e-01 + z * r);
  return x - ((z * (0.5 * y - v * r) - y) - v * -1.66666666666666324348e-01);
}

function __cosKernel(x: number, y: number): number {
  const ix = __hi(x) & 0x7fffffff;
  if (ix < 0x3e400000 && Math.trunc(x) === 0) return 1;
  const z = x * x;
  const r = z * (4.16666666666666019037e-02 + z * (-1.38888888888741095749e-03 + z * (2.48015872894767294178e-05 + z * (-2.75573143513906633035e-07 + z * (2.08757232129817482790e-09 + z * -1.13596475577881948265e-11)))));
  if (ix < 0x3FD33333) return 1 - (0.5 * z - (z * r - x * y));
  const qx = ix > 0x3fe90000 ? 0.28125 : __fromBits(ix - 0x00200000, 0);
  const iz = 0.5 * z - qx, a = 1 - qx;
  return a - (iz - (z * r - x * y));
}

function __tanKernel(x: number, y: number, iy: number): number {
  const hx = __hi(x) | 0, ix = hx & 0x7fffffff;
  if (ix < 0x3e300000 && Math.trunc(x) === 0) {
    if (((ix | __lo(x)) | (iy + 1)) === 0) return 1 / Math.abs(x);
    if (iy === 1) return x;
    const w = x + y, z = __fromBits(__hi(w), 0), v = y - (z - x), a = -1 / w, t = __fromBits(__hi(a), 0), s = 1 + t * z;
    return t + a * (s + t * v);
  }
  if (ix >= 0x3FE59428) {
    if (hx < 0) { x = -x; y = -y; }
    x = 7.85398163397448278999e-01 - x + (3.06161699786838301793e-17 - y);
    y = 0;
  }
  const z = x * x, w = z * z;
  let r = 1.33333333333201242699e-01 + w * (2.18694882948595424599e-02 + w * (3.59207910759131235356e-03 + w * (5.88041240820264096874e-04 + w * (7.81794442939557092300e-05 + w * -1.85586374855275456654e-05))));
  const v = z * (5.39682539762260521377e-02 + w * (8.86323982359930005737e-03 + w * (1.45620945432529025516e-03 + w * (2.46463134818469906812e-04 + w * (7.14072491382608190305e-05 + w * 2.590730518636337e-05)))));
  const s = z * x;
  r = y + z * (s * (r + v) + y);
  r += 3.33333333333334091986e-01 * s;
  const u = x + r;
  if (ix >= 0x3FE59428) return (1 - ((hx >> 30) & 2)) * (iy - 2 * (x - (u * u / (u + iy) - r)));
  if (iy === 1) return u;
  const zz = __fromBits(__hi(u), 0), vv = r - (zz - x), a = -1 / u, t = __fromBits(__hi(a), 0), ss = 1 + t * zz;
  return t + a * (ss + t * vv);
}

// x less a multiple of pi/2: [n, y0, y1], n the multiple's last two bits or
// its negative.
function __reduced(x: number): number[] {
  const hx = __hi(x) | 0, ix = hx & 0x7fffffff;
  if (ix <= 0x3fe921fb) return [0, x, 0];
  if (ix < 0x4002d97c) {
    const up = hx > 0, p1 = 1.57079632673412561417e+00;
    let z = up ? x - p1 : x + p1, tail = 6.07710050650619224932e-11;
    if (ix === 0x3ff921fb) { z = up ? z - 6.07710050630396597660e-11 : z + 6.07710050630396597660e-11; tail = 2.02226624879595063154e-21; }
    const y0 = up ? z - tail : z + tail;
    return [up ? 1 : -1, y0, up ? (z - y0) - tail : (z - y0) + tail];
  }
  if (ix <= 0x413921fb) {
    const t = Math.abs(x), n = Math.trunc(t * 6.36619772367581382433e-01 + 0.5);
    let r = t - n * 1.57079632673412561417e+00, w = n * 6.07710050650619224932e-11, y0 = r - w;
    const j = ix >> 20;
    if (j - ((__hi(y0) >>> 20) & 0x7ff) > 16) {
      let u = r;
      w = n * 6.07710050630396597660e-11;
      r = u - w;
      w = n * 2.02226624879595063154e-21 - ((u - r) - w);
      y0 = r - w;
      if (j - ((__hi(y0) >>> 20) & 0x7ff) > 49) {
        u = r;
        w = n * 2.02226624871116645580e-21;
        r = u - w;
        w = n * 8.47842766036889956997e-32 - ((u - r) - w);
        y0 = r - w;
      }
    }
    const y1 = (r - y0) - w;
    return hx < 0 ? [-n, -y0, -y1] : [n, y0, y1];
  }
  if (ix >= 0x7ff00000) return [0, NaN, NaN];
  // Three parts of 24 bits of |x|.
  const e0 = (ix >> 20) - 1046;
  let z = __fromBits(ix - e0 * 1048576, __lo(x));
  const parts: number[] = [];
  for (let i = 0; i < 2; i++) { const p = Math.trunc(z); parts.push(p); z = (z - p) * 16777216; }
  parts.push(z);
  while (parts.length > 1 && parts[parts.length - 1] === 0) parts.pop();
  const r = __reduceLarge(parts, e0);
  return hx < 0 ? [-r[0], -r[1], -r[2]] : r;
}

function __twoOverPi(): number[] {
  // 2/pi, 24 bits each.
  return [0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163, 0xABDEBB, 0xC561B7,
    0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129, 0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C,
    0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C, 0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11,
    0x8B5A0A, 0x6D1F6D, 0x367ECF, 0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7,
    0x8A5292, 0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3, 0x91615E,
    0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA, 0x73A8C9, 0x60E27B, 0xC08C6B];
}

function __reduceLarge(x: number[], e0: number): number[] {
  const nx = x.length, jk = 4, jx = nx - 1, table = __twoOverPi();
  const jv = Math.max(Math.trunc((e0 - 3) / 24), 0);
  let q0 = e0 - 24 * (jv + 1);
  const f: number[] = [], q: number[] = [], iq: number[] = [];
  for (let i = 0; i <= jx + jk; i++) f.push(jv - jx + i < 0 ? 0 : table[jv - jx + i]);
  for (let i = 0; i <= jk; i++) { let fw = 0; for (let j = 0; j <= jx; j++) fw += x[j] * f[jx + i - j]; q.push(fw); }
  let jz = jk, n = 0, ih = 0, z = 0;
  while (true) {
    iq.length = 0;
    z = q[jz];
    for (let j = jz; j > 0; j--) { const fw = Math.trunc(z / 16777216); iq.push(z - 16777216 * fw); z = q[j - 1] + fw; }
    z = __scale(z, q0);
    z -= 8 * Math.floor(z * 0.125);
    n = Math.trunc(z);
    z -= n;
    ih = 0;
    if (q0 > 0) {
      const i = iq[jz - 1] >> (24 - q0);
      n += i;
      iq[jz - 1] -= i << (24 - q0);
      ih = iq[jz - 1] >> (23 - q0);
    } else if (q0 === 0) ih = iq[jz - 1] >> 23;
    else if (z >= 0.5) ih = 2;
    if (ih > 0) {
      n += 1;
      let carry = false;
      for (let i = 0; i < jz; i++) {
        const j = iq[i];
        if (!carry) { if (j !== 0) { carry = true; iq[i] = 0x1000000 - j; } } else iq[i] = 0xffffff - j;
      }
      if (q0 === 1) iq[jz - 1] &= 0x7fffff; else if (q0 === 2) iq[jz - 1] &= 0x3fffff;
      if (ih === 2) { z = 1 - z; if (carry) z -= __scale(1, q0); }
    }
    if (z !== 0) break;
    let any = 0;
    for (let i = jz - 1; i >= jk; i--) any |= iq[i];
    if (any !== 0) break;
    let k = 1;
    while (iq[jk - k] === 0) k++;
    for (let i = jz + 1; i <= jz + k; i++) {
      f.push(table[jv + i]);
      let fw = 0;
      for (let j = 0; j <= jx; j++) fw += x[j] * f[jx + i - j];
      q.push(fw);
    }
    jz += k;
  }
  if (z === 0) {
    jz--;
    q0 -= 24;
    while (iq[jz] === 0) { jz--; q0 -= 24; }
  } else {
    z = __scale(z, -q0);
    if (z >= 16777216) {
      const fw = Math.trunc(z / 16777216);
      iq.push(z - 16777216 * fw);
      jz++;
      q0 += 24;
      iq.push(fw);
    } else iq.push(z);
  }
  let fw = __scale(1, q0);
  const v: number[] = [];
  for (let i = 0; i <= jz; i++) v.push(0);
  for (let i = jz; i >= 0; i--) { v[i] = fw * iq[i]; fw *= 5.96046447753906250000e-08; }
  const pio2 = [1.57079625129699707031e+00, 7.54978941586159635335e-08, 5.39030252995776476554e-15, 3.28200341580791294123e-22,
    1.27065575308067607349e-29, 1.22933308981111328932e-36, 2.73370053816464559624e-44, 2.16741683877804819444e-51];
  const fq: number[] = [];
  for (let i = jz; i >= 0; i--) { let s = 0; for (let k = 0; k <= jk && k <= jz - i; k++) s += pio2[k] * v[i + k]; fq.push(s); }
  let s = 0;
  for (let i = jz; i >= 0; i--) s += fq[i];
  let t = fq[0] - s;
  for (let i = 1; i <= jz; i++) t += fq[i];
  return ih === 0 ? [n & 7, s, t] : [n & 7, -s, -t];
}

// x * 2^n, for results that are not subnormal.
function __scale(x: number, n: number): number {
  while (n > 1000) { x *= 1.0715086071862673e+301; n -= 1000; }
  while (n < -1000) { x *= 9.33263618503218878990e-302; n += 1000; }
  return x * __fromBits((1023 + n) * 1048576, 0);
}

function __Math_sin(x: number): number {
  if ((__hi(x) & 0x7fffffff) <= 0x3fe921fb) return __sinKernel(x, 0, true);
  if (x - x !== 0) return NaN;
  const r = __reduced(x), n = r[0] & 3;
  if (n === 0) return __sinKernel(r[1], r[2], false);
  if (n === 1) return __cosKernel(r[1], r[2]);
  return n === 2 ? -__sinKernel(r[1], r[2], false) : -__cosKernel(r[1], r[2]);
}

function __Math_cos(x: number): number {
  if ((__hi(x) & 0x7fffffff) <= 0x3fe921fb) return __cosKernel(x, 0);
  if (x - x !== 0) return NaN;
  const r = __reduced(x), n = r[0] & 3;
  if (n === 0) return __cosKernel(r[1], r[2]);
  if (n === 1) return -__sinKernel(r[1], r[2], false);
  return n === 2 ? -__cosKernel(r[1], r[2]) : __sinKernel(r[1], r[2], false);
}

function __Math_tan(x: number): number {
  if ((__hi(x) & 0x7fffffff) <= 0x3fe921fb) return __tanKernel(x, 0, 1);
  if (x - x !== 0) return NaN;
  const r = __reduced(x);
  return __tanKernel(r[1], r[2], 1 - ((r[0] & 1) << 1));
}

function __Math_atan(x: number): number {
  const ix = __hi(x) & 0x7fffffff;
  if (ix >= 0x44100000) return x !== x ? x : x > 0 ? 1.57079632679489655800e+00 + 6.12323399573676603587e-17 : -1.57079632679489655800e+00 - 6.12323399573676603587e-17;
  let id = -1, hi = 0, lo = 0;
  const minus = x < 0;
  if (ix < 0x3fdc0000) {
    if (ix < 0x3e400000) return x;
  } else {
    x = Math.abs(x);
    if (ix < 0x3ff30000) {
      if (ix < 0x3fe60000) { id = 0; hi = 4.63647609000806093515e-01; lo = 2.26987774529616870924e-17; x = (2 * x - 1) / (2 + x); }
      else { id = 1; hi = 7.85398163397448278999e-01; lo = 3.06161699786838301793e-17; x = (x - 1) / (x + 1); }
    } else if (ix < 0x40038000) { id = 2; hi = 9.82793723247329054082e-01; lo = 1.39033110312309984516e-17; x = (x - 1.5) / (1 + 1.5 * x); }
    else { id = 3; hi = 1.57079632679489655800e+00; lo = 6.12323399573676603587e-17; x = -1 / x; }
  }
  const z = x * x, w = z * z;
  const s1 = z * (3.33333333333329318027e-01 + w * (1.42857142725034663711e-01 + w * (9.09088713343650656196e-02 + w * (6.66107313738753120669e-02 + w * (4.97687799461593236017e-02 + w * 1.62858201153657823623e-02)))));
  const s2 = w * (-1.99999999998764832476e-01 + w * (-1.11111104054623557880e-01 + w * (-7.69187620504482999495e-02 + w * (-5.83357013379057348645e-02 + w * -3.65315727442169155270e-02))));
  if (id < 0) return x - x * (s1 + s2);
  const r = hi - ((x * (s1 + s2) - lo) - x);
  return minus ? -r : r;
}

function __Math_atan2(y: number, x: number): number {
  if (x !== x || y !== y) return NaN;
  const tiny = 1.0e-300, pi = 3.1415926535897931160E+00, piLo = 1.2246467991473531772E-16;
  if (x === 1) return __Math_atan(y);
  const hx = __hi(x) | 0, hy = __hi(y) | 0, ix = hx & 0x7fffffff, iy = hy & 0x7fffffff;
  const m = ((hy >> 31) & 1) | ((hx >> 30) & 2);
  if (y === 0) return m < 2 ? y : m === 2 ? pi + tiny : -pi - tiny;
  if (x === 0) return hy < 0 ? -pi / 2 - tiny : pi / 2 + tiny;
  if (ix === 0x7ff00000) {
    const a = iy === 0x7ff00000 ? (m < 2 ? pi / 4 : 3.0 * (pi / 4)) + tiny : m < 2 ? 0 : pi + tiny;
    return (m & 1) === 1 ? -a : a;
  }
  if (iy === 0x7ff00000) return hy < 0 ? -pi / 2 - tiny : pi / 2 + tiny;
  const k = (iy - ix) >> 20;
  let z = 0, n = m;
  if (k > 60) { z = pi / 2 + 0.5 * piLo; n &= 1; }
  else if (hx < 0 && k < -60) z = 0;
  else z = __Math_atan(Math.abs(y / x));
  if (n === 0) return z;
  if (n === 1) return -z;
  return n === 2 ? pi - (z - piLo) : (z - piLo) - pi;
}

function __asinRatio(t: number): number {
  const p = t * (1.66666666666666657415e-01 + t * (-3.25565818622400915405e-01 + t * (2.01212532134862925881e-01 + t * (-4.00555345006794114027e-02 + t * (7.91534994289814532176e-04 + t * 3.47933107596021167570e-05)))));
  const q = 1 + t * (-2.40339491173441421878e+00 + t * (2.02094576023350569471e+00 + t * (-6.88283971605453293030e-01 + t * 7.70381505559019352791e-02)));
  return p / q;
}

function __Math_asin(x: number): number {
  const half = 1.57079632679489655800e+00, low = 6.12323399573676603587e-17, quarter = 7.85398163397448278999e-01;
  const ix = __hi(x) & 0x7fffffff;
  if (ix >= 0x3ff00000) return Math.abs(x) === 1 ? x * half + x * low : NaN;
  if (ix < 0x3fe00000) return ix < 0x3e400000 ? x : x + x * __asinRatio(x * x);
  const w = 1 - Math.abs(x), t = w * 0.5, s = Math.sqrt(t), r = __asinRatio(t);
  let a = 0;
  if (ix >= 0x3FEF3333) a = half - (2 * (s + s * r) - low);
  else {
    const d = __fromBits(__hi(s), 0), c = (t - d * d) / (s + d);
    a = quarter - ((2 * s * r - (low - 2 * c)) - (quarter - 2 * d));
  }
  return x > 0 ? a : -a;
}

function __Math_acos(x: number): number {
  const half = 1.57079632679489655800e+00, low = 6.12323399573676603587e-17, pi = 3.14159265358979311600e+00;
  const ix = __hi(x) & 0x7fffffff;
  if (ix >= 0x3ff00000) return x === 1 ? 0 : x === -1 ? pi + 2 * low : NaN;
  if (ix < 0x3fe00000) return ix <= 0x3c600000 ? half + low : half - (x - (low - x * __asinRatio(x * x)));
  if (x < 0) {
    const z = (1 + x) * 0.5, s = Math.sqrt(z), w = __asinRatio(z) * s - low;
    return pi - 2 * (s + w);
  }
  const z = (1 - x) * 0.5, s = Math.sqrt(z), d = __fromBits(__hi(s), 0), c = (z - d * d) / (s + d);
  return 2 * (d + (__asinRatio(z) * s + c));
}

function __Math_log1p(x: number): number {
  const hx = __hi(x) | 0, ax = hx & 0x7fffffff, ln2hi = 6.93147180369123816490e-01, ln2lo = 1.90821492927058770002e-10;
  let k = 1, f = 0, hu = 1, c = 0;
  if (hx < 0x3FDA827A) {
    if (ax >= 0x3ff00000) return x === -1 ? -Infinity : NaN;
    if (ax < 0x3e200000) return ax < 0x3c900000 ? x : x - x * x * 0.5;
    if (hx > 0 || hx <= (0xbfd2bec4 | 0)) { k = 0; f = x; hu = 1; }
  }
  if (hx >= 0x7ff00000) return x + x;
  if (k !== 0) {
    let u = 0;
    if (hx < 0x43400000) { u = 1 + x; hu = __hi(u) | 0; k = (hu >> 20) - 1023; c = (k > 0 ? 1 - (u - x) : x - (u - 1)) / u; }
    else { u = x; hu = __hi(u) | 0; k = (hu >> 20) - 1023; c = 0; }
    hu &= 0x000fffff;
    if (hu < 0x6a09e) u = __withHi(u, hu | 0x3ff00000);
    else { k += 1; u = __withHi(u, hu | 0x3fe00000); hu = (0x00100000 - hu) >> 2; }
    f = u - 1;
  }
  const hfsq = 0.5 * f * f;
  if (hu === 0) {
    if (f === 0) return k === 0 ? 0 : k * ln2hi + (c + k * ln2lo);
    const R = hfsq * (1 - 0.66666666666666666 * f);
    return k === 0 ? f - R : k * ln2hi - ((R - (k * ln2lo + c)) - f);
  }
  const s = f / (2 + f), z = s * s;
  const R = z * (6.666666666666735130e-01 + z * (3.999999999940941908e-01 + z * (2.857142874366239149e-01 + z * (2.222219843214978396e-01 + z * (1.818357216161805012e-01 + z * (1.531383769920937332e-01 + z * 1.479819860511658591e-01))))));
  return k === 0 ? f - (hfsq - s * (hfsq + R)) : k * ln2hi - ((hfsq - (s * (hfsq + R) + (k * ln2lo + c))) - f);
}

function __Math_expm1(x: number): number {
  const top = __hi(x), minus = top >= 2147483648, hx = top & 0x7fffffff, ln2hi = 6.93147180369123816490e-01, ln2lo = 1.90821492927058770002e-10;
  if (hx >= 0x4043687A) {
    if (hx >= 0x40862E42) {
      if (x !== x) return x;
      if (x === Infinity) return x;
      if (x === -Infinity) return -1;
      if (x > 7.09782712893383973096e+02) return Infinity;
    }
    if (minus) return -1;
  }
  let k = 0, c = 0;
  if (hx > 0x3fd62e42) {
    let hi = 0, lo = 0;
    if (hx < 0x3FF0A2B2) {
      if (minus) { hi = x + ln2hi; lo = -ln2lo; k = -1; } else { hi = x - ln2hi; lo = ln2lo; k = 1; }
    } else {
      k = Math.trunc(1.44269504088896338700e+00 * x + (minus ? -0.5 : 0.5));
      hi = x - k * ln2hi;
      lo = k * ln2lo;
    }
    x = hi - lo;
    c = (hi - x) - lo;
  } else if (hx < 0x3c900000) return x;
  const hfx = 0.5 * x, hxs = x * hfx;
  const r1 = 1 + hxs * (-3.33333333333331316428e-02 + hxs * (1.58730158725481460165e-03 + hxs * (-7.93650757867487942473e-05 + hxs * (4.00821782732936239552e-06 + hxs * -2.01099218183624371326e-07))));
  let t = 3 - r1 * hfx, e = hxs * ((r1 - t) / (6 - x * t));
  if (k === 0) return x - (x * e - hxs);
  e = x * (e - c) - c;
  e -= hxs;
  if (k === -1) return 0.5 * (x - e) - 0.5;
  if (k === 1) return x < -0.25 ? -2 * (e - (x + 0.5)) : 1 + 2 * (x - e);
  if (k <= -2 || k > 56) {
    let y = 1 - (e - x);
    y = k === 1024 ? y * 2 * 8.98846567431158e307 : y * __fromBits(0x3ff00000 + k * 1048576, 0);
    return y - 1;
  }
  const twopk = __fromBits(0x3ff00000 + k * 1048576, 0);
  if (k < 20) { t = __fromBits(0x3ff00000 - (0x200000 >> k), 0); return (t - (e - x)) * twopk; }
  t = __fromBits((0x3ff - k) * 1048576, 0);
  return (x - (e + t) + 1) * twopk;
}

function __Math_sinh(x: number): number {
  const a = Math.abs(x), h = x < 0 ? -0.5 : 0.5;
  if (x - x !== 0 || x === 0) return x;
  if (a < 22) {
    if (a < 3.725290298461914e-9) return x;
    const t = __Math_expm1(a);
    return a < 1 ? h * (2 * t - t * t / (t + 1)) : h * (t + t / (t + 1));
  }
  if (a < 709.7822265625) return h * __Math_exp(a);
  if (a <= 710.4758600739439) { const w = __Math_exp(0.5 * a); return h * w * w; }
  return x * Infinity;
}

function __Math_cosh(x: number): number {
  const ix = __hi(x) & 0x7fffffff, a = Math.abs(x);
  if (ix < 0x3fd62e43) { const t = __Math_expm1(a), w = 1 + t; return ix < 0x3c800000 ? w : 1 + (t * t) / (w + w); }
  if (ix < 0x40360000) { const t = __Math_exp(a); return 0.5 * t + 0.5 / t; }
  if (ix < 0x40862E42) return 0.5 * __Math_exp(a);
  if (a <= 710.4758600739439) { const w = __Math_exp(0.5 * a); return 0.5 * w * w; }
  return x !== x ? x : Infinity;
}

function __Math_tanh(x: number): number {
  const ix = __hi(x) & 0x7fffffff, a = Math.abs(x);
  if (ix >= 0x7ff00000) return x !== x ? x : x > 0 ? 1 : -1;
  let z = 1;
  if (ix < 0x40360000) {
    if (ix < 0x3e300000) return x;
    if (ix >= 0x3ff00000) z = 1 - 2 / (__Math_expm1(2 * a) + 2);
    else { const t = __Math_expm1(-2 * a); z = -t / (t + 2); }
  }
  return x >= 0 ? z : -z;
}

function __Math_asinh(x: number): number {
  const ix = __hi(x) & 0x7fffffff, a = Math.abs(x);
  if (ix >= 0x7ff00000) return x + x;
  if (ix < 0x3e300000) return x;
  let w = 0;
  if (ix > 0x41b00000) w = __Math_log(a) + 6.93147180559945286227e-01;
  else if (ix > 0x40000000) w = __Math_log(2 * a + 1 / (Math.sqrt(x * x + 1) + a));
  else { const t = x * x; w = __Math_log1p(a + t / (1 + Math.sqrt(1 + t))); }
  return x > 0 ? w : -w;
}

function __Math_acosh(x: number): number {
  const hx = __hi(x) | 0;
  if (!(x >= 1)) return NaN;
  if (hx >= 0x41b00000) return hx >= 0x7ff00000 ? x + x : __Math_log(x) + 6.93147180559945286227e-01;
  if (x === 1) return 0;
  if (hx > 0x40000000) return __Math_log(2 * x - 1 / (x + Math.sqrt(x * x - 1)));
  const t = x - 1;
  return __Math_log1p(t + Math.sqrt(2 * t + t * t));
}

function __Math_atanh(x: number): number {
  const ix = __hi(x) & 0x7fffffff, a = Math.abs(x);
  if (!(a <= 1)) return NaN;
  if (a === 1) return x / 0;
  if (ix < 0x3e300000) return x;
  let t = a + a;
  t = 0.5 * __Math_log1p(ix < 0x3fe00000 ? t + t * a / (1 - a) : t / (1 - a));
  return x >= 0 ? t : -t;
}

function __Math_cbrt(x: number): number {
  let hx = __hi(x) & 0x7fffffff;
  if (hx >= 0x7ff00000 || x === 0) return x + x;
  let t = 0;
  if (hx < 0x00100000) { hx = __hi(18014398509481984 * x) & 0x7fffffff; t = __fromBits(Math.trunc(hx / 3) + 696219795, 0); }
  else t = __fromBits(Math.trunc(hx / 3) + 715094163, 0);
  if (x < 0) t = -t;
  let r = (t * t) * (t / x);
  t = t * ((1.87595182427177009643 + r * (-1.88497979543377169875 + r * 1.621429720105354466140)) + ((r * r) * r) * (-0.758397934778766047437 + r * 0.145996192886612446982));
  // Rounded to 23 bits, away from zero.
  const lo = __lo(t) + 0x80000000;
  t = __fromBits(__hi(t) + (lo > 4294967295 ? 1 : 0), ((lo % 4294967296) & 0xc0000000) >>> 0);
  const s = t * t, w = t + t;
  r = x / s;
  r = (r - t) / (w + r);
  return t + t * r;
}

function __Math_log2(x: number): number {
  let hx = __hi(x) | 0, k = 0;
  if (hx < 0x00100000) {
    if (x === 0) return -Infinity;
    if (x < 0) return NaN;
    if (x !== x) return x;
    k -= 54;
    x *= 1.80143985094819840000e+16;
    hx = __hi(x) | 0;
  }
  if (hx >= 0x7ff00000) return x + x;
  if (x === 1) return 0;
  k += (hx >> 20) - 1023;
  hx &= 0x000fffff;
  const i = (hx + 0x95f64) & 0x100000;
  x = __withHi(x, hx | (i ^ 0x3ff00000));
  k += i >> 20;
  const f = x - 1, hfsq = 0.5 * f * f, s = f / (2 + f), z = s * s, w = z * z;
  const t1 = w * (3.999999999940941908e-01 + w * (2.222219843214978396e-01 + w * 1.531383769920937332e-01));
  const t2 = z * (6.666666666666735130e-01 + w * (2.857142874366239149e-01 + w * (1.818357216161805012e-01 + w * 1.479819860511658591e-01)));
  const r = s * (hfsq + (t2 + t1));
  const hi = __fromBits(__hi(f - hfsq), 0), lo = (f - hi) - hfsq + r;
  let valHi = hi * 1.44269504072144627571e+00, valLo = (lo + hi) * 1.67517131648865118353e-10 + lo * 1.44269504072144627571e+00;
  const y = k, ww = y + valHi;
  valLo += (y - ww) + valHi;
  valHi = ww;
  return valLo + valHi;
}

function __Math_log10(x: number): number {
  let hx = __hi(x) | 0, k = 0;
  if (hx < 0x00100000) {
    if (x === 0) return -Infinity;
    if (x < 0) return NaN;
    if (x !== x) return x;
    k -= 54;
    x *= 1.80143985094819840000e+16;
    hx = __hi(x) | 0;
  }
  if (hx >= 0x7ff00000) return x + x;
  if (hx === 0x3ff00000 && __lo(x) === 0) return 0;
  k += (hx >> 20) - 1023;
  const i = k < 0 ? 1 : 0, y = k + i;
  x = __withHi(x, (hx & 0x000fffff) | ((0x3ff - i) << 20));
  return y * 3.69423907715893078616e-13 + 4.34294481903251816668e-01 * __Math_log(x) + y * 3.01029995663611771306e-01;
}

// 2^(i / 128), and what it is more than that.
const __exp2: number[] = [
  1.0, 1.0054299011128027, 1.0108892860517005, 1.016378314910953, 1.0218971486541166, 1.0274459491187637, 1.0330248790212284, 1.0386341019613787,
  1.0442737824274138, 1.0499440858006872, 1.0556451783605572, 1.061377227289262, 1.0671404006768237, 1.0729348675259756, 1.0787607977571199, 1.0846183622133092,
  1.0905077326652577, 1.0964290818163769, 1.102382583307841, 1.1083684117236787, 1.1143867425958924, 1.1204377524096067, 1.1265216186082418, 1.1326385195987192,
  1.1387886347566916, 1.1449721444318042, 1.1511892299529827, 1.1574400736337511, 1.1637248587775775, 1.1700437696832502, 1.1763969916502812, 1.182784710984341,
  1.189207115002721, 1.1956643920398273, 1.202156731452703, 1.2086843236265816, 1.215247359980469, 1.2218460329727576, 1.22848053610687, 1.2351510639369334,
  1.241857812073484, 1.2486009771892048, 1.255380757024691, 1.2621973503942507, 1.2690509571917332, 1.275941778396392, 1.2828700160787783, 1.2898358734066657,
  1.2968395546510096, 1.3038812651919358, 1.3109612115247644, 1.318079601266064, 1.3252366431597413, 1.3324325470831615, 1.339667524053303, 1.3469417862329458,
  1.3542555469368927, 1.3616090206382248, 1.3690024229745905, 1.3764359707545302, 1.383909881963832, 1.3914243757719262, 1.3989796725383112, 1.4065759938190154,
  1.4142135623730951, 1.4218926021691656, 1.42961333839197, 1.4373759974489824, 1.4451808069770467, 1.4530279958490526, 1.460917794180647, 1.4688504333369818,
  1.4768261459394993, 1.4848451658727524, 1.4929077282912648, 1.5010140696264256, 1.5091644275934228, 1.5173590411982147, 1.5255981507445384, 1.533881997840956,
  1.5422108254079407, 1.550584877685, 1.559004400237837, 1.567469639965553, 1.5759808451078865, 1.5845382652524937, 1.593142151342267, 1.6017927556826934,
  1.6104903319492543, 1.6192351351948637, 1.6280274218573478, 1.6368674497669644, 1.645755478153965, 1.6546917676561943, 1.6636765803267364, 1.6727101796415966,
  1.681792830507429, 1.6909247992693053, 1.7001063537185235, 1.709337763100463, 1.718619298122478, 1.7279512309618377, 1.7373338352737062, 1.746767386199169,
  1.7562521603732995, 1.7657884359332727, 1.7753764925265212, 1.785016611318935, 1.7947090750031072, 1.804454167806624, 1.8142521755003989, 1.8241033854070534,
  1.8340080864093424, 1.843966568958626, 1.8539791250833855, 1.864046048397789, 1.8741676341103, 1.8843441790323345, 1.8945759815869656, 1.9048633418176741,
  1.9152065613971474, 1.925605943636125, 1.9360617934922943, 1.9465744175792332, 1.9571441241754002, 1.9677712232331759, 1.978456026387951, 1.9891988469672663,
];
const __exp2Low: number[] = [
  0, 9.4991865354550318e-17, -1.5234778603368577e-17, -5.77217007319966e-17, 5.1092250289734439e-17, -4.9560741746453704e-17, 7.6008388740270885e-18, 5.9962737888525106e-17,
  8.5518897055379649e-17, 5.5929378481270026e-17, 1.759325738772092e-18, -1.1973537085365658e-17, -7.8998539668415821e-17, -3.8396688433588238e-18, -6.6566604360565926e-17, 3.1661528458163461e-17,
  -3.0467820798124711e-17, -5.9199334844493158e-17, 5.2660368715706944e-17, -8.7868138451805266e-17, 1.0410278456845571e-16, -6.2010859065541787e-17, 5.1658567587954567e-17, 3.2373561667380003e-17,
  8.9128126760254078e-17, 4.6412898921700107e-17, 3.2507102188638272e-17, -9.1238712311344003e-17, 3.8292048369240935e-17, -1.8477442017900047e-18, 5.554203254218079e-17, 1.5429754300790761e-17,
  3.9820152314656461e-17, 4.6166036704814814e-17, 6.6449814992523012e-17, -4.7467259452289841e-17, -7.7126306926814881e-17, -1.0611021211402691e-16, -1.89878163130253e-17, -1.0755244344307841e-16,
  4.6580275918369368e-17, -8.2618109990219636e-17, -6.7113898212968784e-18, -3.0844648874738465e-17, 2.6679321313421861e-18, 9.9154302442142903e-17, 1.713594918243561e-17, 8.9492575308975917e-17,
  2.5382502794888315e-17, 8.6476755982678712e-17, -7.1815361355194539e-17, -5.4579558271491535e-17, -2.8587312100388614e-17, -5.101586630916744e-17, 8.927282594831732e-17, 3.2240651012546792e-17,
  7.7009483798029895e-17, 1.533787661270668e-18, 9.5937979191188488e-17, -6.898588935871801e-17, -6.7705116587947863e-17, -4.9061748652889893e-17, -9.6142132090513231e-17, 7.0349148121364222e-18,
  -9.6672933134529135e-17, -1.6077828915890244e-17, -1.2031642489053655e-17, -4.2040340164675566e-17, -3.0237581349939873e-17, -5.7799486093961061e-17, -5.6003771860752158e-17, 8.4658827565336276e-17,
  -3.4839945568927958e-17, 1.0780086764407481e-16, 1.4192920154284036e-17, -6.413767275790235e-17, -1.016455327754295e-16, -4.3086994720433408e-17, -1.1024941712342561e-16, 8.8752268444384461e-17,
  7.9498348096976209e-17, -1.4600706590689385e-17, 3.7812070533575275e-17, -1.0352061768849722e-16, -1.0136916471278304e-17, -1.9337717034585703e-17, -1.0094406542311964e-16, -6.0549174535277843e-17,
  2.4707192569797888e-17, 2.0941334154229092e-17, -6.7129550847070841e-17, 7.6983250713198756e-17, -1.0125679913674773e-16, 9.6432943031960287e-17, 5.8909926967130997e-17, -5.4767159645995631e-17,
  8.1990100205814965e-17, -9.6696714743948802e-17, -8.0237193703977002e-18, -9.8687794566329311e-17, -1.851380418263111e-17, -1.0750981861204642e-16, 3.1643892992929569e-17, -1.0752290483507515e-16,
  2.9601406954488733e-17, 9.4613150180832679e-17, 6.429731796556572e-17, 1.5330400121031314e-17, 1.8227458427912087e-17, -5.1772224087933179e-17, -9.9695315389203488e-17, -1.0159627862277083e-16,
  3.2831072242456272e-17, -5.9397420269499646e-17, 9.7618874907275935e-17, 6.5409126806205717e-17, -6.1227634130041426e-17, -8.2265931255337109e-17, 3.4034035352165297e-17, 6.5338575147182786e-17,
  -1.0619946056195963e-16, -9.9149637696937409e-17, 1.0332385960676326e-16, 6.8110223495338772e-17, 8.9607677910366678e-17, -1.0314928011531132e-16, 4.0388753109278167e-17, 8.2051326383691994e-18,
];
function __Math_pow(x: number, y: number): number {
  if (y === 0) return 1;
  if (y !== y || x !== x) return NaN;
  const hx = __hi(x) | 0, lx = __lo(x), hy = __hi(y) | 0, ly = __lo(y), ix = hx & 0x7fffffff, iy = hy & 0x7fffffff;
  // Whether y is an odd (1) or an even (2) integer, for x < 0.
  let yisint = 0;
  if (hx < 0 && Math.trunc(y) === y) yisint = Math.abs(y % 2) === 1 ? 1 : 2;
  if (ly === 0) {
    if (iy === 0x7ff00000) {
      const a = Math.abs(x);
      if (a === 1) return NaN;
      return a > 1 ? (hy >= 0 ? y : 0) : hy < 0 ? -y : 0;
    }
    if (iy === 0x3ff00000) return hy < 0 ? 1 / x : x;
    if (hy === 0x40000000) return x * x;
    if (hy === 0x3fe00000 && hx >= 0) return Math.sqrt(x + 0);
  }
  let ax = Math.abs(x);
  if (lx === 0 && (ix === 0x7ff00000 || ix === 0 || ix === 0x3ff00000)) {
    let z = hy < 0 ? 1 / ax : ax;
    if (hx < 0) { if (ix === 0x3ff00000 && yisint === 0) z = NaN; else if (yisint === 1) z = -z; }
    return z;
  }
  if (hx < 0 && yisint === 0) return NaN;
  const s = hx < 0 && yisint === 1 ? -1 : 1;
  let t1 = 0, t2 = 0;
  if (iy > 0x41e00000) {
    if (iy > 0x43f00000) {
      if (ix <= 0x3fefffff) return hy < 0 ? Infinity : 0;
      return hy > 0 ? Infinity : 0;
    }
    if (ix < 0x3fefffff) return hy < 0 ? s * Infinity : s * 0;
    if (ix > 0x3ff00000) return hy > 0 ? s * Infinity : s * 0;
    const t = ax - 1, w = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
    const u = 1.44269502162933349609e+00 * t, v = t * 1.92596299112661746887e-08 - w * 1.44269504088896338700e+00;
    t1 = __fromBits(__hi(u + v), 0);
    t2 = v - (t1 - u);
  } else {
    let n = 0, hi = ix;
    if (hi < 0x00100000) { ax *= 9007199254740992; n -= 53; hi = __hi(ax) | 0; }
    n += (hi >> 20) - 0x3ff;
    const j = hi & 0x000fffff;
    hi = j | 0x3ff00000;
    let k = 0;
    if (j <= 0x3988E) k = 0; else if (j < 0xBB67A) k = 1; else { k = 0; n += 1; hi -= 0x00100000; }
    ax = __withHi(ax, hi);
    const bp = k === 0 ? 1 : 1.5;
    let u = ax - bp, v = 1 / (ax + bp);
    const ss = u * v, sh = __fromBits(__hi(ss), 0);
    let th = __fromBits(((hi >> 1) | 0x20000000) + 0x00080000 + (k << 18), 0), tl = ax - (th - bp);
    const sl = v * ((u - sh * th) - sh * tl);
    let s2 = ss * ss;
    let r = s2 * s2 * (5.99999999999994648725e-01 + s2 * (4.28571428578550184252e-01 + s2 * (3.33333329818377432918e-01 + s2 * (2.72728123808534006489e-01 + s2 * (2.30660745775561754067e-01 + s2 * 2.06975017800338417784e-01)))));
    r += sl * (sh + ss);
    s2 = sh * sh;
    th = __fromBits(__hi(3 + s2 + r), 0);
    tl = r - ((th - 3) - s2);
    u = sh * th;
    v = sl * th + tl * ss;
    let ph = __fromBits(__hi(u + v), 0), pl = v - (ph - u);
    const zh = 9.61796700954437255859e-01 * ph, zl = -7.02846165095275826516e-09 * ph + pl * 9.61796693925975554329e-01 + (k === 0 ? 0 : 1.35003920212974897128e-08);
    const dp = k === 0 ? 0 : 5.84962487220764160156e-01;
    t1 = __fromBits(__hi(((zh + zl) + dp) + n), 0);
    t2 = zl - (((t1 - n) - dp) - zh);
  }
  const y1 = __fromBits(__hi(y), 0);
  let pl = (y - y1) * t1 + y * t2, ph = y1 * t1, z = pl + ph;
  let j = __hi(z) | 0;
  const i = __lo(z) | 0;
  if (j >= 0x40900000) {
    if (((j - 0x40900000) | i) !== 0) return s * Infinity;
    if (pl + 8.0085662595372944372e-17 > z - ph) return s * Infinity;
  } else if ((j & 0x7fffffff) >= 0x4090cc00) {
    if (((j - (0xc090cc00 | 0)) | i) !== 0) return s * 0;
    if (pl <= z - ph) return s * 0;
  }
  // 2^(ph + pl) is 2^n times 2^(k / 128), of the tables, times 2^t.
  const m = Math.floor(z * 128 + 0.5), k = m & 127, n = m >> 7, th = ph - m / 128;
  const t = th + pl, tl = pl - (t - th), a = __fromBits(__hi(t), 0);
  const u = a * 6.93147182464599609375e-01, v = ((t - a) + tl) * 6.93147180559945286227e-01 + a * -1.90465429995776804525e-09, q = u + v;
  const e = q * q * (0.5 + q * (1.6666666666666666e-1 + q * (4.1666666666666664e-2 + q * 8.333333333333333e-3)));
  z = __exp2[k] + (__exp2Low[k] + __exp2[k] * ((e + v) + u));
  j = (__hi(z) | 0) + n * 1048576;
  if (j >> 20 <= 0) z = __subnormal(z, n); else z = __withHi(z, j);
  return s * z;
}

// z * 2^n for a result that is subnormal.
function __subnormal(z: number, n: number): number {
  return z * __fromBits((1023 + n + 54) * 1048576, 0) * 5.55111512312578270212e-17;
}

// --- `console.log` of anything, as Node writes it, and `String(x)`.
// `__kind(x)` is 0 null, 1 undefined, 2 a boolean, 3 a number, 4 a string,
// 5 a function, 6 an array or a tuple, 7 another object.

// `String(x)`, which also takes symbols.
function __textOfAny(x: unknown): string {
  if (__typeName(x) !== "__Symbol") return __text(x);
  const text = __valueAt(x, 1);
  return "Symbol(" + (text === undefined ? "" : __text(text)) + ")";
}
function __text(x: unknown): string {
  if (typeof x === "string") return x;
  if (typeof x === "number") return "" + x;
  if (typeof x === "boolean") return x ? "true" : "false";
  const kind = __kind(x);
  if (kind < 2) return kind === 0 ? "null" : "undefined";
  //%n if (x instanceof __BigInt) return __bigText(x, 10);
  //%p if (x instanceof __Proxy && __isList(x)) return __text(__listFrom(x));
  //%q if (kind === 5) { const own = __ownOf(x), to: any = own !== null && own.__has("toString") ? own.__get("toString") : undefined; if (typeof to === "function") return __text(to()); }
  if (kind === 5) return __sourceOf(x);
  //%6 if (__lateHas(x, "toString")) return __text(__lateCall(x, "toString", []));
  if (kind === 6) {
    let s = "";
    const n = __size(x);
    for (let i = 0; i < n; i++) {
      const v = __valueAt(x, i);
      if (i > 0) s += ",";
      if (__kind(v) > 1) s += __text(v);
    }
    return s;
  }
  //% const p = __primitive(x, "string"); if (__kind(x) === 7 && p !== x) return __text(p);
  //%t if (__tagOf(x) !== "") return "[object " + __tagOf(x) + "]";
  //%5 if (__above(x, "toString")) return __text(__overCall(x, "toString", []));
  //%5 if (x instanceof Error && (__typeName(x).indexOf("$b") > 0 || ["Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "EvalError", "URIError", "AggregateError"].includes(__typeName(x))) && (__above(x, "name") || __above(x, "message"))) return __errorLine(__property(x, "name"), __property(x, "message"));
  //%5 if (__isRecord(x) && __belowError(x)) return __errorLine(__property(x, "name"), __property(x, "message"));
  const name = __typeName(x);
  if (name === "__Symbol") throw new TypeError("Cannot convert a Symbol value to a string");
  const own = __ownText(x);
  return typeof own === "string" ? own : own !== null ? __text(own) : __collection(x) !== "" ? "[object " + __collection(x) + "]" : name === "Generator" || name === "AsyncGenerator" || name === "Promise" || name === "WeakMap" || name === "WeakSet" ? "[object " + name + "]" : "[object Object]";
}

// What `Object.getPrototypeOf` gives in TypeScript (`kinds.rs`): one for each
// name of a class.
class __Kind { __of: string; constructor(of: string) { this.__of = of; } }
const __sharedStateOfKinds: Map<string, __Kind> = new Map<string, __Kind>();
function __kindNamed(name: string): __Kind {
  //%o __lock(220);
  let k = __sharedStateOfKinds.get(name);
  if (k === undefined) { k = new __Kind(name); __sharedStateOfKinds.set(name, k); }
  //%o __unlock(220);
  return k;
}
function __objectPrototype(): any { return __kindNamed("Object"); }
// `modules.rs` adds the classes of the program.
function __parentName(name: string): string {
  if (name === "Buffer") return "Uint8Array";
  if (name === "Array" || name === "Error" || name === "TypedArray") return "Object";
  return name.endsWith("Error") ? "Error" : name.endsWith("Array") ? "TypedArray" : "Object";
}
// Whether `x.constructor === Object`.
function __isPlain(x: unknown): boolean {
  if (__kind(x) !== 7 || x instanceof __Kind) return false;
  const name = __typeName(x);
  //%b if (name === "__Record" && __valueAt(x, 3) === true) return false;
  return name === "" || name === "Object" || name === "__Record";
}
function __prototypeOf(x: unknown): any {
  if (__kind(x) < 2) throw new TypeError("Cannot convert undefined or null to object");
  if (x instanceof __Kind) return x.__of === "Object" ? null : __kindNamed(__parentName(x.__of));
  //%b if (__typeName(x) === "__Record" && __valueAt(x, 3) === true) return null;
  return __kindNamed(__isPlain(x) ? "Object" : __className(x));
}

// The getter of `%TypedArray%.prototype[Symbol.toStringTag]`, called on `x`.
function __typedTag(x: unknown): string | undefined {
  if (!__ArrayBuffer_isView(x) || x instanceof DataView) return undefined;
  const name = __className(x);
  return name === "Buffer" ? "Uint8Array" : name;
}
function __ownHas(x: any, key: any): boolean { return Object.hasOwn(x, key); }

// `delete xs[i]`
function __emptied<T>(xs: T[], i: number): boolean {
  const none = new Array<T>(1);
  if (i >= 0 && i < xs.length && i === Math.floor(i)) xs[i] = none[0];
  return true;
}
// "Map" or "Set", also for a class that extends one, or "".
function __collection(x: unknown): string {
  //%m if (x instanceof Map) return "Map"; if (x instanceof Set) return "Set";
  const name = __typeName(x);
  return name === "Map" || name === "Set" ? name : "";
}

// `x.constructor.name`.
//%z // The last object in the chain of plain objects that starts with `x`.
//%z function __endOfChain(x: unknown): any {
//%z   const up = __underOf(x);
//%z   return !__isRecord(x) || up === undefined || up === null ? x : __endOfChain(up);
//%z }
//%z // What `console.log` calls a plain object whose prototype was given: by the
//%z // first `constructor` in the chain, or "" for `Object`.
//%z function __underName(x: unknown): string {
//%z   let up = __underOf(x);
//%z   if (up === null) return "[Object: null prototype]";
//%z   while (up !== undefined && up !== null) {
//%z     const made = up instanceof __Proxy && up.__made;
//%z     if (!__isRecord(up) && !(made && __isRecord((up as __Proxy).__t))) { const c: unknown = up instanceof __Proxy && !made ? undefined : __constructorOf(up); return __kind(c) === 5 && __functionName(c) !== "Object" ? __functionName(c) : ""; }
//%z     const own = (made ? (up as __Proxy).__t : up) as Record<string, unknown>, c = own.__has("constructor") ? own.__get("constructor") : undefined;
//%z     if (__kind(c) === 5 && __functionName(c) !== "") return __functionName(c) === "Object" ? "" : __functionName(c);
//%z     up = made ? (up as __Proxy).__h : own.__under;
//%z   }
//%z   return "";
//%z }
function __objectName(name: string): string { return name === "" || name === "__Record" ? "Object" : __ownTitle(name); }
// The name of a class: that of one of the program with the name of one of the
// language has a mark (`views.rs`).
function __ownTitle(name: string): string { return name.endsWith("%") ? name.slice(0, -1) : name === "__BigInt" || name === "__Symbol" ? name.slice(2) : name; }
function __className(x: unknown): string {
  //%W if (x instanceof __Wrapped) return __className(x.__v);
  //%p if (x instanceof __Prototype || (x instanceof __Proxy && x.__made)) { const c: unknown = __constructorOf(x); return __kind(c) === 5 ? __functionName(c) : "Object"; }
  if (__isRecord(x) && (x as Record<string, unknown>).__has("constructor")) {
    const c: any = (x as Record<string, unknown>).__get("constructor");
    return __kind(c) === 5 ? __functionName(c) : c.name;
  }
  //%5 // What the prototypes above it say.
  //%5 if (__isRecord(x) && __underOf(x) !== undefined) { const c: any = __constructorOf(x); return __kind(c) === 5 ? __functionName(c) : "Object"; }
  const kind = __kind(x);
  //%5 if (kind === 7 && __typeName(x).includes("$b")) return __bridgedName(x, __typeName(x));
  return kind === 2 ? "Boolean" : kind === 3 ? "Number" : kind === 4 ? "String" : kind === 5 ? __functionKind(x) : kind === 6 ? "Array" : __objectName(__typeName(x));
}

function __show(x: unknown): string { return typeof x === "string" ? x : __inspect(x); }

class __Inspector {
  // The objects around the one being written, and those found to contain
  // themselves.
  seen: unknown[] = [];
  circular: unknown[] = [];
  indent: number = 0;
  depth: number = 0;
  // How deep it looks, and how long a line can be.
  most: number = 2;
  width: number = 80;
  //%O items: number = 100;
  //%O chars: number = Infinity;
  //%O sorted: boolean = false;
  //%O tight: boolean = false;

  value(x: unknown, level: number): string {
    //%O if (typeof x === "string" && x.length > this.chars) { const n = x.length - this.chars; return this.quoted(x.slice(0, this.chars)) + "... " + n + " more character" + (n > 1 ? "s" : ""); }
    if (typeof x === "string") return this.quoted(x);
    //%p if (x instanceof __Proxy) return x.__made ? this.value(x.__t, level) : "Proxy(" + this.value(x.__t, level) + ")";
    //%p if (x instanceof __Defined) return x.__get === undefined ? "[Setter]" : x.__set === undefined ? "[Getter]" : "[Getter/Setter]";
    //%p if (x instanceof __Prototype) return "{}";
    if (typeof x === "number") return x === 0 && 1 / x < 0 ? "-0" : "" + x;
    if (typeof x === "boolean") return x ? "true" : "false";
    const kind = __kind(x);
    //%y if (kind >= 5) { const of = __targets.get(x as object); if (of !== undefined) return "Proxy(" + this.value(of, level) + ")"; }
    if (kind === 0) return "null";
    if (kind === 1) return "undefined";
    if (kind === 7 && __typeName(x) === "__Symbol") return __textOfAny(x);
    //%n if (x instanceof __BigInt) return __bigText(x, 10) + "n";
    //%5 if (kind === 5 && __classTitle(x) !== "") {
    //%5   const own = __shownOwn(x);
    //%5   return own !== null && own.__keys().length > 0 ? __classTitle(x) + " " + this.value(own, level) : __classTitle(x);
    //%5 }
    const extended = kind === 5 && __classNumber(x) >= 0 ? __classMember(__classNumber(x), "%extends") : "%";
    if (extended !== "%" && __classMember(__classNumber(x), "%function") !== true) {
      const shown = "[class " + (__functionName(x) === "" ? "(anonymous)" : __functionName(x)) + __text(extended ?? "") + "]", fields = __classMember(__classNumber(x), "%fields");
      //%q const own = __shownOwn(x);
      //%q if (own !== null && own.__keys().length > 0) return shown + " " + this.value(own, level);
      return fields === undefined ? shown : shown + " " + this.value(fields, level);
    }
    if (kind === 5) {
      const shown = "[" + __functionKind(x) + (__functionName(x) === "" ? " (anonymous)]" : ": " + __functionName(x) + "]"), fields = extended !== "%" ? __classMember(__classNumber(x), "%fields") : undefined;
      if (fields !== undefined) return shown + " " + this.value(fields, level);
      //%q const own = __shownOwn(x);
      //%q if (own !== null && own.__keys().length > 0) return shown + " " + this.value(own, level);
      return shown;
    }
    //%F if (x instanceof AbortController) return "AbortController { signal: " + this.value(x.signal, level + 1) + " }";
    //%F if (x instanceof AbortSignal) return "AbortSignal { aborted: " + x.aborted + " }";
    if (this.seen.includes(x)) {
      let i = this.circular.indexOf(x);
      if (i < 0) i = this.circular.push(x) - 1;
      return "[Circular *" + (i + 1) + "]";
    }
    return this.object(x, kind, level);
  }

  object(x: unknown, kind: number, level: number): string {
    //%R if (__isArguments(x)) return "[Arguments] " + this.value(__argumentsRecord(x), level);
    //%W if (x instanceof __Wrapped) {
    //%W   const v = x.__v, of = typeof v === "string" ? "String" : typeof v === "number" ? "Number" : typeof v === "symbol" ? "Symbol" : "Boolean";
    //%W   let title = "";
    //%W   //%5 const made = __typeName(x), shown = __bridgedName(x, made); if (made.includes("$b") && shown !== of) title = " (" + shown + ")";
    //%W   const text = "[" + of + title + ": " + this.value(v, level) + "]", own: Record<string, unknown> = {};
    //%W   //%g const grown = __moreOf(x);
    //%W   //%g if (grown !== undefined) for (const k of grown.__keys()) own[k] = grown.__get(k);
    //%W   return __namesOf(own).length === 0 ? text : text + " " + this.value(own, level);
    //%W }
    let name = __typeName(x);
    //%5 if (kind === 7) name = __bridgedName(x, name);
    const size = __size(x), out: string[] = [];
    let open = "{", close = "}", base = "", isArray = false, numbers = true, more = false;
    //%r const named = __onLists.get(x) as Record<string, unknown> | undefined, none: string[] = [], onX: string[] = named === undefined ? none : named.__keys();
    //%r //%3 if (named !== undefined) for (const p of __symbolSlots(named)) onX.push(p[0]);
    //%r if (name === "RegExp" && onX.length > 0 && level <= this.most) return __text(x) + " " + this.value(named, level);
    if (name === "RegExp") return __text(x);
    //%r if (name === "Date" && onX.length > 0 && level <= this.most) return __text(__ownJson(x) ?? "Invalid Date") + " " + this.value(named, level);
    if (name === "Date") return __text(__ownJson(x) ?? "Invalid Date");
    //%u if (x instanceof URL || x instanceof URLSearchParams) return this.url(x, level);
    if (name === "RegExpMatchArray") {
      const groups = __valueAt(x, 0), index = __valueAt(x, 1), n = __size(groups);
      if (level > this.most) return "[Array]";
      this.indent += 2;
      for (let i = 0; i < n && i < 100/*items*/; i++) out.push(this.value(__valueAt(groups, i), level + 1));
      if (n > 100/*items*/) out.push(this.rest(n - 100/*items*/));
      if (typeof index === "number" && index >= 0) {
        out.push("index: " + index);
        out.push("input: " + this.value(__valueAt(x, 2), level + 1));
        const named = __valueAt(x, 3);
        out.push("groups: " + (named === undefined ? "" : "[Object: null prototype] ") + this.value(named, level + 1));
        //%i if (__valueAt(x, 4) !== undefined) out.push("indices: " + this.value(__valueAt(x, 4), level + 1));
      }
      this.indent -= 2;
      return this.joined(out, out.length, "", "[", "]", level);
    }
    //%i if (name === "RegExpIndicesArray") {
    //%i   const items = __valueAt(x, 0), named = __valueAt(x, 1);
    //%i   if (level > this.most) return "[Array]";
    //%i   this.indent += 2;
    //%i   for (let i = 0; i < __size(items); i++) out.push(this.value(__valueAt(items, i), level + 1));
    //%i   out.push("groups: " + (named === undefined ? "" : "[Object: null prototype] ") + this.value(named, level + 1));
    //%i   this.indent -= 2;
    //%i   return this.joined(out, out.length, "", "[", "]", level);
    //%i }
    const all = __ownItems(x);
    if (all !== x) {
      // Of a class without a name.
      const n = __size(all);
      let sized = name === "" ? "" : name + "(" + n + ")";
      //%a if (x instanceof __Typed && name !== "" && name !== "Buffer" && name !== x.__called()) sized += " [" + x.__called() + "]";
      if (name !== "ArrayBuffer" && name !== "SharedArrayBuffer") {
        //%r if (onX.length > 0 && __isNumbers(name)) {
        //%r   if (level > this.most) return "[" + name + "]";
        //%r   const bytes = name === "Buffer";
        //%r   this.indent += 2;
        //%r   for (let i = 0; i < n && i < (bytes ? 50 : 100/*items*/); i++) { const v = __valueAt(all, i); out.push(bytes && typeof v === "number" ? (v < 16 ? "0" : "") + v.toString(16) : this.value(v, level + 1)); }
        //%r   if (!bytes && n > 100/*items*/) out.push(this.rest(n - 100/*items*/));
        //%r   const fields = onX.map((k) => this.key(k) + ": " + this.value(__onList(x, k), level + 1));
        //%r   this.indent -= 2;
        //%r   if (bytes) return "<Buffer" + (n > 0 ? " " + out.join(" ") : "") + (n > 50 ? " ... " + (n - 50) + " more byte" + (n > 51 ? "s" : "") : "") + (n > 0 ? ", " : " ") + fields.join(", ") + ">";
        //%r   for (const f of fields) out.push(f);
        //%r   return this.joined(out, out.length, sized, "[", "]", level);
        //%r }
        //%f if (name === "Buffer") { let s = "<Buffer"; for (let i = 0; i < n && i < 50; i++) { const b = __valueAt(all, i); if (typeof b === "number") s += (b < 16 ? " 0" : " ") + b.toString(16); } return s + (n > 50 ? " ... " + (n - 50) + " more byte" + (n > 51 ? "s" : "") : "") + ">"; }
        //%M let more: string[] = [];
        //%l if (x instanceof __List) more = __keysOf(x).filter((k) => !__isIndex(k));
        //%L if (__isListed(x)) more = __keysOf(x).filter((k) => !__isIndex(k));
        //%M if (more.length > 0) {
        //%M   if (level > this.most) return "[" + name + "]";
        //%M   this.indent += 2;
        //%M   for (let i = 0; i < n && i < 100/*items*/; i++) out.push(this.value(__valueAt(all, i), level + 1));
        //%M   if (n > 100/*items*/) out.push(this.rest(n - 100/*items*/));
        //%M   for (const k of more) out.push(this.key(k) + ": " + this.value(__fieldOf(x, k) ?? __property(x, k), level + 1));
        //%M   this.indent -= 2;
        //%M   return this.joined(out, out.length, sized, "[", "]", level);
        //%M }
        if (n === 0) return name === "" ? "[]" : sized + " []";
        if (level > this.most) return "[" + name + "]";
        this.indent += 2;
        for (let i = 0; i < n && i < 100/*items*/; i++) out.push(this.value(__valueAt(all, i), level + 1));
        if (n > 100/*items*/) out.push(this.rest(n - 100/*items*/));
        this.indent -= 2;
        return this.joined(out.length > 6 ? this.grouped(out, n > 100/*items*/, true) : out, out.length, sized, "[", "]", level);
      }
      if (level > this.most) return "[" + name + "]";
      const bytes: string[] = [];
      for (let i = 0; i < n && i < 50; i++) {
        const b = __valueAt(all, i);
        if (typeof b === "number") bytes.push((b < 16 ? "0" : "") + b.toString(16));
      }
      const left = n > 50 ? " ... " + (n - 50) + " more byte" + (n > 51 ? "s" : "") : "";
      out.push("[Uint8Contents]: <" + bytes.join(" ") + left + ">");
      out.push("[byteLength]: " + n);
      return this.joined(out, 2, name, "{", "}", level);
    }
    //%k if (kind === 7) { const own = __ownInspect(x, level); if (own !== null) return own; }
    //%r if (onX.length > 0 && __shownShort(name)) {
    //%r   // `X { 1 }` and `X {}` with what is in the table.
    //%r   __onLists.delete(x);
    //%r   const short = this.value(x, level), more = this.value(named, level);
    //%r   __onLists.set(x, named);
    //%r   return short.endsWith("{}") ? short.slice(0, -2) + more : short.slice(0, -2) + "," + more.slice(1);
    //%r }
    if (name === "WeakMap" || name === "WeakSet") return name + " { <items unknown> }";
    if (name === "__ArrayValues") return "Object [Array Iterator] {}";
    if (name === "__Letters") return "Object [String Iterator] {}";
    if (name === "Generator") return "Object [Generator] {}";
    if (name === "AsyncGenerator") return "Object [AsyncGenerator] {}";
    if (name === "DataView") {
      if (level > this.most) return "[DataView]";
      this.indent += 2;
      out.push("[byteLength]: " + __text(__fieldOf(x, "byteLength")), "[byteOffset]: " + __text(__fieldOf(x, "byteOffset")), "[buffer]: " + this.value(__fieldOf(x, "buffer"), level + 1));
      this.indent -= 2;
      return this.joined(out, 3, name, "{", "}", level);
    }
    //%5 // `C [Promise] { 7, tag: "c" }`
    //%5 if (kind === 7 && __typeName(x).startsWith("Promise$b")) {
    //%5   if (level > this.most) return "[" + name + "]";
    //%5   const state = __valueAt(x, 0);
    //%5   this.seen.push(x);
    //%5   this.indent += 2;
    //%5   let at = 7;
    //%5   //%4 at = 10;
    //%5   out.push(state === 0 ? "<pending>" : state === 1 ? this.value(__valueAt(x, at), level + 1) : "<rejected> " + this.value(__valueAt(x, 1), level + 1));
    //%5   const grown = __moreOf(x);
    //%5   if (grown !== undefined) for (const k of grown.__keys()) out.push(this.key(k) + ": " + this.value(grown.__get(k), level + 1));
    //%5   this.indent -= 2;
    //%5   this.seen.pop();
    //%5   return this.joined(out, out.length, name === "Promise" ? name : name + " [Promise]", "{", "}", level);
    //%5 }
    if (name === "Promise") {
      const state = __valueAt(x, 0);
      if (state === 0) return "Promise { <pending> }";
      this.seen.push(x);
      this.indent += 2;
      // `value`, after the fields of `__Awaited`.
      let at = 7;
      //%4 at = 10;
      const s = state === 1 ? this.value(__valueAt(x, at), level + 1) : "<rejected> " + this.value(__valueAt(x, 1), level + 1);
      this.indent -= 2;
      this.seen.pop();
      return this.joined([s], 1, "Promise", "{", "}", level);
    }
    let pairs: [string, unknown][] = [];
    let table: unknown = null, items: unknown = null, hashes: unknown = null;
    const collection = kind === 7 ? __collection(x) : "";
    if (kind === 6) {
      //%r if (onX.length === 0)
      if (size === 0) return "[]";
      open = "[";
      close = "]";
      isArray = true;
    } else if (collection !== "") {
      table = __valueAt(x, 0);
      const count = __valueAt(table, 4);
      open = (name === "" ? collection : name) + "(" + __text(count) + ")" + (name === collection || name === "" ? "" : " [" + collection + "]") + " {";
      hashes = __valueAt(table, 1);
      if (collection === "Map") items = __valueAt(x, 1);
    } else if (name === "__Record") {
      //%p const special = __isRecord(x) && (x as Record<string, unknown>).__special, of = x as Record<string, unknown>;
      //%p if (special) for (const k of of.__keys()) { const d = of.__defined(k); pairs.push([k, d !== null && d.__accessor() ? d : of.__get(k)]); }
      //%p if (!special)
      pairs = __pairs(x);
      //%b if (__valueAt(x, 3) === true) open = "[Object: null prototype] {";
      //%z if (__underName(x) !== "") open = __underName(x) + " {";
    } else if (this.isError(x)) {
      base = "[" + this.errorText(x) + "]";
    } else if (name !== "") open = __ownTitle(name) + " {";
    //%2 if (kind === 7 && __slotAt(x, 0) === "%call") base = this.value(__valueAt(x, 0), level);
    //%3 const symbols: [string, unknown][] = kind === 7 && collection === "" && base === "" ? __symbolSlots(x) : [];
    //%t let tag = kind === 7 && base === "" ? __tagOf(x) : "";
    //%t //%3 if (symbols.some((p) => p[0] === "@@:Symbol.toStringTag")) tag = "";
    //%t //%z if (tag !== "" && name === "__Record" && __underName(x) !== "") open = __underName(x) + (tag === __underName(x) ? " {" : " [" + tag + "] {"); else
    //%t if (tag !== "" && tag !== __ownTitle(name)) open = __objectName(name) + " [" + tag + "] {";
    //%r if (kind === 7) for (const k of onX) if (!__isSymbolKey(k)) pairs.push([k, __onList(x, k)]);
    const fields: number[] = [];
    //%3 const got: string[] = [], hows: string[] = [];
    if (kind === 7 && name !== "__Record" && name !== "Map" && name !== "Set")
      for (let i = 0; i < size; i++) {
        const key = __keyAt(x, i);
        //%3 if (__isSymbolKey(key)) { got.push(key); hows.push(__accessorAt(x, i) === 1 ? "[Getter]" : __accessorAt(x, i) === 3 ? "[Setter]" : "[Getter/Setter]"); continue; }
        if (key !== "" && !(base !== "" && (key === "name" || key === "message"))) fields.push(i);
      }
    //%g const table_ = __moreOf(x); let grown: [string, unknown][] = []; if (table_ !== undefined) grown = __pairs(table_);
    //%g for (let i = 0; i < grown.length; i++) if (__isIndex(grown[i][0])) pairs.push(grown[i]); else fields.push(-1 - i);
    //%3 if (symbols.length === 0)
    if (kind === 7 && fields.length + pairs.length === 0 && (table === null || __valueAt(table, 4) === 0)) return base !== "" ? base : open + "}";
    //%z if (level > this.most && name === "__Record" && __underName(x) !== "") return "[" + __underName(x) + "]";
    if (level > this.most) return isArray ? "[Array]" : "[" + __objectName(name) + "]";
    this.seen.push(x);
    this.depth = level;
    this.indent += 2;
    if (isArray) {
      let holes = 0, shown = 0;
      for (let i = 0; i < size && out.length < 100/*items*/; i++) {
        const v = __valueAt(x, i);
        if (__isHole(v)) {
          holes++;
          if (i + 1 < size && __isHole(__valueAt(x, i + 1))) continue;
          out.push("<" + holes + " empty item" + (holes > 1 ? "s>" : ">"));
          shown += holes;
          holes = 0;
          numbers = false;
          continue;
        }
        shown++;
        if (typeof v !== "number") numbers = false;
        out.push(this.value(v, level + 1));
      }
      if (size > shown) { more = true; out.push(this.rest(size - shown)); }
      //%r for (const k of onX) { numbers = false; out.push((__isIndex(k.slice(1)) && k.startsWith("-") ? "'" + k + "'" : this.key(k)) + ": " + this.value(__onList(x, k), level + 1)); }
    } else if (table !== null) {
      const keys = __valueAt(table, 0), n = __size(keys);
      let left = 0;
      for (let i = 0; i < n; i++) {
        const hash = __valueAt(hashes, i);
        if (typeof hash === "number" && hash < 0) continue;
        if (out.length === 100/*items*/) { left++; continue; }
        const k = this.value(__valueAt(keys, i), level + 1);
        out.push(items === null ? k : k + " => " + this.value(__valueAt(items, i), level + 1));
      }
      if (left > 0) out.push(this.rest(left));
    }
    if (kind === 7) {
      for (const p of pairs) out.push(this.key(p[0]) + ": " + this.value(p[1], level + 1));
      for (const i of fields) {
        //%g if (i < 0) { out.push(this.key(grown[-1 - i][0]) + ": " + this.value(grown[-1 - i][1], level + 1)); continue; }
        const how = __accessorAt(x, i);
        out.push(this.key(__keyAt(x, i)) + ": " + (how === 0 ? this.value(__valueAt(x, i), level + 1) : how === 1 ? "[Getter]" : how === 3 ? "[Setter]" : "[Getter/Setter]"));
      }
      //%3 for (const p of symbols) out.push(__symbolText(p[0]) + ": " + (got.includes(p[0]) ? hows[got.indexOf(p[0])] : this.value(p[1], level + 1)));
    }
    //%O if (this.sorted && !isArray) out.sort();
    this.indent -= 2;
    this.seen.pop();
    const at = this.circular.indexOf(x);
    if (at >= 0) {
      const ref = "<ref *" + (at + 1) + ">";
      if (base === "") open = ref + " " + open; else base = ref + " " + base;
    }
    return this.joined(isArray && out.length > 6 ? this.grouped(out, more, numbers) : out, out.length, base, open, close, level);
  }

  //%u url(x: unknown, level: number): string {
  //%u   const name = x instanceof URL ? "URL" : "URLSearchParams", out: string[] = [];
  //%u   if (level > this.most) return x instanceof URL ? "URL {}" : "[Object]";
  //%u   this.depth = level;
  //%u   this.indent += 2;
  //%u   if (x instanceof URL) for (const p of __showUrl(x)) out.push(p[0] + ": " + this.value(p[1], level + 1));
  //%u   if (x instanceof URLSearchParams) for (const p of x) out.push(this.quoted(p[0]) + " => " + this.quoted(p[1]));
  //%u   this.indent -= 2;
  //%u   return out.length === 0 ? name + " {}" : this.joined(out, out.length, "", name + " {", "}", level);
  //%u }
  rest(n: number): string { return "... " + n + " more item" + (n > 1 ? "s" : ""); }

  isError(x: unknown): boolean { return x instanceof Error; }

  errorText(x: unknown): string { return x instanceof Error ? x.toString() : ""; }

  // On one line if it is short and not too deep.
  joined(out: string[], entries: number, base: string, open: string, close: string, level: number): string {
    const before = (base === "" ? "" : base + " ") + open;
    //%O if (this.tight) return before + " " + out.join(", ") + " " + close;
    if (this.depth - level < 3 && entries === out.length) {
      let total = out.length + (out.length + this.indent + open.length + base.length + 10);
      let fits = total + out.length <= this.width;
      for (const s of out) { total += s.length; if (s.includes("\n")) fits = false; }
      if (fits && total <= this.width && !base.includes("\n")) return before + " " + out.join(", ") + " " + close;
    }
    const line = "\n" + " ".repeat(this.indent);
    return before + line + "  " + out.join("," + line + "  ") + line + close;
  }

  // Many short elements in columns.
  grouped(out: string[], more: boolean, numbers: boolean): string[] {
    //%O if (this.tight) return out;
    const n = more ? out.length - 1 : out.length;
    let total = 0, longest = 0;
    const sizes: number[] = [];
    for (let i = 0; i < n; i++) { const w = __width(out[i]); sizes.push(w); total += w + 2; longest = Math.max(longest, w); }
    const most = longest + 2;
    if (!(most * 3 + this.indent < 80 && (total / most > 5 || longest <= 6))) return out;
    const width = Math.max(most - 3 - Math.sqrt(most - total / out.length), 1);
    const columns = Math.min(Math.round(Math.sqrt(2.5 * width * n) / width), Math.floor((80 - this.indent) / most), 12, 15);
    if (columns <= 1) return out;
    const widths: number[] = [], rows: string[] = [];
    for (let i = 0; i < columns; i++) {
      let w = 0;
      for (let j = i; j < n; j += columns) w = Math.max(w, sizes[j]);
      widths.push(w + 2);
    }
    for (let i = 0; i < n; i += columns) {
      const last = Math.min(i + columns, n) - 1;
      let row = "";
      for (let j = i; j < last; j++) {
        const to = widths[j - i] + out[j].length - sizes[j];
        row += numbers ? (out[j] + ", ").padStart(to) : (out[j] + ", ").padEnd(to);
      }
      rows.push(row + (numbers ? out[last].padStart(widths[last - i] - 2) : out[last]));
    }
    if (more) rows.push(out[n]);
    return rows;
  }

  key(s: string): string {
    //%3 if (__isSymbolKey(s)) return __symbolText(s);
    for (let i = 0; i < s.length; i++) {
      const c = s.charCodeAt(i);
      if (!(c === 95 || (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (i > 0 && c >= 48 && c <= 57))) return this.escaped(s, __quoteOf(s));
    }
    return s === "" ? "''" : s;
  }

  quoted(s: string): string {
    if (s.length <= 16 || s.length <= 80 - this.indent - 4 || !s.includes("\n")) return this.escaped(s, __quoteOf(s));
    // A long one goes on a line for each of its own.
    const lines: string[] = [];
    let from = 0;
    while (from < s.length) {
      const at = s.indexOf("\n", from), to = at < 0 ? s.length : at + 1;
      const line = s.slice(from, to);
      lines.push(this.escaped(line, __quoteOf(line)));
      from = to;
    }
    return lines.join(" +\n" + " ".repeat(this.indent + 2));
  }

  escaped(s: string, quote: string): string {
    let out = "", from = 0;
    for (let i = 0; i < s.length; i++) {
      const c = s.charCodeAt(i);
      let to = "";
      if (c === 92) to = "\\\\";
      else if (c === quote.charCodeAt(0)) to = "\\" + quote;
      else if (c === 10) to = "\\n";
      else if (c === 9) to = "\\t";
      else if (c === 13) to = "\\r";
      else if (c === 8) to = "\\b";
      else if (c === 12) to = "\\f";
      else if (c < 32 || (c >= 127 && c < 160)) to = "\\x" + c.toString(16).toUpperCase().padStart(2, "0");
      else if (c >= 0xD800 && c < 0xE000) {
        if (c < 0xDC00 && i + 1 < s.length && s.charCodeAt(i + 1) >= 0xDC00 && s.charCodeAt(i + 1) < 0xE000) { i++; continue; }
        to = "\\u" + c.toString(16);
      } else continue;
      out += s.slice(from, i) + to;
      from = i + 1;
    }
    return quote + out + s.slice(from) + quote;
  }
}

function __quoteOf(s: string): string {
  return !s.includes("'") ? "'" : !s.includes('"') ? '"' : !s.includes("`") && !s.includes("${") ? "`" : "'";
}

// The columns `s` takes on a terminal: two for each wide character.
function __width(s: string): number {
  let w = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x300) { w++; continue; }
    if (c >= 0xDC00 && c < 0xE000) continue;
    if (c < 0x370 || (c >= 0x200B && c <= 0x200F) || (c >= 0x20D0 && c <= 0x20FF) || (c >= 0xFE00 && c <= 0xFE0F)) continue;
    const wide = (c >= 0x1100 && c <= 0x115F) || (c >= 0x2E80 && c <= 0x3247 && c !== 0x303F) || (c >= 0x3250 && c <= 0x4DBF) || (c >= 0x4E00 && c <= 0xA4C6)
      || (c >= 0xAC00 && c <= 0xD7A3) || (c >= 0xD800 && c < 0xDC00) || (c >= 0xF900 && c <= 0xFAFF) || (c >= 0xFE30 && c <= 0xFE6B) || (c >= 0xFF01 && c <= 0xFF60) || (c >= 0xFFE0 && c <= 0xFFE6);
    w += wide ? 2 : 1;
  }
  return w;
}

function __inspect(x: unknown): string { return new __Inspector().value(x, 0); }

function __numberOf(x: unknown): number {
  if (typeof x === "number") return x;
  if (typeof x === "string") return __toNumber(x);
  if (typeof x === "boolean") return x ? 1 : 0;
  const kind = __kind(x);
  return kind === 0 ? 0 : kind === 1 ? NaN : __typeName(x) === "__Symbol" ? __valueToNumber(x) : __toNumber(__text(x));
}

// `%j`. `modules.rs` adds the rest if the program has one.
function __formatJson(x: unknown): string {
  return "";
}

// The line that `console.log` writes for `args`, with `%d` and the like.
function __format(...args: unknown[]): string {
  let s = "", a = 0, last = 0;
  const first = args.length > 0 ? args[0] : "";
  if (typeof first === "string" && args.length > 1) {
    for (let i = 0; i < first.length - 1; i++) {
      if (first.charCodeAt(i) !== 37) continue;
      i++;
      const c = first.charAt(i);
      if (c === "%") { s += first.slice(last, i); last = i + 1; continue; }
      if (a + 1 === args.length || !"sdifjoOc".includes(c)) continue;
      a++;
      const x = args[a];
      let to = "";
      if (c === "s") to = typeof x === "number" ? __inspect(x) : __kind(x) < 5 || __ownText(x) !== null ? __text(x) : new __Inspector().value(x, 2);
      else if (c === "d") to = __inspect(__kind(x) > 5 ? NaN : __numberOf(x));
      else if (c === "i") to = __inspect(__parseInt(__text(x)));
      else if (c === "f") to = __inspect(__parseFloat(__text(x)));
      else if (c === "j") to = __formatJson(x);
      else if (c !== "c") to = __inspect(x);
      s += first.slice(last, i - 1) + to;
      last = i + 1;
    }
    if (last > 0) { a++; s += first.slice(last); }
  }
  for (let i = a; i < args.length; i++) s += (i > 0 ? " " : "") + __show(args[i]);
  return s;
}

class __Console {
  indent: string = "";
  timers: Map<string, number> = new Map<string, number>();
  counts: Map<string, number> = new Map<string, number>();
}

const __console: __Console = new __Console();

// A line of `console.log` inside of the groups that are open.
function __grouped(s: string): string {
  const by = __console.indent;
  return by === "" ? s : by + s.split("\n").join("\n" + by);
}

function __console_group(...label: unknown[]): void {
  if (label.length > 0) console.log(...label);
  __console.indent += "  ";
}

function __console_groupEnd(): void { __console.indent = __console.indent.slice(2); }

function __console_time(label: string = "default"): void {
  if (__console.timers.has(label)) console.warn("Warning: Label '" + label + "' already exists for console.time()");
  else __console.timers.set(label, performance.now());
}

function __console_timeLog(label: string = "default", ...more: unknown[]): void {
  const from = __console.timers.get(label);
  if (from === undefined) { console.warn("Warning: No such label '" + label + "' for console.timeLog()"); return; }
  const ms = performance.now() - from;
  console.log(label + ": " + (ms >= 1000 ? (ms / 1000).toFixed(3) + "s" : Number(ms.toFixed(3)) + "ms"), ...more);
}

function __console_timeEnd(label: string = "default"): void {
  if (!__console.timers.has(label)) { console.warn("Warning: No such label '" + label + "' for console.timeEnd()"); return; }
  __console_timeLog(label);
  __console.timers.delete(label);
}

function __console_count(label: string = "default"): void {
  const n = (__console.counts.get(label) ?? 0) + 1;
  __console.counts.set(label, n);
  console.log(label + ": " + n);
}

function __console_countReset(label: string = "default"): void {
  if (!__console.counts.delete(label)) console.warn("Warning: Count for '" + label + "' does not exist");
}

function __console_assert(ok: unknown, ...what: unknown[]): void {
  if (ok) return;
  if (what.length === 0) console.warn("Assertion failed");
  else console.warn("Assertion failed: " + __text(what[0]), ...what.slice(1));
}

function __console_trace(...what: unknown[]): void {
  if (what.length === 0) console.error("Trace");
  else console.error("Trace: " + __text(what[0]), ...what.slice(1));
}

function __console_dir(x: unknown, options: { depth?: number | null } = {}): void {
  const depth = options.depth;
  console.log(new __Inspector().value(x, depth === null || depth === Infinity ? -1e9 : depth === undefined ? 0 : 2 - depth));
}

function __console_table(rows: unknown, only?: string[]): void {
  if (__kind(rows) < 6) { console.log(rows); return; }
  const keys = (x: unknown): string[] => {
    if (__kind(x) !== 6) return __keysOf(x);
    const all: string[] = [];
    for (let i = 0; i < __size(x); i++) all.push("" + i);
    return all;
  };
  const show = (x: unknown): string => new __Inspector().value(x, __kind(x) === 7 && __keysOf(x).length > 2 ? 3 : 2);
  const names = keys(rows), columns: string[] = only ?? [], cells: Map<string, string>[] = [], values: string[] = [];
  let single = false;
  for (const name of names) {
    const row = __property(rows, name), cell = new Map<string, string>();
    let value = "";
    if (__kind(row) > 5) {
      for (const k of keys(row)) {
        if (only === undefined && !columns.includes(k)) columns.push(k);
        cell.set(k, show(__property(row, k)));
      }
    } else {
      value = show(row);
      single = true;
    }
    cells.push(cell);
    values.push(value);
  }
  const heads = ["(index)", ...columns], table: string[][] = [names];
  for (const k of columns) table.push(cells.map((c) => c.get(k) ?? ""));
  if (single) { heads.push("Values"); table.push(values); }
  const widths = heads.map((h, i) => { let w = h.length; for (const s of table[i]) w = Math.max(w, s.length); return w + 2; });
  const line = (l: string, m: string, r: string): string => l + widths.map((w) => "─".repeat(w)).join(m) + r;
  const row = (of: string[]): string => "│" + of.map((s, i) => " " + s.padEnd(widths[i] - 1)).join("│") + "│";
  const out = [line("┌", "┬", "┐"), row(heads), line("├", "┼", "┤")];
  for (let i = 0; i < names.length; i++) out.push(row(table.map((c) => c[i])));
  out.push(line("└", "┴", "┘"));
  console.log(out.join("\n"));
}

// What the function of a tagged template takes first.
type TemplateStringsArray = string[];
type PropertyKey = string | number;
interface ErrorOptions { cause?: unknown }
interface Disposable { [Symbol.dispose](): void }
interface AsyncDisposable { [Symbol.asyncDispose](): Promise<void> }

// --- The own properties of an object, for typed code.
// `Reflect.ownKeys(x)`: symbols come last.
function __ownKeys(x: any): any {
  const out: any[] = [];
  for (const k of __ownNames(x)) if (k.charCodeAt(0) !== 64 || k !== "@iterator" && k !== "@asyncIterator" && !k.startsWith("@@:")) out.push(k);
  //%3 for (const s of __symbolsOf(x)) out.push(s);
  return out;
}
// What an error has that `Object.keys` does not show.
function __errorKeys(e: Error): string[] {
  const out = ["stack"];
  if (e.message !== "") out.push("message");
  if (e.cause !== undefined) out.push("cause");
  return out;
}
//%p function __typeNamed(of: any): string { return typeof of === "string" ? of.slice(3) : __isNative(of) ? __functionName(of) : ""; }
function __ownNames(x: any): string[] { return __Object_getOwnPropertyNames(x); }
function __Object_getOwnPropertyNames(x: unknown): string[] {
  //%p if (x instanceof __Proxy && x.__made) return __Object_getOwnPropertyNames(x.__t);
  //%p if (__isRecord(x)) return (x as Record<string, unknown>).__every();
  //%p if (x instanceof __Prototype && __typeNamed(x.__of).endsWith("Error")) return __typeNamed(x.__of) === "Error" ? ["constructor", "name", "message", "toString"] : ["constructor", "name", "message"];
  //%5 if (x instanceof __Prototype && !x.__plain && __namesInPrototype(__typeNamed(x.__of)) !== "") return ["constructor"].concat(__namesInPrototype(__typeNamed(x.__of)).trim().split(" "));
  const out = __namesOf(x);
  if (x instanceof Error) { const own = __errorKeys(x); return own.concat(out.filter(k => !own.includes(k))); }
  if (__kind(x) === 6) out.push("length");
  //%W if (x instanceof __WrappedText) out.splice((x.__v as string).length, 0, "length");
  return out;
}
interface PropertyDescriptor { value?: any; writable?: boolean; get?: () => any; set?: (v: any) => void; enumerable?: boolean; configurable?: boolean }
type TypedPropertyDescriptor<T> = PropertyDescriptor;
type PropertyDescriptorMap = Record<string, PropertyDescriptor>;
function __Object_getOwnPropertyDescriptor(x: unknown, k: unknown): PropertyDescriptor | undefined {
  const name = "" + k;
  if (x instanceof Error && name === "stack") return { get: () => x.stack, set: (v: any) => { (x as any).stack = v; }, enumerable: false, configurable: true };
  if (x instanceof Error && __errorKeys(x).includes(name)) return { value: (x as any)[name], writable: true, enumerable: false, configurable: true };
  if (!__namesOf(x).includes(name)) return undefined;
  const o = x as any;
  if (__kind(x) === 7) for (let i = 0; i < __size(x); i++) {
    const how = __keyAt(x, i) === name ? __accessorAt(x, i) : 0;
    if (how > 0) return { get: how === 3 ? undefined : () => o[name], set: how >= 2 ? (v: any) => { o[name] = v; } : undefined, enumerable: true, configurable: true };
  }
  return { value: o[name], writable: !Object.isFrozen(x), enumerable: true, configurable: !Object.isSealed(x) };
}
function __Object_getOwnPropertyDescriptors(x: unknown): Record<string, PropertyDescriptor> {
  const out: Record<string, PropertyDescriptor> = {};
  for (const k of __namesOf(x)) { const d = __Object_getOwnPropertyDescriptor(x, k); if (d !== undefined) out[k] = d; }
  return out;
}

// --- Newer functions of the language, and stacks for `using`.
function __map_getOrInsert<K, V>(m: Map<K, V>, key: K, value: V): V {
  if (m.has(key)) return m.get(key)!;
  m.set(key, value);
  return value;
}
function __map_getOrInsertComputed<K, V>(m: Map<K, V>, key: K, f: (key: K) => V): V {
  if (m.has(key)) return m.get(key)!;
  const value = f(key);
  m.set(key, value);
  return value;
}

function __Error_isError(x: unknown): boolean { return x instanceof Error; }

function __hex2(n: number): string { return (n < 16 ? "0" : "") + n.toString(16); }
function __RegExp_escape(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i), x = s.charAt(i);
    const digit = c >= 48 && c <= 57, letter = (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
    if (i === 0 && (digit || letter)) out += "\\x" + __hex2(c);
    else if ("^$\\.*+?()[]{}|/".includes(x)) out += "\\" + x;
    else if (c >= 9 && c <= 13) out += "\\" + "tnvfr".charAt(c - 9);
    else if (",-=<>#&!%:;@~'`\" \u00a0".includes(x)) out += "\\x" + __hex2(c);
    else if (c === 0xfeff || c === 0x1680 || (c >= 0x2000 && c <= 0x200a) || c === 0x2028 || c === 0x2029 || c === 0x202f || c === 0x205f || c === 0x3000) out += "\\u" + c.toString(16).padStart(4, "0");
    else if (c >= 0xd800 && c <= 0xdfff) {
      const next = c < 0xdc00 && i + 1 < s.length ? s.charCodeAt(i + 1) : 0;
      if (next >= 0xdc00 && next <= 0xdfff) out += x + s.charAt(++i);
      else out += "\\u" + c.toString(16);
    } else out += x;
  }
  return out;
}

// The bytes of an `Uint8Array` as text.
function __u8_toHex(b: Uint8Array): string {
  let out = "";
  for (let i = 0; i < b.length; i++) out += __hex2(b[i]);
  return out;
}
function __Uint8Array_fromHex(s: string): Uint8Array {
  if (s.length % 2 !== 0) throw new SyntaxError("Input string must contain hex characters in even length");
  const out = new Uint8Array(s.length / 2);
  for (let i = 0; i < out.length; i++) {
    const hi = __hexValue(s.charCodeAt(i * 2)), lo = __hexValue(s.charCodeAt(i * 2 + 1));
    if (hi < 0 || lo < 0) throw new SyntaxError("Input string must contain hex characters in even length");
    out[i] = hi * 16 + lo;
  }
  return out;
}
function __hexValue(c: number): number {
  return c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : -1;
}
interface __Base64Options { alphabet?: string; omitPadding?: boolean; lastChunkHandling?: string }
function __u8_toBase64(b: Uint8Array, options?: __Base64Options): string {
  const url = options?.alphabet === "base64url", bare = options?.omitPadding === true;
  const digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789" + (url ? "-_" : "+/");
  let out = "";
  for (let i = 0; i < b.length; i += 3) {
    const left = b.length - i, n = (b[i] << 16) | (left > 1 ? b[i + 1] << 8 : 0) | (left > 2 ? b[i + 2] : 0);
    out += digits.charAt(n >> 18) + digits.charAt((n >> 12) & 63);
    if (left > 1) out += digits.charAt((n >> 6) & 63); else if (!bare) out += "=";
    if (left > 2) out += digits.charAt(n & 63); else if (!bare) out += "=";
  }
  return out;
}
function __Uint8Array_fromBase64(s: string, options?: __Base64Options): Uint8Array {
  const url = options?.alphabet === "base64url", all: number[] = [];
  let bits = 0, have = 0, digits = 0, ends = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c === 32 || c === 9 || c === 10 || c === 12 || c === 13) continue;
    if (c === 61) { ends++; continue; }
    const v = c >= 65 && c <= 90 ? c - 65 : c >= 97 && c <= 122 ? c - 71 : c >= 48 && c <= 57 ? c + 4 : c === (url ? 45 : 43) ? 62 : c === (url ? 95 : 47) ? 63 : -1;
    if (v < 0 || ends > 0) throw new SyntaxError("Found a character that cannot be part of a valid base64 string.");
    digits++;
    bits = ((bits << 6) | v) & 0xffff;
    have += 6;
    if (have >= 8) { have -= 8; all.push((bits >> have) & 255); }
  }
  if (ends > 0 && (ends > 2 || (digits + ends) % 4 !== 0)) throw new SyntaxError("Found a character that cannot be part of a valid base64 string.");
  if (digits % 4 === 1) throw new SyntaxError("The base64 input terminates with a single character, excluding padding (=).");
  if (options?.lastChunkHandling === "strict") {
    if ((digits + ends) % 4 !== 0) throw new SyntaxError("The base64 input terminates without enough padding.");
    if ((bits & ((1 << have) - 1)) !== 0) throw new SyntaxError("The base64 input terminates with non-zero padding bits.");
  }
  return new Uint8Array(all);
}

// `DisposableStack`: what is disposed of last to first.
class DisposableStack {
  disposed: boolean = false;
  __all: (() => void)[] = [];
  __open(): void { if (this.disposed) throw new ReferenceError("Cannot add values to a disposed stack!"); }
  use<T extends Disposable | null | undefined>(x: T): T {
    this.__open();
    if (x) { const it = x as Disposable; this.__all.push(() => { it[Symbol.dispose](); }); }
    return x;
  }
  adopt<T>(x: T, f: (x: T) => void): T {
    this.__open();
    this.__all.push(() => { f(x); });
    return x;
  }
  defer(f: () => void): void {
    this.__open();
    this.__all.push(f);
  }
  move(): DisposableStack {
    this.__open();
    const to = new DisposableStack();
    to.__all = this.__all;
    this.__all = [];
    this.disposed = true;
    return to;
  }
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    const all = this.__all;
    this.__all = [];
    let failed = false, error: unknown = undefined;
    while (all.length > 0) {
      const f = all.pop()!;
      try { f(); } catch (e) { if (!failed) { failed = true; error = e; } }
    }
    if (failed) throw error;
  }
  [Symbol.dispose](): void { this.dispose(); }
}
class AsyncDisposableStack {
  disposed: boolean = false;
  __all: (() => unknown)[] = [];
  __open(): void { if (this.disposed) throw new ReferenceError("Cannot add values to a disposed stack!"); }
  use<T extends AsyncDisposable | null | undefined>(x: T): T {
    this.__open();
    if (x) { const it = x as AsyncDisposable; this.__all.push(() => it[Symbol.asyncDispose]()); }
    return x;
  }
  adopt<T>(x: T, f: (x: T) => unknown): T {
    this.__open();
    this.__all.push(() => f(x));
    return x;
  }
  defer(f: () => unknown): void {
    this.__open();
    this.__all.push(f);
  }
  async disposeAsync(): Promise<void> {
    if (this.disposed) return;
    this.disposed = true;
    const all = this.__all;
    this.__all = [];
    let failed = false, error: unknown = undefined;
    while (all.length > 0) {
      const f = all.pop()!;
      try { await f(); } catch (e) { if (!failed) { failed = true; error = e; } }
    }
    if (failed) throw error;
  }
  [Symbol.asyncDispose](): Promise<void> { return this.disposeAsync(); }
}

// --- `performance`, besides `now`.
class PerformanceEntry {
  name: string;
  entryType: string;
  startTime: number;
  duration: number;
  detail: unknown;
  constructor(name: string, entryType: string, startTime: number, duration: number, detail: unknown) {
    this.name = name;
    this.entryType = entryType;
    this.startTime = startTime;
    this.duration = duration;
    this.detail = detail;
  }
}
interface __MeasureOptions { start?: number | string; end?: number | string; duration?: number; detail?: unknown }
class __Performance {
  timeOrigin: number = Date.now() - performance.now();
  __all: PerformanceEntry[] = [];
  now(): number { return performance.now(); }
  __add(e: PerformanceEntry): PerformanceEntry {
    let i = this.__all.length;
    while (i > 0 && this.__all[i - 1].startTime > e.startTime) i--;
    this.__all.splice(i, 0, e);
    return e;
  }
  __at(x: number | string): number {
    if (typeof x === "number") return x;
    for (let i = this.__all.length - 1; i >= 0; i--) { const e = this.__all[i]; if (e.name === x && e.entryType === "mark") return e.startTime; }
    throw new SyntaxError("The \"" + x + "\" performance mark has not been set");
  }
  mark(name: string, options?: { startTime?: number; detail?: unknown }): PerformanceEntry {
    return this.__add(new PerformanceEntry(name, "mark", options?.startTime ?? performance.now(), 0, options?.detail ?? null));
  }
  measure(name: string, from?: string | __MeasureOptions, to?: string): PerformanceEntry {
    let start = 0, end = 0, detail: unknown = null;
    if (from === undefined || typeof from === "string") {
      end = to === undefined ? performance.now() : this.__at(to);
      if (from !== undefined) start = this.__at(from);
    } else {
      detail = from.detail ?? null;
      const { start: a, end: b, duration: d } = from;
      end = b !== undefined ? this.__at(b) : a !== undefined && d !== undefined ? this.__at(a) + d : performance.now();
      start = a !== undefined ? this.__at(a) : d !== undefined ? end - d : 0;
    }
    return this.__add(new PerformanceEntry(name, "measure", start, end - start, detail));
  }
  getEntries(): PerformanceEntry[] { return [...this.__all]; }
  getEntriesByName(name: string, type?: string): PerformanceEntry[] { return this.__all.filter((e) => e.name === name && (type === undefined || e.entryType === type)); }
  getEntriesByType(type: string): PerformanceEntry[] { return this.__all.filter((e) => e.entryType === type); }
  clearMarks(name?: string): void { this.__all = this.__all.filter((e) => e.entryType !== "mark" || (name !== undefined && e.name !== name)); }
  clearMeasures(name?: string): void { this.__all = this.__all.filter((e) => e.entryType !== "measure" || (name !== undefined && e.name !== name)); }
}
const __performance = new __Performance();

// --- Records: `Record<string, V>` and `{ [k: string]: V }`.

class __Record<V> {
  // A record of up to 8 keys is two arrays; a larger one is a `Map`.
  // `__pairs` reads these three fields by their numbers, and `console.log`
  // the next one.
  __shape: __Shape = __rootShape;
  __items: V[] = [];
  __map: Map<string, V> | null = null;
  // Without a prototype, for `console.log`.
  //%b __bare: boolean = false;
  // Whether there are properties of `Object.defineProperty` (`reflect.ts`).
  //%p __special: boolean = false;
  // Stands for the prototype of a class, which cannot get anything new.
  //%p __closed: boolean = false;
  // How much `Object.freeze` and the like fixed it.
  //%G __level: number = 0;
  // Where to look for what is not here: methods with computed names.
  //%w __behind: __Record<V> | null = null;
  // The same for what stands for the prototype, with the names that the class
  // has.
  //%w __late: __Record<V> | null = null;
  //%w __taken: string[] | null = null;
  // The prototype that `Object.setPrototypeOf` gave it.
  //%z __under: unknown = undefined;
  // `__protosAt` when it was seen that no class of the language is above it.
  //%5 __plainAt: number = 0;
  // Whether cells have what was found in it or above it (`__nearFound`).
  //%5 __isUnder: boolean = false;
  // The prototype of the instance that has this table.
  //%5 __above: unknown = undefined;
  // What the constructor of the class that has this table takes first.
  //%Q __env: unknown[] | null = null;
  // The class that it extends, if that has static members of its own.
  //%Q __up: unknown = undefined;
  //%p __raw(key: string): unknown { const map = this.__map; if (map !== null) return map.get(key); const i = this.__at(key); return i < 0 ? undefined : this.__items[i]; }
  //%p __defined(key: string): __Defined | null {
  //%p //%w if (this.__late !== null && this.__late.__has(key)) return this.__late.__defined(key);
  //%p if (!this.__special) return null; const d = this.__raw(key); return d instanceof __Defined ? d : null; }
  // The instance whose table this is.
  //%6 __self: unknown = undefined;
  //%w //%6 __readBehind(key: string, of: unknown): unknown { let at: any = this; while (at !== null) { if (at.__has(key)) return at.__read(key, of); at = at.__behind; } return undefined; }
  //%p __read(key: string, of: unknown): unknown {
  //%p //%6 if (this.__self !== undefined && of === this) of = this.__self;
  //%p //%w if (this.__late !== null && this.__late.__has(key)) return this.__late.__get(key);
  //%p //%z if (this.__under !== undefined && !this.__has(key)) return __readFor(this.__under, key, of);
  //%p   const v = this.__raw(key); return !(v instanceof __Defined) ? v : !v.__accessor() ? v.__v : v.__get === undefined ? undefined : __callThis(v.__get, of, []);
  //%p }
  //%p __setter(key: string, of: unknown, v: unknown): boolean {
  //%p //%6 if (this.__self !== undefined && of === this) of = this.__self;
  //%p   const d = this.__defined(key); if (d === null || !d.__accessor()) return false; if (d.__set === undefined) throw new TypeError("Cannot set property " + key + " of #<Object> which has only a getter"); __callThis(d.__set, of, [v]); return true; }
  //%p __define(key: string, d: __Defined): void {
  //%p //%w const late = this.__late, taken = this.__taken;
  //%p //%w //%6 if (late !== null && taken !== null && d.__accessor() && !taken.includes(key)) { late.__define(key, d); return; }
  //%p //%w if (late !== null && taken !== null && !d.__accessor() && !taken.includes(key)) { late.__define(key, d); return; }
  //%p   if (this.__closed) __noNew(key);
  //%p //%z const under = this.__under;
  //%p //%z this.__under = undefined;
  //%p   this.__special = false;
  //%p   this.__put(key, d as unknown as V);
  //%p   this.__special = true;
  //%p //%z this.__under = under;
  //%p }
  //%p //%w __lately(names: string[]): string[] { const late = this.__late; return late === null ? names : names.concat(late.__every()); }
  //%p __every(): string[] { const map = this.__map;
  //%p //%w if (this.__late !== null) return __ordered(this.__lately(map !== null ? [...map.keys()] : this.__shape.names.slice()));
  //%p return __ordered(map !== null ? [...map.keys()] : this.__shape.names.slice()); }
  //%p __shown(): string[] { return this.__every().filter(k => { const d = this.__defined(k); return d === null || d.__shown; }); }
  __at(key: string): number {
    const names = this.__shape.names;
    if (names.length > 8 && this.__shape.__id !== 0) return __placeOf(this.__shape, key);
    for (let i = 0; i < names.length; i++) if (names[i] === key) return i;
    return -1;
  }
  __get(key: string): V | undefined {
    //%w //%6 if (this.__behind !== null && !this.__has(key)) return this.__behind.__readBehind(key, this.__self) as V | undefined;
    //%w if (this.__behind !== null && !this.__has(key)) return this.__behind.__get(key);
    //%w if (this.__late !== null && this.__late.__has(key)) return this.__late.__get(key);
    //%z if (this.__under !== undefined && !this.__has(key)) return __readFor(this.__under, key, this) as V | undefined;
    //%p if (this.__special) return this.__read(key, this) as V | undefined;
    const map = this.__map;
    if (map !== null) return map.get(key);
    const i = this.__at(key);
    return i < 0 ? undefined : this.__items[i];
  }
  // The same for a name in the program, with its number.
  __getNear(key: string, name: number): V | undefined {
    //%5 const found: any = __nearFound(this, key, name);
    //%5 if (found !== __notNear) return found as V | undefined;
    //%w //%6 if (this.__behind !== null && !this.__has(key)) return this.__behind.__readBehind(key, this.__self) as V | undefined;
    //%w if (this.__behind !== null && !this.__has(key)) return this.__behind.__get(key);
    //%w if (this.__late !== null && this.__late.__has(key)) return this.__late.__get(key);
    //%z if (this.__under !== undefined && !this.__has(key)) return __readFor(this.__under, key, this) as V | undefined;
    //%p if (this.__special) return this.__read(key, this) as V | undefined;
    const map = this.__map, at = __near[name];
    if (map === null) {
      const i = __placeIn(this.__shape, key, name);
      return i < 0 ? undefined : this.__items[i];
    }
    const table = map.__table;
    if (at < table.used && table.hashes[at] >= 0 && table.keys[at] === key) return map.__items[at];
    const e = table.find(key, __hash(key));
    if (e < 0) return undefined;
    __near[name] = e;
    return map.__items[e];
  }
  // Stores in what is there, with the number of its name; false if there is
  // none, or if it is not a plain value.
  __putNear(key: string, name: number, value: V): boolean {
    //%p if (this.__special) return false;
    //%5 if (this.__isUnder) __epoch = (__epoch + 1) | 0;
    const map = this.__map, at = __near[name];
    if (map === null) {
      const i = __placeIn(this.__shape, key, name);
      //%5 if (i >= 0) __keepCell(this.__shape, name, i, undefined, undefined);
      if (i >= 0) { this.__items[i] = value; return true; }
      //%5 //%w if (this.__behind !== null || this.__late !== null) return false;
      //%5 if (this.__closed || this.__items.length >= 64 || !__freeAbove(this.__under, key, name)) return false;
      //%5 const before = this.__shape;
      //%5 this.__shape = __shapeNear(before, key, name);
      //%5 if (this.__items.length < 63 && !this.__isUnder && this.__shape.__id !== 0) __keepCell(before, name | 4096, -1, this.__under, this.__shape);
      //%5 this.__items.push(value);
      //%5 if (true) return true;
      return false;
    }
    const table = map.__table;
    let e = at | 0;
    if (!(at < table.used && table.hashes[at] >= 0 && table.keys[at] === key)) {
      e = table.find(key, __hash(key)) | 0;
      if (e < 0) return false;
      __near[name] = e;
    }
    map.__items[e] = value;
    return true;
  }
  __put(key: string, value: V): V {
    //%5 if (this.__isUnder) __epoch = (__epoch + 1) | 0;
    //%w const late = this.__late, taken = this.__taken;
    //%w if (late !== null && taken !== null && !taken.includes(key)) return late.__put(key, value);
    //%p if (this.__closed) __noNew(key);
    //%p const d = this.__defined(key);
    //%p if (d !== null) { if (this.__setter(key, this, value)) return value; if (!d.__free) throw new TypeError("Cannot assign to read only property '" + key + "' of object '#<Object>'"); d.__v = value; return value; }
    //%z if (this.__under !== undefined && !this.__has(key) && __inheritedSet(this.__under, key, this, value)) return value;
    const map = this.__map;
    if (map !== null) { map.set(key, value); return value; }
    const i = this.__at(key);
    if (i >= 0) { this.__items[i] = value; return value; }
    const items = this.__items;
    // A prototype with many methods stays small, and an object that got more
    // by names in the program.
    if (items.length < 8 || (items.length < 30 && __isMethod(value)) || (items.length > 8 && items.length < 64 && this.__shape.__id !== 0)) { this.__shape = __shapeWith(this.__shape, key); items.push(value); return value; }
    const names = this.__shape.names;
    const all = new Map<string, V>(), table = new __Table<string>(names.length < 9 ? 16 : names.length < 31 ? 64 : 256);
    for (let k = 0; k < names.length; k++) table.add(names[k], __hash(names[k]));
    table.add(key, __hash(key));
    items.push(value);
    all.__table = table;
    all.__items = items;
    this.__map = all;
    this.__shape = __mapShape;
    this.__items = [];
    return value;
  }
  __has(key: string): boolean {
    //%w if (this.__late !== null && this.__late.__has(key)) return true;
    const map = this.__map;
    return map !== null ? map.has(key) : this.__at(key) >= 0;
  }
  __remove(key: string): boolean {
    //%5 if (this.__isUnder) __epoch = (__epoch + 1) | 0;
    //%p if (this.__closed) __noNew(key);
    //%p const d = this.__defined(key);
    //%p if (d !== null && !d.__again) throw new TypeError("Cannot delete property '" + key + "' of #<Object>");
    const map = this.__map;
    if (map !== null) { map.delete(key); return true; }
    const i = this.__at(key), items = this.__items;
    if (i < 0) return true;
    const names = this.__shape.names.slice();
    for (let k = i + 1; k < names.length; k++) { names[k - 1] = names[k]; items[k - 1] = items[k]; }
    names.pop();
    items.pop();
    this.__shape = names.length === 0 ? __rootShape : new __Shape(names);
    return true;
  }
  __keys(): string[] {
    //%p if (this.__special) return __named(this.__shown());
    const map = this.__map;
    return __ordered(__named(map !== null ? [...map.keys()] : this.__shape.names.slice()));
  }
  // Also those of symbols.
  __all(): string[] {
    //%p if (this.__special) return this.__shown();
    const map = this.__map;
    return __ordered(map !== null ? [...map.keys()] : this.__shape.names.slice());
  }
  __values(): V[] {
    const out: V[] = [];
    for (const k of this.__keys()) out.push(this.__get(k) as V);
    return out;
  }
  __entries(): [string, V][] {
    const out: [string, V][] = [];
    for (const k of this.__keys()) out.push([k, this.__get(k) as V]);
    return out;
  }
  __copy(from: __Record<V>): void {
    for (const k of from.__all()) this.__put(k, from.__get(k) as V);
  }
  __without(...names: string[]): __Record<V> {
    const out = new __Record<V>();
    for (const k of this.__all()) if (!names.includes(k)) out.__put(k, this.__get(k) as V);
    return out;
  }
}

// A proxy of a record (`typed_proxies.rs`), and the pairs of each.
//%y const __proxyPairs: WeakMap<object, () => [string, unknown][]> = new WeakMap<object, () => [string, unknown][]>();
//%y class __ProxiedRecord<V> extends __Record<V> {
//%y   __proxied_of: Record<string, V>;
//%y   __proxied_by: ProxyHandler<Record<string, V>>;
//%y   constructor(t: Record<string, V>, h: ProxyHandler<Record<string, V>>) {
//%y     super();
//%y     this.__proxied_of = t;
//%y     this.__proxied_by = h;
//%y     __proxyPairs.set(this, () => this.__keys().map((k): [string, unknown] => [k, this.__get(k)]));
//%y   }
//%y   __get(key: string): V | undefined { const h = this.__proxied_by; return h.get && !__isSymbolKey(key) ? h.get!(this.__proxied_of, key, this) as V | undefined : this.__proxied_of.__get(key); }
//%y   __getNear(key: string, name: number): V | undefined { return this.__get(key); }
//%y   __putNear(key: string, name: number, value: V): boolean { return false; }
//%y   __put(key: string, value: V): V {
//%y     const h = this.__proxied_by;
//%y     if (!h.set || __isSymbolKey(key)) this.__proxied_of.__put(key, value); else if (!h.set!(this.__proxied_of, key, value, this)) __proxyRefused(key);
//%y     return value;
//%y   }
//%y   __has(key: string): boolean { const h = this.__proxied_by; return h.has && !__isSymbolKey(key) ? h.has!(this.__proxied_of, key) : this.__proxied_of.__has(key); }
//%y   __remove(key: string): boolean {
//%y     const h = this.__proxied_by;
//%y     if (!h.deleteProperty) return this.__proxied_of.__remove(key);
//%y     if (!h.deleteProperty!(this.__proxied_of, key)) throw new TypeError("'deleteProperty' on proxy: trap returned falsish for property '" + key + "'");
//%y     return true;
//%y   }
//%y   __keys(): string[] { return __named(this.__all()); }
//%y   __all(): string[] {
//%y     const h = this.__proxied_by, own = this.__proxied_of.__all();
//%y     if (!h.ownKeys) return own;
//%y     const out: string[] = [];
//%y     for (const k of h.ownKeys!(this.__proxied_of)) if (typeof k === "string" && own.includes(k)) out.push(k);
//%y     return out;
//%y   }
//%y }

// Whether `s` is the text of an integer that an array could have as an index:
// such keys come first, in the order of the numbers.
function __isIndex(s: string): boolean {
  const n = s.length;
  if (n === 0 || n > 10 || (n > 1 && s.charCodeAt(0) === 48)) return false;
  for (let i = 0; i < n; i++) if (s.charCodeAt(i) < 48 || s.charCodeAt(i) > 57) return false;
  return __small(s) < 4294967295;
}

// The keys of symbols (`symbols.rs`).
function __isSymbolKey(key: string): boolean {
  return key.length > 2 && key.charCodeAt(0) === 64 && (key.startsWith("@@:") || key === "@iterator" || key === "@asyncIterator");
}

function __named(keys: string[]): string[] {
  return keys.some(__isSymbolKey) ? keys.filter(k => !__isSymbolKey(k)) : keys;
}

function __ordered(keys: string[]): string[] {
  if (!keys.some(__isIndex)) return keys;
  const first = keys.filter(__isIndex).sort((a, b) => __small(a) - __small(b));
  for (const k of keys) if (!__isIndex(k)) first.push(k);
  return first;
}

// The keys and values of a record, whatever its type.
function __isMethod(v: unknown): boolean { return __kind(v) === 5; }
//%5 // What `__getNear` finds without asking: a plain value of `r` or of one of
//%5 // the records that are its prototypes.
//%5 const __notNear: unknown = new __Shape([]);
//%5 function __definedFor(d: __Defined, r: unknown): unknown {
//%5   if (!d.__accessor()) return d.__v;
//%5   //%6 if (__isRecord(r) && (r as Record<string, unknown>).__self !== undefined) return __notNear;
//%5   return d.__get === undefined ? undefined : __callThis(d.__get, r, []);
//%5 }
//%5 function __nearFound(r: unknown, key: string, name: number): unknown {
//%5   let at: unknown = r;
//%5   while (__isRecord(at)) {
//%5     const o = at as Record<string, unknown>, map = o.__map;
//%5     //%w if (o.__behind !== null || o.__late !== null) return __notNear;
//%5     if (map === null) {
//%5       const i = __placeIn(o.__shape, key, name);
//%5       if (i >= 0) { const v = o.__items[i]; if (at !== r) __keepAbove(r, name, v); else if (!(v instanceof __Defined)) __keepCell(o.__shape, name, i, undefined, undefined); else if (!v.__accessor()) { o.__isUnder = true; __keepCell(o.__shape, name, -3, o, v.__v); } return o.__special && v instanceof __Defined ? __definedFor(v, r) : v; }
//%5     } else {
//%5       const table = map.__table;
//%5       let e = __near[name] | 0;
//%5       if (!(e < table.used && table.hashes[e] >= 0 && table.keys[e] === key)) e = table.find(key, __hash(key)) | 0;
//%5       if (e >= 0) { __near[name] = e; const v = map.__items[e]; if (at !== r) __keepAbove(r, name, v); return o.__special && v instanceof __Defined ? __definedFor(v, r) : v; }
//%5     }
//%5     at = o.__under;
//%5     if (__isRecord(at)) (at as Record<string, unknown>).__isUnder = true;
//%5   }
//%5   if (at !== undefined) return __notNear;
//%5   if (__isRecord(r)) __keepAbove(r, name, undefined);
//%5   return undefined;
//%5 }
//%5 // Whether nothing there says what storing a new property does.
//%5 function __freeAbove(up: unknown, key: string, name: number): boolean {
//%5   while (__isRecord(up)) {
//%5     const o = up as Record<string, unknown>;
//%5     o.__isUnder = true;
//%5     //%w if (o.__behind !== null || o.__late !== null) return false;
//%5     if (o.__special && (o.__map !== null ? o.__has(key) : __placeIn(o.__shape, key, name) >= 0)) return false;
//%5     up = o.__under;
//%5   }
//%5   return up === undefined || up === null;
//%5 }
function __pairs(x: unknown): [string, unknown][] {
  //%y { const all = __proxyPairs.get(x as object); if (all !== undefined) return all(); }
  //%p if (__isRecord(x)) { const r = x as Record<string, unknown>; if (r.__special) return r.__keys().map((k): [string, unknown] => [k, r.__get(k)]); }
  const map = __valueAt(x, 2), small = map === null, table = small ? null : __valueAt(map, 0), items = small ? __valueAt(x, 1) : __valueAt(map, 1);
  const keys = small ? __valueAt(__valueAt(x, 0), 0) : __valueAt(table, 0), hashes = small ? null : __valueAt(table, 1), n = __size(keys);
  const first: [string, unknown][] = [], out: [string, unknown][] = [];
  for (let i = 0; i < n; i++) {
    const hash = small ? 0 : __valueAt(hashes, i), key = __valueAt(keys, i);
    if ((typeof hash === "number" && hash < 0) || typeof key !== "string" || __isSymbolKey(key)) continue;
    (__isIndex(key) ? first : out).push([key, __valueAt(items, i)]);
  }
  if (first.length === 0) return out;
  first.sort((a, b) => __small(a[0]) - __small(b[0]));
  for (const p of out) first.push(p);
  return first;
}

// `Function.prototype.toString.call(x)`.
function __sourceOf(x: unknown): string {
  if (__kind(x) !== 5) throw new TypeError("Function.prototype.toString requires that 'this' be a Function");
  const n = __classNumber(x), text: any = n < 0 ? __fnSource(x) : __classMember(n, "%source");
  if (typeof text === "string" && text !== "") return text;
  return "function " + __functionName(x) + "() { [native code] }";
}
// `for (k in x)`
function __namesIn(x: unknown): string[] { return __kind(x) < 2 ? [] : __namesOf(x); }
// `Object.keys(x)`
function __namesOf(x: unknown): string[] {
  if (__kind(x) < 2) throw new TypeError("Cannot convert undefined or null to object");
  return typeof x === "string" ? __keysOfText(x) : typeof x === "number" ? [] : __keysOf(x);
}
function __keysOf(x: unknown): string[] {
  //%p x = __asProxy(x);
  //%p if (x instanceof __Proxy) return x.__keys();
  //%p // Those of the language's classes are not enumerable.
  //%p if (x instanceof __Prototype && (x.__plain || typeof x.__of === "string" || __isNative(x.__of))) return [];
  //%p if (x instanceof __Prototype) throw new TypeError("the methods of the prototype of `" + (__kind(x.__of) === 5 ? __functionName(x.__of) : __text(x.__of)) + "` cannot be listed yet");
  if (__kind(x) === 5) {
    const fields = __classNumber(x) < 0 ? undefined : __classMember(__classNumber(x), "%fields");
    //%q const own = __shownOwn(x);
    //%q if (own !== null) return fields === undefined ? own.__keys() : __keysOf(fields).concat(own.__keys());
    return fields === undefined ? [] : __keysOf(fields);
  }
  //%p // Without a call of any getter.
  //%p if (__isRecord(x) && (x as Record<string, unknown>).__special) return (x as Record<string, unknown>).__keys();
  if (__typeName(x) === "__Record") return __pairs(x).map(p => p[0]);
  //%W if (x instanceof __Wrapped) {
  //%W   const own = typeof x.__v === "string" ? __keysOfText(x.__v) : [];
  //%W   //%g const grown = __moreOf(x);
  //%W   //%g if (grown !== undefined) for (const k of grown.__keys()) own.push(k);
  //%W   return own;
  //%W }
  //%r const named = __onLists.get(x);
  //%a if (x instanceof __Typed) x = __ownItems(x);
  //%1 if (x instanceof __BigTyped) x = __ownItems(x);
  const out: string[] = [], n = __typeName(x) === "RegExp" ? 0 : __size(x), isArray = __kind(x) === 6;
  //%5 // `this.name = "E"` in the constructor of a class that extends `Error`.
  //%5 if (x instanceof Error && __hasOwnName(x)) out.push("name");
  for (let i = 0; i < n; i++) {
    if (isArray && __isHole(__valueAt(x, i))) continue;
    const key = isArray ? "" + i : __keyAt(x, i);
    if (key !== "") out.push(key);
  }
  //%r if (named !== undefined) for (const k of (named as Record<string, unknown>).__keys()) out.push(k);
  //%l if (x instanceof __List) { const at = out.indexOf("__l"); if (at >= 0) out.splice(at, 1); for (let i = 0; i < x.__l.length; i++) out.push("" + i); }
  //%L if (!isArray && __isListed(x)) { const l = __ownItems(x), n = l === x ? 0 : __size(l), at = out.indexOf("__l"); if (at >= 0) out.splice(at, 1); for (let i = 0; i < n; i++) out.push("" + i); }
  //%g const grown = __moreOf(x);
  //%g if (grown !== undefined) for (const k of grown.__keys()) out.push(k);
  return isArray ? out : __ordered(out);
}

// The `x` of `key in x`.
function __holder(x: unknown, key: string): unknown {
  if (__kind(x) < 5) throw new TypeError("Cannot use 'in' operator to search for '" + (key.startsWith("@") ? "Symbol(" + (key.endsWith("terator") ? "Symbol." : "") + key.slice(1) + ")" : key) + "' in " + __text(x));
  return x;
}
// `key in x`
//%z function __hasChains(): boolean { return true; }
//%w // What `P.prototype` got in place of a method, or `undefined`.
//%w function __protoNow(name: string, key: string): any { const t = __protos.get(name); return t === undefined || !t.__has(key) ? undefined : t.__get(key); }
//%w // The names that `for...in` finds there.
//%w function __lateKeys(x: unknown): string[] {
//%w   const more = __kind(x) === 7 && !__isRecord(x) ? __moreOf(x) : undefined, out: string[] = [];
//%w   for (let at = more === undefined ? null : more.__behind; at !== null; at = at.__behind) for (const k of at.__keys()) if (!out.includes(k)) out.push(k);
//%w   return out;
//%w }
//%w // Whether the prototype of `x` got it as the program ran.
//%w function __isLate(x: unknown, key: string): boolean {
//%w   const more = __kind(x) === 7 && !__isRecord(x) ? __moreOf(x) : undefined;
//%w   let at = more === undefined ? null : more.__behind;
//%w   while (at !== null) { if (at.__has(key)) return true; at = at.__behind; }
//%w   return false;
//%w }
function __within(x: unknown, key: string): boolean {
  //%w if (__isLate(x, key)) return true;
  //%z const over = (__kind(x) === 5 ? __ownOf(x) : __isRecord(x) ? x : null) as Record<string, unknown> | null;
  //%z if (over !== null && over.__under !== undefined && over.__under !== null && __within(over.__under, key)) return true;
  //%p x = __asProxy(x);
  //%p if (x instanceof __Proxy) return __hasIn(x, key);
  return __hasKey(x, key) || (__kind(x) === 5 && (key === "name" || key === "length" || __classMember(__classNumber(x), key) !== undefined));
}
// The same with a `key` that is computed: also the methods of classes.
function __inAny(x: unknown, key: string): boolean {
  //%p if (x instanceof __Proxy) return __hasIn(x, key);
  return __within(x, key) || (__kind(x) === 7 && !__isRecord(x) && __methodNamed(x, key) !== undefined);
}
function __everyItem(xs: unknown, fits: (x: unknown) => boolean): boolean {
  const items = xs as unknown[];
  for (let i = 0; i < items.length; i++) if (!fits(items[i])) return false;
  return true;
}
// An instance of a class that extends `Array`.
function __extendsList(x: unknown): boolean {
  //%l if (x instanceof __List) return true;
  return false;
}
// `Object.hasOwn(x, key)`. Every error has `message` from a prototype.
function __hasOwnKey(x: unknown, key: string): boolean {
  if (x instanceof Error && (key === "message" || key === "stack")) return __errorKeys(x).includes(key);
  return __hasKey(x, key);
}
function __hasKey(x: unknown, key: string): boolean {
  //%p x = __asProxy(x);
  //%p if (x instanceof __Proxy) return __hasKey(x.__t, key);
  //%p if (x instanceof __Prototype && key === "constructor") return true;
  if (__isRecord(x)) return (x as Record<string, unknown>).__has(key);
  if (key === "length" && (typeof x === "string" || __kind(x) === 6 || __extendsList(x))) return true;
  //%J if (key === "raw") for (const t of __templates) if (t[0] === x) return true;
  //%C if (key === "@iterator" && __kind(x) === 6) return true;
  //%q const own = __kind(x) === 5 ? __ownOf(x) : null;
  //%q if (own !== null && own.__has(key)) return true;
  //%r const named = __onLists.get(x);
  //%r if (named !== undefined && (named as Record<string, unknown>).__has(key)) return true;
  //%g const more = __kind(x) === 7 ? __moreOf(x) : undefined;
  //%g if (more !== undefined && more.__has(key)) return true;
  if (typeof x === "string") return __isIndex(key) && __small(key) < x.length;
  if (__kind(x) === 5) return __functionHas(x, key);
  // Those that `Object.keys` does not give.
  if (x instanceof Error && (key === "message" || key === "name" || (key === "cause" && x.cause !== undefined))) return true;
  if (__isSymbolKey(key)) {
    const n = __size(x);
    for (let i = 0; i < n; i++) if (__slotAt(x, i) === key) return true;
    return __property(x, key) !== undefined;
  }
  //%v if (__kind(x) === 7) { const n = __size(x); for (let i = 0; i < n; i++) if (__slotAt(x, i) === key) return true; }
  return __keysOf(x).includes(key);
}

function __fieldOf(x: unknown, key: string): unknown {
  if (__kind(x) === 6) return __valueAt(x, __small(key));
  const n = __size(x);
  for (let i = 0; i < n; i++) if (__slotAt(x, i) === key) return __valueAt(x, i);
  return undefined;
}

function __pair<A, B>(a: A, b: B): [A, B] { return [a, b]; }
function __Object_fromEntries<V>(entries: [string, V][]): Record<string, V> {
  const out: Record<string, V> = {};
  for (const [k, v] of entries) out[k] = v;
  return out;
}

function __fromNumbered<V>(entries: [number, V][]): Record<string, V> {
  const out: Record<string, V> = {};
  for (const [k, v] of entries) out[String(k)] = v;
  return out;
}

/// The same where both are numbers.
function __fromRows<V>(entries: V[][]): Record<string, V> {
  const out: Record<string, V> = {};
  for (const e of entries) out[String(e[0]!)] = e[1]!;
  return out;
}

function __pairsOf<V>(rows: V[][]): [V, V][] { return rows.map((r): [V, V] => [r[0]!, r[1]!]); }

function __Object_groupBy<T, K>(xs: T[], f: (x: T, i: number) => K): Record<string, T[]> {
  const out: Record<string, T[]> = {};
  //%b out.__bare = true;
  for (let i = 0; i < xs.length; i++) {
    const k = String(f(xs[i], i)), of = out[k];
    if (of === undefined) out[k] = [xs[i]];
    else of.push(xs[i]);
  }
  return out;
}

function __Map_groupBy<T, K>(xs: T[], f: (x: T, i: number) => K): Map<K, T[]> {
  const out = new Map<K, T[]>();
  for (let i = 0; i < xs.length; i++) {
    const k = f(xs[i], i), of = out.get(k);
    if (of === undefined) out.set(k, [xs[i]]);
    else of.push(xs[i]);
  }
  return out;
}

function __Object_assign<V>(to: Record<string, V>, ...from: Record<string, V>[]): Record<string, V> {
  //%G for (const f of from) __mayAssign(to, f);
  for (const r of from) to.__copy(r);
  return to;
}

// A function that makes a class, called again (`factories.rs`).
// `B.prototype = p` and `B.prototype` for what a variable holds (`open_functions.rs`).
function __giveProtoTo(f: any, p: any): any {
  //%5 if (__opens(f)) return __giveProto(f, p);
  f.prototype = p;
  return p;
}
// For `node/plain_emitter.js`: whether `x` is an instance of the class.
function __ofEmitter(x: unknown): boolean {
  //%5 return __kind(x) === 7 && !__isRecord(x);
  return false;
}
function __nextPlain(): void {
  //%5 __plainly = true;
}
function __protoIn(f: any): any {
  //%5 if (__plains.has(f)) return __plains.get(f);
  //%5 if (__kind(f) === 5 && !__opens(f)) { const own = __ownOf(f); if (own === null || !own.__has("prototype")) return __classNumber(f) < 0 ? f.prototype : __prototype(f); }
  return f.prototype;
}
// Any class can have a `toJSON` that the program gives it when it runs.
//%S function __lateJson(): void {}
function __noEval(x: any): any { if (typeof x === "string") throw new Error("`eval` is not supported"); return x; }
function __noOtherClass(name: string): any { throw new Error("a class cannot be made here yet: " + name); }
// `Object.setPrototypeOf(x, p)`. A class has the static members of what it
// extends already.
//%5 let __protosAt = 1;
function __setProto(x: unknown, p: unknown): any {
  //%b if (__isRecord(x)) (x as Record<string, unknown>).__bare = p === null;
  //%z if (__kind(p) !== 0 && __kind(p) < 5) throw new TypeError("Object prototype may only be an Object or null: " + __text(p));
  if (__kind(x) < 2) throw new TypeError("Object.setPrototypeOf called on null or undefined");
  if (__kind(x) < 5) return x;
  //%5 if (__kind(x) >= 6 && !__isRecord(x) && (__protoOf(x, __constructorOf(x)) === p || __putProto(x, p))) return x;
  //%5 __epoch = (__epoch + 1) | 0;
  //%z if (__kind(x) === 5 && __classNumber(x) < 0) { if (__ownOf(x) === null) { const t: Record<string, unknown> = {}; __setFnTable(x, t); } const own = __ownOf(x); if (own !== null) own.__under = p; return x; }
  //%5 if (__isRecord(x) && (x as Record<string, unknown>).__plainAt !== 0) __protosAt++;
  //%z if (__isRecord(x)) { (x as Record<string, unknown>).__under = p; return x; }
  //%z if (x instanceof __Proxy && x.__made) { x.__h = p; return x; }
  if (__kind(x) === 5 || (p === null && __isRecord(x))) return x;
  throw new TypeError("Object.setPrototypeOf of this object is not supported yet: " + __className(x) + ((): string => { let t = ""; for (let i = 0; i < __size(x); i++) t += " " + __slotAt(x, i); return t; })());
}
function __errorLine(name: unknown, message: unknown): string { return __text(message) === "" ? __text(name) : __text(name) + ": " + __text(message); }
function __noHeir(x: unknown, name: string): boolean {
  if (__typeName(x) !== name) throw new TypeError("a method of a class that extends " + name + " cannot be compared yet");
  return true;
}
function __noClassGiven(name: string): any { throw new TypeError("Object.setPrototypeOf of an object that is no " + name + " is not supported yet"); }
// `new String(x)`
/** Thrown where type arguments have too many levels (`not_too_deep`). */
function __tooDeep(): Error { return new TypeError("the type arguments of this call have too many levels"); }
function __notThere(name: string): any { throw new TypeError(name + " is not a function"); }
function __noExtends(): any { throw new TypeError("a class that is only known when the program runs cannot be extended here"); }
//%W class __Wrapped {
//%W   __v: unknown;
//%W   //%g __more: Record<string, unknown> | undefined = undefined;
//%W   constructor(v: unknown) { this.__v = v; }
//%W   toString(): string { return __text(this.__v); }
//%W   valueOf(): unknown { return this.__v; }
//%W   toJSON(): unknown { return this.__v; }
//%W   get length(): number | undefined { const v = this.__v; return typeof v === "string" ? v.length : undefined; }
//%W }
//%W class __WrappedText extends __Wrapped {
//%W   constructor(v: string) { super(v); }
//%W   get __s(): any { return this.__v; }
//%W   [Symbol.iterator](): Iterator<string> { return (this.__v as string)[Symbol.iterator](); }
//%W   concat(...a: any[]): any { return this.__s.concat(...a); }
//%W   charAt(a?: any): any { return this.__s.charAt(a); }
//%W   charCodeAt(a?: any): any { return this.__s.charCodeAt(a); }
//%W   codePointAt(a?: any): any { return this.__s.codePointAt(a); }
//%W   at(a?: any): any { return this.__s.at(a); }
//%W   endsWith(a?: any, b?: any): any { return this.__s.endsWith(a, b); }
//%W   includes(a?: any, b?: any): any { return this.__s.includes(a, b); }
//%W   indexOf(a?: any, b?: any): any { return this.__s.indexOf(a, b); }
//%W   lastIndexOf(a?: any, b?: any): any { return this.__s.lastIndexOf(a, b); }
//%W   localeCompare(a?: any): any { return this.__s.localeCompare(a); }
//%W   match(a?: any): any { return this.__s.match(a); }
//%W   matchAll(a?: any): any { return this.__s.matchAll(a); }
//%W   padEnd(a?: any, b?: any): any { return this.__s.padEnd(a, b); }
//%W   padStart(a?: any, b?: any): any { return this.__s.padStart(a, b); }
//%W   repeat(a?: any): any { return this.__s.repeat(a); }
//%W   replace(a?: any, b?: any): any { return this.__s.replace(a, b); }
//%W   replaceAll(a?: any, b?: any): any { return this.__s.replaceAll(a, b); }
//%W   search(a?: any): any { return this.__s.search(a); }
//%W   slice(a?: any, b?: any): any { return this.__s.slice(a, b); }
//%W   split(a?: any, b?: any): any { return this.__s.split(a, b); }
//%W   startsWith(a?: any, b?: any): any { return this.__s.startsWith(a, b); }
//%W   substr(a?: any, b?: any): any { return this.__s.substr(a, b); }
//%W   substring(a?: any, b?: any): any { return this.__s.substring(a, b); }
//%W   toLocaleLowerCase(): any { return this.__s.toLocaleLowerCase(); }
//%W   toLocaleUpperCase(): any { return this.__s.toLocaleUpperCase(); }
//%W   toLowerCase(): any { return this.__s.toLowerCase(); }
//%W   toUpperCase(): any { return this.__s.toUpperCase(); }
//%W   trim(): any { return this.__s.trim(); }
//%W   trimEnd(): any { return this.__s.trimEnd(); }
//%W   trimStart(): any { return this.__s.trimStart(); }
//%W   isWellFormed(): any { return this.__s.isWellFormed(); }
//%W   toWellFormed(): any { return this.__s.toWellFormed(); }
//%W }
//%W class __WrappedNumber extends __Wrapped {
//%W   constructor(v: number) { super(v); }
//%W   get __n(): number { return this.__v as number; }
//%W   toFixed(a?: any): string { return a === undefined ? this.__n.toFixed() : this.__n.toFixed(Number(a)); }
//%W   toPrecision(a?: any): string { return a === undefined ? this.__n.toString() : this.__n.toPrecision(Number(a)); }
//%W   toExponential(a?: any): string { return a === undefined ? this.__n.toExponential() : this.__n.toExponential(Number(a)); }
//%W   toString(a?: any): string { return a === undefined ? this.__n.toString() : this.__n.toString(Number(a)); }
//%W }
function __wrapped(v: unknown): any {
  //%W if (typeof v === "string") return new __WrappedText(v);
  //%W if (typeof v === "number") return new __WrappedNumber(v);
  //%W if (true) return new __Wrapped(v);
  return v;
}
// `arguments` (`arguments.rs`).
//%R const __allArguments: WeakMap<any, boolean> = new WeakMap<any, boolean>();
//%R let __someArguments = false;
//%R function __markArguments(x: any): void { __someArguments = true; __allArguments.set(x, true); }
//%R function __isArguments(x: any): boolean { return __someArguments && __kind(x) === 6 && __allArguments.has(x); }
//%R function __isRealArray(x: any): boolean { return Array.isArray(x) && !__isArguments(x); }
//%R function __argumentsRecord(x: any): Record<string, unknown> { const out: Record<string, unknown> = {}; for (let i = 0; i < x.length; i++) out["" + i] = x[i]; return out; }
// `Object(x)` of what can be a symbol, and `k in Object(x)` of a string.
function __objectOf(x: any): any {
  //%W if (typeof x === "symbol") return new __Wrapped(x);
  return x;
}
function __inText(x: any, k: any): boolean { const key = __text(k), i = Number(key); return key === "length" || (i >= 0 && i < x.length && "" + i === key); }
function __isPrimitive(x: unknown, kind: string): boolean { return typeof x === kind || __isWrapped(x, kind); }
// `C.prototype.name.call(x)`, where `is` says whether `x` is a `C`.
function __branded(x: any, is: boolean, of: string, name: string): any {
  if (is) return x;
  if (of === "Date") throw new TypeError("this is not a Date object.");
  if (of === "String" || of === "Number" || of === "Boolean") throw new TypeError(of + ".prototype." + name + " requires that 'this' be a " + of);
  if (of === "Symbol") throw new TypeError(__text(x) + " is not a symbol");
  throw new TypeError("Method " + of + ".prototype." + name + " called on incompatible receiver " + (typeof x === "string" ? x : typeof x === "object" && x !== null && !Array.isArray(x) ? __tag(x) : __text(x)));
}
function __isWrapped(x: unknown, kind: string): boolean {
  //%W if (x instanceof __Wrapped) return typeof x.__v === kind;
  return false;
}
function __noWrapper(name: string, x?: unknown): any { throw new TypeError("objects of the class " + name + " are not supported here"); }
// `new Function(text)`: there is no compiler in the program.
function __noFunction(...a: unknown[]): any { throw new Error("a function cannot be made from a text here"); }
// `Object.prototype` as a value, to compare what it has with what others
// have. Its methods cannot be called, as they do not get their object.
let __objectMethods: any = undefined;
function __objectProto(): any {
  if (__objectMethods === undefined) {
    const t: Record<string, any> = {};
    for (const k of ["constructor", "hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"])
      t[k] = () => { throw new TypeError("Object.prototype." + k + " cannot be called as a value yet"); };
    __objectMethods = t;
  }
  return __objectMethods;
}
// `x[Symbol.iterator]` for an array or a string.
function __listIterator(x: unknown): unknown {
  if (typeof x === "string") return () => __str_values(x);
  if (__kind(x) === 6) return () => __array_values<unknown>(__itemsOf(x));
  return undefined;
}
function __iterateOnce(x: any): any {
  const own = __listIterator(x);
  return typeof own === "function" ? own() : x[Symbol.iterator]();
}
// The iterator that an `any` that is no array gives.
function __iteratorOf(x: any): any {
  const make = __kind(x) < 7 ? undefined : x[Symbol.iterator];
  if (typeof make !== "function") throw new TypeError((__kind(x) === 7 ? "object" : __text(x)) + " is not iterable");
  return x[Symbol.iterator]();
}
// `x`, or an array of the first `n` of what it gives, or of all if `n` is
// -1. For `const [a, b] = x`.
// `const [] = x`: nothing is taken from the iterator of `x`, which is closed.
function __closeUnused(from: any): void {
  if (typeof from === "string") return;
  if (from === null || from === undefined || typeof from[Symbol.iterator] !== "function") throw new TypeError(__show(from) + " is not iterable");
  const it = from[Symbol.iterator]();
  if (typeof it.return === "function") it.return();
}
function __loose_firsts(x: unknown, n: number): unknown {
  if (__kind(x) === 6) return x;
  const out: unknown[] = [], from: any = x;
  if (n === 0) {
    __closeUnused(from);
    return out;
  }
  for (const v of from) {
    out.push(v);
    if (out.length === n) break;
  }
  return out;
}
// What the last iterator of a program that ended gave as its result, for the
// `yield*` whose loop it was, and what is sent on to the next one.
let __ended: unknown = undefined;
let __toNext: unknown = undefined;
function __stepOf(it: any): any {
  if (__toNext === undefined) return it.next();
  const v = __toNext;
  __toNext = undefined;
  return it.next(v);
}
// In TypeScript, what is sent to an async generator in a `yield*`.
function __notSent(v: unknown): void { if (v !== undefined) throw new TypeError("a value for an async generator in a `yield*` is not supported yet"); }
function __sendOn(v: unknown): void { __toNext = v; }
// `yield* x` for an `x` of any type. Whether it is a generator, which gets
// what was sent to the one around it.
function __passOn(x: any, how: number, error: unknown, input: unknown): boolean {
  if (__kind(x) !== 7 || __typeName(x) !== "Generator") return false;
  x.__take(how, error, input);
  // For the loops that go through `next`.
  if (how === 0) __toNext = input;
  return true;
}
function __endOf(x: any): any {
  if (__kind(x) !== 7) return undefined;
  if (__typeName(x) === "Generator") {
    // `next` has taken it, or not.
    const r = x.__left();
    if (r !== undefined) return r;
  } else if (__collection(x) !== "" || __kind(__ownItems(x)) === 6 || __isIterator(x)) return undefined;
  const v = __ended;
  __ended = undefined;
  return v;
}
function __return(it: any): void { if (it instanceof __Iterator) { it.__close(); return; } if (typeof it.return === "function") it.return(); }

// What `for (const v of x)` goes through for an `any`.
class __Each extends __Iterator<unknown> {
  list: unknown[] | null = null;
  // An array of another type, or a typed array.
  items: unknown = undefined;
  at: number = -1;
  // An iterator that is not an array's, and what it gave last.
  from: unknown = undefined;
  last: unknown = undefined;
  over: boolean = false;
  constructor(x: unknown) {
    super();
    //%p if (x instanceof __Proxy && __isList(x)) x = __listFrom(x);
    // The array itself: it can change while it is iterated.
    const plain = __plainList(x);
    if (plain !== null) { this.list = plain; return; }
    const kind = __kind(x);
    const items = __ownItems(x);
    if (__kind(items) === 6) this.items = items;
    else if (kind < 7) { if (kind < 4) __iteratorOf(x); this.list = __itemsOf(x); }
    else { if (__collection(x) !== "") this.list = __itemsOf(x); else this.from = __iteratorOf(x); }
  }
  __more(): boolean {
    const list = this.list;
    if (list !== null) { this.at++; return this.at < list.length; }
    if (this.items !== undefined) { this.at++; return this.at < __size(this.items); }
    const r = __stepOf(this.from);
    this.over = __truthy(r.done);
    if (!this.over) this.last = r.value; else __ended = r.value;
    return !this.over;
  }
  __value(): unknown { const list = this.list; return list !== null ? list[this.at] : this.items !== undefined ? __valueAt(this.items, this.at) : this.last; }
  __close(): void { if (this.list === null && this.items === undefined && !this.over) { this.over = true; __return(this.from); } }
}
function __each(x: unknown): __Each { return new __Each(x); }
// `to.push(...x)`
function __append(to: unknown[], x: unknown): void {
  const plain = __plainList(x);
  if (plain !== null) { const n = plain.length; for (let i = 0; i < n; i++) to.push(plain[i]); return; }
  const from: any = x;
  for (const v of from) to.push(v);
}
// `x[Symbol.iterator]()`
function __iterate(x: unknown): unknown {
  return __kind(x) === 7 && __kind(__ownItems(x)) !== 6 && __collection(x) === "" ? __iteratorOf(x) : new __Each(x);
}

// `Iterator.from(x)`: an `x` that cannot be iterated is an iterator.
function __iteratorFrom(x: unknown): unknown {
  if (x instanceof __Iterator) return x;
  if (__kind(x) !== 7) { if (typeof x !== "string" && __kind(x) !== 6) throw new TypeError("Iterator.from called on non-object"); return new __Each(x); }
  const of: any = x;
  if (__collection(x) !== "" || __kind(__ownItems(x)) === 6 || typeof of[Symbol.iterator] === "function") return new __Each(x);
  const it = new __Each([]);
  it.list = null; it.items = undefined;
  it.from = x;
  return it;
}
function __isIterator(x: unknown): boolean { return x instanceof __Iterator; }

// The same for what a collection is made from, which only reads it.
function __itemsFor(x: unknown): unknown[] | null {
  if (x === undefined || x === null) return null;
  const plain = __plainList(x);
  if (typeof x === "number" || typeof x === "boolean") throw new TypeError(typeof x + " " + __text(x) + " is not iterable (cannot read property Symbol(Symbol.iterator))");
  return plain !== null ? plain : __itemsOf(x);
}
// And those of a `Map`.
function __entriesFor(x: unknown): [unknown, unknown][] | null {
  const items = __itemsFor(x);
  if (items === null) return null;
  const out: [unknown, unknown][] = [];
  for (let i = 0; i < items.length; i++) out.push(__entryOf(items[i]));
  return out;
}
function __entryOf(e: unknown): [unknown, unknown] {
  if (__kind(e) < 5) throw new TypeError("Iterator value " + __text(e) + " is not an entry object");
  if (__kind(e) === 6) { const n = __size(e); return [n > 0 ? __valueAt(e, 0) : undefined, n > 1 ? __valueAt(e, 1) : undefined]; }
  return [__property(e, "0"), __property(e, "1")];
}
// All that an `any` gives when it is iterated, as it is now.
function __itemsOf(x: unknown): unknown[] {
  //%p if (x instanceof __Proxy && __isList(x)) return __listFrom(x);
  const plain = __plainList(x);
  if (plain !== null) return plain.slice();
  const out: unknown[] = [];
  if (typeof x === "string") { for (const c of x) out.push(c); return out; }
  const items = __ownItems(x), name = __collection(x);
  if (__kind(items) === 6) {
    const n = __size(items);
    for (let i = 0; i < n; i++) out.push(__valueAt(items, i));
    return out;
  }
  if (name === "") {
    const it = __iteratorOf(x);
    for (;;) {
      const r = __stepOf(it);
      if (__truthy(r.done)) return out;
      out.push(r.value);
    }
  }
  const table = __valueAt(x, 0), keys = __valueAt(table, 0), hashes = __valueAt(table, 1), n = __size(keys);
  const values = name === "Map" ? __valueAt(x, 1) : null;
  for (let i = 0; i < n; i++) {
    const hash = __valueAt(hashes, i);
    if (typeof hash === "number" && hash < 0) continue;
    const key = __valueAt(keys, i);
    if (values === null) out.push(key);
    else { const pair: unknown[] = [key, __valueAt(values, i)]; out.push(pair); }
  }
  return out;
}

// --- Methods, calls and assignments of an `any` (`dynamic.rs`). `a` are the
// arguments.
function __argument(a: unknown[], i: number): unknown { return i < a.length ? a[i] : undefined; }
function __arguments(a: unknown[], i: number): unknown[] { return a.slice(i); }
// The name of the property that `x[k]` stands for.
function __keyText(k: unknown): string {
  return typeof k === "string" ? k : __typeName(k) === "__Symbol" ? __text(__valueAt(k, 0)) : __text(k);
}
function __textAt(a: unknown[], i: number): string { return __text(__argument(a, i)); }
function __numberAt(a: unknown[], i: number, or: number): number {
  const v = __argument(a, i);
  return v === undefined ? or : __valueToNumber(v);
}
// How many elements `xs.splice(...a)` takes out.
function __countAt(a: unknown[]): number { return a.length === 1 ? 1 / 0 : __numberAt(a, 1, 0); }
function __numberOr(x: unknown, or: number): number { return x === undefined ? or : __valueToNumber(x); }
function __truthy(x: unknown): boolean { return x ? true : false; }
function __asNumber(x: unknown): number {
  if (typeof x === "number") return x;
  if (x === undefined) return NaN;
  throw new TypeError("expected a number, found " + __typeText(x));
}
function __asString(x: unknown): string {
  if (typeof x === "string") return x;
  throw new TypeError("expected a string, found " + __typeText(x));
}
function __asBoolean(x: unknown): boolean {
  if (typeof x === "boolean") return x;
  if (x === undefined) return false;
  throw new TypeError("expected a boolean, found " + __typeText(x));
}
function __typeText(x: unknown): string {
  const kind = __kind(x);
  return kind === 0 ? "null" : kind === 1 ? "undefined" : kind === 2 ? "a boolean" : kind === 3 ? "a number" : kind === 4 ? "a string" : kind === 5 ? "a function" : kind === 6 ? "an array" : "an object";
}
function __noObject(x: unknown, name: string, sets: boolean): void {
  const what = x === null ? "null" : "undefined";
  throw new TypeError(sets ? "Cannot set properties of " + what + " (setting '" + name + "')" : "Cannot read properties of " + what + " (reading '" + name + "')");
}
function __notIterable(x: unknown, name: string, _: boolean): void {
  throw new TypeError((name === "" ? __text(x) : name) + " is not iterable");
}
function __notCalled(x: unknown): unknown {
  const text = __siteText();
  throw new TypeError((text !== "" ? text : __callSite(x)) + " is not a function");
}
function __callSite(x: unknown): string {
  const kind = __kind(x);
  return kind === 1 ? "undefined" : typeof x === "string" ? "string \"" + x + "\"" : typeof x + (kind < 5 && typeof x !== "symbol" && typeof x !== "bigint" ? " " + __text(x) : "");
}
// What JavaScript gives to functions of the language.
function __asCallback(x: unknown): unknown {
  if (__kind(x) !== 5) throw new TypeError(__callSite(x) + " is not a function");
  return x;
}
function __asReviver(x: unknown): unknown { return __kind(x) === 5 ? x : undefined; }
function __asListener(x: unknown): unknown { return __asOneOf(x, "listener"); }
function __asJob(x: unknown): unknown { return __asOneOf(x, "callback"); }
function __asOneOf(x: unknown, name: string): unknown {
  const kind = __kind(x);
  if (kind === 5) return x;
  const is = typeof x === "string" ? "'" + (x.length > 28 ? x.slice(0, 25) + "..." : x) + "'" : typeof x === "bigint" ? __text(x) + "n" : kind < 5 ? __text(x) : __show(x);
  throw new __TypeCode("The \"" + name + "\" argument must be of type function. Received " + (kind < 2 ? __text(x) : kind < 5 || typeof x !== "object" ? "type " + typeof x + " (" + is + ")" : "an instance of " + __className(x)));
}
function __asOrder(x: unknown): unknown {
  if (x !== undefined && __kind(x) !== 5) throw new TypeError("The comparison function must be either a function or undefined: " + __text(x));
  return x;
}
function __asText(x: unknown): string { return __text(x); }
function __asSomeNumber(x: unknown): number | undefined { return x === undefined ? undefined : __valueToNumber(x); }
function __asReplacement(x: unknown): unknown { return __kind(x) === 5 ? x : __text(x); }
// `name`, or the whole of what was called.
function __siteOf(name: string): string {
  const text = __siteText();
  return text.endsWith("." + name) ? text : name;
}
// An iterator has some of the methods of arrays, too.
function __iteratorIn(x: unknown): __Each | null { return __kind(x) === 7 && x instanceof __Iterator ? new __Each(x) : null; }
function __noMethod(x: unknown, name: string): TypeError {
  const kind = __kind(x);
  return new TypeError(kind < 2 ? "Cannot read properties of " + (kind === 0 ? "null" : "undefined") + " (reading '" + name + "')" : __siteOf(name) + " is not a function");
}
function __listOf(x: unknown, name: string): unknown[] {
  if (__kind(x) !== 6) throw __noMethod(x, name);
  return x as unknown[];
}
// How often `repeat` repeats.
function __timesOf(n: number): number {
  if (n <= -1 || n === Infinity) throw new RangeError("Invalid count value: " + n);
  return n;
}
// `Array.prototype.push.call(x, ...a)` and the like. `x` can be any object.
function __changeLike(x: unknown, name: string, a: unknown[]): any {
  const o: any = x;
  if (__kind(x) === 6 || __kind(x) === 7 && __kind(__ownItems(x)) === 6) return name === "push" ? o.push(...a) : name === "pop" ? o.pop() : name === "shift" ? o.shift() : o.unshift(...a);
  if (__kind(x) < 2) throw new TypeError("Array.prototype." + name + " called on null or undefined");
  let n = Math.trunc(__valueToNumber(__property(x, "length")));
  if (!(n > 0)) n = 0;
  if (name === "push") {
    for (let i = 0; i < a.length; i++) __any___put(x, ["" + (n + i), a[i]]);
    __any___put(x, ["length", n + a.length]);
    return n + a.length;
  }
  if (name === "unshift") {
    const by = a.length;
    if (by > 0) for (let i = n - 1; i >= 0; i--) __moveIn(x, i, i + by);
    for (let i = 0; i < by; i++) __any___put(x, ["" + i, a[i]]);
    __any___put(x, ["length", n + by]);
    return n + by;
  }
  let out: unknown = undefined;
  if (n > 0) {
    out = __property(x, name === "pop" ? "" + (n - 1) : "0");
    if (name === "shift") for (let i = 1; i < n; i++) __moveIn(x, i, i - 1);
    __any___remove(x, ["" + (n - 1)]);
    n--;
  }
  __any___put(x, ["length", n]);
  return out;
}
function __moveIn(x: unknown, from: number, to: number): void {
  if (__hasKey(x, "" + from)) __any___put(x, ["" + to, __property(x, "" + from)]);
  else __any___remove(x, ["" + to]);
}
// `Array.from(x)` of an object that cannot be iterated: what it has at the
// indices below its length.
function __fromLike(x: unknown): any {
  if (__kind(x) < 2 || __kind(x) === 7 && __kind(__ownItems(x)) !== 6 && __collection(x) === "" && typeof (x as any)[Symbol.iterator] !== "function") return __arrayLikeOf(x);
  if (__kind(x) !== 7 && __kind(x) !== 6 && typeof x !== "string") return [];
  return x;
}
// What the methods of arrays see in `x`: `Array.prototype.map.call(x, f)`.
function __arrayLikeOf(x: unknown): any {
  if (typeof x === "string") return x.split("");
  const kind = __kind(x);
  if (kind < 2) throw new TypeError("Array.prototype method called on null or undefined");
  if (kind === 6) return x;
  // A match, or a typed array, of which `map` and `slice` give arrays here.
  const items = __typeName(x) === "RegExpMatchArray" ? __fieldOf(x, "items") : __ownItems(x);
  if (__kind(items) === 6) return items;
  const out: unknown[] = [];
  if (kind < 5) return out;
  const n = __valueToNumber(__property(x, "length"));
  for (let i = 0; i < n; i++) out.push(__property(x, "" + i));
  return out;
}
function __stringOf(x: unknown, name: string): string {
  if (typeof x !== "string") throw __noMethod(x, name);
  return x;
}
function __flatten(list: unknown[], depth: number): unknown[] {
  const out: unknown[] = [];
  for (let i = 0; i < list.length; i++) {
    if (__isHole(list[i])) continue;
    const v = list[i];
    if (__kind(v) === 6 && depth >= 1) for (const w of __flatten(v as unknown[], depth - 1)) out.push(w);
    else out.push(v);
  }
  return out;
}
function __otherMethod(x: unknown, name: string, a: unknown[]): unknown {
  const kind = __kind(x);
  if (kind < 2) throw new TypeError("Cannot read properties of " + (kind === 0 ? "null" : "undefined") + " (reading '" + name + "')");
  //%5 const at = __siteNow();
  const f = __property(x, name);
  //%5 if (__kind(f) !== 5) __siteAgain(at);
  if (__kind(f) !== 5) throw new TypeError(__siteOf(name) + " is not a function");
  return __callThis(f, x, a);
}
// `f` is what the getter `name` of `x` gave.
function __gotMethod(f: unknown, x: unknown, name: string, a: unknown[]): unknown {
  if (__kind(f) !== 5) throw new TypeError(__siteOf(name) + " is not a function");
  return __callThis(f, x, a);
}
function __any_map(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return __iter_map(it, (v, i) => __call(a[0], [v, i])); return __listOf(x, "map").map((v, i) => __call(a[0], [v, i, x])); }
function __any_filter(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return __iter_filter(it, (v, i) => __truthy(__call(a[0], [v, i]))); return __listOf(x, "filter").filter((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_toHex(x: unknown, a: unknown[]): unknown {
  //%a if (x instanceof Uint8Array) return __u8_toHex(x);
  return __otherMethod(x, "toHex", a);
}
function __any_toBase64(x: unknown, a: unknown[]): unknown {
  //%a if (x instanceof Uint8Array) return __u8_toBase64(x, a.length > 0 && a[0] !== undefined ? { alphabet: __property(a[0], "alphabet") as string | undefined, omitPadding: __property(a[0], "omitPadding") as boolean | undefined } : undefined);
  return __otherMethod(x, "toBase64", a);
}
function __any_find(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return __iter_find(it, (v, i) => __truthy(__call(a[0], [v, i]))); return __listOf(x, "find").find((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_findIndex(x: unknown, a: unknown[]): unknown { return __listOf(x, "findIndex").findIndex((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_findLast(x: unknown, a: unknown[]): unknown { return __listOf(x, "findLast").findLast((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_findLastIndex(x: unknown, a: unknown[]): unknown { return __listOf(x, "findLastIndex").findLastIndex((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_some(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return __iter_some(it, (v, i) => __truthy(__call(a[0], [v, i]))); return __listOf(x, "some").some((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_every(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return __iter_every(it, (v, i) => __truthy(__call(a[0], [v, i]))); return __listOf(x, "every").every((v, i) => __truthy(__call(a[0], [v, i, x]))); }
function __any_forEach(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) { __iter_forEach(it, (v, i) => { __call(a[0], [v, i]); }); return undefined; } __listOf(x, "forEach").forEach((v, i) => { __call(a[0], [v, i, x]); }); return undefined; }
// The methods that only iterators have.
class __Flat extends __Iterator<unknown> {
  it: __Iterator<unknown>;
  f: unknown;
  part: __Each | null = null;
  n: number = 0;
  constructor(it: __Iterator<unknown>, f: unknown) { super(); this.it = it; this.f = f; }
  __more(): boolean {
    for (;;) {
      const part = this.part;
      if (part !== null && part.__more()) return true;
      if (!this.it.__more()) return false;
      const v = __call(this.f, [this.it.__value(), this.n++]);
      if (__kind(v) < 6) throw new TypeError(__text(v) + " is not an object");
      this.part = new __Each(v);
    }
  }
  __value(): unknown { const part = this.part; return part === null ? undefined : part.__value(); }
  __close(): void { const part = this.part; if (part !== null) part.__close(); this.it.__close(); }
}
function __any_toArray(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); return it !== null ? __iter_toArray(it) : __otherMethod(x, "toArray", a); }
function __any_take(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); return it !== null ? __iter_take(it, __asNumber(a[0])) : __otherMethod(x, "take", a); }
function __any_drop(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); return it !== null ? __iter_drop(it, __asNumber(a[0])) : __otherMethod(x, "drop", a); }
function __any_flatMap(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) return new __Flat(it, a[0]); const out: unknown[] = []; const list = __listOf(x, "flatMap"); for (let i = 0; i < list.length; i++) { if (__isHole(list[i])) continue; const v = __call(a[0], [list[i], i, x]); if (__kind(v) === 6) { for (const w of v) if (!__isHole(w)) out.push(w); } else out.push(v); } return out; }
function __any_flat(x: unknown, a: unknown[]): unknown { return __flatten(__listOf(x, "flat"), a.length > 0 ? __asNumber(a[0]) : 1); }
function __any_reduce(x: unknown, a: unknown[]): unknown { const it = __iteratorIn(x); if (it !== null) { const f = (sum: unknown, v: unknown, i: number) => __call(a[0], [sum, v, i]); return a.length > 1 ? __iter_reduce(it, f, a[1]) : __iter_reduce1(it, f); } const list = __listOf(x, "reduce"), n = list.length; let i = 0; if (a.length < 2 && n === 0) throw new TypeError("Reduce of empty array with no initial value"); let sum: unknown = a[1]; if (a.length < 2) { i = __firstOf(list); sum = list[i++]; } for (; i < n; i++) { const k = i; if (!__isHole(list[k])) sum = __call(a[0], [sum, list[k], k, x]); } return sum; }
function __any_reduceRight(x: unknown, a: unknown[]): unknown { const list = __listOf(x, "reduceRight"), n = list.length; let i = 0; if (a.length < 2 && n === 0) throw new TypeError("Reduce of empty array with no initial value"); let sum: unknown = a[1]; if (a.length < 2) { i = __lastOf(list); sum = list[i]; i = n - i; } for (; i < n; i++) { const k = n - 1 - i; if (!__isHole(list[k])) sum = __call(a[0], [sum, list[k], k, x]); } return sum; }
function __any_includes(x: unknown, a: unknown[]): unknown { const from = __numberAt(a, 1, 0); if (typeof x === "string") return x.includes(__textAt(a, 0), from); return __listOf(x, "includes").includes(__argument(a, 0), from); }
function __any_indexOf(x: unknown, a: unknown[]): unknown { const from = __numberAt(a, 1, 0); if (typeof x === "string") return x.indexOf(__textAt(a, 0), from); return __listOf(x, "indexOf").indexOf(__argument(a, 0), from); }
function __any_lastIndexOf(x: unknown, a: unknown[]): unknown { if (typeof x === "string") return x.lastIndexOf(__textAt(a, 0), __numberAt(a, 1, Infinity)); return __listOf(x, "lastIndexOf").lastIndexOf(__argument(a, 0), a.length > 1 ? __numberAt(a, 1, 0) : Infinity); }
function __any_join(x: unknown, a: unknown[]): unknown { return __listOf(x, "join").map((v) => __kind(v) < 2 ? "" : __text(v)).join(a.length > 0 && a[0] !== undefined ? __text(a[0]) : ","); }
function __any_slice(x: unknown, a: unknown[]): unknown { const from = __numberAt(a, 0, 0), to = __numberAt(a, 1, Infinity); if (typeof x === "string") return x.slice(from, to); return __listOf(x, "slice").slice(from, to); }
function __any_concat(x: unknown, a: unknown[]): unknown { if (typeof x === "string") { let s: string = x; for (const v of a) s += __text(v); return s; } const out: unknown[] = []; __joinTo(out, __listOf(x, "concat")); for (const v of a) { if (Array.isArray(v)) __joinTo(out, __itemsOf(v)); else out.push(v); } return out; }
function __joinTo(out: unknown[], list: unknown[]): void { for (const v of list) { out.push(v); if (__isHole(v)) __makeHole(out, out.length - 1); } }
function __any_at(x: unknown, a: unknown[]): unknown { const i = __numberAt(a, 0, 0); if (typeof x === "string") return x.at(i); return __listOf(x, "at").at(i); }
function __any_keys(x: unknown, a: unknown[]): unknown { const out: unknown[] = []; for (let i = 0; i < __listOf(x, "keys").length; i++) out.push(i); return out.values(); }
function __any_values(x: unknown, a: unknown[]): unknown { return __listOf(x, "values").values(); }
function __any_entries(x: unknown, a: unknown[]): unknown { const out: unknown[] = [], list = __listOf(x, "entries"); for (let i = 0; i < list.length; i++) { const e: unknown[] = [i]; e.push(list[i]); out.push(e); } return out.values(); }
function __any_toUpperCase(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "toUpperCase"); return s.toUpperCase(); }
function __any_toLowerCase(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "toLowerCase"); return s.toLowerCase(); }
function __any_trim(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "trim"); return s.trim(); }
function __any_trimStart(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "trimStart"); return s.trimStart(); }
function __any_trimEnd(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "trimEnd"); return s.trimEnd(); }
function __any_startsWith(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "startsWith"); return s.startsWith(__textAt(a, 0), __numberAt(a, 1, 0)); }
function __any_endsWith(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "endsWith"); return s.endsWith(__textAt(a, 0), __numberAt(a, 1, Infinity)); }
function __any_charAt(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "charAt"); return s.charAt(__numberAt(a, 0, 0)); }
function __any_charCodeAt(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "charCodeAt"); return s.charCodeAt(__numberAt(a, 0, 0)); }
function __any_codePointAt(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "codePointAt"); return s.codePointAt(__numberAt(a, 0, 0)); }
function __any_repeat(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "repeat"); return s.repeat(__numberAt(a, 0, 0)); }
function __any_padStart(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "padStart"); return s.padStart(__numberAt(a, 0, 0), a.length > 1 && a[1] !== undefined ? __text(a[1]) : " "); }
function __any_padEnd(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "padEnd"); return s.padEnd(__numberAt(a, 0, 0), a.length > 1 && a[1] !== undefined ? __text(a[1]) : " "); }
function __any_substring(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "substring"); return s.substring(__numberAt(a, 0, 0), __numberAt(a, 1, Infinity)); }
function __any_trimLeft(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "trimLeft"); return s.trimStart(); }
function __any_trimRight(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "trimRight"); return s.trimEnd(); }
function __any_substr(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "substr"); return s.substr(__numberAt(a, 0, 0), __numberAt(a, 1, Infinity)); }
function __any_normalize(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "normalize"); return s.normalize(a.length > 0 && a[0] !== undefined ? __text(a[0]) : "NFC"); }
function __any_toLocaleUpperCase(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "toLocaleUpperCase"); return s.toUpperCase(); }
function __any_toLocaleLowerCase(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "toLocaleLowerCase"); return s.toLowerCase(); }
function __any_isWellFormed(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "isWellFormed"); return s.isWellFormed(); }
function __any_toWellFormed(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "toWellFormed"); return s.toWellFormed(); }
function __any_copyWithin(x: unknown, a: unknown[]): unknown { const list = __listOf(x, "copyWithin"); return __any_put_all(x, [...list].copyWithin(__numberAt(a, 0, 0), __numberAt(a, 1, 0), __numberAt(a, 2, Infinity))); }
function __any_put_all(x: unknown, all: unknown[]): unknown { for (let i = 0; i < all.length; i++) __putAt(x, i, all[i]); return x; }
function __any_toReversed(x: unknown, a: unknown[]): unknown { return [...__listOf(x, "toReversed")].reverse(); }
function __any_toSorted(x: unknown, a: unknown[]): unknown { const list = [...__listOf(x, "toSorted")], by = __argument(a, 0); if (by === undefined) return list.sort(); return list.sort((p, q) => __valueToNumber(__call(by, [p, q]))); }
function __any_toSpliced(x: unknown, a: unknown[]): unknown { const list = [...__listOf(x, "toSpliced")]; if (a.length === 0) return list; list.splice(__numberAt(a, 0, 0), a.length > 1 ? __numberAt(a, 1, 0) : Infinity, ...a.slice(2)); return list; }
function __any_with(x: unknown, a: unknown[]): unknown { const list = [...__listOf(x, "with")], n = list.length, k = Math.trunc(__numberAt(a, 0, 0)), i = k < 0 ? n + k : k; if (!(i >= 0 && i < n)) throw new RangeError("Invalid index : " + k); list[i] = __argument(a, 1); return list; }
function __any_toLocaleString(x: unknown, a: unknown[]): unknown { if (typeof x === "number") return x.toLocaleString(a.length > 0 && a[0] !== undefined ? __text(a[0]) : "en-US"); if (__kind(x) === 6) return __listOf(x, "").map((v) => __kind(v) < 2 ? "" : __text(__any_toLocaleString(v, a))).join(","); return __text(x); }
function __any_localeCompare(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "localeCompare"); return s.localeCompare(__textAt(a, 0)); }
function __splitAny(s: string, by: unknown, n?: unknown): string[] { return __any_split(s, n === undefined ? [by] : [by, n]) as string[]; }
function __searchAny(s: string, of: unknown): number { return __re_search(s, of instanceof RegExp ? of : new RegExp(of === undefined ? "" : __text(of))); }
function __any_split(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "split"); const by = __argument(a, 0), n = __numberAt(a, 1, 4294967295) >>> 0; let out: string[] = [s]; if (by instanceof RegExp) out = s.split(by); else if (by !== undefined) out = s.split(__text(by)); return n < out.length ? out.slice(0, n) : out; }
function __any_replace(x: unknown, a: unknown[]): unknown { return __replaceAny(__stringOf(x, "replace"), __argument(a, 0), __argument(a, 1), false); }
function __any_replaceAll(x: unknown, a: unknown[]): unknown { return __replaceAny(__stringOf(x, "replaceAll"), __argument(a, 0), __argument(a, 1), true); }
function __replaceAny(s: string, of: unknown, by: unknown, all: boolean): string {
  const calls = __kind(by) === 5;
  if (of instanceof RegExp) {
    if (!calls) return __re_replace(s, of, all, __text(by));
    return __re_replace(s, of, all, (m: RegExpMatchArray): string => {
      const args: unknown[] = [];
      for (const g of m.items) args.push(g);
      args.push(m.index, m.input);
      if (m.groups !== undefined) args.push(m.groups);
      return __text(__call(by, args));
    });
  }
  const what = __text(of);
  if (!calls) return all ? s.replaceAll(what, __text(by)) : s.replace(what, __text(by));
  const parts: string[] = [];
  let from = 0, at = s.indexOf(what);
  while (at >= 0) {
    parts.push(s.slice(from, at), __text(__call(by, [what, at, s])));
    from = at + what.length;
    const next = at + Math.max(what.length, 1);
    if (!all || next > s.length) break;
    at = s.indexOf(what, next);
  }
  parts.push(s.slice(from));
  return parts.join("");
}
function __any_match(x: unknown, a: unknown[]): unknown {
  const s = __stringOf(x, "match"), of = __argument(a, 0);
  if (of instanceof RegExp) return of.global ? __re_matches(s, of) : of.exec(s);
  return new RegExp(of === undefined ? "" : __text(of)).exec(s);
}
function __any_search(x: unknown, a: unknown[]): unknown { const s = __stringOf(x, "search"), of = __argument(a, 0); return __re_search(s, of instanceof RegExp ? of : new RegExp(of === undefined ? "" : __text(of))); }
function __any_matchAll(x: unknown, a: unknown[]): unknown {
  const s = __stringOf(x, "matchAll"), of = __argument(a, 0), out: unknown[] = [];
  for (const m of __re_matchAll(s, of instanceof RegExp ? of : new RegExp(of === undefined ? "" : __text(of), "g"))) out.push(m);
  return __iterate(out);
}
function __any_toFixed(x: unknown, a: unknown[]): unknown { if (typeof x !== "number") throw __noMethod(x, "toFixed"); return a.length > 0 ? x.toFixed(__asNumber(a[0])) : x.toFixed(); }
function __any_toPrecision(x: unknown, a: unknown[]): unknown { if (typeof x !== "number") throw __noMethod(x, "toPrecision"); return a.length > 0 ? x.toPrecision(__asNumber(a[0])) : x.toPrecision(); }
function __any_toExponential(x: unknown, a: unknown[]): unknown { if (typeof x !== "number") throw __noMethod(x, "toExponential"); return a.length > 0 ? x.toExponential(__asNumber(a[0])) : x.toExponential(); }
function __any_toString(x: unknown, a: unknown[]): unknown { if (typeof x === "number" && a.length > 0) return x.toString(__asNumber(a[0])); return __text(x); }
function __any_valueOf(x: unknown, a: unknown[]): unknown { return x; }
function __any_hasOwnProperty(x: unknown, a: unknown[]): unknown { return __hasKey(x, __textAt(a, 0)); }
function __any_call(x: unknown, a: unknown[]): unknown { if (typeof x !== "function") throw __noMethod(x, "call"); return __callThis(x, a[0], a.slice(1)); }
function __any_bind(x: unknown, a: unknown[]): unknown { if (typeof x !== "function") throw __noMethod(x, "bind"); return __bindThis(x, a[0], a.slice(1)); }
function __any_apply(x: unknown, a: unknown[]): unknown { if (typeof x !== "function") throw __noMethod(x, "apply"); return __callThis(x, a[0], a.length > 1 ? __itemsOf(a[1]) : []); }
// `a` is the key and the value.
// Arrays have room for all of their elements, also for holes.
function __notFar(more: number): void { if (more > 100000000) throw new RangeError("an array with a gap of " + more + " elements is not supported yet"); }
function __any___put(x: unknown, a: unknown[]): unknown {
  //%p x = __asProxy(x);
  //%p if (x instanceof __Proxy) { x.__write(__keyText(a[0]), a[1]); return undefined; }
  const kind = __kind(x), k = a[0], v = a[1];
  if (kind < 2) throw new TypeError("Cannot set properties of " + (kind === 0 ? "null" : "undefined") + " (setting '" + __text(k) + "')");
  if (kind === 6) {
    const n = __size(x);
    if (typeof k === "number" && k >= 0 && k < n && Math.floor(k) === k) { __putAt(x, k, v === undefined ? undefined : v); return undefined; }
    const key = __keyText(k);
    if (key === "length") {
      for (let i = n; i > __asNumber(v); i--) __popOf(x);
      __notFar(__asNumber(v) - n);
      for (let i = n; i < __asNumber(v); i++) { __pushTo(x, undefined); __putAt(x, i, __hole()); }
      return undefined;
    }
    if (__isIndex(key) && __small(key) < n) { __putAt(x, __small(key), v === undefined ? undefined : v); return undefined; }
    if (__isIndex(key)) {
      __notFar(Number(key) - n);
      for (let i = n; i < __small(key); i++) { __pushTo(x, undefined); __putAt(x, i, __hole()); }
      __pushTo(x, v);
      return undefined;
    }
    //%r __setNamed(x, key, a.slice(1)); return undefined;
    throw new TypeError("cannot store in " + key + " of an array of " + n);
  }
  __setNamed(x, __keyText(k), a.slice(1));
  return undefined;
}
// The element of a typed array that `x[k]` is, or one that none has.
function __elementKey(k: unknown): number {
  if (typeof k === "number") return k >= 0 && Math.floor(k) === k ? k : 2147483647;
  const key = __keyText(k);
  return __isIndex(key) ? __small(key) : 2147483647;
}
function __popOf(x: any): void { x.pop(); }
function __pushTo(x: any, v: unknown): void { x.push(v); }
function __setMember(x: unknown, key: string, a: unknown[]): unknown { return __any___put(x, [key, a[0]]); }
//%r // The properties with names that the program gave its arrays.
//%r function __isNumbers(name: string): boolean { return name === "Buffer" || (name.endsWith("Array") && " Uint8Array Uint8ClampedArray Uint16Array Uint32Array Int8Array Int16Array Int32Array Float32Array Float64Array BigInt64Array BigUint64Array ".includes(" " + name + " ")); }
//%r // Objects whose properties with names are in a table of their own: those of
//%r // the language, whose types have only what the language gives them.
//%r function __opaque(x: unknown): boolean { return __kind(x) === 7 && !__isRecord(x) && !(x instanceof __Symbol); }
//%r const __onLists: WeakMap<any, any> = new WeakMap<any, any>();
//%r let __anyOn = false;
//%r function __shownShort(name: string): boolean { return " WeakMap WeakSet Promise Generator AsyncGenerator __ArrayValues __Letters ".includes(" " + name + " "); }
//%r function __putOnList(x: any, key: string, v: unknown): void { __anyOn = true; let t = __onLists.get(x); if (t === undefined) { const o: Record<string, unknown> = {}; t = o; __onLists.set(x, o); } (t as Record<string, unknown>).__put(key, v); }
//%r function __onList(x: any, key: string): unknown { const t = __onLists.get(x); return t === undefined ? undefined : (t as Record<string, unknown>).__get(key); }
//%d // `x[i]` for an `i` that is `NaN` or below 0, which programs can store in.
//%d function __belowList(x: unknown, i: number): unknown { return __onList(x, __text(i)); }
function __setNamed(x: unknown, key: string, a: unknown[]): unknown {
  //%p x = __asProxy(x);
  //%r if (__kind(x) === 6) { __putOnList(x, key, a[0]); return undefined; }
  //%p if (x instanceof __Proxy) { x.__write(key, a[0]); return undefined; }
  //%5 if (__overSet(x, key, a[0])) return undefined;
  if (__isRecord(x)) { (x as Record<string, unknown>).__put(key, a[0]); return undefined; }
  //%c if (__kind(x) === 5 && __classStore(__classNumber(x), key, a[0])) return undefined;
  //%z if (__kind(x) === 5 && __inheritedSet(x, key, x, a[0])) return undefined;
  //%q if (__kind(x) === 5 && key !== "name" && key !== "length" && __classMember(__classNumber(x), key) === undefined) { __giveOwn(x, key, a[0]); return undefined; }
  //%B if (key === "stack" && x instanceof Error) { x.stack = __text(a[0]); return undefined; }
  //%6 const late = __kind(x) === 7 ? __moreOf(x) : undefined;
  //%6 if (late !== undefined && late.__special && late.__has(key)) { late.__put(key, a[0]); return undefined; }
  if (__kind(x) === 7) {
    const n = __size(x);
    //%g let table = -1;
    for (let i = 0; i < n; i++) {
      const slot = __slotAt(x, i);
      if (slot === key) { __putAt(x, i, a[0]); return undefined; }
      //%g if (slot === "__more") table = i;
    }
    //%s if (__setterNamed(x, key, a[0])) return undefined;
    //%g if (table >= 0) {
    //%g   const more = __valueAt(x, table);
    //%g   if (more === undefined) __putAt(x, table, new __Record<unknown>());
    //%g   if (__tablePut(more === undefined ? __valueAt(x, table) as Record<string, unknown> : more as Record<string, unknown>, key, a[0])) return undefined;
    //%g }
  }
  //%r if (__opaque(x)) { __putOnList(x, key, a[0]); return undefined; }
  throw new TypeError("cannot add property " + key + ": the object has only those of its type" + (__kind(x) === 7 ? ", " + __typeName(x) : ""));
}
//%6 // `late_accessors.rs`: the names whose every use asks for getters.
//%6 const __lateNames = "";
//%6 function __lateGet(x: unknown, key: string): any { const v = __property(x, key); return v === undefined && __kind(x) === 7 ? __methodNamed(x, key) : v; }
//%6 function __lateSet(x: unknown, key: string, v: unknown): any {
//%w //%6 if (__lateHas(x, key) && !__hasSlot(x, key) && !(__moreOf(x) as Record<string, unknown>).__has(key)) for (let at = (__moreOf(x) as Record<string, unknown>).__behind; at !== null; at = at.__behind) if (at.__has(key)) { if (at.__setter(key, x, v)) return v; break; }
//%6   __any___put(x, [key, v]);
//%6   return v;
//%6 }
//%6 function __hasSlot(x: unknown, key: string): boolean { const n = __size(x); for (let i = 0; i < n; i++) if (__slotAt(x, i) === key) return true; return false; }
//%6 // Whether `x`, an instance of a class, or its prototype got `key` as the
//%6 // program ran, and the call of a method for which that is so.
//%6 function __lateHas(x: unknown, key: string): boolean {
//%6   if (__kind(x) !== 7 || __isRecord(x)) return false;
//%6   const more = __moreOf(x);
//%w //%6 if (more !== undefined && __isLate(x, key)) return true;
//%6   return more !== undefined && more.__has(key);
//%6 }
//%6 function __lateCall(x: unknown, key: string, a: unknown[]): any {
//%6   const f = __lateGet(x, key);
//%6   if (typeof f !== "function") throw new TypeError("x." + key + " is not a function");
//%6   return __callThis(f, x, a);
//%6 }
//%6 // Whether `x`, an instance of a class, got the getter or setter.
//%6 function __lateDefined(x: unknown, key: string, d: __Defined): boolean {
//%6   if (__kind(x) !== 7 || __isRecord(x)) return false;
//%6   const n = __size(x);
//%6   let table = -1, own = false;
//%6   for (let i = 0; i < n; i++) { const slot = __slotAt(x, i); if (slot === "__more") table = i; if (slot === key) own = true; }
//%6   if (table < 0 || (own && !__lateNames.includes("," + key + ","))) return false;
//%6   if (__valueAt(x, table) === undefined) __putAt(x, table, new __Record<unknown>());
//%6   const more = __valueAt(x, table) as Record<string, unknown>;
//%6   more.__define(key, d);
//%6   more.__self = x;
//%6   return true;
//%6 }
//%g // The properties that an object has besides those of its class.
//%g function __moreOf(x: unknown): Record<string, unknown> | undefined { const more = __tableOf(x); return more === undefined ? undefined : more as Record<string, unknown>; }
//%w // The methods that `P.prototype[k] = f` gave the class with each name.
//%w const __protos: Map<string, Record<string, unknown>> = new Map<string, Record<string, unknown>>();
//%w function __protoTable(name: string): Record<string, unknown> { let t = __protos.get(name); if (t === undefined) { t = {}; __protos.set(name, t); } return t; }
//%w // `of` stands for the function that made the class, as often as it runs.
//%w function __protoPut(name: string, key: unknown, v: any, of?: unknown): any {
//%w   __protoTable(name).__put(__keyText(key), v);
//%w   if (of !== undefined) {
//%w     let t = __protoMakers.get(of);
//%w     if (t === undefined) { t = {}; __protoMakers.set(of, t); __protoOwn.add(t); __protoNames.set(t, name); }
//%w     t.__put(__keyText(key), v);
//%w   }
//%w   return v;
//%w }
//%w // The tables in it.
//%w const __protoOwn: Set<unknown> = new Set<unknown>();
//%w const __protoMakers: Map<unknown, Record<string, unknown>> = new Map<unknown, Record<string, unknown>>();
//%w // `x` is made by a class that the function of `of` made.
//%w function __protoHere(x: unknown, of: unknown): void {
//%w   const more = __moreOf(x), t = __protoMakers.get(of);
//%w   if (more === undefined || t === undefined || more.__behind === null) return;
//%w   //%5 __epoch = (__epoch + 1) | 0;
//%w   if (t.__behind === null) t.__behind = more.__behind;
//%w   if (t.__behind === more.__behind) more.__behind = t;
//%w }
// `line` has the names of the classes that `P` extends after its own.
//%w function __protoLine(line: string): Record<string, unknown> {
//%w   const old = __protoLines.get(line);
//%w   if (old !== undefined) return old;
//%w   const at = line.indexOf(","), name = at < 0 ? line : line.slice(0, at), t = __protoTable(name);
//%w   __protoNames.set(t, name);
//%w   //%5 __epoch = (__epoch + 1) | 0;
//%w   if (at >= 0) t.__behind = __protoLine(line.slice(at + 1));
//%w   __protoLines.set(line, t);
//%w   return t;
//%w }
//%w const __protoLines: Map<string, Record<string, unknown>> = new Map<string, Record<string, unknown>>();
//%w const __protoNames: Map<Record<string, unknown>, string> = new Map<Record<string, unknown>, string>();
//%w // What the prototypes of these classes got while the program runs.
//%w function __protoGot(line: string, key: string, x?: unknown): unknown {
//%w   const more = x === undefined || __protoMakers.size === 0 ? undefined : __moreOf(x);
//%w   for (const name of line.split(",")) {
//%w     let t = __protos.get(name);
//%w     if (more !== undefined) for (let at = more.__behind; at !== null; at = at.__behind) if (__protoOwn.has(at) && __protoNames.get(at) === name) { t = at; break; }
//%w     if (t !== undefined && t.__has(key)) return t.__get(key);
//%w   }
//%w   return undefined;
//%w }
//%w function __superNow(f: any, older: (args: any[]) => any, self: any, args: any[]): any { return f === undefined ? older(args) : f.apply(self, args); }
//%w function __patches(x: string): string { return x; }
//%w function __moreOn(line: string, x: unknown): Record<string, unknown> { const t: Record<string, unknown> = {}; return __moreTo(t, line, x); }
//%w function __moreTo(t: Record<string, unknown> | undefined, line: string, x: unknown): Record<string, unknown> {
//%w   if (t === undefined) return __moreOn(line, x);
//%w   //%5 __epoch = (__epoch + 1) | 0;
//%w   t.__behind = __protoLine(line);
//%w //%6 t.__self = x;
//%w   return t;
//%w }
//%w // Lets the program store in what stands for `P.prototype`, but not what the
//%w // class has already.
//%w function __protoOpen(name: string, p: any, taken: string[]): void {
//%w   const own: Record<string, unknown> = p instanceof __Proxy ? p.__t : p;
//%w   //%5 __epoch = (__epoch + 1) | 0;
//%w   own.__late = __protoTable(name);
//%w   own.__taken = taken;
//%w }
//%g // What `x` has besides the properties `names`, for an object of a type with
//%g // these that is made from it.
//%g function __extras(x: unknown, names: string, n: number): Record<string, unknown> | undefined {
//%g   // `n` properties that are always there, and no others.
//%g   if (n > 0 && __typeName(x) === "__Record" && __valueAt(x, 2) === null && __size(__valueAt(__valueAt(x, 0), 0)) === n) return undefined;
//%g   let out: Record<string, unknown> | undefined = undefined;
//%g   for (const k of __keysOf(x)) {
//%g     if (names.includes("," + k + ",")) continue;
//%g     if (out === undefined) out = {};
//%g     out.__put(k, __property(x, k));
//%g   }
//%g   return out;
//%g }
//%g // `more` with what an object that is spread has in its table, but for the
//%g // properties `names`.
//%g function __spreadExtras(more: Record<string, unknown> | undefined, table: Record<string, unknown> | undefined, names: string): Record<string, unknown> | undefined {
//%g   if (table === undefined) return more;
//%g   let out: Record<string, unknown> | undefined = more;
//%g   for (const k of table.__keys()) {
//%g     if (names.includes("," + k + ",")) continue;
//%g     if (out === undefined) out = {};
//%g     out.__put(k, table.__get(k));
//%g   }
//%g   return out;
//%g }
//%g function __tableGet(more: Record<string, unknown> | undefined, key: string): unknown { return more === undefined ? undefined : more.__get(key); }
//%g // A method of an object that a program replaces in some.
//%g function __methodNow(x: unknown, key: string, of: string): unknown { return __tableUnder(__moreOf(x), key, of); }
//%g // `of` names the classes that declare method `key`: such a method hides what
//%g // the prototypes above got.
//%g function __tableUnder(more: Record<string, unknown> | undefined, key: string, of: string): unknown {
//%g   if (more === undefined) return undefined;
//%w   if (!more.__has(key)) {
//%w     for (let at = more.__behind; at !== null; at = at.__behind) {
//%w       if (at.__has(key)) break;
//%w       const name = __protoNames.get(at);
//%w       if (name !== undefined && of.includes("," + name + ",")) return undefined;
//%w     }
//%w   }
//%g   return more.__get(key);
//%g }
//%g function __tableNear(more: Record<string, unknown> | undefined, key: string, name: number): unknown { return more === undefined ? undefined : more.__getNear(key, name); }
//%g function __tablePut(more: Record<string, unknown> | undefined, key: string, v: unknown): boolean {
//%g   if (more === undefined) return false;
//%g   more.__put(key, v);
//%g   return true;
//%g }
function __any___remove(x: unknown, a: unknown[]): unknown {
  //%p x = __asProxy(x);
  const key = __keyText(a[0]);
  //%p if (x instanceof __Proxy) return x.__remove(key);
  if (__isRecord(x)) return (x as Record<string, unknown>).__remove(key);
  if (!__hasKey(x, key)) return true;
  if (__kind(x) === 6 && key !== "length") {
    __any___put(x, [key, undefined]);
    if (__isIndex(key)) __putAt(x, __small(key), __hole());
    return true;
  }
  //%q const own = __kind(x) === 5 ? __ownOf(x) : null;
  //%q if (own !== null && own.__has(key)) return own.__remove(key);
  //%r const onX = __onLists.get(x);
  //%r if (onX !== undefined && (onX as Record<string, unknown>).__has(key)) return (onX as Record<string, unknown>).__remove(key);
  if (__kind(x) === 7) {
    const n = __size(x);
    for (let i = 0; i < n; i++) if (__keyAt(x, i) === key && __optionalAt(x, i)) { __putAt(x, i, undefined); return true; }
    //%g const more = __moreOf(x);
    //%g if (more !== undefined && more.__has(key)) return more.__remove(key);
  }
  throw new TypeError("cannot delete " + key + ": the object always has it");
}
function __indexed(x: unknown, k: unknown): unknown {
  //%d if (typeof k === "number" && !(k >= 0 && Math.floor(k) === k) && __kind(x) === 6) return __belowList(x, k);
  if (typeof k === "number" && __kind(x) === 6) return k >= 0 && k < __size(x) && Math.floor(k) === k ? __valueAt(x, k) : undefined;
  //%l if (typeof k === "number" && x instanceof __List) { const l = x.__l; return k >= 0 && k < l.length && Math.floor(k) === k ? l[k] : undefined; }
  //%L if (typeof k === "number" && __isListed(x)) { const l = __ownItems(x); if (l !== x) return k >= 0 && k < __size(l) && Math.floor(k) === k ? __valueAt(l, k) : undefined; }
  //%a if (typeof k === "number" && x instanceof __Typed) return k >= 0 && k < x.length && Math.floor(k) === k ? x.__num(k) : undefined;
  //%1 if (typeof k === "number" && x instanceof __BigTyped) return k >= 0 && k < x.length && Math.floor(k) === k ? x.__big(k) : undefined;
  const key = __keyText(k);
  //%C if (key === "@iterator") return (x as any)[Symbol.iterator];
  const v = __property(x, key);
  return v === undefined ? __methodNamed(x, key) : v;
}
// `Object.assign(x, ...from)`.
// `Object.assign(...all)`
function __assignList(all: any[]): any { return __assignAny(all[0], all.slice(1)); }
function __assignAny(x: unknown, from: unknown[]): unknown {
  //%G for (const f of from) __mayAssign(x, f);
  for (const f of from) if (__kind(f) > 1) for (const k of __isRecord(f) ? (f as Record<string, unknown>).__all() : __keysOf(f)) __any___put(x, [k, __property(f, k)]);
  //%3 for (const f of from) if (__kind(f) > 1 && !__isRecord(f)) for (const [k, v] of __symbolSlots(f)) __any___put(x, [k, v]);
  return x;
}
function __keysOfText(s: string): string[] { return s.split("").map((_, i) => "" + i); }
function __valuesOfText(s: string): string[] { return s.split(""); }
function __entriesOfText(s: string): [string, unknown][] {
  const out: [string, unknown][] = [];
  for (let i = 0; i < s.length; i++) out.push(["" + i, s.charAt(i)]);
  return out;
}
function __valuesOf(x: unknown): unknown[] { return __namesOf(x).map((k) => __property(x, k)); }
function __entriesOf(x: unknown): [string, unknown][] {
  const out: [string, unknown][] = [];
  for (const k of __namesOf(x)) out.push([k, __property(x, k)]);
  return out;
}
function __valuesAs<X, T>(x: X): T[] { return __namesOf(x).map((k) => __property(x, k) as T); }
function __takeSet<T>(x: unknown): Set<T> {
  const out = new Set<T>();
  for (const v of __itemsOf(x)) out.add(v as T);
  return out;
}
// An `any` that can be iterated, where the type of its items is given.
async function* __itemsAsync<T>(x: any): AsyncGenerator<T, void, unknown> {
  const each = __async_each(x);
  let over = false;
  try {
    while (true) {
      over = true;
      const r = await each.next();
      if (r.done === true) return;
      over = false;
      yield r.value as T;
    }
  } finally { if (!over) await each.return(); }
}
function __takePromise<T>(x: unknown): Promise<T> {
  if (!(x instanceof __Awaited)) throw new TypeError("a value that is no promise is used as one");
  return __promise_as<T>(x);
}
function __takeAsync<T>(x: unknown): AsyncIterable<T> { return __itemsAsync<T>(x); }
function* __itemsIn<T>(x: any): Generator<T, void, unknown> { for (const v of x) yield v as T; }
function __takeIterable<T>(x: unknown): Iterable<T> { return __itemsIn<T>(x); }
function __iterates(x: unknown): boolean {
  if (typeof x === "string" || __kind(x) === 6) return true;
  return __kind(x) === 7 && (__collection(x) !== "" || __kind(__ownItems(x)) === 6 || __property(x, "@iterator") !== undefined);
}
function __takeMap<K, V>(x: unknown): Map<K, V> {
  const out = new Map<K, V>();
  for (const e of __itemsOf(x)) out.set(__valueAt(e, 0) as K, __valueAt(e, 1) as V);
  return out;
}
function __itemsAs<X, T>(x: X): T[] { return __itemsOf(x).map((v) => v as T); }
function __entriesAs<X, T>(x: X): [string, T][] {
  const out: [string, T][] = [];
  for (const k of __namesOf(x)) out.push([k, __property(x, k) as T]);
  return out;
}
// (A `Record` as the type of `to` would put that class in every program.)
function __fromAny(entries: unknown): unknown {
  const out: any = {};
  for (const e of __itemsOf(entries)) out[__text(__property(e, "0"))] = __property(e, "1");
  return out;
}
function __restOf(x: unknown, ...names: string[]): unknown {
  const out: any = {};
  for (const k of __keysOf(x)) if (!names.includes(k)) out[k] = __property(x, k);
  //%3 for (const [k, v] of __symbolSlots(x)) if (!names.includes(k)) __setNamed(out, k, [v]);
  return out;
}
// The `x` of `{ ...x }`, where nothing has no properties.
function __spreadable(x: unknown): unknown { return x === undefined || x === null ? {} : x; }
function __spreadInto(to: unknown, x: unknown): void {
  if (typeof x === "string") { for (let i = 0; i < x.length; i++) __setNamed(to, "" + i, [x.charAt(i)]); return; }
  //%a if (x instanceof __Typed) { for (let i = 0; i < x.length; i++) __setNamed(to, "" + i, [x.__num(i)]); return; }
  //%1 if (x instanceof __BigTyped) { for (let i = 0; i < x.length; i++) __setNamed(to, "" + i, [x.__big(i)]); return; }
  if (__kind(x) >= 4) for (const k of __keysOf(x)) __setNamed(to, k, [__property(x, k)]);
  //%3 if (__kind(x) === 7) for (const [k, v] of __symbolSlots(x)) __setNamed(to, k, [v]);
}

// `x.key` for an `any`.
// `x.key` that is only looked at, and the function for a method `key` of the
// language.
function __propertyOrMethod(x: unknown, key: string, method: unknown): unknown {
  const v = __property(x, key);
  return v === undefined && __hasMethod(x, key) ? method : v;
}
// `x.hasOwnProperty` as a value, where `v` is what `x` has of its own.
function __orOfObject(x: unknown, v: unknown, f: unknown): any {
  if (v !== undefined || __kind(x) < 2) return v;
  //%b if (__isRecord(x) && (x as Record<string, unknown>).__bare) return v;
  return f;
}
function __ownOrOfObject(x: unknown, key: string, f: unknown): any { return __orOfObject(x, __property(x, key), f); }
// `modules.rs` adds the names.
function __hasMethod(x: any, key: string): boolean {
  return false;
}
//%p // Whether the prototype of class `of` of the language is known to lack `key`.
//%5 function __namesInPrototype(of: string): string {
//%5   if (of === "Map") return "get set has delete clear entries forEach keys size values getOrInsert getOrInsertComputed";
//%5   return of === "Set" ? "has add delete difference clear entries forEach intersection isSubsetOf isSupersetOf isDisjointFrom size symmetricDifference union values keys" : "";
//%5 }
//%p function __notInPrototype(of: string, key: string): boolean {
//%p   if (key === "constructor") return false;
//%p   if (of.endsWith("Error") && of !== "Error") return key !== "name" && key !== "message" && __notInPrototype("Error", key);
//%p   if (of !== "Array" && of !== "TypedArray" && of.endsWith("Array")) return key !== "BYTES_PER_ELEMENT" && __notInPrototype("TypedArray", key);
//%p   let own = "";
//%p   if (of === "Object") own = " __defineGetter__ __defineSetter__ hasOwnProperty __lookupGetter__ __lookupSetter__ isPrototypeOf propertyIsEnumerable toString valueOf __proto__ toLocaleString ";
//%p   if (of === "Function") own = " length name apply bind call toString arguments caller ";
//%p   if (of === "Array") own = " length at concat copyWithin fill find findIndex findLast findLastIndex lastIndexOf pop push reverse shift unshift slice sort splice includes indexOf join keys entries values forEach filter flat flatMap map every some reduce reduceRight toReversed toSorted toSpliced with toLocaleString toString ";
//%p   if (of === "String") own = " length anchor at big blink bold charAt charCodeAt codePointAt concat endsWith fontcolor fontsize fixed includes indexOf isWellFormed italics lastIndexOf link localeCompare match matchAll normalize padEnd padStart repeat replace replaceAll search slice small split strike sub substr substring sup startsWith toString toWellFormed trim trimStart trimLeft trimEnd trimRight toLocaleLowerCase toLocaleUpperCase toLowerCase toUpperCase valueOf ";
//%p   if (of === "Number") own = " toExponential toFixed toPrecision toString valueOf toLocaleString ";
//%p   if (of === "Boolean") own = " toString valueOf ";
//%p   if (of === "BigInt") own = " toLocaleString toString valueOf ";
//%p   if (of === "Symbol") own = " toString valueOf description ";
//%p   if (of === "Date") own = " toString toDateString toTimeString toISOString toUTCString toGMTString getDate setDate getDay getFullYear setFullYear getHours setHours getMilliseconds setMilliseconds getMinutes setMinutes getMonth setMonth getSeconds setSeconds getTime setTime getTimezoneOffset getUTCDate setUTCDate getUTCDay getUTCFullYear setUTCFullYear getUTCHours setUTCHours getUTCMilliseconds setUTCMilliseconds getUTCMinutes setUTCMinutes getUTCMonth setUTCMonth getUTCSeconds setUTCSeconds valueOf getYear setYear toJSON toLocaleString toLocaleDateString toLocaleTimeString toTemporalInstant ";
//%p   if (of === "RegExp") own = " exec dotAll flags global hasIndices ignoreCase multiline source sticky unicode unicodeSets compile toString test ";
//%p   if (of === "Map") own = " get set has delete clear entries forEach keys size values getOrInsert getOrInsertComputed ";
//%p   if (of === "Set") own = " has add delete difference clear entries forEach intersection isSubsetOf isSupersetOf isDisjointFrom size symmetricDifference union values keys ";
//%p   if (of === "WeakMap") own = " delete get set has getOrInsert getOrInsertComputed ";
//%p   if (of === "WeakSet") own = " delete has add ";
//%p   if (of === "Promise") own = " then catch finally ";
//%p   if (of === "Stream") return key !== "pipe" && __notInPrototype("EventEmitter", key);
//%p   if (of === "EventEmitter") own = " on once off emit addListener removeListener removeAllListeners listenerCount listeners rawListeners eventNames prependListener prependOnceListener setMaxListeners getMaxListeners _eventsCount ";
//%p   if (of === "Error") own = " name message toString ";
//%p   if (of === "ArrayBuffer") own = " byteLength slice maxByteLength resizable resize transfer transferToFixedLength detached ";
//%p   if (of === "DataView") own = " buffer byteLength byteOffset getInt8 setInt8 getUint8 setUint8 getInt16 setInt16 getUint16 setUint16 getInt32 setInt32 getUint32 setUint32 getFloat32 setFloat32 getFloat64 setFloat64 getBigInt64 setBigInt64 getBigUint64 setBigUint64 getFloat16 setFloat16 ";
//%p   if (of === "TypedArray") own = " buffer byteLength byteOffset length entries keys values at copyWithin every fill filter find findIndex findLast findLastIndex forEach includes indexOf join lastIndexOf map reverse reduce reduceRight set slice some sort subarray toReversed toSorted with toLocaleString toString ";
//%p   if (own === "") return false;
//%p   if (key.startsWith("@")) return key.startsWith("@@:for:");
//%p   return !own.includes(" " + key + " ") && (of === "Object" || __notInPrototype("Object", key));
//%p }
//%5 function __ofFunction(f: unknown, key: string): unknown {
//%5   if (key === "call") return (t?: unknown, ...a: unknown[]): unknown => __callThis(f, t, a);
//%5   if (key === "apply") return (t?: unknown, a?: any): unknown => { const all: unknown[] = []; if (a !== undefined && a !== null) for (let i = 0; i < a.length; i++) all.push(a[i]); return __callThis(f, t, all); };
//%5   return (t?: unknown, ...a: unknown[]): unknown => (...b: unknown[]): unknown => __callThis(f, t, a.concat(b));
//%5 }
function __refused(text: string): void { throw new TypeError(text); }
function __property(x: unknown, key: string): unknown {
  //%p x = __asProxy(x);
  //%p if (x instanceof __Proxy) return x.__read(key, x);
  //%5 if (__isRecord(x) && __recordInherits(x, key)) return key === "__proto__" ? __protoOf(x, __constructorOf(x)) : __sharedBy(x, key);
  if (__isRecord(x)) return (x as Record<string, unknown>).__get(key);
  //%p if (x instanceof __Prototype && !x.__plain && key === "isPrototypeOf" && typeof x.__of !== "string") { const f: any = x.__of; return (v: any) => typeof v === "object" && v !== null && __isInstance(v, f); }
  //%5 if (x instanceof __Prototype && !x.__plain && (__bases.has(x.__of) || __typeNamed(x.__of) === "Stream" || __typeNamed(x.__of) === "EventEmitter") && __notInPrototype(__functionName(x.__of), key)) return undefined;
  //%p if (x instanceof __Prototype && !x.__plain && __notInPrototype(typeof x.__of === "string" ? x.__of.slice(3) : __isNative(x.__of) ? __functionName(x.__of) : "", key)) return undefined;
  //%p if (x instanceof __Prototype && !x.__plain && (key === "name" || key === "message") && __typeNamed(x.__of).endsWith("Error")) return key === "name" ? __typeNamed(x.__of) : "";
  //%5 // `typeof x.constructor.prototype.next`
  //%5 if (x instanceof __Prototype && !x.__plain && (typeof x.__of === "string" ? x.__of : __functionName(x.__of)).endsWith("Generator") && (key === "next" || key === "return" || key === "throw")) return (...a: any[]): any => { const t: any = __takeThis(); return key === "next" ? t.next(...a) : key === "return" ? t.return(...a) : t.throw(...a); };
  //%5 // A symbol of the program.
  //%5 if (x instanceof __Prototype && !x.__plain && (key.startsWith("@@:") || key.endsWith("%own"))) return undefined;
  //%5 if (x instanceof __Prototype && !x.__plain && key !== "constructor" && key !== "size" && !key.startsWith("@") && !__ofObject(key) && (__typeNamed(x.__of) === "Map" || __typeNamed(x.__of) === "Set")) return __ofCollection(key);
  //%5 if (x instanceof __Prototype && !x.__plain && key !== "constructor" && __ofObject(key) && (__typeNamed(x.__of) === "Map" || __typeNamed(x.__of) === "Set")) return __ofAll(key);
  //%5 if (x instanceof __Prototype && !x.__plain && __kind(x.__of) === 5 && " Writable Readable Duplex Transform PassThrough ".includes(" " + __functionName(x.__of) + " ") && " pipe unpipe write end destroy read push pause resume cork uncork ".includes(" " + key + " ")) return __ofStreams(__functionName(x.__of) === "Writable" ? "Writable" : "Readable", key);
  //%p //%f if (x instanceof __Prototype && key.endsWith("Slice") && (typeof x.__of === "string" ? x.__of.slice(3) : __functionName(x.__of)) === "Buffer") return (from?: any, to?: any): any => { const t: any = __takeThis(); return new Buffer(t.buffer as ArrayBuffer, t.byteOffset as number, t.byteLength as number).toString(key.slice(0, -5), from, to); };
  //%p if (x instanceof __Prototype && !x.__plain && key !== "constructor") throw new TypeError("`" + key + "` of the prototype of `" + (typeof x.__of === "string" ? x.__of.slice(3) : __functionName(x.__of)) + "` is not supported yet");
  //%5 if (__overHere(x, key)) return __overRead(x, key);
  const kind = __kind(x);
  if (kind < 2) throw new TypeError("Cannot read properties of " + (kind === 0 ? "null" : "undefined") + " (reading '" + (key.startsWith("@") && key.endsWith("terator") ? "Symbol(Symbol." + key.slice(1) + ")" : key) + "')");
  if (key === "length") {
    if (typeof x === "string") return x.length;
    if (kind === 6) return __size(x);
  }
  //%C if (key === "@iterator" && (kind === 6 || typeof x === "string")) return __listIterator(x);
  //%q const own = kind === 5 ? __ownOf(x) : null;
  //%z if (own !== null && (own.__has(key) || own.__under !== undefined && key !== "name" && key !== "length")) return own.__read(key, x);
  //%q if (own !== null && own.__has(key)) return own.__get(key);
  //%Q if (own !== null && own.__up !== undefined && key !== "name" && key !== "length" && key !== "prototype" && __classMember(__classNumber(x), key) === undefined) return __property(own.__up, key);
  //%5 if (kind === 5 && key === "prototype" && __opens(x)) return __ownProto(x);
  //%p if (kind === 5 && key === "prototype" && __isNative(x) && __functionHas(x, key)) { const p = __classMember(__classNumber(x), key); return p === undefined ? __prototype(x) : p; }
  //%5 if (kind === 5 && (key === "apply" || key === "call" || key === "bind") && __classMember(__classNumber(x), key) === undefined) return __ofFunction(x, key);
  //%W if (x instanceof __WrappedText && __isIndex(key)) { const s = x.__v as string; return __small(key) < s.length ? s.charAt(__small(key)) : undefined; }
  if (kind === 5) return key === "name" ? __functionName(x) : key === "length" ? __functionLength(x) : __classMember(__classNumber(x), key);
  if (typeof x === "string") return __isIndex(key) && __small(key) < x.length ? x.charAt(__small(key)) : undefined;
  //%r if (kind === 6 && !__isIndex(key)) return __onList(x, key);
  if (kind === 6) return __isIndex(key) && __small(key) < __size(x) ? __valueAt(x, __small(key)) : undefined;
  const name = __typeName(x);
  //%T if (key === "size" && (name === "Map" || name === "Set")) { const m: any = x; return m.size; }
  //%6 const late = __moreOf(x);
  //%6 if (late !== undefined && late.__special && late.__has(key)) return late.__read(key, x);
  //%w //%6 if (__lateHas(x, key) && !__hasSlot(x, key)) return __moreOf(x)!.__get(key);
  if (name !== "__Record") {
    if ((key === "length" || __isIndex(key)) && name !== "ArrayBuffer") {
      // A match, or a typed array.
      const items = name === "RegExpMatchArray" || name === "RegExpIndicesArray" ? __fieldOf(x, "items") : __ownItems(x);
      if (__kind(items) === 6) return key === "length" ? __size(items) : __small(key) < __size(items) ? __valueAt(items, __small(key)) : undefined;
    }
    //%r if (__anyOn && __opaque(x) && __fieldOf(x, key) === undefined) { const t = __onLists.get(x); if (t !== undefined && (t as Record<string, unknown>).__has(key)) return (t as Record<string, unknown>).__get(key); }
    //%g const more = __fieldOf(x, key) === undefined ? __moreOf(x) : undefined;
    //%g if (more !== undefined && (key !== "stack" || !(x instanceof Error))) return __tableGet(more, key);
    if (key === "stack" && x instanceof Error) return x.stack;
    return __fieldOf(x, key);
  }
  for (const p of __pairs(x)) if (p[0] === key) return p[1];
  return undefined;
}

// `modules.rs` adds the names of methods, if some are computed.
function __methodNamed(x: any, key: string): unknown {
  return undefined;
}

// An `unknown` as an array or a record (`takes.rs`).
function __takeArray<T>(x: unknown): T[] {
  // A match gives its groups.
  if (__kind(x) === 7) x = __ownItems(x);
  if (__kind(x) !== 6) throw new TypeError(__text(x) + " is not an array");
  const out: T[] = [], n = __size(x);
  for (let i = 0; i < n; i++) out.push(__valueAt(x, i) as T);
  return out;
}

function __takeRecord<T>(x: unknown): Record<string, T> {
  const out: Record<string, T> = {};
  if (__typeName(x) === "__Record") for (const p of __pairs(x)) out[p[0]] = p[1] as T;
  else for (const k of __keysOf(x)) out[k] = __fieldOf(x, k) as T;
  return out;
}

// --- JSON. The messages are those of V8.

class __JsonParser {
  text: string;
  at: number = 0;
  keys: string[] = new Array<string>(64).fill("");
  constructor(text: string) { this.text = text; }

  // The next character that is not white space, or -1.
  next(): number {
    const s = this.text, n = s.length;
    let i = this.at;
    if (i < n) { const c = s.charCodeAt(i); if (c > 32) return c; }
    while (i < n) {
      const c = s.charCodeAt(i);
      if (c !== 32 && c !== 10 && c !== 13 && c !== 9) { this.at = i; return c; }
      i++;
    }
    this.at = n;
    return -1;
  }

  where(at: number): string {
    let line = 1, start = 0;
    for (let i = 0; i < at; i++) {
      const c = this.text.charCodeAt(i);
      if (c === 10 || c === 13) {
        if (c === 13 && i + 1 < at && this.text.charCodeAt(i + 1) === 10) i++;
        line++;
        start = i + 1;
      }
    }
    return " in JSON at position " + at + " (line " + line + " column " + (at - start + 1) + ")";
  }

  // What is wrong at `this.at`: `expected` if there is anything there.
  unexpected(expected: string): SyntaxError {
    const s = this.text, at = this.at, n = s.length;
    if (expected !== "") return new SyntaxError(expected + this.where(at));
    if (at >= n) return new SyntaxError("Unexpected end of JSON input");
    const c = s.charCodeAt(at);
    if (c === 34) return new SyntaxError("Unexpected string" + this.where(at));
    if (c === 45 || (c >= 48 && c <= 57)) return new SyntaxError("Unexpected number" + this.where(at));
    if (s === "NaN" || s === "Infinity" || s === "undefined" || s === "[object Object]") return new SyntaxError("\"" + s + "\" is not valid JSON");
    let around = "\"" + s + "\"";
    if (n > 20) {
      const from = at < 10 ? 0 : at - 10, to = at >= n - 10 ? n : at + 10;
      around = (from > 0 ? "..." : "") + "\"" + s.slice(from, to) + "\"" + (to < n ? "..." : "");
    }
    return new SyntaxError("Unexpected token '" + s.charAt(at) + "', " + around + " is not valid JSON");
  }

  value(): unknown {
    const c = this.next();
    if (c === 34) return this.string();
    if (c === 123) return this.object();
    if (c === 91) return this.array();
    if (c === 45 || (c >= 48 && c <= 57)) return this.number(c);
    if (c === 116) { this.word("true"); return true; }
    if (c === 102) { this.word("false"); return false; }
    if (c === 110) { this.word("null"); return null; }
    throw this.unexpected("");
  }

  word(w: string): void {
    if (__jsonSame(this.text, this.at, w)) { this.at += w.length; return; }
    for (let i = 0; i < w.length; i++) {
      if (this.at >= this.text.length || this.text.charCodeAt(this.at) !== w.charCodeAt(i)) throw this.unexpected("");
      this.at++;
    }
  }

  digits(): number {
    const s = this.text, n = s.length, from = this.at;
    let i = from;
    while (i < n) { const c = s.charCodeAt(i); if (c < 48 || c > 57) break; i++; }
    this.at = i;
    return i - from;
  }

  number(first: number): number {
    const s = this.text, n = s.length, from = this.at;
    const whole = __jsonInt(s, from);
    if (whole === whole) { this.at = __jsonEnd(); return whole; }
    let i = from, c = first, value = 0;
    if (c === 45) {
      i++;
      c = i < n ? s.charCodeAt(i) : -1;
      if (c < 48 || c > 57) { this.at = i; throw this.unexpected("No number after minus sign"); }
    }
    if (c === 48) {
      i++;
      if (i < n && s.charCodeAt(i) >= 48 && s.charCodeAt(i) <= 57) { this.at = i; throw this.unexpected(""); }
    } else while (i < n) {
      c = s.charCodeAt(i);
      if (c < 48 || c > 57) break;
      value = value * 10 + (c - 48);
      i++;
    }
    this.at = i;
    c = i < n ? s.charCodeAt(i) : 0;
    if (c !== 46 && c !== 101 && c !== 69 && i - from < 16) return first === 45 ? -value : value;
    if (c === 46) {
      this.at++;
      if (this.digits() === 0) throw new SyntaxError("Unterminated fractional number" + this.where(this.at));
      c = this.at < n ? s.charCodeAt(this.at) : 0;
    }
    if (c === 101 || c === 69) {
      this.at++;
      c = this.at < n ? s.charCodeAt(this.at) : 0;
      if (c === 43 || c === 45) this.at++;
      if (this.digits() === 0) throw new SyntaxError("Exponent part is missing a number" + this.where(this.at));
    }
    const x = __readNumber(s, from, this.at);
    return x === x ? x : __toNumber(s.slice(from, this.at));
  }

  // The same names come again and again, mostly.
  key(): string {
    const s = this.text, from = this.at + 1, to = __jsonScan(s, from), n = to - from;
    if (n === 0 || to >= s.length || s.charCodeAt(to) !== 34) return this.string();
    const at = (n * 7 + s.charCodeAt(from) * 3 + s.charCodeAt(to - 1)) & 63, old = this.keys[at];
    if (old.length === n && __jsonSame(s, from, old)) { this.at = to + 1; return old; }
    return this.keys[at] = this.string();
  }

  string(): string {
    const s = this.text, n = s.length;
    let from = this.at + 1, i = from, out = "";
    while ((i = __jsonScan(s, i)) < n) {
      const c = s.charCodeAt(i);
      if (c === 34) {
        this.at = i + 1;
        return out === "" ? s.slice(from, i) : out + s.slice(from, i);
      }
      if (c < 32) throw new SyntaxError("Bad control character in string literal" + this.where(i));
      out += s.slice(from, i);
      i++;
      if (i >= n) { this.at = n; throw this.unexpected(""); }
      const e = s.charCodeAt(i);
      if (e === 110) out += "\n";
      else if (e === 34 || e === 92 || e === 47) out += s.charAt(i);
      else if (e === 116) out += "\t";
      else if (e === 114) out += "\r";
      else if (e === 98) out += "\b";
      else if (e === 102) out += "\f";
      else if (e === 117) {
        let code = 0;
        for (let k = 0; k < 4; k++) {
          i++;
          const h = i < n ? s.charCodeAt(i) : 0, d = h >= 48 && h <= 57 ? h - 48 : (h | 32) >= 97 && (h | 32) <= 102 ? (h | 32) - 87 : -1;
          if (d < 0) throw new SyntaxError("Bad Unicode escape" + this.where(i));
          code = code * 16 + d;
        }
        out += String.fromCharCode(code);
      } else throw new SyntaxError("Bad escaped character" + this.where(i));
      i++;
      from = i;
    }
    throw new SyntaxError("Unterminated string" + this.where(n));
  }

  array(): unknown[] {
    const out: unknown[] = [];
    this.at++;
    if (this.next() === 93) { this.at++; return out; }
    while (true) {
      out.push(this.value());
      const c = this.next();
      this.at++;
      if (c === 93) return out;
      if (c !== 44) { this.at--; throw this.unexpected("Expected ',' or ']' after array element"); }
    }
  }

  object(): Record<string, unknown> {
    const out: Record<string, unknown> = {};
    this.at++;
    let c = this.next();
    if (c === 125) { this.at++; return out; }
    if (c !== 34) throw this.unexpected("Expected property name or '}'");
    while (true) {
      const key = this.key();
      if (this.next() !== 58) throw this.unexpected("Expected ':' after property name");
      this.at++;
      out.__put(key, this.value());
      c = this.next();
      if (c === 125) { this.at++; return out; }
      if (c !== 44) throw this.unexpected("Expected ',' or '}' after property value");
      this.at++;
      if (this.next() !== 34) throw this.unexpected("Expected double-quoted property name");
    }
  }

  // What `reads.rs` calls to read a value of a type. Where the text has
  // something else, `wrong` leaves for `__jsonAs`.
  wrong(): void { throw new SyntaxError(""); }
  aNull(): boolean {
    if (this.next() !== 110) return false;
    this.word("null");
    return true;
  }
  aNumber(): number {
    const c = this.next();
    if (c !== 45 && (c < 48 || c > 57)) this.wrong();
    return this.number(c);
  }
  aString(): string {
    if (this.next() !== 34) this.wrong();
    return this.string();
  }
  aBoolean(): boolean {
    const c = this.next();
    if (c === 116) { this.word("true"); return true; }
    if (c !== 102) this.wrong();
    this.word("false");
    return false;
  }
  // The start of an object, and whether a property follows.
  open(): boolean {
    if (this.next() !== 123) this.wrong();
    this.at++;
    const c = this.next();
    if (c === 125) { this.at++; return false; }
    if (c !== 34) this.wrong();
    return true;
  }
  another(): boolean {
    const c = this.next();
    this.at++;
    if (c === 125) return false;
    if (c !== 44 || this.next() !== 34) this.wrong();
    return true;
  }
  isKey(name: string): boolean {
    const to = __jsonKey(this.text, this.at, name);
    if (to < 0) return false;
    this.at = to;
    return true;
  }
  // A property that the type does not have. One with an escape in its name
  // may be one that it has.
  skip(): void {
    const from = this.at, key = this.key();
    if (this.at - from !== key.length + 2 || this.next() !== 58) this.wrong();
    this.at++;
    this.value();
  }
  //%g skipInto(more: Record<string, unknown> | undefined): Record<string, unknown> {
  //%g   const from = this.at, key = this.key();
  //%g   if (this.at - from !== key.length + 2 || this.next() !== 58) this.wrong();
  //%g   this.at++;
  //%g   const out: Record<string, unknown> = more === undefined ? {} : more;
  //%g   out.__put(key, this.value());
  //%g   return out;
  //%g }
}

function __jsonArray<T>(p: __JsonParser): T[] {
  const out: T[] = [];
  if (p.next() !== 91) p.wrong();
  p.at++;
  if (p.next() === 93) { p.at++; return out; }
  while (true) {
    out.push(__jsonRead(p) as T);
    const c = p.next();
    p.at++;
    if (c === 93) return out;
    if (c !== 44) p.wrong();
  }
}

function __jsonAs<T>(text: string): T {
  const p = new __JsonParser(text);
  try {
    const v = __jsonRead(p) as T;
    if (p.next() < 0) return v;
  } catch { }
  return __JSON_parse(text) as T;
}

function __revive(key: string, x: unknown, f: (key: string, value: unknown) => unknown, of: unknown): unknown {
  if (__isRecord(x)) {
    const r = x as Record<string, unknown>;
    for (const k of r.__keys()) {
      const v = __revive(k, r.__get(k), f, x);
      if (v === undefined) r.__remove(k); else r.__put(k, v);
    }
  } else if (__kind(x) === 6) {
    const a = x as unknown[];
    for (let i = 0; i < a.length; i++) a[i] = __revive("" + i, a[i], f, x);
  }
  //%5 return __callThis(f, of, [key, x]);
  return f(key, x);
}

function __JSON_parse(text: string, reviver?: (key: string, value: unknown) => unknown): unknown {
  const p = new __JsonParser(text), v = p.value();
  if (p.next() >= 0) throw new SyntaxError("Unexpected non-whitespace character after JSON" + p.where(p.at).slice(8));
  if (reviver === undefined) return v;
  return __revive("", v, reviver, __onlyValue(v));
}

// What it writes is in one array (`json.rs`).
function __onlyValue(x: unknown): unknown { const of: Record<string, unknown> = {}; of[""] = x; return of; }
class __JsonWriter {
  gap: string = "";
  indent: string = "\n";
  only: string[] | null = null;
  replace: ((key: string, value: unknown) => unknown) | null = null;
  inside: unknown[] = [];
  // Where each of these is in the one before: a name, or an index.
  names: string[] = [];
  places: number[] = [];
  place: number = -1;

  circle(key: string, x: unknown): TypeError {
    const from = this.inside.indexOf(x), n = this.inside.length;
    const of = (i: number): string => {
      const v = this.inside[i];
      let name: string = __kind(v) === 6 ? "Array" : __typeName(v);
      //%5 if (name === "__Record") { const c: any = __constructorOf(v); if (typeof c === "function") name = __functionName(c); }
      return "object with constructor '" + (name === "" || name === "__Record" ? "Object" : name) + "'";
    };
    const step = (name: string, place: number): string => place < 0 ? "property '" + name + "'" : "index " + place;
    let out = "Converting circular structure to JSON\n    --> starting at " + of(from);
    for (let i = from + 1; i < n; i++) {
      if (i === from + 3 && i < n - 1) { out += "\n    |     ..."; i = n - 1; }
      out += "\n    |     " + step(this.names[i], this.places[i]) + " -> " + of(i);
    }
    return new TypeError(out + "\n    --- " + step(key, this.place) + " closes the circle");
  }

  // Whether JSON has a text for it.
  write(key: string, given: unknown): boolean {
    let x = given;
    let asked = false;
    //%p if (x instanceof __Proxy) { const of: any = x; if (typeof of.toJSON === "function") { x = of.toJSON(key); asked = true; } }
    //%p if (x instanceof __Proxy) x = x.__plain();
    //%S __lateJson();
    //%j if (!asked && __kind(x) === 7) { const of: any = x; if (typeof of.toJSON === "function") { x = of.toJSON(key); asked = true; } }
    //%z if (!asked && __isRecord(x) && (x as Record<string, unknown>).__under !== undefined) { const f: any = __property(x, "toJSON"); if (typeof f === "function") { x = __callThis(f, x, [key]); asked = true; } }
    if (!asked && __kind(x) === 7) x = __ownJson(x);
    //%R if (__isArguments(x)) x = __argumentsRecord(x);
    const f = this.replace;
    //%5 if (f !== null) { const at = this.inside.length; x = __callThis(f, at > 0 ? this.inside[at - 1] : __onlyValue(given), [key, x]); } else
    if (f !== null) x = f(key, x);
    //%n if (x instanceof __BigInt) throw new TypeError("Do not know how to serialize a BigInt");
    if (typeof x === "string") { __outQuoted(x); return true; }
    if (typeof x === "number") { if (x - x === 0) __outNumber(x); else __outText("null"); return true; }
    if (typeof x === "boolean") { __outText(x ? "true" : "false"); return true; }
    const kind = __kind(x);
    if (kind === 0) { __outText("null"); return true; }
    if (kind === 1 || kind === 5) return false;
    //%2 if (kind === 7 && __slotAt(x, 0) === "%call") return false;
    const name = kind === 6 ? "" : __typeName(x);
    if (name === "__Symbol") return false;
    if (this.inside.includes(x)) throw this.circle(key, x);
    this.inside.push(x);
    this.names.push(key);
    this.places.push(this.place);
    const outer = this.indent, pretty = this.gap !== "";
    if (pretty) this.indent += this.gap;
    let any = false;
    __outUnit(kind === 6 ? 91 : 123);
    if (kind === 6) {
      const n = __size(x);
      for (let i = 0; i < n; i++) {
        let key = this.replace === null ? "" : "" + i;
        //%j key = "" + i;
        if (i > 0) __outUnit(44);
        if (pretty) __outText(this.indent);
        this.place = i;
        if (!this.write(key, __valueAt(x, i))) __outText("null");
      }
      any = n > 0;
    } else if (this.only !== null) {
      for (const k of this.only) if (this.entry(k, __property(x, k), any)) any = true;
    } else if (name === "__Record") {
      for (const p of __pairs(x)) if (this.entry(p[0], p[1], any)) any = true;
    } else if (name !== "Map" && name !== "Set" && name !== "ArrayBuffer") {
      // Of a typed array.
      //%5 if (x instanceof Error && __hasOwnName(x) && this.entry("name", x.name, any)) any = true;
      const items = __ownItems(x), n = items === x ? __size(x) : 0;
      if (items !== x) for (let i = 0; i < __size(items); i++) if (this.entry("" + i, __valueAt(items, i), any)) any = true;
      for (let i = 0; i < n; i++) {
        const k = __keyAt(x, i);
        if (k !== "" && this.entry(k, __valueAt(x, i), any)) any = true;
      }
      //%g const more = __moreOf(x);
      //%g if (more !== undefined) for (const p of __pairs(more)) if (this.entry(p[0], p[1], any)) any = true;
    }
    //%r if (__anyOn && kind !== 6 && this.only === null) { const named = __onLists.get(x); if (named !== undefined) for (const p of __pairs(named)) if (this.entry(p[0], p[1], any)) any = true; }
    this.indent = outer;
    this.inside.pop();
    this.names.pop();
    this.places.pop();
    if (any && pretty) __outText(outer);
    __outUnit(kind === 6 ? 93 : 125);
    return true;
  }

  entry(key: string, value: unknown, any: boolean): boolean {
    const at = __outAt();
    if (any) __outUnit(44);
    if (this.gap !== "") __outText(this.indent);
    __outQuoted(key);
    __outUnit(58);
    this.place = -1;
    if (this.gap !== "") __outUnit(32);
    if (this.write(key, value)) return true;
    __outCut(at);
    return false;
  }
}

function __JSON_stringify(x: unknown, replacer?: ((key: string, value: unknown) => unknown) | (string | number)[] | null, space?: string | number | null): string {
  const w = new __JsonWriter();
  if (typeof space === "number") w.gap = " ".repeat(Math.max(0, Math.min(10, Math.floor(space))));
  else if (typeof space === "string") w.gap = space.slice(0, 10);
  if (typeof replacer === "function") w.replace = replacer;
  else if (replacer !== null && replacer !== undefined) w.only = replacer.map(k => "" + k);
  const at = __outAt();
  //%r if (!__anyOn)
  if (w.gap === "" && w.replace === null && w.only === null) {
    const quick = __jsonQuick(x);
    if (quick === 1) return __outTake(at);
    __outCut(at);
    if (quick === 0) return "undefined";
  }
  try {
    return w.write("", x) ? __outTake(at) : "undefined";
  } catch (e) {
    __outCut(at);
    throw e;
  }
}

// --- Promises, timers and the loop that runs them (promises.rs). ---

class __Timer {
  due: number;
  order: number;
  every: number;
  job: (() => void) | null;
  // Whether the program waits for it (`unref`).
  kept: boolean = true;
  constructor(due: number, order: number, every: number, job: () => void) {
    this.due = due; this.order = order; this.every = every; this.job = job;
  }
  before(t: __Timer): boolean { return this.due < t.due || (this.due === t.due && this.order < t.order); }
  hasRef(): boolean { return this.kept; }
  [Symbol.toPrimitive](): number { return this.order; }
  ref(): __Timer {
    if (!this.kept) { this.kept = true; if (this.job !== null) __loop.waiting++; }
    return this;
  }
  unref(): __Timer {
    if (this.kept) { this.kept = false; if (this.job !== null) __loop.waiting--; }
    return this;
  }
}

// What `AsyncLocalStorage`s hold for what runs now, and `job` for the same.
//%K let __context: Map<unknown, unknown> = new Map<unknown, unknown>();
//%K function __setContext(c: Map<unknown, unknown>): void { __context = c; }
//%K function __kept(job: () => void): () => void {
//%K   const own = __context;
//%K   return () => { const before = __context; __context = own; try { job(); } finally { __context = before; } };
//%K }

class __Loop {
  jobs: (() => void)[] = [];
  at: number = 0;
  // A heap, the first one to run at 0.
  timers: __Timer[] = [];
  // What `setImmediate` was given, for the next round and for this one.
  soon: __Timer[] = [];
  round: __Timer[] = [];
  // Timers that the program waits for.
  waiting: number = 0;
  made: number = 0;
  now: number = performance.now();
  rejected: __Awaited[] = [];
  // The async function that the last job went on with. While it runs, nothing
  // else is on the stack but the loop.
  top: __Awaited | null = null;
  // Of `process.nextTick`. All of them run, then all jobs, and again.
  ticks: (() => void)[] = [];
  ticking: boolean = true;

  add(job: () => void): void {
    //%K job = __kept(job);
    this.jobs.push(job);
  }
  tick(job: () => void): void {
    //%K job = __kept(job);
    this.ticks.push(job);
  }

  start(job: () => void, ms: number, repeat: boolean): __Timer {
    //%K job = __kept(job);
    const wait = ms >= 1 && ms <= 2147483647 ? ms : 1;
    const t = new __Timer(this.now + wait, this.made++, repeat ? wait : 0, job);
    this.waiting++;
    this.insert(t);
    return t;
  }

  insert(t: __Timer): void {
    const heap = this.timers;
    let i = heap.push(t) - 1;
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (!t.before(heap[up])) break;
      heap[i] = heap[up];
      i = up;
    }
    heap[i] = t;
  }

  first(): __Timer {
    const heap = this.timers, out = heap[0], t = heap.pop() as __Timer, n = heap.length;
    if (n === 0) return out;
    let i = 0;
    while (true) {
      let down = 2 * i + 1;
      if (down >= n) break;
      if (down + 1 < n && heap[down + 1].before(heap[down])) down++;
      if (!heap[down].before(t)) break;
      heap[i] = heap[down];
      i = down;
    }
    heap[i] = t;
    return out;
  }

  // One job, or one timer when there are no jobs; false when nothing is left.
  step(): boolean {
    if (this.ticking) {
      const tick = this.ticks.shift();
      if (tick !== undefined) { tick(); return true; }
      this.ticking = false;
    }
    if (this.at < this.jobs.length) {
      const job = this.jobs[this.at++];
      if (this.at >= 1024 && this.at * 2 >= this.jobs.length) {
        this.jobs = this.jobs.slice(this.at);
        this.at = 0;
      }
      job();
      return true;
    }
    if (this.ticks.length > 0) { this.ticking = true; return true; }
    if (this.rejected.length > 0) {
      const all = this.rejected;
      this.rejected = [];
      for (const p of all) if (!(p.root ?? p).handled) throw p.reason;
    }
    if (this.round.length > 0) {
      const t = this.round.shift() as __Timer;
      this.fire(t);
      return true;
    }
    if (this.timers.length > 0 && this.timers[0].due <= this.now) {
      const t = this.first();
      const every = t.every;
      if (every > 0 && t.job !== null) {
        const job = t.job;
        this.ticking = true;
        job();
        if (t.job !== null) { t.due = this.now + every; t.order = this.made++; this.insert(t); }
      } else {
        this.fire(t);
      }
      return true;
    }
    this.now = performance.now();
    const next = this.timers.length > 0 ? this.timers[0].due : Infinity;
    if (__receive() || next <= this.now) return true;
    if (this.soon.length > 0) {
      this.round = this.soon;
      this.soon = [];
      return true;
    }
    //%4 if (this.waiting <= 0 && !__inbox.end()) { __receive(); return true; }
    if (this.waiting <= 0) return false;
    __sleep(next - this.now);
    //%o if (__stuck()) __deadlocked();
    const now = performance.now();
    this.now = now < next ? next : now;
    return true;
  }

  fire(t: __Timer): void {
    this.ticking = true;
    const job = t.job;
    if (job === null) return;
    this.stop(t);
    job();
  }

  stop(t: __Timer): void {
    if (t.job !== null) { t.job = null; if (t.kept) this.waiting--; }
  }

  run(): void {
    while (this.step()) {}
    //%A __ending(-1);
  }

  // Forgets all that is left to do.
  clear(): void {
    this.jobs = [];
    this.ticks = [];
    this.at = 0;
    this.round = [];
    this.soon = [];
    this.timers = [];
    this.rejected = [];
    this.waiting = 0;
  }
}
const __loop: __Loop = new __Loop();

// What `process.on("exit", f)` was given runs once, when the program ends
// (`node/exits.ts`).
//%A let __atExit: ((code: number) => void) | null = null;
//%A function __setAtExit(f: (code: number) => void): void { __atExit = f; }
function __ending(code: number): void {
  //%A const f = __atExit;
  //%A if (f !== null) { __atExit = null; f(code); }
}

// --- Threads (threads.rs). ---

class __Shared {
  // What the threads that start now are for.
  starting: (() => void)[] = [];
  // The last `threadId`.
  ids: number = 0;
}
const __sharedState: __Shared = new __Shared();

// The jobs that other threads give to this one.
class __Inbox {
  at: number = __block();
  jobs: (() => void)[] = [];
  post(job: () => void): void {
    __lock(this.at + 200);
    this.jobs.push(job);
    __unlock(this.at + 200);
    __wake(this.at + 204);
  }
  // Whether its thread has nothing more to do.
  over: boolean = false;
  // Lets its thread see whether `p`, which another one rejected, is handled.
  looks(p: __Awaited): boolean {
    __lock(this.at + 200);
    const over = this.over;
    if (!over) this.jobs.push(() => { if (!(p.root ?? p).handled) __loop.rejected.push(p); });
    __unlock(this.at + 200);
    if (!over) __wake(this.at + 204);
    return !over;
  }
  // False if something came.
  end(): boolean {
    __lock(this.at + 200);
    const over = this.jobs.length === 0;
    this.over = over;
    __unlock(this.at + 200);
    return over;
  }
}
const __inbox: __Inbox = new __Inbox();

function __take(): boolean {
  const from = __inbox;
  if (!__posted(from.at + 204)) return false;
  __lock(from.at + 200);
  const jobs = from.jobs;
  from.jobs = [];
  __unlock(from.at + 200);
  for (const job of jobs) __loop.add(job);
  return true;
}

// The inbox of the thread that calls it.
function __here(): __Inbox { return __inbox; }

function __threadMain(): void {
  __lock(220);
  const job = __sharedState.starting.pop();
  __unlock(220);
  if (job !== undefined) job();
}
// When a thread has nothing left to do.
function __threadLeft(): void {
  //%o if (__last()) __deadlocked();
}

// Ends the program when every thread waits for another.
function __deadlocked(): void {
  console.error("Error: deadlock: all threads wait");
  __wasi_proc_exit(1);
}

function __go<T>(f: () => T | Promise<T>): Promise<T> {
  const home = __inbox;
  return new Promise<T>((resolve, reject) => {
    __lock(220);
    __sharedState.starting.push(() => {
      const run = async (): Promise<T> => f();
      // The thread stays until `f` is done.
      __loop.waiting++;
      run().then(
        (x) => { __loop.waiting--; home.post(() => { __loop.waiting--; resolve(x); }); },
        (e) => { __loop.waiting--; home.post(() => { __loop.waiting--; reject(e); }); },
      );
    });
    __unlock(220);
    if (__start() < 0) throw new Error("cannot start a thread");
    __loop.waiting++;
  });
}

function __setTimeout(job: () => void, ms: number = 1): __Timer { return __loop.start(job, ms, false); }
function __setInterval(job: () => void, ms: number = 1): __Timer { return __loop.start(job, ms, true); }
function __setImmediate(job: () => void): __Timer {
  //%K job = __kept(job);
  const t = new __Timer(0, 0, 0, job);
  __loop.waiting++;
  __loop.soon.push(t);
  return t;
}
function __clearTimeout(t?: unknown): void { if (t instanceof __Timer) __loop.stop(t); }
function __clearInterval(t?: unknown): void { if (t instanceof __Timer) __loop.stop(t); }
function __clearImmediate(t?: unknown): void { if (t instanceof __Timer) __loop.stop(t); }
function __queueMicrotask(job: () => void): void { __loop.add(job); }
function __bound1<A>(f: (a: A) => void, a: A): () => void { return () => f(a); }
function __bound2<A, B>(f: (a: A, b: B) => void, a: A, b: B): () => void { return () => f(a, b); }
// `setTimeout` and the others as values (`browser.rs`).
function __setTimeoutOf(f: (...args: any[]) => void, ms: number = 1, ...args: any[]): __Timer { return __setTimeout(() => { f(...args); }, ms); }
function __setIntervalOf(f: (...args: any[]) => void, ms: number = 1, ...args: any[]): __Timer { return __setInterval(() => { f(...args); }, ms); }
function __setImmediateOf(f: (...args: any[]) => void, ...args: any[]): __Timer { return __setImmediate(() => { f(...args); }); }
function __boundAll(f: any, args: any[]): () => void { return () => { f(...args); }; }
function __bound3<A, B, C>(f: (a: A, b: B, c: C) => void, a: A, b: B, c: C): () => void { return () => f(a, b, c); }

// A promise whatever its type is. The inspector knows the order of the fields.
class __Awaited {
  // 0 pending, 1 fulfilled, 2 rejected.
  state: number = 0;
  reason: unknown = undefined;
  handled: boolean = false;
  // The one that this is with another type: `handled` is that one's.
  root: __Awaited | null = null;
  // Whether it has got its value, perhaps another promise that is pending.
  locked: boolean = false;
  waits: (() => void)[] | null = null;
  // Promises that are this one with another type.
  same: (() => void) | null = null;
  // With threads: the one that made it, and those that wait where it is
  // another one, at the same places as in `waits`. A lock of that thread is
  // held for changes of `state`, `waits` and `same`.
  //%4 home: __Inbox = __here();
  //%4 others: (__Inbox | null)[] | null = null;
  // Whether it had its value before anybody could see it: no lock is needed.
  //%4 made: boolean = false;

  __any(): unknown { return undefined; }
  // Whether it is settled, for one that takes its value at once.
  __now(): boolean {
    //%4 if (this.made) return true;
    //%4 if (this.home !== __here()) return false;
    //%4 __lock(this.home.at + 236);
    const settled = this.state !== 0;
    //%4 __unlock(this.home.at + 236);
    if (settled) (this.root ?? this).handled = true;
    return settled;
  }
  // Runs `job` as a job once this is settled.
  __on(job: () => void): void {
    //%K job = __kept(job);
    (this.root ?? this).handled = true;
    //%4 if (this.made) { __loop.add(job); return; }
    //%4 __lock(this.home.at + 236);
    //%4 const settled = this.state !== 0;
    //%4 if (!settled) this.__wait_here(job);
    //%4 __unlock(this.home.at + 236);
    //%4 if (settled) __loop.add(job);
    //%4 if (this.home.at >= 0) return;
    if (this.state !== 0) { __loop.add(job); return; }
    if (this.waits === null) this.waits = [job]; else this.waits.push(job);
  }
  // The thread stays for what another one settles.
  //%4 __wait_here(job: () => void): void {
  //%4   const me = __here(), away = me !== this.home;
  //%4   let waits = this.waits;
  //%4   if (waits === null) this.waits = waits = [];
  //%4   waits.push(away ? () => { __loop.waiting--; job(); } : job);
  //%4   if (!away) return;
  //%4   __loop.waiting++;
  //%4   let others = this.others;
  //%4   if (others === null) this.others = others = [];
  //%4   while (others.length < waits.length - 1) others.push(null);
  //%4   others.push(me);
  //%4 }
  // Gives each job to the thread that waits.
  //%4 __tell(waits: (() => void)[], others: (__Inbox | null)[] | null): void {
  //%4   const me = __here();
  //%4   for (let i = 0; i < waits.length; i++) {
  //%4     const at = (others !== null && i < others.length ? others[i] : null) ?? this.home;
  //%4     if (at === me) __loop.add(waits[i]); else at.post(waits[i]);
  //%4   }
  //%4 }
  // Whether this one settles it. If so, it has the lock.
  //%4 __first(): boolean {
  //%4   __lock(this.home.at + 236);
  //%4   if (this.state === 0) return true;
  //%4   __unlock(this.home.at + 236);
  //%4   return false;
  //%4 }
  __settled(): void {
    const same = this.same, waits = this.waits;
    this.same = null;
    this.waits = null;
    //%4 const others = this.others;
    //%4 this.others = null;
    //%4 __unlock(this.home.at + 236);
    //%4 if (same !== null) same();
    //%4 if (waits !== null) this.__tell(waits, others);
    //%4 if (this.home.at >= 0) return;
    if (same !== null) same();
    if (waits !== null) for (const job of waits) __loop.add(job);
  }
  __reject(e: unknown): void {
    //%4 if (!this.__first()) return;
    if (this.state !== 0) return;
    this.locked = true;
    this.state = 2;
    this.reason = e;
    //%4 // The thread that made it may be about to handle it: that one looks once
    //%4 // its turn is over. If it has ended, this one does.
    //%4 if (this.home !== __here()) {
    //%4   this.__settled();
    //%4   if (!this.home.looks(this)) __loop.rejected.push(this);
    //%4   return;
    //%4 }
    if (!(this.root ?? this).handled) __loop.rejected.push(this);
    this.__settled();
  }
}

class Promise<T> extends __Awaited {
  value!: T;
  __body: (() => boolean) | null = null;
  __go: (() => void) | null = null;
  __result: unknown = undefined;

  constructor(run?: (resolve: (value?: T | Promise<T>) => void, reject: (reason?: unknown) => void) => void) {
    super();
    if (run) {
      try {
        run((v?: T | Promise<T>) => { if (!this.locked) this.__resolve(v); }, (e?: unknown) => { if (!this.locked) this.__reject(e); });
      } catch (e) {
        if (!this.locked) this.__reject(e);
      }
    }
  }
  __any(): unknown { return this.value; }
  __fulfill(v: T): void {
    //%4 if (!this.__first()) return;
    if (this.state !== 0) return;
    this.locked = true;
    this.state = 1;
    this.value = v;
    this.__settled();
  }
  // Settles this as `p` was.
  __adopt(p: __Awaited): void { if (p.state === 1) this.__fulfill(p.__any() as T); else this.__reject(p.reason); }
  // `v` is a `T` or a promise of one.
  __resolve(v: unknown): void {
    this.locked = true;
    //%h if (__thenable(v)) { __loop.add(() => __follow(v, this)); return; }
    if (v instanceof __Awaited) {
      const p: __Awaited = v;
      if (__same(p, this)) { this.__reject(new TypeError("Chaining cycle detected for promise #<Promise>")); return; }
      __loop.add(() => p.__on(() => this.__adopt(p)));
    } else {
      this.__fulfill(v as T);
    }
  }
  __taken(): T {
    if (this.state === 2) throw this.reason;
    return this.value;
  }
  then<U = T, V = U>(ok?: ((value: T) => U | Promise<U>) | null, bad?: ((reason: any) => V | Promise<V>) | null): Promise<U | V> {
    const p = new Promise<U | V>();
    this.__on(() => {
      try {
        if (this.state === 1) {
          if (ok) p.__resolve(ok(this.value)); else p.__resolve(this.__any());
        } else if (bad) {
          p.__resolve(bad(this.reason));
        } else {
          p.__reject(this.reason);
        }
      } catch (e) {
        p.__reject(e);
      }
    });
    return p;
  }
  catch<U = T>(bad?: ((reason: any) => U | Promise<U>) | null): Promise<T | U> {
    const p = new Promise<T | U>();
    this.__on(() => {
      try {
        if (this.state === 1) p.__resolve(this.__any());
        else if (bad) p.__resolve(bad(this.reason));
        else p.__reject(this.reason);
      } catch (e) {
        p.__reject(e);
      }
    });
    return p;
  }
  // Of an async function: its body is a closure that returns true when it has
  // got to an `await` (resume.rs).
  __start(body: () => boolean): void { this.__body = body; this.__step(); }
  __returned(v: T | Promise<T>): void { this.__result = v; }
  // Whether it has to leave. It can go on if the event loop called it, and
  // the job that would go on is the next one.
  __wait(p: __Awaited): boolean {
    if (__loop.top === this && __loop.at >= __loop.jobs.length && p.__now()) return false;
    if (this.__go === null) this.__go = () => { __loop.top = this; this.__step(); };
    p.__on(this.__go);
    return true;
  }
  __step(): void {
    const body = this.__body;
    if (body === null) return;
    try {
      if (body()) return;
      this.__body = null;
      this.__resolve(this.__result);
    } catch (e) {
      this.__body = null;
      this.__reject(e);
    }
  }
  finally(f?: (() => unknown) | null): Promise<T> {
    const p = new Promise<T>();
    this.__on(() => {
      if (!f) { p.__adopt(this); return; }
      try {
        // What `f` gives is waited for, and is not the value.
        const got = f();
        const wait = __promise_from<unknown>(got);
        const last = new Promise<T>();
        wait.__on(() => { if (wait.state === 1) last.__adopt(this); else last.__reject(wait.reason); });
        p.__resolve(last);
      } catch (e) {
        p.__reject(e);
      }
    });
    return p;
  }
}
type PromiseLike<T> = Promise<T>;
type DOMHighResTimeStamp = number;
type FrameRequestCallback = (time: number) => void;
type __RequestFrame = (callback: FrameRequestCallback) => number;
type __CancelFrame = (handle: number) => void;
function __absent(name: string): any { throw new ReferenceError(name + " is not defined"); }
function __requestFrame(): __RequestFrame { throw new ReferenceError("requestAnimationFrame is not defined"); }
function __cancelFrame(): __CancelFrame { throw new ReferenceError("cancelAnimationFrame is not defined"); }
type PromiseConstructorLike = (executor: (resolve: (value?: any) => void, reject: (reason?: any) => void) => void) => Promise<any>;
function __promiseMade(executor: (resolve: (value?: any) => void, reject: (reason?: any) => void) => void): Promise<any> { return new Promise<any>(executor); }
type PromiseWithResolvers<T> = { promise: Promise<T>; resolve: (value?: T | Promise<T>) => void; reject: (reason?: unknown) => void };

function __async_new<T>(): Promise<T> { return new Promise<T>(); }
function __same(a: unknown, b: unknown): boolean { return a === b; }
function __promise_new<T>(v: T): Promise<T> {
  const p = new Promise<T>();
  //%4 p.made = true;
  p.locked = true;
  p.state = 1;
  p.value = v;
  return p;
}
function __promise_rejected<T>(e?: unknown): Promise<T> {
  const p = new Promise<T>();
  p.__reject(e);
  return p;
}
function __promise_resolvers<T>(): PromiseWithResolvers<T> {
  const promise = new Promise<T>();
  return {
    promise,
    resolve: (v?: T | Promise<T>) => { if (!promise.locked) promise.__resolve(v); },
    reject: (e?: unknown) => { if (!promise.locked) promise.__reject(e); },
  };
}
// Copies whose items have wider types (`read_only.rs`).
function __mapAs<K, V, A, B>(from: Map<A, B> | null): Map<K, V> | null {
  if (from === null) return null;
  const out = new Map<K, V>();
  from.forEach((v, k) => { out.set(k as unknown as K, v as unknown as V); });
  return out;
}
// A `Record<string, V>` of which some properties have the types that they have
// in `S`. In the wasm it is a `__Record<V>`.
class __Named<V, S> extends __Record<V> {}
function __recordAs<V, A>(from: Record<string, A> | null): Record<string, V> | null {
  if (from === null) return null;
  const out: Record<string, V> = {};
  for (const k of Object.keys(from)) out[k] = from[k] as unknown as V;
  return out;
}
function __setAs<K, A>(from: Set<A> | null): Set<K> | null {
  if (from === null) return null;
  const out = new Set<K>();
  from.forEach((v) => { out.add(v as unknown as K); });
  return out;
}
// `p` with another type for its value.
function __promise_as<T>(p: __Awaited): Promise<T> {
  const out = new Promise<T>();
  out.root = p.root ?? p;
  //%4 if (!p.__first()) { out.__adopt(p); return out; }
  if (p.state !== 0) { out.__adopt(p); return out; }
  const more = p.same;
  p.same = () => { if (more !== null) more(); out.__adopt(p); };
  //%4 __unlock(p.home.at + 236);
  return out;
}
//%h function __thenable(v: any): boolean { return v !== null && typeof v === "object" && (!(v instanceof __Awaited) || __ownPromise(v)) && typeof v.then === "function"; }
//%h // Whether its class is one of the program that extends `Promise`, where `await`
//%h // and the like call its `then`.
//%h function __ownPromise(v: any): boolean { const name = __typeName(v); return name !== "Promise" && name !== "__Awaited"; }
//%h function __follow<T>(v: any, p: Promise<T>): void {
//%h   let once = false;
//%h   try {
//%h     v.then((x: any) => { if (!once) { once = true; p.__resolve(x); } }, (e: any) => { if (!once) { once = true; p.__reject(e); } });
//%h   } catch (e) { if (!once) { once = true; p.__reject(e); } }
//%h }
function __promise_from<T>(v: unknown): Promise<T> {
  //%h if (__thenable(v)) { const p = new Promise<T>(); __loop.add(() => __follow(v, p)); return p; }
  return v instanceof __Awaited ? __promise_as<T>(v) : __promise_new<T>(v as T);
}
function __promises<E>(xs: Iterable<E>): __Awaited[] {
  const out: __Awaited[] = [];
  for (const x of xs) {
    const v: unknown = x;
    //%h if (__thenable(v)) { out.push(__promise_from<unknown>(v)); continue; }
    if (v instanceof __Awaited) out.push(v); else out.push(__promise_new<unknown>(v));
  }
  return out;
}
// `await` outside functions.
function __await_now<T>(p: Promise<T>): T {
  if (__loop.at >= __loop.jobs.length && (!__loop.ticking || __loop.ticks.length === 0) && p.__now()) { __loop.ticking = false; return p.__taken(); }
  let done = false;
  p.__on(() => { done = true; });
  while (!done) if (!__loop.step()) throw new Error("unsettled top-level await");
  return p.__taken();
}

function __promise_tuple<T>(ps: __Awaited[], make: (values: unknown[]) => T): Promise<T> {
  const out = new Promise<T>();
  let left = ps.length;
  if (left === 0) out.__fulfill(make([]));
  for (const p of ps) {
    p.__on(() => {
      if (p.state === 2) { out.__reject(p.reason); return; }
      if (--left > 0 || out.state !== 0) return;
      const values: unknown[] = [];
      for (const q of ps) values.push(q.__any());
      out.__fulfill(make(values));
    });
  }
  return out;
}
function __Promise_all<T>(ps: __Awaited[]): Promise<T[]> {
  return __promise_tuple<T[]>(ps, (values) => {
    const out: T[] = [];
    for (const v of values) out.push(v as T);
    return out;
  });
}
function __Promise_race<T>(ps: __Awaited[]): Promise<T> {
  const out = new Promise<T>();
  for (const p of ps) p.__on(() => out.__adopt(p));
  return out;
}
interface PromiseFulfilledResult<T> { status: "fulfilled"; value: T; }
interface PromiseRejectedResult { status: "rejected"; reason: any; }
type PromiseSettledResult<T> = PromiseFulfilledResult<T> | PromiseRejectedResult;
function __Promise_allSettled<T>(ps: __Awaited[]): Promise<PromiseSettledResult<T>[]> {
  const out = new Promise<PromiseSettledResult<T>[]>();
  let left = ps.length;
  const finish = () => {
    const all: PromiseSettledResult<T>[] = [];
    for (const p of ps) {
      if (p.state === 1) all.push({ status: "fulfilled", value: p.__any() as T }); else all.push({ status: "rejected", reason: p.reason });
    }
    out.__fulfill(all);
  };
  if (left === 0) finish();
  for (const p of ps) p.__on(() => { if (--left === 0) finish(); });
  return out;
}
// Of promises of different types: `make` gives the tuple.
function __settled_tuple<T>(ps: __Awaited[], make: (ps: __Awaited[]) => T): Promise<T> {
  const out = new Promise<T>();
  let left = ps.length;
  for (const p of ps) p.__on(() => { if (--left === 0) out.__fulfill(make(ps)); });
  return out;
}
function __settled_one<T>(p: __Awaited): PromiseSettledResult<T> {
  return p.state === 1 ? { status: "fulfilled", value: p.__any() as T } : { status: "rejected", reason: p.reason };
}
class AggregateError extends Error {
  errors: unknown[];
  constructor(errors: Iterable<unknown>, message?: string, options?: { cause?: unknown }) { super(message, options); this.name = "AggregateError"; this.errors = [...errors]; }
}
function __Promise_any<T>(ps: __Awaited[]): Promise<T> {
  const out = new Promise<T>();
  let left = ps.length;
  const fail = () => {
    const errors: unknown[] = [];
    for (const p of ps) errors.push(p.reason);
    out.__reject(new AggregateError(errors, "All promises were rejected"));
  };
  if (left === 0) fail();
  for (const p of ps) p.__on(() => { if (p.state === 1) out.__fulfill(p.__any() as T); else if (--left === 0) fail(); });
  return out;
}

// What an `async function*` gives: calls of `next` wait for their turn.
class __Asked<T, R, N> {
  how: number;
  input: N | undefined;
  extra: unknown;
  promise: Promise<IteratorResult<T, R>> = new Promise<IteratorResult<T, R>>();
  constructor(how: number, input: N | undefined, extra: unknown) { this.how = how; this.input = input; this.extra = extra; }
}
class AsyncGenerator<T, R = any, N = any> {
  body: (() => boolean) | null = null;
  item!: T;
  result!: R | undefined;
  input: N | undefined = undefined;
  error: unknown = undefined;
  how: number = 0;
  started: boolean = false;
  done: boolean = false;
  running: boolean = false;
  // Whether the body stopped at a `yield`, not at an `await`.
  given: boolean = false;
  asked: __Asked<T, R, N>[] = [];

  __start(body: () => boolean): void { this.body = body; }
  __yielded(x: T): void { this.item = x; this.given = true; }
  __returned(x: R): void { this.result = x; }
  __stopped(): boolean { return this.how === 2; }
  __sent(): N {
    if (this.how === 1) { this.how = 0; throw this.error; }
    return this.input as N;
  }
  __wait(p: __Awaited): boolean { p.__on(() => this.__step()); return true; }
  __ask(how: number, input: N | undefined, extra: unknown): Promise<IteratorResult<T, R>> {
    const a = new __Asked<T, R, N>(how, input, extra);
    this.asked.push(a);
    if (!this.running) this.__serve();
    return a.promise;
  }
  __serve(): void {
    while (this.asked.length > 0 && !this.running) {
      const a = this.asked[0];
      if (a.how === 2) {
        // `return(v)` waits for `v`, whether anything is left to run or not.
        this.running = true;
        const p = __promise_from<unknown>(a.extra);
        p.__on(() => this.__comeBack(p));
        return;
      }
      if (this.done || (!this.started && a.how !== 0)) {
        this.done = true;
        this.asked.shift();
        if (a.how === 1) a.promise.__reject(a.extra);
        else a.promise.__fulfill({ value: undefined, done: true });
        continue;
      }
      this.how = a.how;
      this.input = a.input;
      if (a.how === 1) this.error = a.extra;
      this.started = true;
      this.running = true;
      this.__step();
    }
  }
  __comeBack(p: Promise<unknown>): void {
    if (this.done || !this.started) {
      this.__finish();
      const a = this.asked.shift() as __Asked<T, R, N>;
      if (p.state === 1) a.promise.__fulfill({ value: p.value as R | undefined, done: true }); else a.promise.__reject(p.reason);
      this.__serve();
      return;
    }
    this.input = undefined;
    if (p.state === 1) { this.how = 2; this.result = p.value as R | undefined; } else { this.how = 1; this.error = p.reason; }
    this.__step();
  }
  __step(): void {
    const body = this.body;
    if (body === null) return;
    let more = false;
    try {
      more = body();
    } catch (e) {
      this.__finish();
      (this.asked.shift() as __Asked<T, R, N>).promise.__reject(e);
      this.__serve();
      return;
    }
    if (more && !this.given) return;
    if (more) {
      this.given = false;
      this.running = false;
      (this.asked.shift() as __Asked<T, R, N>).promise.__fulfill({ value: this.item, done: false });
    } else {
      const r = this.result;
      this.__finish();
      (this.asked.shift() as __Asked<T, R, N>).promise.__fulfill({ value: r, done: true });
    }
    this.__serve();
  }
  __finish(): void { this.done = true; this.running = false; this.body = null; this.result = undefined; }
  //%H // The methods that the program gave it (`generator_methods.rs`).
  //%H __own: any[] = [undefined, undefined, undefined];
  //%H __ownStep(how: number, x: unknown): Promise<IteratorResult<T, R>> {
  //%H   const f = this.__own[how];
  //%H   __giveThis(f, this);
  //%H   const p: any = f(x);
  //%H   return __asStep(__promise_from<unknown>(p)) as Promise<IteratorResult<T, R>>;
  //%H }
  next(x?: N): Promise<IteratorResult<T, R>> {
    //%H if (this.__own[0] !== undefined) return this.__ownStep(0, x);
    return this.__ask(0, x, undefined);
  }
  return(x?: R): Promise<IteratorResult<T, R>> {
    //%H if (this.__own[2] !== undefined) return this.__ownStep(2, x);
    return this.__ask(2, undefined, x);
  }
  throw(e: unknown): Promise<IteratorResult<T, R>> {
    //%H if (this.__own[1] !== undefined) return this.__ownStep(1, e);
    return this.__ask(1, undefined, e);
  }
  [Symbol.asyncIterator](): AsyncGenerator<T, R, N> { return this; }
}
//%H function __genKey(key: string): number { return key === "next" ? 0 : key === "throw" ? 1 : 2; }
//%H function __genSet(x: any, key: string, f: any): any {
//%H   if (x instanceof AsyncGenerator) x.__own[__genKey(key)] = f; else x[key] = f;
//%H   return f;
//%H }
//%H function __genGet(x: any, key: string): any {
//%H   if (!(x instanceof AsyncGenerator)) return x[key];
//%H   const own = x.__own[__genKey(key)];
//%H   if (own !== undefined) return own;
//%H   // Programs only call these for `x`.
//%H   const how = __genKey(key);
//%H   return (v?: any) => x.__ask(how, how === 0 ? v : undefined, how === 0 ? undefined : v);
//%H }
// An `AsyncGenerator<T, number, undefined>` where the types of the last value
// and of what `next` takes are not given, as in `AsyncIterable<T>`.
class __AsyncAny<T, R, N> extends AsyncGenerator<T> {
  from: AsyncGenerator<T, R, N>;
  constructor(from: AsyncGenerator<T, R, N>) { super(); this.from = from; }
  __ask(how: number, input: any, extra: unknown): Promise<IteratorResult<T, any>> {
    const p = this.from.__ask(how, input as N | undefined, extra), out = new Promise<IteratorResult<T, any>>();
    p.__on(() => {
      if (p.state !== 1) { out.__reject(p.reason); return; }
      const r = p.value;
      if (r.done) out.__fulfill({ value: r.value, done: true }); else out.__fulfill({ value: r.value, done: false });
    });
    return out;
  }
}
function __async_any<T, R, N>(from: AsyncGenerator<T, R, N>): AsyncGenerator<T> { return new __AsyncAny<T, R, N>(from); }
interface AsyncIterator<T, R = any, N = any> { next(): Promise<IteratorResult<T, R>>; return?(): Promise<any>; }
interface AsyncIterable<T, R = any, N = any> { [Symbol.asyncIterator](): AsyncIterator<T, R, N>; }
type AsyncIterableIterator<T, R = any, N = any> = AsyncGenerator<T, R, N>;

// The end of something that is not async takes one more job, as its values do.
function __asyncDone<T>(out: Promise<IteratorResult<T>>): void {
  const p = __promise_from<unknown>(__ended);
  __ended = undefined;
  p.__on(() => { if (p.state === 1) out.__fulfill({ value: p.value, done: true }); else out.__reject(p.reason); });
}

// `for await` over things that are not async.
class __AsyncFrom<E, T> {
  from: __Iterator<E>;
  make: (x: E) => Promise<T>;
  constructor(from: __Iterator<E>, make: (x: E) => Promise<T>) { this.from = from; this.make = make; }
  next(): Promise<IteratorResult<T>> {
    const out = new Promise<IteratorResult<T>>();
    __ended = undefined;
    if (!this.from.__more()) { __asyncDone<T>(out); return out; }
    const make = this.make;
    const p = make(this.from.__value());
    p.__on(() => { if (p.state === 1) out.__fulfill({ value: p.value, done: false }); else out.__reject(p.reason); });
    return out;
  }
  return(): Promise<undefined> { this.from.__close(); return __promise_new<undefined>(undefined); }
}
// `for await` over an `any`.
// `got` with the type of a step of an iterator: it settles at the same time.
function __asStep(got: Promise<unknown>): Promise<IteratorResult<unknown>> {
  const out = new Promise<IteratorResult<unknown>>(), more = got.same;
  const settle = () => {
    if (more !== null) more();
    if (got.state !== 1) { out.__reject(got.reason); return; }
    const r: any = got.value;
    if (__truthy(r.done)) out.__fulfill({ value: r.value, done: true }); else out.__fulfill({ value: r.value, done: false });
  };
  out.root = got.root ?? got;
  //%4 if (!got.__first()) { settle(); return out; }
  if (got.state !== 0) settle(); else got.same = settle;
  //%4 __unlock(got.home.at + 236);
  return out;
}
class __EachAsync {
  from: any = undefined;
  each: __Each | null = null;
  constructor(x: any) {
    const make = __kind(x) < 7 && x !== null && x !== undefined ? undefined : x[Symbol.asyncIterator];
    if (typeof make === "function") this.from = x[Symbol.asyncIterator]();
    else this.each = new __Each(x);
  }
  next(v?: unknown): Promise<IteratorResult<unknown>> {
    const each = this.each;
    if (each === null) return __asStep(__promise_from<unknown>(v === undefined ? this.from.next() : this.from.next(v)));
    const out = new Promise<IteratorResult<unknown>>();
    __ended = undefined;
    if (!each.__more()) { __asyncDone<unknown>(out); return out; }
    const p = __promise_from<unknown>(each.__value());
    p.__on(() => { if (p.state === 1) out.__fulfill({ value: p.value, done: false }); else out.__reject(p.reason); });
    return out;
  }
  return(): Promise<unknown> {
    if (this.each === null) return __asyncReturn(this.from);
    this.each.__close();
    return __promise_new<unknown>(undefined);
  }
}
function __asyncReturn(from: any): Promise<unknown> {
  return typeof from.return === "function" ? __promise_from<unknown>(from.return()) : __promise_new<unknown>(undefined);
}
function __async_each(x: unknown): __EachAsync { return new __EachAsync(x); }
function __async_from<E, T>(xs: Iterable<E>, make: (x: E) => Promise<T>): __AsyncFrom<E, T> { return new __AsyncFrom<E, T>(xs[Symbol.iterator](), make); }

// --- Typed arrays. `typed_array.ts` has the class of each, and `typed.rs`
// reads and writes their elements. `__I8`, `__I16`, `__I32` and `__F64` are
// WebAssembly arrays of such elements, and `__I8(n)` makes one.
abstract class __Typed extends __Iterable<number> {
  length: number = 0;
  __num(i: number): number { throw new Error("no elements"); }
  __items(): number[] { return []; }
  // Its name in the language.
  __called(): string { return ""; }
  get buffer(): ArrayBuffer { throw new Error("no buffer"); }
  //%x get byteOffset(): number { return 0; }
  // The bytes of an element that is an integer, or 0, and an element with these
  // bits.
  //%x __whole(): number { return 0; }
  //%x __as(v: number): number { return v; }
}

class __TypedValues extends __Iterator<number> {
  list: __Typed;
  at: number = -1;
  constructor(list: __Typed) { super(); this.list = list; }
  __more(): boolean { this.at++; return this.at < this.list.length; }
  __value(): number { return this.list.__num(this.at); }
}

// The bytes are in elements of the size that the first view of them has.
class ArrayBuffer {
  // The bytes of an element, or 0 before the first view.
  kind: number = 0;
  byteLength: number = 0;
  b1: __I8 | null = null;
  b2: __I16 | null = null;
  b4: __I32 | null = null;
  b8: __F64 | null = null;
  constructor(byteLength?: number) {
    const n = Math.trunc(byteLength ?? 0);
    if (!(n >= 0 && n <= 2147483640)) throw new RangeError("Array buffer allocation failed");
    this.byteLength = n | 0;
  }
  use(kind: number): void {
    // Other threads may make their first views now.
    __enter();
    if (this.kind === 0) {
      this.kind = kind | 0;
      const words = (this.byteLength + 7) >>> 3;
      if (kind === 1) this.b1 = __I8(words * 8);
      else if (kind === 2) this.b2 = __I16(words * 4);
      else if (kind === 4) this.b4 = __I32(words * 2);
      else this.b8 = __F64(words);
    }
    __leave();
  }
  // Four bytes, of which the first is `w * 4`.
  word(w: number): number {
    const kind = this.kind;
    if (kind === 4) return this.b4[w];
    if (kind === 8) return (w & 1) === 1 ? __hi(this.b8[w >> 1]) | 0 : __lo(this.b8[w >> 1]) | 0;
    if (kind === 2) return (this.b2[w * 2] & 0xffff) | (this.b2[w * 2 + 1] << 16);
    const b = this.b1, i = w * 4;
    return (b[i] & 255) | ((b[i + 1] & 255) << 8) | ((b[i + 2] & 255) << 16) | (b[i + 3] << 24);
  }
  setWord(w: number, v: number): void {
    const kind = this.kind;
    if (kind === 4) this.b4[w] = v | 0;
    else if (kind === 8) {
      const x = this.b8[w >> 1];
      this.b8[w >> 1] = (w & 1) === 1 ? __fromBits(v, __lo(x)) : __fromBits(__hi(x), v);
    } else if (kind === 2) {
      this.b2[w * 2] = v | 0;
      this.b2[w * 2 + 1] = v >> 16;
    } else {
      const b = this.b1, i = w * 4;
      b[i] = v | 0;
      b[i + 1] = v >> 8;
      b[i + 2] = v >> 16;
      b[i + 3] = v >> 24;
    }
  }
  byte(i: number): number {
    if (this.kind === 1) return this.b1[i] & 255;
    return (this.word(i >> 2) >>> ((i & 3) * 8)) & 255;
  }
  setByte(i: number, v: number): void {
    if (this.kind === 1) { this.b1[i] = v | 0; return; }
    const at = (i & 3) * 8;
    this.setWord(i >> 2, (this.word(i >> 2) & ~(255 << at)) | ((v & 255) << at));
  }
  // `size` bytes from `p`, which is a multiple of it.
  bits(p: number, size: number): number {
    const w = this.word(p >> 2);
    if (size === 4) return w;
    return size === 2 ? (w >>> ((p & 2) * 8)) & 0xffff : (w >>> ((p & 3) * 8)) & 255;
  }
  setBits(p: number, size: number, v: number): void {
    if (size === 4) { this.setWord(p >> 2, v); return; }
    const at = (p & 3) * 8, mask = (size === 2 ? 0xffff : 255) << at;
    this.setWord(p >> 2, (this.word(p >> 2) & ~mask) | ((v << at) & mask));
  }
  slice(begin?: number, end?: number): ArrayBuffer {
    const n = this.byteLength, a = __index(begin ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    const out = new ArrayBuffer(z - a);
    if (this.kind === 0) return out;
    if (a % this.kind !== 0) {
      out.use(1);
      for (let i = a; i < z; i++) out.setByte(i - a, this.byte(i));
      return out;
    }
    out.use(this.kind);
    const from = (a / this.kind) | 0, count = Math.ceil((z - a) / this.kind);
    if (this.kind === 1) __copy(out.b1, 0, this.b1, from, count);
    else if (this.kind === 2) __copy(out.b2, 0, this.b2, from, count);
    else if (this.kind === 4) __copy(out.b4, 0, this.b4, from, count);
    else __copy(out.b8, 0, this.b8, from, count);
    return out;
  }
  __items(): number[] {
    const all: number[] = [];
    if (this.kind === 0) this.use(1);
    for (let i = 0; i < this.byteLength; i++) all.push(this.byte(i));
    return all;
  }
}
// `x === s`, where `s` is the only symbol that `x` can be (`published.rs`).
function __isOnly(x: unknown, s: __Symbol): x is __Symbol { return x === s; }
function __ArrayBuffer_isView(x: unknown): boolean {
  //%1 if (x instanceof __BigTyped) return true;
  return x instanceof __Typed || x instanceof DataView;
}
type ArrayBufferLike = ArrayBuffer;
type ArrayBufferView = __Typed;
type BufferSource = ArrayBuffer | __Typed;

// Any buffer can be shared; this one says that it is.
class SharedArrayBuffer extends ArrayBuffer {}

// What `Atomics` does with elements that no instruction changes: of another size
// than 4 bytes, or in a view of a buffer that holds elements of another size.
// `op` is 0 to read, 1 to store, 2 to 6 for `add`, `sub`, `and`, `or` and `xor`,
// and 7 to store `y` if there is `x`. Gives what was there.
function __atomically(a: __Typed, i: number, op: number, x: number, y: number): number {
  const size = a.__whole();
  if (size === 0) throw new TypeError("[object " + __className(a) + "] is not an integer typed array.");
  i = Math.trunc(i) || 0;
  if (!(i >= 0 && i < a.length)) throw new RangeError("Invalid atomic access index");
  const mask = size === 4 ? -1 : size === 2 ? 0xffff : 255, v = x & mask, z = y & mask;
  __lock(220);
  const b = a.buffer, p = a.byteOffset + i * size;
  if (b.kind !== 4) {
    const old = b.bits(p, size);
    if (op !== 0) b.setBits(p, size, __changed(op, old, v, z));
    __unlock(220);
    return a.__as(old);
  }
  __unlock(220);
  // Other threads can change the word with instructions.
  const at = p >> 2, shift = (p & 3) * 8;
  while (true) {
    const word = __atomic("get", b.b4, at), old = (word >>> shift) & mask;
    if (op === 0) return a.__as(old);
    const next = (word & ~(mask << shift)) | ((__changed(op, old, v, z) & mask) << shift);
    if (__atomic("cmpxchg", b.b4, at, word, next) === word) return a.__as(old);
  }
}
function __changed(op: number, old: number, x: number, y: number): number {
  if (op === 1) return x;
  if (op === 2) return (old + x) | 0;
  if (op === 3) return (old - x) | 0;
  if (op === 4) return old & x;
  if (op === 5) return old | x;
  if (op === 6) return old ^ x;
  return old === x ? y : old;
}
function __word(a: Int32Array, i: number): number {
  if (a.direct !== a.length) throw new TypeError("Atomics needs a buffer that holds elements of 4 bytes here");
  if (i >= 0 && i < a.length) return a.start + Math.trunc(i);
  // NaN and -0.5 are 0.
  if (a.length === 0 || Math.trunc(i)) throw new RangeError("Invalid atomic access index");
  return a.start;
}
// Calls with what is known to be an `Int32Array` are of those with `_word`. In
// a program whose buffers all hold words, they call nothing that returns: what
// is to be kept for after such a call would be stored in each turn of a loop.
function __Atomics_load_word(a: Int32Array, i: number): number {
  //%0 const at = __word(a, i); return __atomic("get", a.data, at);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("get", a.data, (a.start + k) | 0);
  return __atomically(a, i, 0, 0, 0);
}
function __Atomics_load(a: __Typed, i: number): number {
  return a instanceof Int32Array ? __Atomics_load_word(a, i) : __atomically(a, i, 0, 0, 0);
}
function __Atomics_store_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); __atomic("set", a.data, at, x); return Math.trunc(x) || 0;
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) __atomic("set", a.data, (a.start + k) | 0, x);
  else __atomically(a, i, 1, x, 0);
  return Math.trunc(x) || 0;
}
function __Atomics_store(a: __Typed, i: number, x: number): number {
  if (a instanceof Int32Array) return __Atomics_store_word(a, i, x);
  __atomically(a, i, 1, x, 0);
  return Math.trunc(x) || 0;
}
function __Atomics_add_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("add", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("add", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 2, x, 0);
}
function __Atomics_add(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_add_word(a, i, x) : __atomically(a, i, 2, x, 0);
}
function __Atomics_sub_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("sub", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("sub", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 3, x, 0);
}
function __Atomics_sub(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_sub_word(a, i, x) : __atomically(a, i, 3, x, 0);
}
function __Atomics_and_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("and", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("and", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 4, x, 0);
}
function __Atomics_and(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_and_word(a, i, x) : __atomically(a, i, 4, x, 0);
}
function __Atomics_or_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("or", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("or", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 5, x, 0);
}
function __Atomics_or(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_or_word(a, i, x) : __atomically(a, i, 5, x, 0);
}
function __Atomics_xor_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("xor", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("xor", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 6, x, 0);
}
function __Atomics_xor(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_xor_word(a, i, x) : __atomically(a, i, 6, x, 0);
}
function __Atomics_exchange_word(a: Int32Array, i: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("xchg", a.data, at, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("xchg", a.data, (a.start + k) | 0, x);
  return __atomically(a, i, 1, x, 0);
}
function __Atomics_exchange(a: __Typed, i: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_exchange_word(a, i, x) : __atomically(a, i, 1, x, 0);
}
function __Atomics_compareExchange_word(a: Int32Array, i: number, old: number, x: number): number {
  //%0 const at = __word(a, i); return __atomic("cmpxchg", a.data, at, old, x);
  const k = i | 0;
  if (k === i && k >= 0 && k < a.length && a.direct === a.length) return __atomic("cmpxchg", a.data, (a.start + k) | 0, old, x);
  return __atomically(a, i, 7, old, x);
}
function __Atomics_compareExchange(a: __Typed, i: number, old: number, x: number): number {
  return a instanceof Int32Array ? __Atomics_compareExchange_word(a, i, old, x) : __atomically(a, i, 7, old, x);
}
function __Atomics_isLockFree(size: number): boolean { return size === 1 || size === 2 || size === 4 || size === 8; }

// A thread in `Atomics.wait`, or what `Atomics.waitAsync` waits for.
class __Sleeper {
  // The buffer and the byte.
  of: ArrayBuffer;
  at: number;
  // What the word is to be, and the next one for a BigInt.
  low: number = 0;
  high: number | null = null;
  block: number = __block();
  woken: boolean = false;
  // Of `Atomics.waitAsync`: what to do on the thread of `home`.
  home: __Inbox | null = null;
  job: (() => void) | null = null;
  constructor(of: ArrayBuffer, at: number) { this.of = of; this.at = at; }
}
const __sharedStateOfWaits: __Sleeper[] = [];

function __sleeper(a: Int32Array, i: number): __Sleeper {
  i = Math.trunc(i) || 0;
  if (!(i >= 0 && i < a.length)) throw new RangeError("Invalid atomic access index");
  __lock(220);
  const of = a.buffer;
  __unlock(220);
  return new __Sleeper(of, a.byteOffset + i * 4);
}
//%1 function __bigSleeper(a: __BigTyped, i: number): __Sleeper {
  //%1 i = Math.trunc(i) || 0;
  //%1 if (!(i >= 0 && i < a.length)) throw new RangeError("Invalid atomic access index");
  //%1 return new __Sleeper(a.buffer, a.byteOffset + i * 8);
//%1 }
// Whether nothing has changed the word, for one that holds the lock.
function __still(s: __Sleeper): boolean {
  const w = s.at >> 2, high = s.high;
  return (s.of.kind === 4 ? __atomic("get", s.of.b4, w) : s.of.word(w)) === s.low && (high === null || s.of.word(w + 1) === high);
}

function __Atomics_wait(a: Int32Array, i: number, x: number, ms: number = Infinity): string {
  const me = __sleeper(a, i);
  me.low = x | 0;
  return __sleepOn(me, ms);
}
//%1 function __Atomics_wait_big(a: __BigTyped, i: number, x: __BigInt, ms: number = Infinity): string {
  //%1 const me = __bigSleeper(a, i);
  //%1 me.low = __bigLow(x);
  //%1 me.high = __bigHigh(x);
  //%1 return __sleepOn(me, ms);
//%1 }
function __sleepOn(me: __Sleeper, ms: number): string {
  __lock(220);
  if (!__still(me)) { __unlock(220); return "not-equal"; }
  __store32(me.block + 228, 0);
  __sharedStateOfWaits.push(me);
  __unlock(220);
  const end = performance.now() + (ms !== ms ? Infinity : Math.max(ms, 0));
  while (true) {
    __waitFor(me.block + 228, end - performance.now());
    //%o if (__stuck()) __deadlocked();
    __lock(220);
    const woken = me.woken, late = !woken && performance.now() >= end;
    if (late) __sharedStateOfWaits.splice(__sharedStateOfWaits.indexOf(me), 1);
    __unlock(220);
    if (woken) return "ok";
    if (late) return "timed-out";
  }
}

function __Atomics_waitAsync(a: Int32Array, i: number, x: number, ms: number = Infinity): { async: false; value: "not-equal" | "timed-out" } | { async: true; value: Promise<"ok" | "timed-out"> } {
  const me = __sleeper(a, i);
  me.low = x | 0;
  return __sleepAsync(me, ms);
}
//%1 function __Atomics_waitAsync_big(a: __BigTyped, i: number, x: __BigInt, ms: number = Infinity): { async: false; value: "not-equal" | "timed-out" } | { async: true; value: Promise<"ok" | "timed-out"> } {
  //%1 const me = __bigSleeper(a, i);
  //%1 me.low = __bigLow(x);
  //%1 me.high = __bigHigh(x);
  //%1 return __sleepAsync(me, ms);
//%1 }
function __sleepAsync(me: __Sleeper, ms: number): { async: false; value: "not-equal" | "timed-out" } | { async: true; value: Promise<"ok" | "timed-out"> } {
  let timer: __Timer | null = null;
  let done: (r: "ok" | "timed-out") => void = (r) => {};
  const value = new Promise<"ok" | "timed-out">((resolve) => { done = resolve; });
  me.home = __here();
  me.job = () => {
    //%o __loop.waiting--;
    if (timer !== null) __loop.stop(timer);
    done("ok");
  };
  __lock(220);
  const equal = __still(me), now = ms <= 0;
  if (equal && !now) __sharedStateOfWaits.push(me);
  __unlock(220);
  if (!equal) return { async: false, value: "not-equal" };
  if (now) return { async: false, value: "timed-out" };
  // As in Node, this alone does not keep the program running. A thread of
  // `go` has to stay for it.
  //%o __loop.waiting++;
  if (ms < Infinity) {
    timer = __loop.start(() => {
      __lock(220);
      const late = !me.woken;
      if (late) __sharedStateOfWaits.splice(__sharedStateOfWaits.indexOf(me), 1);
      __unlock(220);
      if (!late) return;
      //%o __loop.waiting--;
      done("timed-out");
    }, ms, false);
    timer.unref();
  }
  return { async: true, value };
}

function __Atomics_notify(a: Int32Array, i: number, count: number = Infinity): number { return __wakeUp(__sleeper(a, i), count); }
//%1 function __Atomics_notify_big(a: __BigTyped, i: number, count: number = Infinity): number { return __wakeUp(__bigSleeper(a, i), count); }
function __wakeUp(me: __Sleeper, count: number): number {
  const all = __sharedStateOfWaits;
  let n = 0;
  __lock(220);
  for (let k = 0; k < all.length && n < count;) {
    const s = all[k];
    if (s.at !== me.at || s.of !== me.of) { k++; continue; }
    all.splice(k, 1);
    s.woken = true;
    if (s.home !== null && s.job !== null) s.home.post(s.job);
    else __wake(s.block + 228);
    n++;
  }
  __unlock(220);
  return n;
}

class DataView {
  buffer: ArrayBuffer;
  byteOffset: number;
  byteLength: number;
  constructor(buffer: ArrayBuffer, byteOffset?: number, byteLength?: number) {
    const off = byteOffset ?? 0;
    if (!(off >= 0 && off <= buffer.byteLength)) throw new RangeError("Start offset " + off + " is outside the bounds of the buffer");
    const n = byteLength ?? buffer.byteLength - off;
    if (!(n >= 0 && off + n <= buffer.byteLength)) throw new RangeError("Invalid DataView length " + n);
    buffer.use(1);
    this.buffer = buffer;
    this.byteOffset = off | 0;
    this.byteLength = n | 0;
  }
  // Where `size` bytes from `at` are in the buffer.
  place(at: number, size: number): number {
    if (!(at >= 0 && at + size <= this.byteLength)) throw new RangeError("Offset is outside the bounds of the DataView");
    return this.byteOffset + (at | 0);
  }
  read2(p: number, little: boolean): number {
    const b = this.buffer, x = b.byte(p), y = b.byte(p + 1);
    return little ? x | (y << 8) : (x << 8) | y;
  }
  read4(p: number, little: boolean): number {
    const b = this.buffer;
    if (little && (p & 3) === 0) return b.word(p >> 2);
    const x = this.read2(p, little), y = this.read2(p + 2, little);
    return little ? x | (y << 16) : (x << 16) | y;
  }
  write2(p: number, v: number, little: boolean): void {
    const b = this.buffer;
    b.setByte(p, little ? v : v >> 8);
    b.setByte(p + 1, little ? v >> 8 : v);
  }
  write4(p: number, v: number, little: boolean): void {
    if (little && (p & 3) === 0) { this.buffer.setWord(p >> 2, v); return; }
    this.write2(p, little ? v : v >> 16, little);
    this.write2(p + 2, little ? v >> 16 : v, little);
  }
  getUint8(at: number): number { return this.buffer.byte(this.place(at, 1)); }
  getInt8(at: number): number { return (this.buffer.byte(this.place(at, 1)) << 24) >> 24; }
  getUint16(at: number, little: boolean = false): number { return this.read2(this.place(at, 2), little); }
  getInt16(at: number, little: boolean = false): number { return (this.read2(this.place(at, 2), little) << 16) >> 16; }
  getUint32(at: number, little: boolean = false): number { return this.read4(this.place(at, 4), little) >>> 0; }
  getInt32(at: number, little: boolean = false): number { return this.read4(this.place(at, 4), little) | 0; }
  getFloat32(at: number, little: boolean = false): number { return __f32(this.read4(this.place(at, 4), little)); }
  getFloat64(at: number, little: boolean = false): number {
    const p = this.place(at, 8), x = this.read4(p, little), y = this.read4(p + 4, little);
    return little ? __fromBits(y, x) : __fromBits(x, y);
  }
  //%n getBigInt64(at: number, little: boolean = false): __BigInt {
    //%n const p = this.place(at, 8), x = this.read4(p, little), y = this.read4(p + 4, little);
    //%n return little ? __bigOfWords(x, y | 0) : __bigOfWords(y, x | 0);
  //%n }
  //%n getBigUint64(at: number, little: boolean = false): __BigInt {
    //%n const p = this.place(at, 8), x = this.read4(p, little), y = this.read4(p + 4, little);
    //%n return little ? __bigOfWords(x, y >>> 0) : __bigOfWords(y, x >>> 0);
  //%n }
  //%n setBigInt64(at: number, v: __BigInt, little: boolean = false): void {
    //%n const p = this.place(at, 8), hi = __bigHigh(v), lo = __bigLow(v);
    //%n this.write4(p, little ? lo : hi, little);
    //%n this.write4(p + 4, little ? hi : lo, little);
  //%n }
  //%n setBigUint64(at: number, v: __BigInt, little: boolean = false): void { this.setBigInt64(at, v, little); }
  setUint8(at: number, v: number): void { this.buffer.setByte(this.place(at, 1), v | 0); }
  setInt8(at: number, v: number): void { this.buffer.setByte(this.place(at, 1), v | 0); }
  setUint16(at: number, v: number, little: boolean = false): void { this.write2(this.place(at, 2), v | 0, little); }
  setInt16(at: number, v: number, little: boolean = false): void { this.write2(this.place(at, 2), v | 0, little); }
  setUint32(at: number, v: number, little: boolean = false): void { this.write4(this.place(at, 4), v | 0, little); }
  setInt32(at: number, v: number, little: boolean = false): void { this.write4(this.place(at, 4), v | 0, little); }
  setFloat32(at: number, v: number, little: boolean = false): void { this.write4(this.place(at, 4), __f32bits(v) | 0, little); }
  setFloat64(at: number, v: number, little: boolean = false): void {
    const p = this.place(at, 8), hi = __hi(v) | 0, lo = __lo(v) | 0;
    this.write4(p, little ? lo : hi, little);
    this.write4(p + 4, little ? hi : lo, little);
  }
}

// What a `Uint8ClampedArray` stores: the nearest of 0 to 255, and the even
// one of two that are as near.
function __clamp(x: number): number {
  if (!(x > 0)) return 0;
  if (x >= 255) return 255;
  const n = Math.floor(x), d = x - n;
  return d > 0.5 || (d === 0.5 && (n & 1) === 1) ? n + 1 : n;
}

// Sorts numbers as typed arrays do: -0 before 0, and NaN last.
function __sorted(a: number[]): number[] {
  let from: number[] = [], nans = 0, minus = 0;
  for (const x of a) {
    if (x !== x) nans++;
    else { if (x === 0 && 1 / x < 0) minus++; from.push(x); }
  }
  const n = from.length;
  for (let s = 0; s < n; s += 8)
    for (let i = s + 1; i < n && i < s + 8; i++) {
      const x = from[i];
      let j = i - 1;
      while (j >= s && from[j] > x) { from[j + 1] = from[j]; j--; }
      from[j + 1] = x;
    }
  let to = from.slice();
  for (let w = 8; w < n; w *= 2) {
    for (let s = 0; s < n; s += 2 * w) {
      const m = Math.min(s + w, n), z = Math.min(s + 2 * w, n);
      let i = s, j = m;
      for (let k = s; k < z; k++) to[k] = i < m && (j >= z || from[i] <= from[j]) ? from[i++] : from[j++];
    }
    const t = from;
    from = to;
    to = t;
  }
  if (minus > 0) {
    let i = 0;
    while (from[i] !== 0) i++;
    for (; from[i] === 0 && i < n; i++) from[i] = minus-- > 0 ? -0 : 0;
  }
  for (let i = 0; i < nans; i++) from.push(NaN);
  return from;
}

class TextEncoder {
  encoding: string = "utf-8";
  encode(text?: string): Uint8Array {
    const s = text ?? "";
    return __u8(__bytes(s), __size8(s));
  }
  encodeInto(s: string, to: Uint8Array): { read: number; written: number } {
    let read = 0, written = 0;
    while (read < s.length) {
      const units = s.codePointAt(read)! > 0xffff ? 2 : 1, b = this.encode(s.slice(read, read + units));
      if (written + b.length > to.length) break;
      to.set(b, written);
      written += b.length;
      read += units;
    }
    return { read, written };
  }
}

// The class that `assert.throws` expects (`node_forms.rs`).
class __Thrown {
  name: string;
  fits: (e: unknown) => boolean;
  constructor(name: string, fits: (e: unknown) => boolean) { this.name = name; this.fits = fits; }
}

// How many bytes at the end begin a character that is not whole.
function __cutOff(b: Uint8Array): number {
  const n = b.length;
  for (let k = 1; k <= 3 && k <= n; k++) {
    const c = b[n - k];
    if ((c & 0xc0) === 0x80) continue;
    return k < (c >= 0xf0 && c < 0xf5 ? 4 : c >= 0xe0 && c < 0xf0 ? 3 : c >= 0xc2 && c < 0xe0 ? 2 : 1) ? k : 0;
  }
  return 0;
}
const __CP1252: string = "\u20ac\x81\u201a\u0192\u201e\u2026\u2020\u2021\u02c6\u2030\u0160\u2039\u0152\x8d\u017d\x8f\x90\u2018\u2019\u201c\u201d\u2022\u2013\u2014\u02dc\u2122\u0161\u203a\u0153\x9d\u017e\u0178";
class TextDecoder {
  encoding: string = "utf-8";
  fatal: boolean = false;
  ignoreBOM: boolean = false;
  // What is left of the last part, and whether something came before.
  __rest: Uint8Array | null = null;
  __begun: boolean = false;
  constructor(label?: string, options?: { fatal?: boolean; ignoreBOM?: boolean }) {
    const l = (label ?? "utf-8").trim().toLowerCase();
    if (l === "utf-16le" || l === "utf-16" || l === "ucs-2") this.encoding = "utf-16le";
    else if (l === "latin1" || l === "iso-8859-1" || l === "ascii" || l === "us-ascii" || l === "windows-1252") this.encoding = "windows-1252";
    else if (l !== "utf-8" && l !== "utf8") throw new RangeError("The \"" + label + "\" encoding is not supported");
    if (options !== undefined) {
      this.fatal = options.fatal ?? false;
      this.ignoreBOM = options.ignoreBOM ?? false;
    }
  }
  decode(from?: Uint8Array | ArrayBuffer, options?: { stream?: boolean }): string {
    const stream = options !== undefined && options.stream === true, rest = this.__rest;
    if (from === undefined && rest === null) { if (!stream) this.__begun = false; return ""; }
    const given = from === undefined ? new Uint8Array(0) : from instanceof ArrayBuffer ? new Uint8Array(from) : from;
    let b = given.direct === given.length ? given : new Uint8Array(given);
    if (rest !== null) {
      const all = new Uint8Array(rest.length + b.length);
      all.set(rest);
      all.set(b, rest.length);
      b = all;
      this.__rest = null;
    }
    let n = b.length;
    if (stream) {
      const more = this.encoding === "utf-8" ? __cutOff(b) : this.encoding === "utf-16le" ? n % 2 + (n % 2 === 0 && n > 1 && (b[n - 1] & 0xfc) === 0xd8 ? 2 : 0) : 0;
      if (more > 0) { n -= more; this.__rest = b.slice(n); }
    }
    const first = !this.__begun;
    this.__begun = stream && (first ? n > 0 : true);
    if (this.encoding === "utf-8") {
      const mark = first && !this.ignoreBOM && n >= 3 && b[0] === 0xef && b[1] === 0xbb && b[2] === 0xbf ? 3 : 0;
      const s = __utf8(b.data, b.start + mark, b.start + n);
      if (this.fatal && s.includes("\ufffd")) {
        let own = 0, all = 0;
        for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) === 0xfffd) all++;
        for (let i = 2; i < n; i++) if (b[i] === 0xbd && b[i - 1] === 0xbf && b[i - 2] === 0xef) own++;
        if (all > own) this.__fail();
      }
      return s;
    }
    let out = "";
    if (this.encoding === "utf-16le") {
      for (let i = first && !this.ignoreBOM && n >= 2 && b[0] === 0xff && b[1] === 0xfe ? 2 : 0; i + 1 < n; i += 2) out += String.fromCharCode(b[i] | (b[i + 1] << 8));
      if (n % 2 === 1) out += "\ufffd";
      if (this.fatal && (n % 2 === 1 || !out.isWellFormed())) this.__fail();
      return out.toWellFormed();
    }
    for (let i = 0; i < n; i++) out += b[i] >= 0x80 && b[i] < 0xa0 ? __CP1252.charAt(b[i] - 0x80) : String.fromCharCode(b[i]);
    return out;
  }
  __fail(): void {
    this.__rest = null;
    this.__begun = false;
    throw new TypeError("The encoded data was not valid for encoding " + this.encoding);
  }
}

// --- Regular expressions. A pattern is compiled to a list of numbers, which
// `__Pattern.run` follows, going back to the last choice when it fails. Jumps
// are relative, so a part can be copied.
//
//  0 done               1 char c            2 char c, backwards
//  3 set ...            4 set, backwards    5 jump by
//  6 try next, then by  7 try by, then next 8 save slot
//  9 clear from, to    10 line start       11 line end
// 12 word boundary     13 no word boundary 14 back reference group
// 15 the same, backwards                   16 look negative, size
// 17 fail if the position is that in slot  18 repeat min, max, size, set or char
//
// A set is its size, 8 numbers with a bit for each character below 256, and
// the ranges of those above.
class __Pattern {
  source: string;
  // The thread that uses it, by its `__patterns`.
  //%4 home: Map<string, __Pattern> = __patterns;
  //%4 flags: string;
  code: __I32 | null = null;
  size: number = 0;
  // Two slots for each group, and those of loops.
  groups: number = 1;
  slots: number = 0;
  names: string[] = [];
  nameOf: number[] = [];
  // Characters below 256 that a match can start with, if that is known.
  first: __I32 | null = null;
  // A character that is in every match, or -1.
  must: number = -1;
  deep: number = 0;
  shown: string;
  ignoreCase: boolean;
  multiline: boolean;
  dotAll: boolean;
  unicode: boolean;
  //%i places: boolean;
  //%D sets: boolean;
  at: number = 0;
  back: boolean = false;
  total: number = 1;
  loops: number = 0;
  // What replaced its last match.
  template: __Template | null = null;
  // While it runs: where the groups are, and the choices to go back to.
  caps: __I32 | null = null;
  stack: __I32 | null = null;
  room: number = 0;
  sp: number = 0;

  constructor(source: string, flags: string) {
    this.source = source;
    this.shown = flags;
    //%4 this.flags = flags;
    this.ignoreCase = flags.includes("i");
    this.multiline = flags.includes("m");
    this.dotAll = flags.includes("s");
    this.unicode = flags.includes("u") || flags.includes("v");
    //%i this.places = flags.includes("d");
    //%D this.sets = flags.includes("v");
    this.count();
    const out = this.either();
    if (this.at < source.length) this.fail(source.charAt(this.at) === ")" ? "Unmatched ')'" : "Unexpected character");
    out.push(0);
    if (out.length > 1000000) this.fail("Regular expression too large");
    const code = __I32(out.length), slots = (this.groups + this.loops) * 2;
    for (let i = 0; i < out.length; i++) {
      // The slots of loops come after those of all groups.
      code[i] = out[i] | 0;
    }
    this.code = code;
    this.size = out.length | 0;
    this.slots = slots | 0;
    this.caps = __I32(slots);
    this.room = 384;
    this.stack = __I32(384);
    const first = __I32(8);
    if (this.starts(0, first, 0)) this.first = first;
  }
  fail(why: string): void {
    throw new SyntaxError("Invalid regular expression: /" + this.source + "/" + this.shown + ": " + why);
  }
  // The number of groups, and their names.
  count(): void {
    const s = this.source;
    let inside = false;
    for (let i = 0; i < s.length; i++) {
      const c = s.charAt(i);
      if (c === "\\") i++;
      else if (c === "[") inside = true;
      else if (c === "]") inside = false;
      else if (c === "(" && !inside) {
        if (s.charAt(i + 1) !== "?") this.total++;
        else if (s.charAt(i + 2) === "<" && s.charAt(i + 3) !== "=" && s.charAt(i + 3) !== "!") {
          const end = s.indexOf(">", i);
          if (end < 0) this.fail("Invalid capture group name");
          this.names.push(s.slice(i + 3, end));
          this.nameOf.push(this.total);
          this.total++;
        }
      }
    }
  }
  peek(): string { return this.source.charAt(this.at); }
  eat(c: string): boolean {
    if (!this.source.startsWith(c, this.at)) return false;
    this.at += c.length;
    return true;
  }

  either(): number[] {
    this.deep++;
    const all = [this.sequence()];
    while (this.eat("|")) all.push(this.sequence());
    this.deep--;
    if (this.deep === 0 && all.length > 1) this.must = -1;
    let out = all[all.length - 1];
    for (let i = all.length - 2; i >= 0; i--) {
      const a = all[i];
      out = [6, a.length + 4, ...a, 5, out.length + 2, ...out];
    }
    return out;
  }
  sequence(): number[] {
    let out: number[] = [];
    while (this.at < this.source.length && this.peek() !== "|" && this.peek() !== ")") {
      const from = this.groups;
      let part = this.term();
      part = this.repeated(part, from);
      if (this.deep === 1) this.needs(part);
      if (this.back) out = part.concat(out);
      else for (const x of part) out.push(x);
    }
    return out;
  }
  // Remembers a character that `part`, which every match has, starts with.
  // One that is no letter, digit or space is rarer in most texts.
  needs(part: number[]): void {
    if (part.length < 2) return;
    const i = part[0] === 8 ? 2 : part[0] === 18 && part[1] > 0 ? 4 : 0;
    if (part.length < i + 2 || part[i] !== 1) return;
    const c = part[i + 1], old = this.must;
    if (old < 0 || !__common(c) || __common(old)) this.must = c;
  }
  digits(): number {
    const from = this.at;
    let n = 0;
    while (this.peek() >= "0" && this.peek() <= "9") n = n * 10 + this.source.charCodeAt(this.at++) - 48;
    return this.at === from ? -1 : n;
  }
  repeated(a: number[], from: number): number[] {
    let min = 0, max = -1;
    const at = this.at;
    if (this.eat("*")) {}
    else if (this.eat("+")) min = 1;
    else if (this.eat("?")) max = 1;
    else if (this.eat("{")) {
      min = this.digits();
      max = min;
      if (min >= 0 && this.eat(",")) max = this.digits();
      if (min < 0 || !this.eat("}")) {
        if (this.unicode) this.fail("Incomplete quantifier");
        this.at = at;
        return a;
      }
      if (max >= 0 && max < min) this.fail("numbers out of order in {} quantifier");
    } else return a;
    const lazy = this.eat("?");
    if ("*+?".includes(this.peek()) && this.peek() !== "") this.fail("Nothing to repeat");
    if (a.length === 0) return a;
    // One character, again and again.
    const op = a[0];
    if (!lazy && !this.back && ((op === 1 && a.length === 2) || (op === 3 && a.length === a[1] + 1))) return [18, min, max, a.length + 4, ...a];
    if (this.groups > from) a = [9, from * 2, this.groups * 2, ...a];
    const out: number[] = [];
    if ((min + Math.max(max - min, 1)) * a.length > 5000) {
      // Too much to have a copy for each time: a slot counts them.
      const slot = (this.total + this.loops++) * 2;
      if (this.empty(a)) a = [8, slot, ...a, 22, slot, min];
      out.push(19, slot + 1, 20, slot + 1, min, max, lazy ? 1 : 0, a.length + 10, 21, slot + 1);
      for (const x of a) out.push(x);
      out.push(5, -a.length - 8);
      return out;
    }
    for (let i = 0; i < min; i++) for (const x of a) out.push(x);
    if (max < 0) {
      // An iteration that matches nothing ends the loop.
      if (this.empty(a)) {
        const slot = (this.total + this.loops++) * 2;
        a = [8, slot, ...a, 17, slot];
      }
      out.push(lazy ? 7 : 6, a.length + 4);
      for (const x of a) out.push(x);
      out.push(5, -a.length - 2);
    } else {
      let left = max - min;
      const each = this.empty(a) ? a.length + 6 : a.length + 2;
      const slot = each > a.length + 2 ? (this.total + this.loops++) * 2 : 0;
      for (; left > 0; left--) {
        out.push(lazy ? 7 : 6, each * left);
        if (slot > 0) out.push(8, slot);
        for (const x of a) out.push(x);
        if (slot > 0) out.push(17, slot);
      }
    }
    return out;
  }
  // Whether code may match nothing; true if it is not clear.
  empty(a: number[]): boolean {
    let i = 0;
    while (i < a.length) {
      const op = a[i];
      if (op === 1 || op === 2 || op === 3 || op === 4) return false;
      if (op === 18 && a[i + 1] > 0) return false;
      if (op === 8) i += 2;
      else if (op === 9) i += 3;
      else if (op === 19 && a[i + 4] > 0) i += 10;
      else if (op === 18) i += a[i + 3];
      else if (op === 16) i += a[i + 2];
      else if (op >= 10 && op <= 13) i++;
      else return true;
    }
    return true;
  }
  term(): number[] {
    const c = this.source.charCodeAt(this.at++);
    if (c === 94) return [10];
    if (c === 36) return [11];
    if (c === 40) return this.group();
    if (c === 46) return this.set(this.dotAll ? [0, 0x10ffff] : [0, 9, 11, 12, 14, 0x2027, 0x202a, 0x10ffff]);
    //%D if (c === 91 && this.sets) return this.set(this.sets_());
    if (c === 91) return this.set(this.brackets());
    if (c === 92) return this.escape();
    if (c === 42 || c === 43 || c === 63) this.fail("Nothing to repeat");
    if (c === 123) {
      const at = this.at, ok = this.unicode || (this.digits() >= 0 && (this.eat("}") || (this.eat(",") && (this.digits() >= -1) && this.eat("}"))));
      if (ok) this.fail("Nothing to repeat");
      this.at = at;
    }
    if (this.unicode && (c === 125 || c === 93)) this.fail("Lone quantifier brackets");
    this.at--;
    return this.char(this.point());
  }
  // The character at `at`; with the flag `u`, a pair is one.
  point(): number {
    const c = this.source.charCodeAt(this.at++);
    if (this.unicode && c >= 0xd800 && c < 0xdc00 && this.at < this.source.length) {
      const d = this.source.charCodeAt(this.at);
      if (d >= 0xdc00 && d < 0xe000) { this.at++; return 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00); }
    }
    return c;
  }
  char(c: number): number[] {
    if (this.ignoreCase && __foldCase(c) !== c) return this.set([c, c]);
    if (c > 0xffff) return this.set([c, c]);
    return [this.back ? 2 : 1, c];
  }
  group(): number[] {
    let out: number[] = [];
    if (!this.eat("?")) return this.capture();
    if (this.eat(":")) {
      out = this.either();
    } else {
      const back = this.back;
      let negative = 0;
      if (this.eat("=")) this.back = false;
      else if (this.eat("!")) { this.back = false; negative = 1; }
      else if (this.eat("<=")) this.back = true;
      else if (this.eat("<!")) { this.back = true; negative = 1; }
      else if (this.eat("<")) {
        this.at = this.source.indexOf(">", this.at) + 1;
        return this.capture();
      } else this.fail("Invalid group");
      const inside = this.either();
      this.back = back;
      out = [16, negative, inside.length + 4, ...inside, 0];
    }
    if (!this.eat(")")) this.fail("Unterminated group");
    return out;
  }
  capture(): number[] {
    const n = this.groups++, inside = this.either();
    if (!this.eat(")")) this.fail("Unterminated group");
    return this.back ? [8, n * 2 + 1, ...inside, 8, n * 2] : [8, n * 2, ...inside, 8, n * 2 + 1];
  }
  escape(): number[] {
    if (this.at >= this.source.length) this.fail("\\ at end of pattern");
    const c = this.peek();
    if (c === "b") { this.at++; return [12]; }
    if (c === "B") { this.at++; return [13]; }
    if (c >= "1" && c <= "9") {
      const at = this.at, n = this.digits();
      if (n < this.total) return [this.back ? 15 : 14, n];
      if (this.unicode) this.fail("Invalid escape");
      this.at = at;
    }
    if (c === "k" && (this.unicode || this.names.length > 0)) {
      const end = this.source.indexOf(">", this.at);
      const i = this.source.charAt(this.at + 1) === "<" && end > 0 ? this.names.indexOf(this.source.slice(this.at + 2, end)) : -1;
      if (i < 0) this.fail("Invalid named reference");
      this.at = end + 1;
      return [this.back ? 15 : 14, this.nameOf[i]];
    }
    //%D if (c === "p" && this.sets) { const p = this.strings(); if (p.length > 0) return p; }
    const kind = this.kind();
    if (kind.length > 0) return this.set(kind);
    return this.char(this.escaped());
  }
  // The ranges of `\d` and the like, or none.
  kind(): number[] {
    const c = this.peek();
    let out: number[] = [];
    if (c === "d" || c === "D") out = [48, 57];
    else if (c === "w" || c === "W") out = [48, 57, 65, 90, 95, 95, 97, 122];
    else if (c === "s" || c === "S") out = [9, 13, 32, 32, 160, 160, 0x1680, 0x1680, 0x2000, 0x200a, 0x2028, 0x2029, 0x202f, 0x202f, 0x205f, 0x205f, 0x3000, 0x3000, 0xfeff, 0xfeff];
    else if ((c === "p" || c === "P") && this.unicode) return this.property();
    else return out;
    this.at++;
    return c === "D" || c === "W" || c === "S" ? __inverted(out) : out;
  }
  //%D // The pattern of a property of strings, or nothing.
  //%D strings(): number[] {
    //%D const end = this.source.indexOf("}", this.at), table = end < 0 ? "" : __propertyTable(this.source.slice(this.at + 2, end));
    //%D if (!table.startsWith("(")) return [];
    //%D const source = this.source;
    //%D this.source = table; this.at = 0;
    //%D const out = this.term();
    //%D this.source = source; this.at = end + 1;
    //%D return out;
  //%D }
  // The ranges of `\p{...}`.
  property(): number[] {
    const not = this.source.charAt(this.at++) === "P", end = this.source.indexOf("}", this.at);
    if (this.peek() !== "{" || end < 0) this.fail("Invalid property name");
    const name = this.source.slice(this.at + 1, end), table = __propertyTable(name);
    if (table === "?" || name === "") this.fail("Invalid property name");
    //%D if (table.startsWith("(")) this.fail("Invalid property name");
    if (table === "") this.fail("the property " + name + " is only known if a string or a regular expression of the program contains \\p{" + name + "}");
    this.at = end + 1;
    let out: number[] = [], at = 0, n = 0;
    for (let i = 0; i < table.length; i++) {
      const c = table.charCodeAt(i);
      if (c === 44) { at += n; n = 0; out.push(at); } else n = n * 36 + (c < 58 ? c - 48 : c - 87);
    }
    if (not) out = __inverted(out);
    // No character, but a set.
    if (out.length === 0) return [0x110000, 0x110000];
    return this.ignoreCase ? __withCases(out) : out;
  }
  hex(n: number): number {
    const x = this.source.slice(this.at, this.at + n);
    if (x.length < n) return -1;
    let v = 0;
    for (let i = 0; i < n; i++) {
      const d = "0123456789abcdef".indexOf(x.charAt(i).toLowerCase());
      if (d < 0) return -1;
      v = v * 16 + d;
    }
    this.at += n;
    return v;
  }
  // The character that is written with a backslash.
  escaped(): number {
    const c = this.peek(), at = "tnvfr".indexOf(c);
    if (at >= 0) { this.at++; return "\t\n\v\f\r".charCodeAt(at); }
    if (c === "x" || c === "u") {
      this.at++;
      if (c === "u" && this.unicode && this.eat("{")) {
        let v = 0;
        while (!this.eat("}")) {
          const d = this.hex(1);
          if (d < 0) this.fail("Invalid Unicode escape");
          v = v * 16 + d;
          if (v > 0x10ffff) this.fail("Invalid Unicode escape");
        }
        return v;
      }
      const v = this.hex(c === "x" ? 2 : 4);
      if (v < 0) {
        if (this.unicode) this.fail("Invalid escape");
        return c.charCodeAt(0);
      }
      if (c === "u" && this.unicode && v >= 0xd800 && v < 0xdc00 && this.source.startsWith("\\u", this.at)) {
        const from = this.at;
        this.at += 2;
        const d = this.hex(4);
        if (d >= 0xdc00 && d < 0xe000) return 0x10000 + ((v - 0xd800) << 10) + (d - 0xdc00);
        this.at = from;
      }
      return v;
    }
    if (c === "c") {
      const l = this.source.charCodeAt(this.at + 1) | 32;
      if (l >= 97 && l <= 122) { this.at += 2; return l & 31; }
      return 92;
    }
    if (c >= "0" && c <= "7") {
      let v = 0;
      if (this.unicode && c !== "0") this.fail("Invalid escape");
      for (let i = 0; i < 3 && this.peek() >= "0" && this.peek() <= "7" && v * 8 < 256; i++) v = v * 8 + this.source.charCodeAt(this.at++) - 48;
      return v;
    }
    if (this.unicode && !"^$\\.*+?()[]{}|/-".includes(c)) this.fail("Invalid escape");
    return this.point();
  }
  brackets(): number[] {
    const not = this.eat("^"), out: number[] = [];
    while (!this.eat("]")) {
      if (this.at >= this.source.length) this.fail("Unterminated character class");
      const from = this.member(out);
      if (this.peek() === "-" && this.source.charAt(this.at + 1) !== "]" && this.at + 1 < this.source.length) {
        this.at++;
        const to = this.member(out);
        if (from < 0 || to < 0) {
          if (this.unicode) this.fail("Invalid character class");
          out.push(45, 45);
          if (from >= 0) out.push(from, from);
          if (to >= 0) out.push(to, to);
          continue;
        }
        if (from > to) this.fail("Range out of order in character class");
        out.push(from, to);
      } else if (from >= 0) out.push(from, from);
    }
    let ranges = this.ignoreCase ? __withCases(out) : __ranges(out);
    return not ? __inverted(ranges) : ranges;
  }
  //%D // `[...]` with the flag `v`: sets in sets, `--` and `&&`.
  //%D sets_(): number[] {
    //%D const not = this.eat("^");
    //%D let all: number[] = [], op = "", first = true;
    //%D while (!this.eat("]")) {
      //%D if (this.at >= this.source.length) this.fail("Unterminated character class");
      //%D const next = this.eat("--") ? "-" : this.eat("&&") ? "&" : "";
      //%D if (!first && (op === "" ? next !== "" && op !== next && this.many : next !== op)) this.fail("Invalid set operation in character class");
      //%D if (first && next !== "") this.fail("Invalid set operation in character class");
      //%D const one = this.operand(next === "");
      //%D if (first) { all = one; this.many = false; }
      //%D else if (next === "") { all = __ranges(all.concat(one)); this.many = true; }
      //%D else all = __inverted(__ranges(__inverted(all).concat(next === "-" ? one : __inverted(one))));
      //%D op = next;
      //%D first = false;
    //%D }
    //%D this.many = false;
    //%D return not ? __inverted(all) : all;
  //%D }
  //%D many: boolean = false;
  //%D operand(range: boolean): number[] {
    //%D let out: number[] = [];
    //%D if (this.eat("[")) {
      //%D const many = this.many;
      //%D out = this.sets_();
      //%D this.many = many;
      //%D return out;
    //%D }
    //%D if (this.eat("\\q{")) this.fail("strings in a set are not supported yet");
    //%D let from = this.single(out);
    //%D if (from >= 0) {
      //%D let to = from;
      //%D if (range && this.peek() === "-" && this.source.charAt(this.at + 1) !== "-") {
        //%D this.at++;
        //%D to = this.single(out);
        //%D if (to < 0) this.fail("Invalid character class");
        //%D if (from > to) this.fail("Range out of order in character class");
      //%D }
      //%D out.push(from, to);
    //%D }
    //%D return this.ignoreCase ? __withCases(out) : __ranges(out);
  //%D }
  //%D single(out: number[]): number {
    //%D const c = this.peek();
    //%D if (c === "\\") {
      //%D const d = this.source.charAt(this.at + 1);
      //%D if (d !== "" && "&-!#%,:;<=>@`~".includes(d)) { this.at += 2; return d.charCodeAt(0); }
      //%D return this.member(out);
    //%D }
    //%D if ("()[]{}/-|".includes(c)) this.fail("Invalid character in character class");
    //%D if ("&!#$%*+,.:;<=>?@^`~".includes(c) && this.source.charAt(this.at + 1) === c) this.fail("Invalid set operation in character class");
    //%D return this.point();
  //%D }
  // A character of `[...]`, or -1 after adding a set such as `\d` to `out`.
  member(out: number[]): number {
    if (!this.eat("\\")) return this.point();
    if (this.eat("b")) return 8;
    if (this.unicode && this.eat("-")) return 45;
    const kind = this.kind();
    if (kind.length === 0) return this.escaped();
    for (const x of kind) out.push(x);
    return -1;
  }
  set(ranges: number[]): number[] {
    if (this.ignoreCase && ranges.length === 2 && ranges[0] === ranges[1]) ranges = __withCases(ranges);
    const out = [this.back ? 4 : 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for (let i = 0; i < ranges.length; i += 2) {
      const from = ranges[i], to = ranges[i + 1];
      for (let c = from; c <= to && c < 256; c++) out[2 + (c >> 5)] |= 1 << (c & 31);
      if (to >= 256) out.push(Math.max(from, 256), to);
    }
    out[1] = out.length - 1;
    return out;
  }

  // Adds what a match from `pc` can start with to `bits`; false if not known.
  starts(pc: number, bits: __I32, depth: number): boolean {
    const code = this.code;
    if (depth > 20) return false;
    while (true) {
      const op = code[pc];
      if (op === 1) {
        const c = code[pc + 1];
        if (c < 256) bits[c >> 5] = bits[c >> 5] | (1 << (c & 31));
        return true;
      }
      if (op === 3) {
        for (let i = 0; i < 8; i++) bits[i] = bits[i] | code[pc + 2 + i];
        return true;
      }
      if (op === 8 || op === 19 || op === 21) pc += 2;
      else if (op === 9) pc += 3;
      else if (op === 20) {
        if (code[pc + 2] === 0 && !this.starts(pc + code[pc + 5], bits, depth + 1)) return false;
        pc += 6;
      } else if (op >= 10 && op <= 13) pc += 1;
      else if (op === 16) pc += code[pc + 2];
      else if (op === 17) pc += 2;
      else if (op === 5) { if (code[pc + 1] < 0) return false; pc += code[pc + 1]; }
      else if (op === 6 || op === 7) {
        if (!this.starts(pc + 2, bits, depth + 1)) return false;
        pc += code[pc + 1];
      } else if (op === 18) {
        if (!this.starts(pc + 4, bits, depth + 1)) return false;
        if (code[pc + 1] > 0) return true;
        pc += code[pc + 3];
      } else return false;
    }
  }

  // Looks for a match in `s` from `from`, or only there. The groups are in
  // `caps` then.
  find(s: string, from: number, only: boolean): boolean {
    const u = __units(s), n = s.length | 0, caps = this.caps, slots = this.slots | 0, first = this.first, must = this.must | 0;
    // Where `must` is next, once it has been looked for.
    let i = from | 0, next = -1;
    // One that starts with `^` matches only there.
    if (!this.multiline && this.code[0] === 10) only = true;
    // A run that finds nothing leaves the groups as they were.
    for (let k = 0; k < slots; k++) caps[k] = -1;
    while (i <= n) {
      if (first !== null && !only) {
        while (i < n) {
          const c = u[i] & 0xffff;
          if (c >= 256 || ((first[c >> 5] >>> (c & 31)) & 1) !== 0) break;
          i = (i + 1) | 0;
        }
        if (i >= n) return false;
      }
      if (must >= 0 && next < i && !only) {
        next = i;
        while (next < n && (u[next] & 0xffff) !== must) next = (next + 1) | 0;
        if (next >= n) return false;
      }
      this.sp = 0;
      const end = this.run(u, n, 0, i);
      if (end >= 0) {
        caps[0] = i;
        caps[1] = end | 0;
        return true;
      }
      if (only) return false;
      i = (i + 1) | 0;
    }
    return false;
  }
  // Makes room for the choices of any one step.
  grow(sp: number): void {
    const more = __I32(this.room * 2);
    __copy(more, 0, this.stack, 0, sp);
    this.stack = more;
    this.room = (this.room * 2) | 0;
  }
  // Where the set at `pc` ends its match of the character at `at`, or -1.
  one(u: __I16, n: number, pc: number, at: number): number {
    const code = this.code;
    if (at >= n) return -1;
    let c = u[at] & 0xffff;
    if (c < 256) return ((code[(pc + 2 + (c >> 5)) | 0] >>> (c & 31)) & 1) !== 0 ? at + 1 : -1;
    let end = (at + 1) | 0;
    if (this.unicode && (c & 0xfc00) === 0xd800 && end < n && (u[end] & 0xfc00) === 0xdc00) {
      c = (0x10000 + ((c & 0x3ff) << 10) + (u[end] & 0x3ff)) | 0;
      end = (end + 1) | 0;
    }
    return this.inside(pc, c) ? end : -1;
  }
  before(u: __I16, pc: number, at: number): number {
    if (at <= 0) return -1;
    let end = (at - 1) | 0;
    let c = u[end] & 0xffff;
    if (this.unicode && (c & 0xfc00) === 0xdc00 && end > 0 && (u[(end - 1) | 0] & 0xfc00) === 0xd800) {
      end = (end - 1) | 0;
      c = (0x10000 + ((u[end] & 0x3ff) << 10) + (c & 0x3ff)) | 0;
    }
    return this.inside(pc, c) ? end : -1;
  }
  inside(pc: number, c: number): boolean {
    const code = this.code;
    if (c < 256) return ((code[(pc + 2 + (c >> 5)) | 0] >>> (c & 31)) & 1) !== 0;
    // The first range that ends at `c` or later.
    const first = (pc + 10) | 0;
    let from = 0, to = ((code[(pc + 1) | 0] - 9) | 0) >> 1;
    const n = to;
    while (from < to) {
      const mid = (from + to) >> 1;
      if (code[(first + 2 * mid + 1) | 0] < c) from = (mid + 1) | 0; else to = mid;
    }
    return from < n && code[(first + 2 * from) | 0] <= c;
  }
  word(u: __I16, n: number, i: number): boolean {
    if (i < 0 || i >= n) return false;
    const c = u[i] & 0xffff;
    return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57) || c === 95;
  }
  newline(c: number): boolean { return c === 10 || c === 13 || c === 0x2028 || c === 0x2029; }

  // Follows the code from `pc`; where the match from `at` ends, or -1.
  // `stack` has three numbers for each choice: go on at `pc` from `at`, or
  // from any position down to the third. With `pc` below 0: put `at` back in
  // slot `-1 - pc`.
  run(u: __I16, n: number, pc: number, at: number): number {
    const code = this.code, caps = this.caps, base = this.sp | 0, most = (this.slots * 3 + 8) | 0;
    let stack = this.stack, sp = base;
    if (((sp + most) | 0) > this.room) { this.grow(sp); stack = this.stack; }
    pc = pc | 0;
    at = at | 0;
    while (true) {
      let ok = true;
      if (((sp + most) | 0) > this.room) { this.grow(sp); stack = this.stack; }
      switch (code[pc]) {
        case 0:
          this.sp = sp;
          return at;
        case 1:
          if (at < n && (u[at] & 0xffff) === code[(pc + 1) | 0]) { at = (at + 1) | 0; pc = (pc + 2) | 0; } else ok = false;
          break;
        case 2:
          if (at > 0 && (u[(at - 1) | 0] & 0xffff) === code[(pc + 1) | 0]) { at = (at - 1) | 0; pc = (pc + 2) | 0; } else ok = false;
          break;
        case 3: {
          const c = at < n ? u[at] & 0xffff : -1;
          if (c >= 0 && c < 256) {
            if (((code[(pc + 2 + (c >> 5)) | 0] >>> (c & 31)) & 1) !== 0) { at = (at + 1) | 0; pc = (pc + 1 + code[(pc + 1) | 0]) | 0; } else ok = false;
            break;
          }
          const end = this.one(u, n, pc, at) | 0;
          if (end >= 0) { at = end; pc = (pc + 1 + code[(pc + 1) | 0]) | 0; } else ok = false;
          break;
        }
        case 4: {
          const end = this.before(u, pc, at) | 0;
          if (end >= 0) { at = end; pc = (pc + 1 + code[(pc + 1) | 0]) | 0; } else ok = false;
          break;
        }
        case 5:
          pc = (pc + code[(pc + 1) | 0]) | 0;
          break;
        case 6:
          stack[sp] = (pc + code[(pc + 1) | 0]) | 0;
          stack[(sp + 1) | 0] = at;
          stack[(sp + 2) | 0] = -1;
          sp = (sp + 3) | 0;
          pc = (pc + 2) | 0;
          break;
        case 7:
          stack[sp] = (pc + 2) | 0;
          stack[(sp + 1) | 0] = at;
          stack[(sp + 2) | 0] = -1;
          sp = (sp + 3) | 0;
          pc = (pc + code[(pc + 1) | 0]) | 0;
          break;
        case 8: {
          const slot = code[(pc + 1) | 0];
          stack[sp] = (-1 - slot) | 0;
          stack[(sp + 1) | 0] = caps[slot];
          stack[(sp + 2) | 0] = -1;
          sp = (sp + 3) | 0;
          caps[slot] = at;
          pc = (pc + 2) | 0;
          break;
        }
        case 9: {
          const to = code[(pc + 2) | 0];
          for (let i = code[(pc + 1) | 0] | 0; i < to; i++) {
            const old = caps[i];
            if (old >= 0) {
              stack[sp] = (-1 - i) | 0;
              stack[(sp + 1) | 0] = old;
              stack[(sp + 2) | 0] = -1;
              sp = (sp + 3) | 0;
              caps[i] = -1;
            }
          }
          pc = (pc + 3) | 0;
          break;
        }
        case 10:
          if (at === 0 || (this.multiline && this.newline(u[(at - 1) | 0] & 0xffff))) pc = (pc + 1) | 0; else ok = false;
          break;
        case 11:
          if (at === n || (this.multiline && this.newline(u[at] & 0xffff))) pc = (pc + 1) | 0; else ok = false;
          break;
        case 12:
          if (this.word(u, n, (at - 1) | 0) !== this.word(u, n, at)) pc = (pc + 1) | 0; else ok = false;
          break;
        case 13:
          if (this.word(u, n, (at - 1) | 0) === this.word(u, n, at)) pc = (pc + 1) | 0; else ok = false;
          break;
        case 14:
        case 15: {
          const g = code[(pc + 1) | 0] * 2, from = caps[g | 0], size = (caps[(g + 1) | 0] - from) | 0;
          if (from >= 0 && caps[(g + 1) | 0] >= 0) {
            const to = code[pc] === 14 ? at : (at - size) | 0;
            if (to < 0 || to + size > n) ok = false;
            for (let i = 0; ok && i < size; i++) {
              const a = u[(from + i) | 0] & 0xffff, b = u[(to + i) | 0] & 0xffff;
              if (a !== b && !(this.ignoreCase && __foldCase(a) === b)) ok = false;
            }
            if (ok) at = code[pc] === 14 ? (at + size) | 0 : to;
          }
          pc = (pc + 2) | 0;
          break;
        }
        case 16: {
          const mark = sp, negative = code[(pc + 1) | 0] === 1;
          this.sp = sp;
          const found = this.run(u, n, (pc + 3) | 0, at) >= 0;
          if (found && !negative) this.keep(mark);
          else if (found) this.unwind(mark);
          sp = this.sp | 0;
          stack = this.stack;
          if (found !== negative) pc = (pc + code[(pc + 2) | 0]) | 0; else ok = false;
          break;
        }
        case 17:
          if (caps[code[(pc + 1) | 0]] === at) ok = false; else pc = (pc + 2) | 0;
          break;
        case 22:
          if (caps[code[(pc + 1) | 0]] === at && caps[(code[(pc + 1) | 0] + 1) | 0] > code[(pc + 2) | 0]) ok = false; else pc = (pc + 3) | 0;
          break;
        // A loop that counts: from 0, whether to go on, and one more.
        case 19:
        case 21: {
          const slot = code[(pc + 1) | 0], old = caps[slot];
          stack[sp] = (-1 - slot) | 0;
          stack[(sp + 1) | 0] = old;
          stack[(sp + 2) | 0] = -1;
          sp = (sp + 3) | 0;
          caps[slot] = code[pc] === 19 ? 0 : (old + 1) | 0;
          pc = (pc + 2) | 0;
          break;
        }
        case 20: {
          const times = caps[code[(pc + 1) | 0]], max = code[(pc + 3) | 0], out = (pc + code[(pc + 5) | 0]) | 0;
          if (times < code[(pc + 2) | 0]) { pc = (pc + 6) | 0; break; }
          if (max >= 0 && times >= max) { pc = out; break; }
          const lazy = code[(pc + 4) | 0] === 1;
          stack[sp] = lazy ? (pc + 6) | 0 : out;
          stack[(sp + 1) | 0] = at;
          stack[(sp + 2) | 0] = -1;
          sp = (sp + 3) | 0;
          pc = lazy ? out : (pc + 6) | 0;
          break;
        }
        default: {
          const max = code[(pc + 2) | 0], item = (pc + 4) | 0, next = (pc + code[(pc + 3) | 0]) | 0;
          const stop = max >= 0 && max < n - at ? (at + max) | 0 : n | 0;
          let i = at;
          if (code[item] === 1) {
            const c = code[(item + 1) | 0];
            while (i < stop && (u[i] & 0xffff) === c) i = (i + 1) | 0;
          } else if (!this.unicode) {
            while (i < stop) {
              const c = u[i] & 0xffff;
              if (c < 256 ? ((code[(item + 2 + (c >> 5)) | 0] >>> (c & 31)) & 1) === 0 : !this.inside(item, c)) break;
              i = (i + 1) | 0;
            }
          } else {
            let left = max;
            while (i < n && left !== 0) {
              const end = this.one(u, n, item, i) | 0;
              if (end < 0) break;
              i = end;
              left--;
            }
          }
          let low = (at + code[(pc + 1) | 0]) | 0;
          if (this.unicode && code[item] !== 1) {
            // Characters of two units count as one.
            low = at;
            for (let k = code[(pc + 1) | 0] | 0; k > 0 && low <= i; k--) low = low < i && (u[low] & 0xfc00) === 0xd800 && low + 1 < n && (u[(low + 1) | 0] & 0xfc00) === 0xdc00 ? (low + 2) | 0 : (low + 1) | 0;
          }
          if (i < low) { ok = false; break; }
          if (i > low) {
            stack[sp] = next;
            stack[(sp + 1) | 0] = i;
            stack[(sp + 2) | 0] = low;
            sp = (sp + 3) | 0;
          }
          at = i;
          pc = next;
        }
      }
      if (ok) continue;
      // Back to the last choice.
      while (true) {
        if (sp === base) { this.sp = base; return -1; }
        sp = (sp - 3) | 0;
        const to = stack[sp], old = stack[(sp + 1) | 0], low = stack[(sp + 2) | 0];
        if (to < 0) {
          caps[(-1 - to) | 0] = old;
          continue;
        }
        pc = to;
        at = old;
        if (low >= 0) {
          at = (at - 1) | 0;
          if (this.unicode && at > low && (u[at] & 0xfc00) === 0xdc00 && (u[(at - 1) | 0] & 0xfc00) === 0xd800) at = (at - 1) | 0;
          if (at > low) { stack[(sp + 1) | 0] = at; sp = (sp + 3) | 0; }
        }
        break;
      }
    }
  }
  // Drops the choices since `mark`, and keeps what puts groups back.
  keep(mark: number): void {
    const stack = this.stack, sp = this.sp | 0;
    let to = mark | 0;
    for (let i = mark | 0; i < sp; i = (i + 3) | 0) {
      if (stack[i] >= 0) continue;
      stack[to] = stack[i];
      stack[(to + 1) | 0] = stack[(i + 1) | 0];
      stack[(to + 2) | 0] = -1;
      to = (to + 3) | 0;
    }
    this.sp = to;
  }
  unwind(mark: number): void {
    const stack = this.stack, caps = this.caps;
    for (let i = ((this.sp | 0) - 3) | 0; i >= mark; i = (i - 3) | 0) if (stack[i] < 0) caps[(-1 - stack[i]) | 0] = stack[(i + 1) | 0];
    this.sp = mark | 0;
  }
}

function __common(c: number): boolean {
  return c === 32 || (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
}

// The other case of the characters that `i` treats as one: ASCII, Latin-1,
// Greek and Cyrillic letters.
function __foldCase(c: number): number {
  if (c < 128) return (c >= 65 && c <= 90) || (c >= 97 && c <= 122) ? c ^ 32 : c;
  if (c >= 0xc0 && c <= 0xfe && c !== 0xd7 && c !== 0xf7 && c !== 0xdf) return c ^ 32;
  if (c >= 0x100 && c <= 0x17f) {
    const odd = (c >= 0x139 && c <= 0x148) || (c >= 0x179 && c <= 0x17e);
    if (c === 0x130 || c === 0x131 || c === 0x138 || c === 0x149 || c === 0x178 || c === 0x17f) return c;
    return ((c & 1) === 1) === odd ? c + 1 : c - 1;
  }
  if ((c >= 0x391 && c <= 0x3a9 && c !== 0x3a2)) return c + 32;
  if ((c >= 0x3b1 && c <= 0x3c9 && c !== 0x3c2)) return c - 32;
  if (c >= 0x410 && c <= 0x42f) return c + 32;
  if (c >= 0x430 && c <= 0x44f) return c - 32;
  if (c >= 0x400 && c <= 0x40f) return c + 80;
  if (c >= 0x450 && c <= 0x45f) return c - 80;
  return c;
}
// Ranges in order, without overlaps.
function __ranges(r: number[]): number[] {
  const at: number[] = [];
  for (let i = 0; i < r.length; i += 2) at.push(i);
  at.sort((a, b) => r[a] - r[b]);
  const out: number[] = [];
  for (const i of at) {
    const n = out.length;
    if (n > 0 && r[i] <= out[n - 1] + 1) out[n - 1] = Math.max(out[n - 1], r[i + 1]);
    else out.push(r[i], r[i + 1]);
  }
  return out;
}
function __inverted(r: number[]): number[] {
  const out: number[] = [];
  let from = 0;
  for (let i = 0; i < r.length; i += 2) {
    if (r[i] > from) out.push(from, r[i] - 1);
    from = r[i + 1] + 1;
  }
  if (from <= 0x10ffff) out.push(from, 0x10ffff);
  return out;
}
function __withCases(r: number[]): number[] {
  const out = r.slice();
  for (let i = 0; i < r.length; i += 2)
    for (let c = r[i]; c <= r[i + 1] && c < 0x460; c++) {
      const o = __foldCase(c);
      if (o !== c) out.push(o, o);
    }
  return __ranges(out);
}

const __patterns: Map<string, __Pattern> = new Map<string, __Pattern>();
// A `RegExp` that several threads use has the pattern of the one that made it,
// which holds the state of a search. Each thread searches with its own: in
// programs with threads the compiler writes this for `re.pattern/*own*/`.
//%4 let __theirPattern: __Pattern | null = null;
//%4 let __samePattern: __Pattern | null = null;
//%4 function __ownPattern(re: RegExp): __Pattern {
//%4   const p = re.pattern;
//%4   if (p.home === __patterns) return p;
//%4   if (p === __theirPattern && __samePattern !== null) return __samePattern;
//%4   const key = p.flags + "/" + p.source;
//%4   let own = __patterns.get(key);
//%4   if (own === undefined) {
//%4     own = new __Pattern(p.source, p.flags);
//%4     __patterns.set(key, own);
//%4   }
//%4   __theirPattern = p;
//%4   __samePattern = own;
//%4   return own;
//%4 }
// Those that are written out in the program, by their numbers.
const __literals: (RegExp | null)[] = [];

// The strings of templates, each with the raw ones (`templates.rs`).
const __templates: [unknown, string[]][] = [];
function __template(strings: unknown, raw: string[]): any {
  __templates.push([strings, raw]);
  return strings;
}
const __tagged: string[][] = [];
function __tagStrings(strings: string[], raw: string[]): string[] {
  __tagged.push(strings, raw);
  return strings;
}
function __rawOf(strings: string[]): string[] {
  for (let i = 0; i < __tagged.length; i += 2) if (__tagged[i] === strings) return __tagged[i + 1];
  throw new TypeError("these are not the strings of a template");
}
function __String_raw(strings: any, ...v: unknown[]): string {
  const raw: any = __rawStrings(strings), n = Number(__property(raw, "length"));
  let text = "";
  for (let i = 0; i < n; i++) text += String(__property(raw, String(i))) + (i + 1 < n && i < v.length ? String(v[i]) : "");
  return text;
}
function __rawStrings(x: unknown): any {
  for (let i = 0; i < __tagged.length; i += 2) if (__tagged[i] === x) return __tagged[i + 1];
  for (const t of __templates) if (t[0] === x) return t[1];
  return __property(x, "raw");
}

/// What `process.hrtime` gives as the text of one number.
function __nanoseconds(t: number[]): string { return t[0] + String(t[1]).padStart(9, "0"); }
class __Symbol {
  __key: string;
  description: string | undefined;
  constructor(key: string, description: string | undefined) {
    this.__key = key;
    this.description = description;
  }
  toString(): string { return "Symbol(" + (this.description ?? "") + ")"; }
  valueOf(): __Symbol { return this; }
}
/// What the program keeps in `globalThis`.
const __globals: Record<string, unknown> = {};
let __symbolCount = 0;
const __sharedStateOfSymbols: Map<string, __Symbol> = new Map<string, __Symbol>();
function __symbol(description: unknown, key?: string): __Symbol {
  // Two threads can read the same count.
  const text = description === undefined ? undefined : __text(description);
  const s = new __Symbol(key ?? "@@:" + ++__symbolCount + "." + Math.random() + ":" + (text ?? ""), text);
  //%o __lock(220);
  //%e __sharedStateOfMade.set(s.__key, s);
  //%o __unlock(220);
  return s;
}
// The one symbol with this key.
function __symbolAt(key: string, description: string): __Symbol {
  //%o __lock(220);
  let s = __sharedStateOfSymbols.get(key);
  if (s === undefined) {
    s = new __Symbol(key, description);
    __sharedStateOfSymbols.set(key, s);
  }
  //%o __unlock(220);
  return s;
}
function __symbolFor(name: unknown): __Symbol { return __symbolAt("@@:for:" + __text(name), __text(name)); }
function __symbolKeyFor(s: __Symbol): string | undefined { return s.__key.startsWith("@@:for:") ? s.description : undefined; }
//%e // The symbols of a program that asks for those of an object.
//%e const __sharedStateOfMade: Map<string, __Symbol> = new Map<string, __Symbol>();
function __symbolNamed(key: string): __Symbol {
  //%o __lock(220);
  //%e const made = __sharedStateOfMade.get(key);
  //%o __unlock(220);
  //%e if (made !== undefined) return made;
  return new __Symbol(key, undefined);
}
// The properties of `x` that have symbols as names, by the keys of those.
function __symbolSlots(x: unknown): [string, unknown][] {
  const out: [string, unknown][] = [];
  if (__isRecord(x)) {
    const r = x as Record<string, unknown>;
    for (const k of r.__all()) if (__isSymbolKey(k)) out.push([k, r.__get(k)]);
  } else if (__typeName(x) === "__Record") {
    const map = __valueAt(x, 2), table = map === null ? null : __valueAt(map, 0), items = map === null ? __valueAt(x, 1) : __valueAt(map, 1);
    const names = table === null ? __valueAt(__valueAt(x, 0), 0) : __valueAt(table, 0), hashes = table === null ? null : __valueAt(table, 1);
    for (let i = 0, n = __size(names); i < n; i++) {
      const k = __valueAt(names, i), hash = table === null ? 0 : __valueAt(hashes, i);
      if (typeof k === "string" && !(typeof hash === "number" && hash < 0) && __isSymbolKey(k)) out.push([k, __valueAt(items, i)]);
    }
  } else for (let i = 0, n = __size(x); i < n; i++) {
    const k = __slotAt(x, i);
    if (__isSymbolKey(k) && !(__optionalAt(x, i) && __valueAt(x, i) === undefined)) out.push([k, __valueAt(x, i)]);
  }
  //%g const more = __isRecord(x) || __typeName(x) === "__Record" ? undefined : __moreOf(x);
  //%g if (more !== undefined) for (const p of __symbolSlots(more)) out.push(p);
  return out;
}
// As `Symbol(name)`, for the key of a symbol.
function __symbolText(key: string): string {
  if (!key.startsWith("@@:")) return "Symbol(Symbol." + key.slice(1) + ")";
  if (key.startsWith("@@:for:")) return "Symbol(" + key.slice(7) + ")";
  if (key.startsWith("@@:Symbol.")) return "Symbol(" + key.slice(3) + ")";
  return "Symbol(" + key.slice(key.indexOf(":", 3) + 1) + ")";
}
// The symbols that are names of properties of `x`.
function __symbolKeys(x: unknown): string[] {
  //%p if (x instanceof __Proxy && x.__made) return __symbolKeys(x.__t);
  //%p if (__isRecord(x) && (x as Record<string, unknown>).__special) return (x as Record<string, unknown>).__every().filter((k) => __isSymbolKey(k));
  return __symbolSlots(x).map((s) => s[0]);
}
function __symbolsOf(x: unknown): any {
  const out: any[] = [];
  if (__kind(x) === 7) {
    for (const k of __symbolKeys(x)) out.push(!k.startsWith("@@:") ? __symbolAt(k, "Symbol." + k.slice(1)) : k.startsWith("@@:for:") ? __symbolAt(k, k.slice(7)) : __symbolNamed(k));
  }
  //%r const named = __onLists.get(x);
  //%r if (named !== undefined) for (const [k] of __symbolSlots(named)) if (k.startsWith("@@:")) out.push(k.startsWith("@@:for:") ? __symbolAt(k, k.slice(7)) : __symbolNamed(k));
  return out;
}
// `const {} = x` and `const { ...rest } = x`
function __present(x: unknown): boolean {
  if (x === null || x === undefined) throw new TypeError("Cannot destructure '" + x + "' as it is " + x + ".");
  return true;
}
// `x; let x = 1;`
function __constant(): any { throw new TypeError("Assignment to constant variable."); }
function __early(name: string): any { throw new ReferenceError("Cannot access '" + name + "' before initialization"); }
// Whether `Object.prototype` has this property.
function __ofObject(name: unknown): boolean {
  const k = __text(name);
  return k === "toString" || k === "valueOf" || k === "hasOwnProperty" || k === "isPrototypeOf" || k === "propertyIsEnumerable" || k === "toLocaleString" || k === "constructor" || k === "__proto__" ||
    k === "__defineGetter__" || k === "__defineSetter__" || k === "__lookupGetter__" || k === "__lookupSetter__";
}
// Whether `x` has `key` from its prototype, for a class of the language.
function __inherits(x: unknown, key: string): boolean {
  const kind = __kind(x);
  if (kind === 7 && __typeName(x) === "__Record") return __recordInherits(x, key);
  if (__ofObject(key)) return true;
  if (kind === 5) return __inNames(key, " apply bind call ");
  if (kind === 6) return __inNames(key, " at concat copyWithin entries every fill filter find findIndex findLast findLastIndex flat flatMap forEach includes indexOf join keys lastIndexOf map pop push reduce reduceRight reverse shift slice some sort splice toReversed toSorted toSpliced unshift values with ");
  if (kind !== 7) return false;
  if (x instanceof Error) return __inNames(key, " message name stack ");
  const name = __typeName(x);
  if (name === "Map") return __inNames(key, " get set has delete clear size forEach keys values entries ");
  if (name === "Set") return __inNames(key, " add has delete clear size forEach keys values entries ");
  if (name === "Promise") return __inNames(key, " then catch finally ");
  if (name === "Date") return __inNames(key, " getTime toISOString toJSON ");
  return name === "RegExp" && __inNames(key, " exec test source flags global ");
}
// The same for a record.
function __recordInherits(x: unknown, key: string): boolean {
  // By their lengths first: most keys are none of these.
  const n = key.length;
  if (n < 7 || n === 10 || n === 12 || n === 15 || n > 20) return false;
  const c = key.charCodeAt(0);
  if (c !== 116 && c !== 118 && c !== 104 && c !== 105 && c !== 112 && c !== 99 && c !== 95 || !__ofObject(key)) return false;
  //%b if (__valueAt(x, 3) === true) return false;
  //%5 if (__endsBare(x)) return false;
  return true;
}
function __inNames(key: string, names: string): boolean { return names.includes(" " + key + " "); }
function __never(x: unknown): boolean { return false; }
// `typeof x.toString`, given `x.toString`.
function __typeofCommon(x: unknown, f: unknown): string { return f === undefined && !(__typeName(x) === "__Record" && (x as Record<string, unknown>).__has("toString")) ? "function" : typeof f; }
// Whether `x[name]` is what `Object.prototype` has: `toString` or `valueOf`.
function __inheritsPlain(x: any, name: string): boolean {
  const t = typeof x;
  if (t !== "object" && t !== "function") return false;
  if (x === null) throw new TypeError("Cannot read properties of null (reading '" + name + "')");
  if (name === "toString" && (t === "function" || Array.isArray(x))) return false;
  const tag = __tag(x);
  if (tag === "[object Date]" || name === "toString" && (tag === "[object RegExp]" || tag === "[object Error]")) return false;
  return !(name in x);
}

class RegExp {
  source: string;
  flags: string;
  lastIndex: number = 0;
  pattern: __Pattern;
  global: boolean;
  sticky: boolean;
  constructor(from: string | RegExp, flags?: string) {
    if (typeof from !== "string" && flags === undefined) {
      this.source = from.source;
      this.flags = from.flags;
      this.pattern = from.pattern;
      this.global = from.global;
      this.sticky = from.sticky;
      return;
    }
    let source = typeof from === "string" ? from : from.source;
    const f = flags ?? (typeof from === "string" ? "" : from.flags);
    let sorted = "";
    for (const c of ["d", "g", "i", "m", "s", "u", "v", "y"]) if (f.includes(c)) sorted += c;
    if (sorted.length !== f.length) throw new SyntaxError("Invalid flags supplied to RegExp constructor '" + f + "'");
    const key = sorted + "/" + source;
    let p = __patterns.get(key);
    if (p === undefined) {
      p = new __Pattern(source, sorted);
      __patterns.set(key, p);
    }
    this.pattern = p;
    this.source = source === "" ? "(?:)" : __slashed(source);
    this.flags = sorted;
    this.global = sorted.includes("g");
    this.sticky = sorted.includes("y");
  }
  get ignoreCase(): boolean { return this.flags.includes("i"); }
  get multiline(): boolean { return this.flags.includes("m"); }
  get dotAll(): boolean { return this.flags.includes("s"); }
  get unicode(): boolean { return this.flags.includes("u"); }
  get unicodeSets(): boolean { return this.flags.includes("v"); }
  get hasIndices(): boolean { return this.flags.includes("d"); }
  toString(): string { return "/" + this.source + "/" + this.flags; }
  __find(s: string): boolean {
    const p = this.pattern/*own*/, moves = this.global || this.sticky;
    const from = moves ? this.lastIndex : 0;
    if (from > s.length || !p.find(s, from, this.sticky)) {
      if (moves) this.lastIndex = 0;
      return false;
    }
    if (moves) this.lastIndex = p.caps[1];
    return true;
  }
  test(s: string): boolean { return this.__find(s); }
  exec(s: string): RegExpMatchArray | null { return this.__find(s) ? new RegExpMatchArray(this.pattern/*own*/, s) : null; }
  //%P [Symbol.match](s: string): RegExpMatchArray | null { return __re_match(s, this); }
  //%P [Symbol.matchAll](s: string): __Iterator<RegExpMatchArray> { return __re_matchAll(s, this); }
  //%P [Symbol.search](s: string): number { return __re_search(s, this); }
  //%P [Symbol.split](s: string, limit?: number): string[] { return __re_split(s, this, limit); }
  //%P [Symbol.replace](s: string, by: string | ((m: string, ...a: any[]) => string)): string {
  //%P   return __re_replace(s, this, false, typeof by === "string" ? by : (m) => __byGroups(by, m));
  //%P }
}
//%P function __byGroups(by: (m: string, ...a: any[]) => string, m: RegExpMatchArray): string {
//%P   const a: any[] = [];
//%P   for (let i = 1; i < m.items.length; i++) a.push(m.items[i]);
//%P   a.push(m.index, m.input);
//%P   if (m.groups !== undefined) a.push(m.groups);
//%P   return by(m.items[0]!, ...a);
//%P }
// The pattern with number `i` of those that are written out in the program.
function __shared(source: string, flags: string, i: number): RegExp {
  while (__literals.length <= i) __literals.push(null);
  const known = __literals[i];
  if (known !== null) {
    known.lastIndex = 0;
    return known;
  }
  const re = new RegExp(source, flags);
  __literals[i] = re;
  return re;
}
function __pattern(source: string, flags: string, i: number): RegExp { return new RegExp(__shared(source, flags, i)); }
// `/` and line ends of a source as they are in a literal.
function __slashed(s: string): string {
  if (!s.includes("/") && !s.includes("\n")) return s;
  let out = "", inside = false;
  for (let i = 0; i < s.length; i++) {
    const c = s.charAt(i);
    if (c === "\\") { out += c + s.charAt(++i); continue; }
    if (c === "[") inside = true;
    else if (c === "]") inside = false;
    out += c === "/" && !inside ? "\\/" : c === "\n" ? "\\n" : c;
  }
  return out;
}

// A match. The compiler reads `m[1]` from `items`.
class RegExpMatchArray extends __Iterable<string> {
  items: (string | undefined)[];
  index: number;
  input: string;
  groups: Record<string, string> | undefined = undefined;
  //%i indices: RegExpIndicesArray | undefined = undefined;
  constructor(p: __Pattern, s: string) {
    super();
    const caps = p.caps;
    this.index = caps[0];
    this.input = s;
    const items = new Array<string | undefined>(p.groups);
    for (let i = 0; i < p.groups; i++) {
      const from = caps[i * 2], to = caps[i * 2 + 1];
      if (from >= 0 && to >= 0) items[i] = s.slice(from, to);
    }
    this.items = items;
    if (p.names.length > 0) {
      const groups: Record<string, string> = {};
      for (let i = 0; i < p.names.length; i++) {
        const x = items[p.nameOf[i]];
        if (x !== undefined) groups[p.names[i]] = x;
      }
      this.groups = groups;
    }
    //%i if (p.places) this.indices = new RegExpIndicesArray(p);
  }
  __strings(): string[] {
    const out: string[] = [];
    for (const x of this.items) {
      if (x === undefined) throw new TypeError("a group that did not match has no string");
      out.push(x);
    }
    return out;
  }
  [Symbol.iterator](): __Iterator<string> { return new __ArrayValues<string>(this.__strings()); }
  // What an `any` gives when it is iterated.
  __items(): unknown { return this.items; }
  toJSON(): unknown { return this.items; }
}
type RegExpExecArray = RegExpMatchArray;
// A match as a list that takes anything (`twice.rs`).
//%r function __matchList(x: any): any {
//%r   if (!(x instanceof RegExpMatchArray)) return x;
//%r   const out: any[] = [], named: Record<string, unknown> = {};
//%r   for (const i of x.items) out.push(i);
//%r   named["index"] = x.index;
//%r   named["input"] = x.input;
//%r   named["groups"] = x.groups;
//%r   __onLists.set(out, named);
//%r   return out;
//%r }
// `[]` in `const [, a, b] = r.exec(s) ?? []`.
function __noMatch(): RegExpMatchArray {
  const m = new RegExp("").exec("")!;
  m.items = new Array<string | undefined>(100);
  return m;
}
// Where the groups of a match start and end, for the flag `d`.
class RegExpIndicesArray extends __Iterable<[number, number]> {
  items: ([number, number] | undefined)[];
  groups: Record<string, [number, number]> | undefined = undefined;
  constructor(p: __Pattern) {
    super();
    const caps = p.caps, items = new Array<[number, number] | undefined>(p.groups);
    for (let i = 0; i < p.groups; i++) {
      const from = caps[i * 2], to = caps[i * 2 + 1];
      if (from >= 0 && to >= 0) items[i] = [from, to];
    }
    this.items = items;
    if (p.names.length > 0) {
      const groups: Record<string, [number, number]> = {};
      for (let i = 0; i < p.names.length; i++) {
        const x = items[p.nameOf[i]];
        if (x !== undefined) groups[p.names[i]] = x;
      }
      this.groups = groups;
    }
  }
  [Symbol.iterator](): __Iterator<[number, number]> {
    const out: [number, number][] = [];
    for (const x of this.items) {
      if (x === undefined) throw new TypeError("a group that did not match has no indices");
      out.push(x);
    }
    return new __ArrayValues<[number, number]>(out);
  }
}

class __Matches extends __Iterator<RegExpMatchArray> {
  re: RegExp;
  input: string;
  last: RegExpMatchArray | null = null;
  constructor(re: RegExp, input: string) {
    super();
    this.re = new RegExp(re);
    this.re.lastIndex = re.lastIndex;
    this.input = input;
  }
  __more(): boolean {
    const m = this.re.exec(this.input);
    this.last = m;
    if (m === null) return false;
    if (m.items[0] === "") this.re.lastIndex = __after(this.re, this.input, this.re.lastIndex);
    return true;
  }
  __value(): RegExpMatchArray {
    const m = this.last;
    if (m === null) throw new Error("no value");
    return m;
  }
}
type RegExpStringIterator<T> = __Iterator<T>;

// The position after the character at `i`.
function __after(re: RegExp, s: string, i: number): number {
  if (re.pattern.unicode && i + 1 < s.length) {
    const c = s.charCodeAt(i), d = s.charCodeAt(i + 1);
    if (c >= 0xd800 && c < 0xdc00 && d >= 0xdc00 && d < 0xe000) return i + 2;
  }
  return i + 1;
}
function __re_match(s: string, re: RegExp): RegExpMatchArray | null {
  if (!re.global) return re.exec(s);
  // The compiler did not see the flag `g`. All matches, without an index.
  const all = __re_matches(s, re);
  if (all === null) return null;
  const m = new RegExpMatchArray(re.pattern/*own*/, s);
  m.items = new Array<string | undefined>(all.length);
  for (let i = 0; i < all.length; i++) m.items[i] = all[i];
  m.index = -1;
  m.groups = undefined;
  return m;
}
// `s.match(re)` with the flag `g`.
function __re_matches(s: string, re: RegExp): string[] | null {
  //%E if (re.global) return __matchesBy(s, re);
  const out: string[] = [], p = re.pattern/*own*/;
  let at = 0;
  while (at <= s.length && p.find(s, at, re.sticky)) {
    const from = p.caps[0], to = p.caps[1];
    out.push(s.slice(from, to));
    at = to === from ? __after(re, s, to) : to;
  }
  re.lastIndex = 0;
  return out.length === 0 ? null : out;
}
// With the program's own `exec`.
//%E function __matchesBy(s: string, re: RegExp): string[] | null {
//%E   const out: string[] = [];
//%E   re.lastIndex = 0;
//%E   for (let m = re.exec(s); m !== null; m = re.exec(s)) {
//%E     const it = m.items[0]!;
//%E     out.push(it);
//%E     if (it === "") re.lastIndex = __after(re, s, re.lastIndex);
//%E   }
//%E   return out.length === 0 ? null : out;
//%E }
function __re_matchAll(s: string, re: RegExp): __Iterator<RegExpMatchArray> {
  if (!re.global) throw new TypeError("String.prototype.matchAll called with a non-global RegExp argument");
  return new __Matches(re, s);
}
function __re_search(s: string, re: RegExp): number { return re.pattern/*own*/.find(s, 0, re.sticky) ? re.pattern/*own*/.caps[0] : -1; }
function __re_split(s: string, re: RegExp, limit?: number): string[] {
  const out: string[] = [], p = re.pattern/*own*/, max = limit ?? 4294967295;
  if (max === 0) return out;
  if (s === "") return p.find(s, 0, true) ? out : [""];
  let from = 0, at = 0;
  while (at < s.length && p.find(s, at, false)) {
    const a = p.caps[0], z = p.caps[1];
    if (a >= s.length) break;
    // An empty match right after the last piece splits nothing.
    if (z === from) { at = __after(re, s, a); continue; }
    out.push(s.slice(from, a));
    if (out.length === max) return out;
    for (let i = 1; i < p.groups; i++) {
      const b = p.caps[i * 2], e = p.caps[i * 2 + 1];
      out.push(b < 0 || e < 0 ? "" : s.slice(b, e));
      if (out.length === max) return out;
    }
    from = z;
    at = z === a ? __after(re, s, z) : z;
  }
  out.push(s.slice(from));
  return out;
}
function __re_replace(s: string, re: RegExp, all: boolean, by: string | ((m: RegExpMatchArray) => string)): string {
  if (all && !re.global) throw new TypeError("String.prototype.replaceAll called with a non-global RegExp argument");
  const p = re.pattern/*own*/, marks = typeof by === "string" && by.includes("$");
  const parts: string[] = [];
  let from = 0, at = re.sticky && !re.global ? re.lastIndex : 0;
  while (at <= s.length && p.find(s, at, re.sticky)) {
    const a = p.caps[0], z = p.caps[1];
    parts.push(s.slice(from, a));
    if (typeof by !== "string") parts.push(by(new RegExpMatchArray(p, s)));
    else if (marks) __templateOf(by, p).put(parts, p, s);
    else parts.push(by);
    from = z;
    at = z === a ? __after(re, s, z) : z;
    if (!re.global) break;
  }
  if (re.global) re.lastIndex = 0;
  if (parts.length === 0) return s;
  parts.push(s.slice(from));
  return parts.join("");
}
// What replaces a match, with `$1`, `$<name>`, `$&` and the like, in parts:
// the number of a group, or -1 for a text, -2 for all before the match, and
// -3 for all after it.
class __Template {
  of: string;
  texts: string[] = [];
  kinds: number[] = [];
  constructor(by: string, p: __Pattern) {
    this.of = by;
    let from = 0, i = by.indexOf("$");
    while (i >= 0 && i + 1 < by.length) {
      const d = by.charAt(i + 1);
      let kind = -4, end = i + 2, text = "";
      if (d === "$") { kind = -1; text = "$"; }
      else if (d === "&") kind = 0;
      else if (d === "`") kind = -2;
      else if (d === "'") kind = -3;
      else if (d === "<" && p.names.length > 0) {
        const close = by.indexOf(">", i);
        if (close > 0) {
          const k = p.names.indexOf(by.slice(i + 2, close));
          kind = k < 0 ? -1 : p.nameOf[k];
          end = close + 1;
        }
      } else if (d >= "0" && d <= "9") {
        const e = by.charAt(i + 2), one = d.charCodeAt(0) - 48;
        const two = e >= "0" && e <= "9" ? one * 10 + e.charCodeAt(0) - 48 : 0;
        if (two > 0 && two < p.groups) { kind = two; end = i + 3; }
        else if (one > 0 && one < p.groups) kind = one;
      }
      if (kind > -4) {
        if (i > from) this.add(-1, by.slice(from, i));
        this.add(kind, text);
        from = end;
      } else end = i + 1;
      i = by.indexOf("$", end);
    }
    if (from < by.length) this.add(-1, by.slice(from));
  }
  add(kind: number, text: string): void { this.kinds.push(kind); this.texts.push(text); }
  // Adds what replaces the match that `p` has just found.
  put(to: string[], p: __Pattern, s: string): void {
    const caps = p.caps, kinds = this.kinds;
    for (let i = 0; i < kinds.length; i++) {
      const k = kinds[i];
      if (k === -1) to.push(this.texts[i]);
      else if (k === -2) to.push(s.slice(0, caps[0]));
      else if (k === -3) to.push(s.slice(caps[1]));
      else {
        const from = caps[k * 2], end = caps[k * 2 + 1];
        if (from >= 0 && end >= 0) to.push(s.slice(from, end));
      }
    }
  }
}
// The same as for the match before, in most cases.
function __templateOf(by: string, p: __Pattern): __Template {
  const last = p.template;
  if (last !== null && last.of === by) return last;
  return (p.template = new __Template(by, p));
}

// --- UTF-8.
function __size8(s: string): number {
  const u = __units(s), n = s.length | 0;
  let size = n;
  for (let i = 0; i < n; i++) {
    const c = u[i] & 0xffff;
    if (c < 0x80) continue;
    // Each half of a pair has two of its four bytes.
    if (c < 0x800) size++;
    else if (c < 0xd800 || c >= 0xe000) size += 2;
    else if (c < 0xdc00 && i + 1 < n && (u[i + 1] & 0xfc00) === 0xdc00) { size += 2; i++; }
    else size += 2;
  }
  return size;
}
function __bytes(s: string): __I8 {
  const u = __units(s), n = s.length | 0, size = __size8(s), out = __I8((size + 7) & ~7);
  if (size === n) {
    for (let i = 0; i < n; i++) out[i] = u[i];
    return out;
  }
  let at = 0;
  for (let i = 0; i < n; i++) {
    let c = u[i] & 0xffff;
    if (c < 0x80) { out[at] = c; at++; continue; }
    if (c < 0x800) { out[at] = 0xc0 | (c >> 6); out[at + 1] = 0x80 | (c & 63); at += 2; continue; }
    if (c >= 0xd800 && c < 0xe000) {
      const d = c < 0xdc00 && i + 1 < n ? u[i + 1] & 0xffff : 0;
      if (d >= 0xdc00 && d < 0xe000) {
        i++;
        c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00);
        out[at] = 0xf0 | (c >> 18);
        out[at + 1] = 0x80 | ((c >> 12) & 63);
        out[at + 2] = 0x80 | ((c >> 6) & 63);
        out[at + 3] = 0x80 | (c & 63);
        at += 4;
        continue;
      }
      c = 0xfffd;
    }
    out[at] = 0xe0 | (c >> 12);
    out[at + 1] = 0x80 | ((c >> 6) & 63);
    out[at + 2] = 0x80 | (c & 63);
    at += 3;
  }
  return out;
}
// The string of the bytes from `from` to `to`.
function __utf8(b: __I8, from: number, to: number): string {
  const n = (to - from) | 0, first = from | 0;
  let units = __I16(n), i = 0;
  while (i < n) {
    const c = b[first + i];
    if (c < 0) break;
    units[i] = c;
    i++;
  }
  if (i === n) return __ofUnits(units);
  let at = i;
  i = first + i;
  while (i < to) {
    const c = b[i] & 255;
    i++;
    if (c < 0x80) { units[at] = c; at++; continue; }
    let more = c >= 0xc2 && c < 0xe0 ? 1 : c >= 0xe0 && c < 0xf0 ? 2 : c >= 0xf0 && c < 0xf5 ? 3 : 0;
    let low = c === 0xe0 ? 0xa0 : c === 0xf0 ? 0x90 : 0x80, high = c === 0xed ? 0x9f : c === 0xf4 ? 0x8f : 0xbf;
    let x = more === 0 ? 0xfffd : c & (0x3f >> more);
    while (more > 0 && i < to && (b[i] & 255) >= low && (b[i] & 255) <= high) {
      x = (x << 6) | (b[i] & 63);
      i++;
      low = 0x80;
      high = 0xbf;
      more--;
    }
    if (more > 0) x = 0xfffd;
    if (x < 0x10000) { units[at] = x; at++; continue; }
    units[at] = 0xd800 + ((x - 0x10000) >> 10);
    units[at + 1] = 0xdc00 + ((x - 0x10000) & 0x3ff);
    at += 2;
  }
  const out = __I16(at);
  __copy(out, 0, units, 0, at);
  return __ofUnits(out);
}
// The first `n` of these bytes, of which there are a multiple of 8.
function __u8(a: __I8, n: number): Uint8Array {
  const out = new Uint8Array(0);
  out.data = a;
  out.length = n | 0;
  out.direct = n | 0;
  return out;
}
// The bytes from the first element on.
function __raw(from: Uint8Array): __I8 {
  const whole = from.direct === from.length ? from : new Uint8Array(from), out = __I8((whole.length + 7) & ~7);
  __copy(out, 0, whole.data, whole.start, whole.length);
  return out;
}

// `this.name = v` in a function that is called without `this`.
function __noThis(name: string, v: any): any { throw new TypeError("Cannot set properties of undefined (setting '" + name + "')"); }

// Ends the program where it gets to a statement that could not be compiled.
// The arguments of a call: `first` ends with those that were not given.
function __argumentsOf(first: any[], more: any[]): any[] {
  if (more.length > 0) return first.concat(more);
  while (first.length > 0 && first[first.length - 1] === undefined) first.pop();
  return first;
}
// The same as a value.
function __notHere(why: string): any { __unsupported(why); return undefined; }
function __unsupported(why: string): void {
  console.error("greent-tsc cannot compile this yet: " + why);
  __wasi_proc_exit(1);
}

// Errors of Node, which have a code.
class __RangeCode extends RangeError {
  code: string;
  constructor(message: string, code: string = "ERR_OUT_OF_RANGE") { super(message); this.code = code; }
}
class __TypeCode extends TypeError {
  code: string;
  constructor(message: string, code: string = "ERR_INVALID_ARG_TYPE") { super(message); this.code = code; }
}

// Ends the program for an exception that nothing caught.
function __uncaught(e: unknown): void {
  if (!(e instanceof Error)) return __uncaughtValue(e);
  console.error(e.message === "" ? e.name : e.name + ": " + e.message);
  __wasi_proc_exit(1);
}
function __uncaughtValue(e: unknown): void {
  if (typeof e === "string") console.error("Uncaught '" + e + "'");
  else if (typeof e === "number") console.error("Uncaught " + e);
  else console.error("Uncaught exception (not an Error)");
  __wasi_proc_exit(1);
}

// --- `node:worker_threads`. The statements of a worker's file run on a
// thread of its own, which has its own variables.

class __Listener {
  event: string;
  f: (x: any) => void;
  once: boolean;
  constructor(event: string, f: (x: any) => void, once: boolean) { this.event = event; this.f = f; this.once = once; }
}

class __Emitter {
  __listeners: __Listener[] = [];
  on(event: string, f: (x: any) => void): void { this.__listeners.push(new __Listener(event, f, false)); this.__changed(); }
  addListener(event: string, f: (x: any) => void): void { this.on(event, f); }
  once(event: string, f: (x: any) => void): void { this.__listeners.push(new __Listener(event, f, true)); this.__changed(); }
  off(event: string, f: (x: any) => void): void {
    const i = this.__listeners.findIndex((l) => l.event === event && l.f === f);
    if (i >= 0) this.__listeners = this.__listeners.filter((_, k) => k !== i);
    this.__changed();
  }
  removeListener(event: string, f: (x: any) => void): void { this.off(event, f); }
  removeAllListeners(event?: string): void {
    this.__listeners = this.__listeners.filter((l) => event !== undefined && l.event !== event);
    this.__changed();
  }
  listenerCount(event: string): number { return this.__listeners.filter((l) => l.event === event).length; }
  emit(event: string, x?: any): boolean {
    let any = false;
    for (const l of this.__listeners.filter((l) => l.event === event)) {
      if (l.once) this.__listeners = this.__listeners.filter((o) => o !== l);
      any = true;
      l.f(x);
    }
    if (any) this.__changed();
    return any;
  }
  // The listeners are others now.
  __changed(): void {}
}

class MessagePort extends __Emitter {
  __peer: MessagePort | null = null;
  __queue: unknown[] = [];
  __first: number = 0;
  // Of the thread that listens.
  __home: __Inbox | null = null;
  __closed: boolean = false;
  // Whether its thread waits for it, and whether it should.
  __kept: boolean = false;
  __keep: boolean = true;

  postMessage(value: any, transfer?: unknown[]): void {
    const copy = __structuredClone<unknown>(value, { transfer });
    const to = this.__peer;
    if (to === null || to.__closed) return;
    __lock(220);
    to.__queue.push(copy);
    const home = to.__home;
    __unlock(220);
    if (home !== null) home.post(() => to.__deliver());
  }
  // The next message, or null.
  __next(): { message: any } | null {
    __lock(220);
    const queue = this.__queue, at = this.__first;
    if (at >= queue.length) { __unlock(220); return null; }
    const message = queue[at];
    queue[at] = undefined;
    this.__first++;
    if (at >= 32 && at * 2 >= queue.length) {
      this.__queue = queue.slice(at + 1);
      this.__first = 0;
    }
    __unlock(220);
    return { message };
  }
  __deliver(): void {
    if (this.__closed) return;
    const m = this.__next();
    if (m !== null) this.emit("message", m.message);
  }
  start(): void {
    if (this.__home !== null || this.__closed) return;
    __lock(220);
    this.__home = __here();
    const n = this.__queue.length - this.__first;
    __unlock(220);
    for (let i = 0; i < n; i++) __loop.add(() => this.__deliver());
  }
  __changed(): void {
    const listens = !this.__closed && this.listenerCount("message") > 0;
    if (listens) this.start();
    this.__hold(listens && this.__keep);
  }
  __hold(kept: boolean): void {
    if (kept === this.__kept) return;
    this.__kept = kept;
    __loop.waiting += kept ? 1 : -1;
  }
  ref(): void { this.__keep = true; this.__changed(); }
  unref(): void { this.__keep = false; this.__changed(); }
  __end(): void {
    if (this.__closed) return;
    this.__closed = true;
    this.__hold(false);
    this.emit("close");
  }
  close(): void {
    const peer = this.__peer;
    __loop.add(() => this.__end());
    if (peer === null) return;
    const home = peer.__home;
    if (home === null) peer.__closed = true;
    else home.post(() => peer.__end());
  }
}

class MessageChannel {
  port1: MessagePort = new MessagePort();
  port2: MessagePort = new MessagePort();
  constructor() {
    this.port1.__peer = this.port2;
    this.port2.__peer = this.port1;
  }
}

function __receiveMessageOnPort(port: MessagePort): { message: any } | undefined {
  const m = port.__next();
  return m === null ? undefined : m;
}

// What a thread is: 0 is the main one, others are `Worker`s.
class __Self {
  id: number = 0;
  code: number = 0;
  port: MessagePort | null = null;
  data: unknown = null;
}
const __self: __Self = new __Self();

// `process.exit()` in a worker.
class __ThreadExit {
  code: number;
  constructor(code: number) { this.code = code; }
}

interface WorkerOptions { workerData?: any; name?: string; transferList?: unknown[]; }

class Worker extends __Emitter {
  threadId: number;
  __port: MessagePort;
  __inbox: __Inbox | null = null;
  __stopped: boolean = false;
  __code: number | null = null;
  __kept: boolean = true;

  constructor(file: number, options?: WorkerOptions) {
    super();
    const both = new MessageChannel();
    this.__port = both.port1;
    this.__port.unref();
    this.__port.on("message", (x) => { this.emit("message", x); });
    const data: unknown = options === undefined ? undefined : __structuredClone<unknown>(options.workerData, { transfer: options.transferList });
    __lock(220);
    this.threadId = ++__sharedState.ids;
    __unlock(220);
    __loop.waiting++;
    __startWorker(file, this, both.port2, data);
  }
  postMessage(value: any, transfer?: unknown[]): void { this.__port.postMessage(value, transfer); }
  // The thread ends when it next waits or takes a job.
  terminate(): Promise<number> {
    __lock(220);
    this.__stopped = true;
    const inbox = this.__inbox;
    __unlock(220);
    if (inbox !== null) inbox.post(() => { throw new __ThreadExit(1); });
    return new Promise<number>((resolve) => {
      if (this.__code !== null) resolve(this.__code);
      else this.once("exit", (code: number) => resolve(code));
    });
  }
  ref(): void { if (!this.__kept && this.__code === null) { this.__kept = true; __loop.waiting++; } }
  unref(): void { if (this.__kept && this.__code === null) { this.__kept = false; __loop.waiting--; } }
  __failed(e: unknown): void { if (!this.emit("error", e)) throw e; }
  __ended(code: number): void {
    this.__code = code;
    this.threadId = -1;
    if (this.__kept) __loop.waiting--;
    this.__port.__end();
    this.emit("exit", code);
  }
}

function __startWorker(file: number, worker: Worker, port: MessagePort, data: unknown): void {
  const home = __inbox, id = worker.threadId;
  __lock(220);
  __sharedState.starting.push(() => {
    __self.id = id;
    __self.port = port;
    __self.data = data;
    __lock(220);
    worker.__inbox = __inbox;
    const stopped = worker.__stopped;
    __unlock(220);
    let code = 1;
    if (!stopped) {
      home.post(() => { worker.emit("online"); });
      try {
        __runWorker(file);
        __loop.run();
        code = __self.code;
      } catch (e) {
        if (e instanceof __ThreadExit) code = e.code;
        else {
          let error: unknown = e;
          try { error = __structuredClone<unknown>(e); } catch (_) { error = new Error(String(e)); }
          home.post(() => worker.__failed(error));
        }
      }
    }
    __loop.clear();
    home.post(() => worker.__ended(code));
  });
  __unlock(220);
  if (__start() < 0) throw new Error("cannot start a thread");
}

// --- `Date`. The local time is UTC.

// The days from 1970-01-01 to the first of month `m` (0 is January) of `y`.
function __monthStart(y: number, m: number): number {
  y += Math.floor(m / 12);
  m -= Math.floor(m / 12) * 12;
  // Years that start in March, so that a leap day is the last one.
  const year = m < 2 ? y - 1 : y, month = m < 2 ? m + 10 : m - 2;
  const era = Math.floor(year / 400), inEra = year - era * 400;
  return era * 146097 + inEra * 365 + Math.floor(inEra / 4) - Math.floor(inEra / 100) + Math.floor((153 * month + 2) / 5) - 719468;
}

// The date of a day, as `(year * 12 + month) * 32 + day`.
function __civil(days: number): number {
  const z = days + 719468, era = Math.floor(z / 146097), day = z - era * 146097;
  const y = Math.floor((day - Math.floor(day / 1460) + Math.floor(day / 36524) - Math.floor(day / 146096)) / 365);
  const inYear = day - (365 * y + Math.floor(y / 4) - Math.floor(y / 100));
  const m = Math.floor((5 * inYear + 2) / 153), d = inYear - Math.floor((153 * m + 2) / 5) + 1;
  return ((y + era * 400) * 12 + m + 2) * 32 + d;
}

function __timeClip(t: number): number { return Math.abs(t) <= 8.64e15 ? Math.trunc(t) + 0 : NaN; }

function __timeOf(y: number, m: number, d: number, h: number, min: number, s: number, ms: number): number {
  const sum = y + m + d + h + min + s + ms;
  if (sum - sum !== 0) return NaN;
  const days = __monthStart(Math.trunc(y), Math.trunc(m)) + Math.trunc(d) - 1;
  return days * 86400000 + (Math.trunc(h) * 3600000 + Math.trunc(min) * 60000 + Math.trunc(s) * 1000 + Math.trunc(ms));
}

// 0 to 99 are years of the 20th century.
function __fullYear(y: number): number {
  const n = Math.trunc(y);
  return n >= 0 && n <= 99 ? 1900 + n : y;
}

function __Date_UTC(y: number, m: number = 0, d: number = 1, h: number = 0, min: number = 0, s: number = 0, ms: number = 0): number {
  return __timeClip(__timeOf(__fullYear(y), m, d, h, min, s, ms));
}

// The digits of `s` from `i`, `n` of them, as a number; -1 if they are not.
function __dateDigits(s: string, i: number, n: number): number {
  let v = 0;
  if (i + n > s.length) return -1;
  for (let k = i; k < i + n; k++) {
    const c = s.charCodeAt(k);
    if (c < 48 || c > 57) return -1;
    v = v * 10 + c - 48;
  }
  return v;
}

function __Date_parse(s: string): number {
  const t = __parseIso(s);
  return __timeClip(t === Infinity ? __parseDate(s) : t);
}

// `2020-01-02T03:04:05.678Z`; Infinity if `s` is not written so.
function __parseIso(s: string): number {
  let i = 0, y = 0, m = 1, d = 1, h = 0, min = 0, sec = 0, ms = 0, zone = 0;
  const sign = s.charCodeAt(0);
  if (sign === 43 || sign === 45) {
    y = __dateDigits(s, 1, 6);
    if (y < 0) return Infinity;
    if (sign === 45 && y === 0) return NaN;
    if (sign === 45) y = -y;
    i = 7;
  } else {
    y = __dateDigits(s, 0, 4);
    if (y < 0) return Infinity;
    i = 4;
  }
  if (s.charCodeAt(i) === 45) {
    m = __dateDigits(s, i + 1, 2);
    if (m < 0) return Infinity;
    i += 3;
    if (s.charCodeAt(i) === 45) {
      d = __dateDigits(s, i + 1, 2);
      if (d < 0) return Infinity;
      i += 3;
    }
  }
  if (i < s.length) {
    const t = s.charCodeAt(i);
    if (t !== 84 && t !== 116 && t !== 32) return Infinity;
    h = __dateDigits(s, i + 1, 2);
    min = __dateDigits(s, i + 4, 2);
    if (h < 0 || min < 0 || s.charCodeAt(i + 3) !== 58) return Infinity;
    i += 6;
    if (s.charCodeAt(i) === 58) {
      sec = __dateDigits(s, i + 1, 2);
      if (sec < 0) return Infinity;
      i += 3;
      if (s.charCodeAt(i) === 46) {
        const from = ++i;
        let unit = 100;
        while (i < s.length && __dateDigits(s, i, 1) >= 0) {
          ms += Math.floor(__dateDigits(s, i++, 1) * unit);
          unit = unit > 1 ? unit / 10 : 0;
        }
        if (i === from) return Infinity;
      }
    }
    const z = s.charCodeAt(i);
    if (z === 90 || z === 122) i++;
    else if (z === 43 || z === 45) {
      const zh = __dateDigits(s, i + 1, 2), zm = __dateDigits(s, i + 4, 2);
      if (zh < 0 || zm < 0 || s.charCodeAt(i + 3) !== 58) return Infinity;
      if (zh > 23 || zm > 59) return NaN;
      zone = (zh * 60 + zm) * (z === 43 ? 1 : -1);
      i += 6;
    }
    if (i !== s.length) return Infinity;
  }
  if (m < 1 || m > 12 || d < 1 || d > 31 || h > 24 || min > 59 || sec > 59 || (h === 24 && min + sec + ms > 0)) return NaN;
  return __timeOf(y, m - 1, d, h, min - zone, sec, ms);
}

const __MONTHS = "JanFebMarAprMayJunJulAugSepOctNovDec";
const __DAYS = "SunMonTueWedThuFriSat";

// `Dec 25, 1995 13:30 GMT+0900`, `25 December 1995`, `12/25/1995 1:30 PM`.
function __parseDate(s: string): number {
  const nums: number[] = [], time: number[] = [];
  let month = -1, zone = 0, half = -1, i = 0;
  const n = s.length;
  while (i < n) {
    const c = s.charCodeAt(i);
    if (c === 40) {
      while (i < n && s.charCodeAt(i) !== 41) i++;
      i++;
    } else if (c >= 48 && c <= 57) {
      let v = 0;
      const from = i;
      while (i < n && __dateDigits(s, i, 1) >= 0) v = v * 10 + __dateDigits(s, i++, 1);
      const next = s.charCodeAt(i);
      if (next === 58 && time.length < 2) { time.push(v); i++; }
      else if (time.length > 0 && time.length < 3 && s.charCodeAt(from - 1) === 58) {
        time.push(v);
        if (next === 46) {
          let ms = 0, unit = 100;
          i++;
          while (i < n && __dateDigits(s, i, 1) >= 0) { ms += Math.floor(__dateDigits(s, i++, 1) * unit); unit = unit > 1 ? unit / 10 : 0; }
          while (time.length < 3) time.push(0);
          time.push(ms);
        }
      } else nums.push(v);
    } else if ((c | 32) >= 97 && (c | 32) <= 122) {
      // `toLowerCase` would bring in the tables of all letters.
      let word = "";
      while (i < n && (s.charCodeAt(i) | 32) >= 97 && (s.charCodeAt(i) | 32) <= 122) word += String.fromCharCode(s.charCodeAt(i++) | 32);
      if (word === "am" || word === "pm") half = word === "am" ? 0 : 12;
      else if (word === "z" || word === "gmt" || word === "utc" || word === "ut") zone = 0;
      else if (word === "t" && nums.length > 0) continue;
      else if (word.length >= 3) {
        const key = String.fromCharCode(word.charCodeAt(0) - 32) + word.slice(1, 3), at = __MONTHS.indexOf(key);
        if (at >= 0 && at % 3 === 0) month = at / 3;
        else if (nums.length > 0 || __DAYS.indexOf(key) % 3 !== 0) return NaN;
      } else return NaN;
    } else if ((c === 43 || c === 45) && time.length > 0) {
      const sign = c === 43 ? 1 : -1, four = __dateDigits(s, i + 1, 4), two = __dateDigits(s, i + 1, 2);
      if (four >= 0) { zone = sign * (Math.floor(four / 100) * 60 + four % 100); i += 5; }
      else if (two >= 0) {
        const rest = s.charCodeAt(i + 3) === 58 ? __dateDigits(s, i + 4, 2) : -1;
        zone = sign * (two * 60 + (rest < 0 ? 0 : rest));
        i += rest < 0 ? 3 : 6;
      } else return NaN;
    } else i++;
  }
  // Numbers that are left out are 1, also the year: 2001.
  const count = nums.length;
  if (count < (month >= 0 ? 1 : 2) || count > 3) return NaN;
  while (nums.length < 3) nums.push(1);
  const yearFirst = nums[0] < 1 || nums[0] > 31;
  let y = 0, d = 1;
  if (month >= 0) {
    y = nums[yearFirst ? 0 : 1];
    d = nums[yearFirst ? 1 : 0];
  } else {
    y = nums[yearFirst ? 0 : 2];
    month = nums[yearFirst ? 1 : 0] - 1;
    d = nums[yearFirst ? 2 : 1];
  }
  if (y < 50) y += 2000;
  else if (y < 100) y += 1900;
  while (time.length < 4) time.push(0);
  let h = time[0];
  if (half >= 0) {
    if (h > 12) return NaN;
    h = h % 12 + half;
  }
  if (month < 0 || month > 11 || d < 1 || d > 31 || time[1] > 59 || time[2] > 59) return NaN;
  if (h > 24 || (h === 24 && time[1] + time[2] + time[3] > 0)) return NaN;
  return __timeOf(y, month, d, h, time[1] - zone, time[2], time[3]);
}

// Writes `v` with `width` digits and the unit `after`; returns where it ends.
function __put(out: __I16, at: number, v: number, width: number, after: number): number {
  for (let i = at + width - 1; i >= at; i--) {
    const rest = Math.floor(v / 10);
    out[i] = 48 + v - rest * 10;
    v = rest;
  }
  out[at + width] = after;
  return at + width + 1;
}

function __pad(n: number, width: number): string { return ("" + n).padStart(width, "0"); }

// What `new Date(x)` is given in JavaScript.
function __dateFrom(x: any): number | string | Date {
  if (typeof x === "string" || typeof x === "number") return x;
  if (x instanceof Date) return x;
  return x === undefined ? NaN : +x;
}
class Date {
  __time: number;
  constructor(from?: number | string | Date, m?: number, d: number = 1, h: number = 0, min: number = 0, s: number = 0, ms: number = 0) {
    if (from === undefined) this.__time = Date.now();
    else if (typeof from === "string") this.__time = __Date_parse(from);
    else if (typeof from !== "number") this.__time = from.__time;
    else this.__time = __timeClip(m === undefined ? from : __timeOf(__fullYear(from), m, d, h, min, s, ms));
  }
  // 0 the year, 1 the month, 2 the day of the month, 3 the weekday, 4 the
  // hour, 5 the minute, 6 the second, 7 the millisecond.
  __part(what: number): number {
    const t = this.__time;
    if (t !== t) return NaN;
    const days = Math.floor(t / 86400000), ms = t - days * 86400000;
    if (what === 3) return (days % 7 + 11) % 7;
    if (what === 4) return Math.floor(ms / 3600000);
    if (what === 5) return Math.floor(ms / 60000) % 60;
    if (what === 6) return Math.floor(ms / 1000) % 60;
    if (what === 7) return ms % 1000;
    const date = __civil(days);
    if (what === 2) return date - Math.floor(date / 32) * 32;
    const months = Math.floor(date / 32), y = Math.floor(months / 12);
    return what === 0 ? y : months - y * 12;
  }
  // The date `y`-`m`-`d` at the same time of day.
  __setDay(y: number, m: number, d: number): number {
    const t = this.__time;
    this.__time = __timeClip(__timeOf(y, m, d, 0, 0, 0, t - Math.floor(t / 86400000) * 86400000));
    return this.__time;
  }
  // The time of the same day.
  __setTime(h: number, min: number, s: number, ms: number): number {
    const t = Math.floor(this.__time / 86400000) * 86400000;
    this.__time = __timeClip(t + __timeOf(1970, 0, 1, h, min, s, ms));
    return this.__time;
  }

  getTime(): number { return this.__time; }
  valueOf(): number { return this.__time; }
  getTimezoneOffset(): number { return this.__time - this.__time; }
  getFullYear(): number { return this.__part(0); }
  getMonth(): number { return this.__part(1); }
  getDate(): number { return this.__part(2); }
  getDay(): number { return this.__part(3); }
  getHours(): number { return this.__part(4); }
  getMinutes(): number { return this.__part(5); }
  getSeconds(): number { return this.__part(6); }
  getMilliseconds(): number { return this.__part(7); }
  getUTCFullYear(): number { return this.__part(0); }
  getYear(): number { return this.__part(0) - 1900; }
  setYear(y: number): number { const n = Math.trunc(y); return this.setFullYear(n >= 0 && n <= 99 ? 1900 + n : y); }
  toGMTString(): string { return this.toUTCString(); }
  getUTCMonth(): number { return this.__part(1); }
  getUTCDate(): number { return this.__part(2); }
  getUTCDay(): number { return this.__part(3); }
  getUTCHours(): number { return this.__part(4); }
  getUTCMinutes(): number { return this.__part(5); }
  getUTCSeconds(): number { return this.__part(6); }
  getUTCMilliseconds(): number { return this.__part(7); }
  setTime(t: number): number { this.__time = __timeClip(t); return this.__time; }
  setFullYear(y: number, m?: number, d?: number): number {
    if (!this.__valid()) this.__time = 0;
    return this.__setDay(y, m ?? this.__part(1), d ?? this.__part(2));
  }
  setMonth(m: number, d?: number): number { return this.__setDay(this.__part(0), m, d ?? this.__part(2)); }
  setDate(d: number): number { return this.__setDay(this.__part(0), this.__part(1), d); }
  setHours(h: number, min?: number, s?: number, ms?: number): number { return this.__setTime(h, min ?? this.__part(5), s ?? this.__part(6), ms ?? this.__part(7)); }
  setMinutes(min: number, s?: number, ms?: number): number { return this.__setTime(this.__part(4), min, s ?? this.__part(6), ms ?? this.__part(7)); }
  setSeconds(s: number, ms?: number): number { return this.__setTime(this.__part(4), this.__part(5), s, ms ?? this.__part(7)); }
  setMilliseconds(ms: number): number { return this.__setTime(this.__part(4), this.__part(5), this.__part(6), ms); }
  setUTCFullYear(y: number, m?: number, d?: number): number {
    if (!this.__valid()) this.__time = 0;
    return this.__setDay(y, m ?? this.__part(1), d ?? this.__part(2));
  }
  setUTCMonth(m: number, d?: number): number { return this.__setDay(this.__part(0), m, d ?? this.__part(2)); }
  setUTCDate(d: number): number { return this.__setDay(this.__part(0), this.__part(1), d); }
  setUTCHours(h: number, min?: number, s?: number, ms?: number): number { return this.__setTime(h, min ?? this.__part(5), s ?? this.__part(6), ms ?? this.__part(7)); }
  setUTCMinutes(min: number, s?: number, ms?: number): number { return this.__setTime(this.__part(4), min, s ?? this.__part(6), ms ?? this.__part(7)); }
  setUTCSeconds(s: number, ms?: number): number { return this.__setTime(this.__part(4), this.__part(5), s, ms ?? this.__part(7)); }
  setUTCMilliseconds(ms: number): number { return this.__setTime(this.__part(4), this.__part(5), this.__part(6), ms); }
  __date(): string {
    return __DAYS.substr(this.__part(3) * 3, 3) + " " + __MONTHS.substr(this.__part(1) * 3, 3) + " " + __pad(this.__part(2), 2) + " " + this.__year();
  }
  __year(): string {
    const y = this.__part(0);
    return (y < 0 ? "-" : "") + __pad(Math.abs(y), 4);
  }
  __clock(): string { return __pad(this.__part(4), 2) + ":" + __pad(this.__part(5), 2) + ":" + __pad(this.__part(6), 2) + " GMT"; }
  __valid(): boolean { return this.__time === this.__time; }
  toString(): string { return this.__valid() ? this.__date() + " " + this.toTimeString() : "Invalid Date"; }
  toDateString(): string { return this.__valid() ? this.__date() : "Invalid Date"; }
  toTimeString(): string { return this.__valid() ? this.__clock() + "+0000 (Coordinated Universal Time)" : "Invalid Date"; }
  toUTCString(): string {
    if (!this.__valid()) return "Invalid Date";
    return __DAYS.substr(this.__part(3) * 3, 3) + ", " + __pad(this.__part(2), 2) + " " + __MONTHS.substr(this.__part(1) * 3, 3) + " " + this.__year() + " " + this.__clock();
  }
  toISOString(): string {
    if (!this.__valid()) throw new RangeError("Invalid time value");
    const t = this.__time, days = Math.floor(t / 86400000), ms = t - days * 86400000;
    const date = __civil(days), months = Math.floor(date / 32), y = Math.floor(months / 12);
    const plain = y >= 0 && y <= 9999;
    const out = __I16(plain ? 24 : 27);
    let at = 0;
    if (!plain) out[at++] = y < 0 ? 45 : 43;
    at = __put(out, at, Math.abs(y), plain ? 4 : 6, 45);
    at = __put(out, at, months - y * 12 + 1, 2, 45);
    at = __put(out, at, date - months * 32, 2, 84);
    at = __put(out, at, Math.floor(ms / 3600000), 2, 58);
    at = __put(out, at, Math.floor(ms / 60000) % 60, 2, 58);
    at = __put(out, at, Math.floor(ms / 1000) % 60, 2, 46);
    __put(out, at, ms % 1000, 3, 90);
    return __ofUnits(out);
  }
  toJSON(): string | null { return this.__valid() ? this.toISOString() : null; }
  // As in American English, which is what Node writes unless it is told more.
  toLocaleDateString(locale?: "en-US"): string {
    if (!this.__valid()) return "Invalid Date";
    const y = this.__part(0);
    return (this.__part(1) + 1) + "/" + this.__part(2) + "/" + (y <= 0 ? 1 - y : y);
  }
  toLocaleTimeString(locale?: "en-US"): string {
    if (!this.__valid()) return "Invalid Date";
    const h = this.__part(4);
    return (h % 12 === 0 ? 12 : h % 12) + ":" + __pad(this.__part(5), 2) + ":" + __pad(this.__part(6), 2) + " " + (h < 12 ? "AM" : "PM");
  }
  toLocaleString(locale?: "en-US"): string {
    return this.__valid() ? this.toLocaleDateString() + ", " + this.toLocaleTimeString() : "Invalid Date";
  }
}

// --- `WeakMap` and `WeakSet`. They keep their keys: WebAssembly has no weak
// references.

// --- structuredClone.
class DOMException extends Error {
  constructor(message?: string, name: string = "Error") { super(message); this.name = name; }
}

// The copies that were made, by what they are of.
class __Copies {
  table: __Table<unknown> = new __Table<unknown>(8);
  items: unknown[] = [];
  set(x: unknown, copy: unknown): void {
    if (this.table.full()) this.table = this.table.packed();
    this.table.add(x, __hash(x));
    this.items.push(copy);
  }
}

function __notCloned(what: string): never { throw new DOMException(what + " could not be cloned.", "DataCloneError"); }

function __copyAll(x: unknown, made: __Copies): unknown {
  const kind = __kind(x);
  if (kind < 5) return x;
  if (kind === 5) __notCloned("a function");
  const e = made.table.find(x, __hash(x));
  if (e >= 0) return made.items[e];
  if (kind === 7) {
    const name = __typeName(x);
    if (name === "SharedArrayBuffer") return x;
    if (name === "MessagePort") throw new DOMException("Object that needs transfer was found in message but not listed in transferList", "DataCloneError");
    if (name === "Promise" || name === "WeakMap" || name === "WeakSet") __notCloned("#<" + name + ">");
    // Views of shared memory stay views of it.
    let of = x instanceof __Typed ? __fieldOf(x, "made") : undefined;
    //%1 if (x instanceof __BigTyped) of = __fieldOf(x, "made");
    if (of === null) {
      // Nothing else has its elements.
      const out = __copyOf(x);
      for (let i = 0; i < __size(x); i++) if (__keyAt(x, i) === "data") __setAt(out, i, __copyOf(__valueAt(x, i)));
      made.set(x, out);
      return out;
    }
    if (__typeName(of) === "SharedArrayBuffer") {
      for (let i = 0; i < __size(of); i++) {
        const part = __valueAt(of, i);
        if (__kind(part) === 6) made.set(part, part);
      }
    }
  }
  //%z // The copy of an object is a plain one.
  //%z if (__isRecord(x)) {
  //%z   const plain: Record<string, unknown> = {};
  //%z   made.set(x, plain);
  //%z   for (const k of __keysOf(x)) plain[k] = __copyAll(__property(x, k), made);
  //%z   return plain;
  //%z }
  const flat = __flat(x);
  if (flat === 2) __notCloned("an object with getters or setters");
  const out = __copyOf(x);
  made.set(x, out);
  if (flat === 1) return out;
  const n = __size(x);
  for (let i = 0; i < n; i++) {
    const v = __valueAt(x, i);
    if (__kind(v) >= 5) __setAt(out, i, __copyAll(v, made));
  }
  return out;
}

function __structuredClone<T>(x: T, options?: { transfer?: unknown[] }): T {
  const made = new __Copies();
  if (options !== undefined && options.transfer !== undefined) for (const t of options.transfer) made.set(t, t);
  return __copyAll(x, made) as T;
}

// What `Object.freeze` (3), `seal` (2) and `preventExtensions` (1) were called
// with, in programs that ask for it: records know it themselves.
const __fixedObjects: Map<unknown, number> = new Map<unknown, number>();
// Each has a hash, so that `__numbered` tells the others apart.
// Of which kinds there are some, a bit for each; 256 for those of the map.
let __fixedKinds: number = 0;
function __fixed<T>(x: T, how: number): T {
  const kind = __kind(x);
  if (kind < 5) return x;
  if (__fixedKinds === 0) __fixedKinds = 1;
  //%G if (__isRecord(x)) { const r = x as unknown as Record<string, unknown>; if (how > r.__level) r.__level = how; __hash(x); return x; }
  __fixedKinds = __fixedKinds | 1 << kind;
  __fixedObjects.set(x, Math.max(how, __fixedObjects.get(x) ?? 0));
  return x;
}
function __levelOf(x: unknown): number {
  //%G if (__isRecord(x)) return (x as Record<string, unknown>).__level;
  if (!__numbered(x) || (__fixedKinds >> __kind(x) & 1) === 0) return 0;
  return __fixedObjects.get(x) ?? 0;
}
// Whether `x` is fixed at least as much as by `how`.
function __changes(x: unknown, how: number): boolean {
  if (__kind(x) < 5) return true;
  const is = __levelOf(x);
  return is >= how || (is > 0 && __kind(x) !== 5 && __keysOf(x).length === 0);
}
function __fixedName(x: unknown): string {
  if (__kind(x) === 6) return "[object Array]";
  //%b if (__isRecord(x) && (x as Record<string, unknown>).__bare) return "[object Object]";
  //%5 if (__isRecord(x) && __underName(x) !== "") return "#<" + __underName(x) + ">";
  return __kind(x) === 5 || x instanceof Error ? __text(x) : "#<" + __className(x) + ">";
}
function __readOnly(x: unknown, key: string): boolean {
  throw new TypeError("Cannot assign to read only property '" + key + "' of " + (__kind(x) === 5 ? "function" : "object") + " '" + __fixedName(x) + "'");
}
function __notAdded(key: string): boolean { throw new TypeError("Cannot add property " + key + ", object is not extensible"); }
function __notDropped(x: unknown, key: string): boolean { throw new TypeError("Cannot delete property '" + key + "' of " + __fixedName(x)); }
// Whether `x[key]` can be stored (`fixed_stores.rs`).
// `sets`: whether some object of the program has a setter of that name.
function __mayPut(x: unknown, key: unknown, strict: boolean, sets: boolean): boolean {
  if (__fixedKinds === 0) return true;
  const level = __levelOf(x);
  return level === 0 || __putsIn(x, level, key, strict, sets);
}
function __putsIn(x: unknown, level: number, key: unknown, strict: boolean, sets: boolean): boolean {
  const k = __keyText(key);
  //%p if (__isRecord(x)) { const d = (x as Record<string, unknown>).__defined(k); if (d !== null && d.__accessor()) return true; }
  //%p //%z if (__isRecord(x) && !(x as Record<string, unknown>).__has(k)) for (let at: unknown = (x as Record<string, unknown>).__under; __isRecord(at); at = (at as Record<string, unknown>).__under) {
  //%p //%z   if (!(at as Record<string, unknown>).__has(k)) continue;
  //%p //%z   const d = (at as Record<string, unknown>).__defined(k);
  //%p //%z   if (d !== null && d.__accessor()) return true;
  //%p //%z   break;
  //%p //%z }
  const kind = __kind(x);
  if (kind === 7 && !__isRecord(x)) {
    // A field that its class has, or one with a setter.
    const n = __size(x);
    for (let i = 0; i < n; i++) if (__slotAt(x, i) === k) {
      if (__accessorAt(x, i) !== 0) return true;
      if ((level > 2 || __optionalAt(x, i)) && __valueAt(x, i) === undefined) return strict && __notAdded(k);
      return level < 3 || (strict && __readOnly(x, k));
    }
    if (sets) return true;
  }
  // It is taken to get shorter: the new length is not known here.
  if (kind === 6 && level === 2 && k === "length" && __size(x) > 0) return strict && __notDropped(x, __text(__size(x) - 1));
  if (kind === 6 ? k === "length" || (__isIndex(k) && __small(k) < __size(x)) : __hasKey(x, k)) return level < 3 || (strict && __readOnly(x, k));
  return strict && __notAdded(k);
}
function __mayDrop(x: unknown, key: unknown, strict: boolean): boolean {
  if (__fixedKinds === 0) return true;
  const level = __levelOf(x);
  if (level < 2) return true;
  const k = __keyText(key);
  if (!(__kind(x) === 6 ? __isIndex(k) && __small(k) < __size(x) : __hasKey(x, k))) return true;
  return strict && __notDropped(x, k);
}
// A method of arrays with `count` arguments. The array would grow by `more`,
// if that is known.
function __mayChange(x: unknown, name: string, count: number, more: number): boolean {
  if (__fixedKinds === 0 || __kind(x) !== 6) return true;
  const level = __levelOf(x);
  if (level === 0) return true;
  const n = __size(x);
  if (name === "push" || name === "unshift") return count > 0 ? __notAdded(__text(n)) : level < 3 || __readOnly(x, "length");
  if (name === "splice" && more > 0) return __notAdded(__text(n));
  if (level === 1) return true;
  if (name === "pop") return n > 0 ? __notDropped(x, __text(n - 1)) : level < 3 || __readOnly(x, "length");
  if (name === "shift" || name === "splice") {
    if (name === "splice" ? more === 0 : n === 0) return level < 3 || __readOnly(x, "length");
    return level < 3 ? __notDropped(x, __text(n - 1)) : __readOnly(x, "0");
  }
  return level < 3 || n < (name === "sort" || name === "reverse" ? 2 : 1) || __readOnly(x, "0");
}
function __mayAssign(to: unknown, from: unknown): boolean {
  if (__fixedKinds !== 0 && __kind(from) >= 5 && __levelOf(to) !== 0) for (const k of __keysOf(from)) __mayPut(to, k, true, false);
  return true;
}
function __mayDefine(x: unknown, key: unknown): boolean {
  if (__fixedKinds === 0) return true;
  const level = __levelOf(x);
  if (level === 0) return true;
  const k = __keyText(key);
  if (!__hasKey(x, k)) throw new TypeError("Cannot define property " + k + ", object is not extensible");
  if (level === 3) throw new TypeError("Cannot redefine property: " + k);
  return true;
}
function __mayGetPrototype(x: unknown): boolean {
  if (__fixedKinds !== 0 && __levelOf(x) !== 0) throw new TypeError(__fixedName(x) + " is not extensible");
  return true;
}
// `x[name](...)`
function __mayCall(x: unknown, name: unknown, count: number): boolean {
  if (__fixedKinds === 0 || __kind(x) !== 6) return true;
  const n = __keyText(name);
  return !(n === "push" || n === "pop" || n === "shift" || n === "unshift" || n === "splice" || n === "sort" || n === "reverse" || n === "fill" || n === "copyWithin") || __mayChange(x, n, count, n === "splice" ? count - 3 : 0);
}
// The same for what has no name; they give `x`.
function __toChange<T>(x: T, name: string, count: number): T { __mayChange(x, name, count, name === "splice" ? count - 3 : 0); return x; }
function __toPut<T>(x: T, key: unknown, strict: boolean): T {
  if (!__mayPut(x, key, strict, true)) __notStored();
  return x;
}
function __toDrop<T>(x: T, key: unknown, strict: boolean): T {
  if (!__mayDrop(x, key, strict)) __notStored();
  return x;
}
function __notStored(): boolean { __unsupported("the value of a store in a fixed object, in code that is not strict"); return true; }

class WeakMap<K, V> {
  __map: Map<K, V> = new Map<K, V>();
  constructor(entries?: [K, V][] | null) { if (entries) for (const [k, v] of entries) this.__map.set(k, v); }
  get(key: K): V | undefined { return this.__map.get(key); }
  has(key: K): boolean { return this.__map.has(key); }
  set(key: K, value: V): WeakMap<K, V> { this.__map.set(key, value); return this; }
  delete(key: K): boolean { return this.__map.delete(key); }
}

// It holds the object as long as it is there itself.
class WeakRef<T> {
  #target: T;
  constructor(target: T) { this.#target = target; }
  deref(): T | undefined { return this.#target; }
}

class FinalizationRegistry<T> {
  __cleanup: (held: T) => void;
  constructor(cleanup: (held: T) => void) { this.__cleanup = cleanup; }
  register(target: unknown, held: T, token?: unknown): void {}
  unregister(token: unknown): boolean { return false; }
}

class WeakSet<T> {
  __set: Set<T> = new Set<T>();
  constructor(values?: T[] | null) { if (values) for (const v of values) this.__set.add(v); }
  has(value: T): boolean { return this.__set.has(value); }
  add(value: T): WeakSet<T> { this.__set.add(value); return this; }
  delete(value: T): boolean { return this.__set.delete(value); }
}

// `require(name)` with a name that is not in the source of the program.
class __NoModule extends Error {
  code: string = "MODULE_NOT_FOUND";
}
// A function of one of Node's modules that is not there yet.
function __lacksNow(name: string): any { throw new Error("`" + name + "` is not supported by greent-tsc yet"); }
function __lacks(name: string): any { return (...a: any[]): any => { throw new Error("`" + name + "` is not supported by greent-tsc yet"); }; }
// What `import()` gives for a file of CommonJS or a module of Node.
function __asModule(x: any): any {
  const all: Record<string, unknown> = {};
  if (typeof x === "object" && x !== null || typeof x === "function") for (const k of Object.keys(x)) all[k] = x[k];
  all["default"] = x;
  return all;
}
class __NoImport extends Error {
  code: string = "ERR_MODULE_NOT_FOUND";
}
// The options of an error, which can be anything in JavaScript.
function __causeOf(o: unknown): { cause?: unknown } | undefined { const of: any = o; return __kind(o) === 7 && "cause" in of ? { cause: of.cause } : undefined; }
function __noSuchImport(name: unknown): any { __unsupported("`import()` of a name that is only known as the program runs: " + __text(name)); return undefined; }
function __noImport(name: string): any { throw new __NoImport("Cannot find " + (name.startsWith(".") || name.startsWith("/") ? "module" : "package") + " '" + name + "'"); }
function __noModule(name: unknown): any { throw new __NoModule("Cannot find module '" + __text(name) + "'"); }

// What a `for...in` of JavaScript goes through (`shown.rs`).
function __withShown(x: any, names: string[]): any {
  const all: Record<string, unknown> = {};
  for (const k of __keysOf(x)) all[k] = true;
  for (const k of names) all[k] = true;
  return all;
}

// `Object(x)`: a string or number stays what it is, as there are no objects
// for them.
function __asObject(x: any): any { return x === null || x === undefined ? {} as any : x; }
// `Object(x) === x`
function __isObject(x: any): boolean { return x !== null && (typeof x === "object" || typeof x === "function"); }

// An array that the language has just made, and its pairs, as `any[]`s.
function __looseItem(x: unknown): unknown { return __kind(x) === 6 && __plainList(x) === null ? __looseList(x) : x; }
function __looseList(x: unknown): any[] {
  const plain = __plainList(x);
  if (plain !== null) return plain;
  const out: unknown[] = [], n = __size(x);
  for (let i = 0; i < n; i++) out.push(__looseItem(__valueAt(x, i)));
  return out;
}

// An array of strings in which the program stores other values, too.
function __looseTexts(x: any): any {
  if (__kind(x) !== 6) return x;
  const out: unknown[] = [], n = __size(x);
  for (let i = 0; i < n; i++) out.push(__valueAt(x, i));
  return out;
}

// `Object.defineProperties(x, ...)` of any object in TypeScript.
function __definesOf(x: unknown): any {
  throw new TypeError("Object.defineProperties of any object is not supported yet");
}

// `Object.create(x)` of an object in TypeScript.
function __createOf(x: unknown): any {
  throw new TypeError("Object.create with this prototype is not supported yet");
}
