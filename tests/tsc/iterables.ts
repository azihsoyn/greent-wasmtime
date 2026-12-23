class Range implements Iterable<number> {
  from: number; to: number;
  constructor(from: number, to: number) { this.from = from; this.to = to; }
  [Symbol.iterator](): Iterator<number> {
    let i = this.from; const to = this.to;
    return { next: () => i < to ? { done: false, value: i++ } : { done: true, value: undefined } };
  }
}
for (const x of new Range(1, 4)) console.log(x);
function sum(xs: Iterable<number>): number { let s = 0; for (const x of xs) s += x; return s; }
console.log(sum([1, 2, 3]), sum(new Set([4, 5])), sum(new Range(0, 5)));
function* g(): Generator<number> { yield 10; yield 20; }
console.log(sum(g()));
class Down implements IterableIterator<number> {
  n = 3;
  next(): IteratorResult<number> { return this.n > 0 ? { done: false, value: this.n-- } : { done: true, value: undefined }; }
  [Symbol.iterator](): IterableIterator<number> { return this; }
}
console.log([...new Down()].join());
function first<T>(xs: Iterable<T>): T | undefined { for (const x of xs) return x; return undefined; }
console.log(first(["a"]), first([7, 8]), first(new Map([["k", 1]]))![0], first("héy"));
function* chars(s: Iterable<string>) { for (const c of s) yield c + c; }
console.log([...chars("ab")], [...chars(["x"])]);
const it: Iterable<string> = { *[Symbol.iterator]() { yield "p"; yield "q"; } };
console.log([...it]);
function* zip<A, B>(a: Iterable<A>, b: Iterable<B>): Generator<[A, B]> {
  const i = a[Symbol.iterator](), j = b[Symbol.iterator]();
  while (true) {
    const x = i.next(), y = j.next();
    if (x.done || y.done) return;
    yield [x.value, y.value];
  }
}
for (const [a, b] of zip([1, 2, 3], ["a", "b"])) console.log(a, b);
function* fib(): Generator<number, void, unknown> { let [a, b] = [0, 1]; while (true) { yield a; [a, b] = [b, a + b]; } }
const out: number[] = [];
for (const f of fib()) { if (f > 50) break; out.push(f); }
console.log(out);
const m = new Map<string, number>([["a", 1], ["b", 2]]);
console.log(new Map(m).size, new Set(g()).size, Array.from(g()), Math.max(...g()));
const [p, q] = g();
console.log(p, q);
console.log(g());
