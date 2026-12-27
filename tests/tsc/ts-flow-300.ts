// `Extract` by a type parameter that stands for one string, and `#x` of a
// class around another.
type Ev = { type: "x"; a: number } | { type: "y"; b: string };
class Emitter {
  hs: { [K in Ev["type"]]?: ((e: Extract<Ev, { type: K }>) => void)[] } = {};
  on<K extends Ev["type"]>(k: K, f: (e: Extract<Ev, { type: K }>) => void) {
    (this.hs[k] ??= [] as any).push(f);
  }
}
const e = new Emitter();
e.on("x", (v) => console.log(v.a));
e.on("y", (v) => console.log(v.b.length));
e.hs.x!.forEach((f) => f({ type: "x", a: 3 }));
e.hs.y!.forEach((f) => f({ type: "y", b: "abc" }));

interface A {
  kind: "a";
  run(): string;
}
interface B {
  kind: "b";
  go(): number;
}
const make = <K extends "a" | "b">(k: K): Extract<A | B, { kind: K }> =>
  (k === "a" ? { kind: "a", run: () => "r" } : { kind: "b", go: () => 1 }) as Extract<A | B, { kind: K }>;
console.log(make("a").run(), make("b").go() + 1);

type Fields = { a: number; b: string };
function get<K extends keyof Fields>(k: K): Fields[K] {
  if (k !== "b") return 1 as Fields[K];
  return "s" as Fields[K];
}
console.log(get("a") + 1, get("b").length);

type Cmd = { op: "add"; n: number } | { op: "say"; s: string };
const hs: { [K in Cmd["op"]]: (c: Extract<Cmd, { op: K }>) => string } = {
  add: (c) => String(c.n + 1),
  say: (c) => c.s.toUpperCase(),
};
const run = <K extends Cmd["op"]>(op: K, c: Extract<Cmd, { op: K }>) => hs[op](c);
console.log(run("add", { op: "add", n: 1 }), run("say", { op: "say", s: "x" }));

class Bag<T> {
  #xs: T[] = [];
  #reads = 0;
  #read(i: number) {
    this.#reads++;
    return this.#xs[i];
  }
  add(x: T) {
    this.#xs.push(x);
    return this;
  }
  iter() {
    const bag = this;
    class Iter {
      #i = 0;
      next(): T | undefined {
        return bag.#read(this.#i++);
      }
      left() {
        return bag.#xs.length - this.#i;
      }
      reads() {
        return bag.#reads;
      }
    }
    return new Iter();
  }
}
const it = new Bag<string>().add("a").add("b").iter();
console.log(it.next(), it.left(), it.next(), it.next(), it.reads());
export {};
