// Generic classes: explicit and inferred type arguments, instances of
// instances, inheritance in each direction, recursion, number fields.
class Box<T> {
  value: T;
  constructor(value: T) { this.value = value; }
  get(): T { return this.value; }
  set(v: T): void { this.value = v; }
}
const a = new Box<number>(5);
const b = new Box("five");
const c: Box<boolean> = new Box(true);
console.log(a.get(), b.get(), c.get(), a.value + 1, b.value + "!");
a.set(2147483647);
console.log(a.get() + 1, a.value * 2);
a.set(-0);
console.log(1 / a.get());
a.set(0.5);
console.log(a.get() * 3);
const nested = new Box(new Box(new Box("deep")));
console.log(nested.value.value.get());

class Stack<T> {
  items: T[] = [];
  push(x: T): void { this.items.push(x); }
  pop(): T { return this.items.pop()!; }
  size(): number { return this.items.length; }
}
const s: Stack<number> = new Stack();
for (let i = 0; i < 10; i++) s.push(i * 1.5);
const t = new Stack<string>();
t.push("x");
t.push("y");
console.log(s.pop(), s.size(), t.pop() + t.pop(), t.size());

class Node<T> {
  value: T;
  next: Node<T> | null;
  constructor(value: T, next: Node<T> | null) { this.value = value; this.next = next; }
}
class List<T> {
  head: Node<T> | null = null;
  length: number = 0;
  add(v: T): List<T> { this.head = new Node(v, this.head); this.length++; return this; }
  each(f: (v: T) => void): void {
    let n = this.head;
    while (n !== null) { f(n.value); n = n.next; }
  }
}
const list = new List<string>().add("a").add("b").add("c");
let joined = "";
list.each((v) => { joined += v; });
console.log(joined, list.length);

class Pair<A, B> {
  a: A;
  b: B;
  constructor(a: A, b: B) { this.a = a; this.b = b; }
  swap(): Pair<B, A> { return new Pair<B, A>(this.b, this.a); }
}
const p = new Pair("one", 1);
const q = p.swap();
console.log(p.a, p.b, q.a + 1, q.b + "!");

// A generic class of a generic class, one of an instance, and a plain one of a generic one.
class Named<T> extends Box<T> {
  name: string;
  constructor(name: string, v: T) { super(v); this.name = name; }
  get(): T { console.log("get " + this.name); return this.value; }
}
class Counter extends Box<number> {
  constructor() { super(0); }
  next(): number { this.value++; return this.value; }
}
class Swapped<X, Y> extends Pair<Y, X> {}
const n: Box<number> = new Named("n", 7);
const k = new Counter();
k.next();
const w = new Swapped<number, string>("s", 3);
console.log(n.get(), k.next(), k.get(), w.a, w.b + 1, w.swap().a);

function unbox<T>(x: Box<T>): T { return x.get(); }
function wrap<T>(x: T): Box<T> { return new Box(x); }
function top<T>(n: Node<T> | null, or: T): T { return n === null ? or : n.value; }
const m = unbox(new Named("m", "v"));
console.log(unbox(wrap(3)) + 1, unbox(new Counter()), m, top(list.head, "none"), top(null, 9));

// Closures, arrays, functions and unions as type arguments.
class Lazy<T> {
  make: () => T;
  done: boolean = false;
  made: T[] = [];
  constructor(make: () => T) { this.make = make; }
  get(): T {
    if (!this.done) { this.made.push(this.make()); this.done = true; }
    return this.made[0];
  }
}
let calls = 0;
const lazy = new Lazy(() => { calls++; return [1, 2, 3]; });
console.log(lazy.get().length, lazy.get()[2], calls);
const f = new Box<(x: number) => number>((x) => x * 2);
const g = f.get();
console.log(g(21));
const u = new Box<number | string>(1);
u.set("text");
const v = u.get();
console.log(typeof v === "string" ? v : "number");
abstract class Shape<T> {
  abstract area(): number;
  tag: T;
  constructor(tag: T) { this.tag = tag; }
  show(): string { return `${this.area()}`; }
}
class Sq extends Shape<string> { side: number; constructor(s: number) { super("sq"); this.side = s; } area(): number { return this.side * this.side; } }
class Un<T> extends Shape<T> { area(): number { return 1; } }
const shapes: Shape<string>[] = [new Sq(65536), new Un("u")];
console.log(shapes[0].show(), shapes[0].tag, shapes[1].show(), shapes[1].tag, new Un(4).tag + 1);
