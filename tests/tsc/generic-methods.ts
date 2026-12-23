// Methods with type parameters, and `instanceof` with a generic class.
class Box<T> {
  value: T;
  constructor(value: T) { this.value = value; }
  map<U>(f: (x: T) => U): Box<U> { return new Box<U>(f(this.value)); }
  with<U>(other: Box<U>): Pair<T, U> { return new Pair<T, U>(this.value, other.value); }
  or<T>(x: T): T { return x; }
}
class Pair<A, B> {
  a: A;
  b: B;
  constructor(a: A, b: B) { this.a = a; this.b = b; }
}
const n = new Box(20);
const s = n.map((x) => `<${x}>`);
const d = n.map((x) => x / 8).map((x) => x > 2);
console.log(s.value, d.value, n.map<number>((x) => x + 2147483647).value);
const p = s.with(n).a + s.with(n).b;
console.log(p, n.or("shadowed"), n.or(-0) === 0, 1 / n.or(-0));
// Overriding, calling through the parent, and `super`.
class Plain {
  calls: number = 0;
  pick<T>(a: T, b: T): T { this.calls++; return a; }
  both(): string { return this.pick("x", "y") + `${this.pick(1.5, 2)}`; }
}
class Second extends Plain {
  pick<V>(a: V, b: V): V { super.pick(b, a); return b; }
}
class Third extends Second {}
const all: Plain[] = [new Plain(), new Second(), new Third()];
for (let i = 0; i < all.length; i++) console.log(all[i].both(), all[i].pick(true, false), all[i].calls);
// A generic method that calls itself and another one, with other types.
class Walk {
  fold<T, A>(xs: T[], i: number, acc: A, f: (acc: A, x: T) => A): A {
    return i === xs.length ? acc : this.fold(xs, i + 1, f(acc, xs[i]), f);
  }
  join<T>(xs: T[], show: (x: T) => string): string { return this.fold(xs, 0, "", (acc: string, x: T) => acc + show(x) + ";"); }
}
const w = new Walk();
console.log(w.fold([1, 2, 3.5], 0, 0, (a: number, x: number) => a + x), w.join([1, 2], (x: number) => `${x * 2}`), w.join(["a"], (x: string) => x));
// `instanceof` with a generic class.
class Sub extends Box<string> { constructor() { super("sub"); } }
function kind(x: Box<number> | Pair<number, string> | string | null): string {
  if (x instanceof Box) return `box ${x.value + 1}`;
  if (x instanceof Pair) return `pair ${x.a} ${x.b}`;
  return x === null ? "null" : "string " + x;
}
console.log(kind(n), kind(new Pair(1, "b")), kind("s"), kind(null));
console.log(new Sub() instanceof Box, s instanceof Box, new Sub() instanceof Pair);
class Never<T> { v: T; constructor(v: T) { this.v = v; } }
console.log(n instanceof Never);
function caught(k: number): string {
  try {
    if (k === 0) throw new Box("thrown");
    if (k === 1) throw new Sub();
    throw "text";
  } catch (e) {
    return e instanceof Box ? "a box" : "no box";
  }
}
console.log(caught(0), caught(1), caught(2));
