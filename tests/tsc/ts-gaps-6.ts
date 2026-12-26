// Typed emitters: `K` stands for the string that is given.
type EventMap = { login: { user: string }; logout: undefined; error: Error };
class Emitter<M extends Record<string, unknown>> {
  private handlers: { [K in keyof M]?: ((p: M[K]) => void)[] } = {};
  on<K extends keyof M>(k: K, f: (p: M[K]) => void): () => void {
    (this.handlers[k] ??= []).push(f);
    return () => {
      this.handlers[k] = this.handlers[k]?.filter((g) => g !== f);
    };
  }
  emit<K extends keyof M>(k: K, p: M[K]): number {
    const fs = this.handlers[k] ?? [];
    fs.forEach((f) => f(p));
    return fs.length;
  }
}
const events = new Emitter<EventMap>();
const off = events.on("login", ({ user }) => console.log("in", user));
events.on("error", (e) => console.log(e.message));
console.log(events.emit("login", { user: "ann" }), events.emit("logout", undefined), events.emit("error", new Error("bad")));
off();
console.log(events.emit("login", { user: "bob" }));

// Brands.
type Brand<T, B extends string> = T & { readonly __brand: B };
type Id = Brand<string, "Id">;
type Cents = Brand<number, "Cents">;
const id = (s: string): Id => s as Id;
const price = 250 as Cents;
console.log(id("u1").length, id("u1") + "!", price / 100, typeof price);

// Generic functions in an object, and type parameters that nothing says.
const make = { one: () => 1, list: <T>(x: T, n: number): T[] => Array.from({ length: n }, () => x), pair: <A, B>(a: A, b: B): [A, B] => [a, b] };
console.log(make.list("a", 2), make.list(make.one(), 3), make.pair(1, "x"));
function local(n: number) {
  const of = { twice: <T>(x: T) => [x, x] };
  return [of.twice(n).length, of.twice("s")[1]];
}
console.log(local(3));
class Limited<T> {
  items: T[] = [];
  constructor(max: number) {
    if (max < 1) throw new RangeError("max must be positive");
  }
}
try {
  new Limited(0);
} catch (e) {
  if (e instanceof RangeError) console.log(e.message);
}

// What may not be there: arguments, spreads, and fields replaced later.
interface Tree<T> { value: T; left?: Tree<T>; right?: Tree<T> }
function* walk<T>(t?: Tree<T>): Generator<T> {
  if (!t) return;
  yield* walk(t.left);
  yield t.value;
  yield* walk(t.right);
}
const tree: Tree<number> | undefined = { value: 2, left: { value: 1 }, right: { value: 3 } };
console.log([...walk(tree)]);
const links = new Map([["a", new Set(["b", "c"])]]);
const next = (k: string) => [...(links.get(k) ?? [])].sort();
console.log(next("a"), next("z"), [0, ...(links.get("a")?.values() ?? [])]);
interface Dto { tags: string[]; id: number; by?: string }
function whole(o: Partial<Dto>): Dto {
  if (typeof o.id !== "number") throw new TypeError("id");
  return { tags: [], ...o, id: o.id + 1 };
}
console.log(whole({ id: 1 }), whole({ id: 2, tags: ["x"], by: "me" }));

// Functions that tell a type, given to `filter` and `find`.
abstract class Shape { abstract area(): number }
class Circle extends Shape { r = 1; area() { return 3; } }
class Rect extends Shape { w = 2; h = 5; area() { return this.w * this.h; } }
const isRect = (s: Shape): s is Rect => s instanceof Rect;
const shapes: Shape[] = [new Circle(), new Rect()];
console.log(shapes.filter(isRect).map((r) => r.w), shapes.find(isRect)?.h, shapes.filter((s): s is Circle => s instanceof Circle)[0].r);
const mixed: (string | number)[] = ["a", 1, "b"];
const isNumber = (x: string | number): x is number => typeof x === "number";
const n = mixed.find(isNumber);
console.log(n !== undefined && n + 1);

// Arrays by length.
console.log([...Array(3).keys()], [...Array(2)].map((_, i) => i * 2), Array(2).fill("z"));

// Aborting.
const c = new AbortController();
const seen: string[] = [];
c.signal.addEventListener("abort", () => seen.push("one"));
c.signal.addEventListener("abort", () => seen.push("once"), { once: true });
const gone = () => seen.push("gone");
c.signal.addEventListener("abort", gone);
c.signal.removeEventListener("abort", gone);
c.signal.onabort = () => seen.push("on");
const either = AbortSignal.any([c.signal, new AbortController().signal]);
either.addEventListener("abort", () => seen.push("either"));
console.log(c.signal.aborted, c.signal.reason);
c.signal.throwIfAborted();
c.abort();
c.abort("again");
console.log(seen, c.signal.aborted, either.aborted, (c.signal.reason as Error).name, (c.signal.reason as Error).message);
try {
  AbortSignal.abort(new Error("stop")).throwIfAborted();
} catch (e) {
  console.log((e as Error).message);
}
const target = new EventTarget();
target.addEventListener("x", (e: Event) => { e.preventDefault(); console.log(e.type, e.target === target); });
console.log(target.dispatchEvent(new Event("x", { cancelable: true })), target.dispatchEvent(new Event("x")), target.dispatchEvent(new Event("y")));
function wait(ms: number, signal: AbortSignal): Promise<string> {
  return new Promise((resolve, reject) => {
    const t = setTimeout(() => resolve("done"), ms);
    signal.addEventListener("abort", () => { clearTimeout(t); reject(signal.reason); }, { once: true });
  });
}
wait(1, new AbortController().signal).then(console.log);
wait(10000, AbortSignal.timeout(5)).catch((e) => console.log(e.name, e.message));
const keep = setTimeout(() => clearTimeout(keep), 30);
console.log(btoa("hello"), atob("aGk="));
console.log(new AbortController(), new EventTarget());
