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
