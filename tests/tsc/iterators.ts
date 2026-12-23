const o = { data: [3, 4], *[Symbol.iterator]() { for (const x of this.data) yield x; } };
for (const x of o) console.log(x);
console.log([...o].length);
function make() {
  let i = 0;
  return { next() { i++; return { done: i > 3, value: i }; }, [Symbol.iterator]() { return this; } };
}
for (const x of make()) console.log(x);
class Coll<T> {
  xs: T[] = [];
  add(x: T): this { this.xs.push(x); return this; }
  [Symbol.iterator]() { return this.xs[Symbol.iterator](); }
}
for (const x of new Coll<string>().add("a").add("b")) console.log(x);
function* take<T>(n: number, xs: Iterable<T>): Generator<T, void, undefined> {
  if (n <= 0) return;
  for (const x of xs) { yield x; if (--n === 0) return; }
}
function* map<A, B>(xs: Iterable<A>, f: (a: A) => B): Generator<B, void, undefined> { for (const x of xs) yield f(x); }
function* nat() { let i = 0; while (true) yield i++; }
console.log([...take(3, map(nat(), x => x * x))]);
const delegate = function* () { const r = yield* inner(); console.log("got", r); return "end"; };
function* inner() { yield 1; yield 2; return "inner"; }
const d = delegate();
console.log(d.next(), d.next(), d.next(), d.next());
function* fin() { try { yield 1; return 5; } finally { yield 2; console.log("f"); } }
const f = fin();
console.log(f.next(), f.next(), f.next(), f.next());
const f2 = fin();
console.log(f2.next(), f2.return(9), f2.next(), f2.next());
function* thrower() { yield 1; throw new Error("boom"); }
const t = thrower();
t.next();
try { t.next(); } catch (e) { console.log((e as Error).message); }
console.log(t.next());
try { nat().throw(new Error("early")); } catch (e) { console.log((e as Error).message); }
let s = 0;
for (const x of nat()) { for (const y of nat()) { if (y > x) break; s += y; } if (x > 5) break; }
console.log(s);
function* clos() { const fs: (() => number)[] = []; for (let i = 0; i < 3; i++) { fs.push(() => i); yield i; } yield fs.map(f => f()).join(); }
console.log([...clos()]);
function* dw() { let i = 0; do { i++; if (i === 2) continue; yield i; } while (i < 4); }
console.log([...dw()]);
function* nested() {
  for (const a of [1, 2]) {
    try { for (const b of ["x", "y"]) { if (b === "y" && a === 1) continue; yield a + b; } }
    finally { yield "after " + a; }
  }
}
console.log([...nested()]);
function* args(this: void, ...xs: number[]) { yield* xs; yield* "hi"; yield* new Set([1]); }
console.log([...args(1, 2)]);
const obj = { a: 1, *g() { yield this.a; } };
console.log([...obj.g()]);
