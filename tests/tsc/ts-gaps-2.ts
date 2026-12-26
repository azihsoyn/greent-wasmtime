// Arrays that hold `undefined`, stores right after the end, enums as objects,
// pairs, tuples as rest parameters, and literals of type parameters.

function groupBy<T, K extends string>(xs: readonly T[], f: (x: T) => K): Map<K, T[]> {
  const m = new Map<K, T[]>();
  for (const x of xs) {
    const l = m.get(f(x));
    if (l) l.push(x);
    else m.set(f(x), [x]);
  }
  return m;
}
for (const [k, v] of groupBy([1, 2, 3, 4, 5], (n) => (n % 2 ? "odd" : "even"))) console.log(k, v);

class Failure extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "Failure";
  }
}
const failure = new Failure("outer", { cause: new Error("inner") });
console.log(failure.message, (failure.cause as Error).message, new Failure("alone").cause);

class Queue<T> {
  private head = 0;
  private items: (T | undefined)[] = [];
  static made = 0;
  enqueue(x: T) { this.items.push(x); }
  dequeue(): T | undefined {
    const x = this.items[this.head];
    this.items[this.head++] = undefined;
    return x;
  }
  get size(): number { return this.items.length; }
}
const q = new Queue<{ id: number }>();
q.enqueue({ id: 1 });
console.log(q.dequeue()?.id, q.dequeue()?.id, q.size, Queue.name);

const squares: number[] = [];
for (let i = 0; i < 5; i++) squares[i] = i * i;
const names: string[] = [];
let count = 0;
names[count++] = "a";
console.log((names[count++] = "b"), names, squares);
// The value is worked out before the array is looked at.
function grow(xs: number[]): number { xs.push(7); return 8; }
const late: number[] = [1];
late[1] = grow(late);
console.log(late);

interface Options { size?: number; label?: string }
class Box {
  size = 1;
  label = "box";
  constructor(init?: Options) { Object.assign(this, init); }
}
console.log(new Box(), new Box({ size: 3 }), new Box({ size: 4, label: "x" }));

const prices = { apple: 1, pear: 2 };
console.log(Object.fromEntries(Object.entries(prices).map(([k, v]) => [k, v * 2])));
const people = [{ name: "ann", age: 30 }, { name: "bob", age: 40 }];
const byName = new Map(people.map((p) => [p.name, p] as const));
console.log(byName.get("bob")?.age, byName.size, byName.has("eve"));
const ages = new Map(people.map((p) => { return [p.name, p.age]; }));
console.log(ages);

const config = { port: 80, host: "h", nested: { a: [1, 2] } } as const;
type Config = typeof config;
function total(c: Config): number { return c.port + c.nested.a[1]; }
console.log(total(config), config);

function memo<A extends unknown[], R>(f: (...a: A) => R): (...a: A) => R {
  const known = new Map<string, R>();
  return (...a: A) => {
    const key = JSON.stringify(a);
    const old = known.get(key);
    if (old !== undefined) return old;
    const r = f(...a);
    known.set(key, r);
    return r;
  };
}
let calls = 0;
const add = memo((x: number, y: number) => { calls++; return x + y; });
console.log(add(1, 2), add(1, 2), add(2, 2), calls);
const none = memo(() => { calls++; return "none"; });
console.log(none(), none(), calls);

enum Color { Red, Green = 5, Blue }
enum Shape { Round = "round", Flat = "flat" }
console.log(Object.keys(Color), Object.values(Color), Color[5], Color);
console.log(Object.values(Shape), Object.entries(Shape), Shape);
for (const s of Object.values(Shape)) console.log(s === Shape.Flat);
for (const k in Shape) console.log(k);
console.log(Object.values(Shape).includes("round" as Shape), "Flat" in Shape);

class Emitter<E extends Record<string, unknown[]>> {
  private all = new Map<keyof E, ((...a: any[]) => void)[]>();
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): this {
    const l = this.all.get(k) ?? [];
    l.push(f as any);
    this.all.set(k, l);
    return this;
  }
  emit<K extends keyof E>(k: K, ...a: E[K]): void {
    for (const f of this.all.get(k) ?? []) f(...a);
  }
}
const events = new Emitter<{ open: [string]; close: [number, string]; end: [] }>();
events.on("open", (s) => console.log("open", s.toUpperCase())).on("close", (n, s) => console.log(n + 1, s));
events.on("end", () => console.log("end"));
events.emit("open", "a");
events.emit("close", 1, "b");
events.emit("end");
