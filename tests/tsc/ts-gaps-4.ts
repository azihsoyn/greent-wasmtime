// Forms that longer programs use: loops that keep a narrowed type, elements
// that need not be there, functions of the language as values, and more.

// A loop that keeps a narrowed type, and ones that do not.
interface Node2 { next: Node2 | null; kids: { [c: string]: Node2 }; list: Node2[]; v: number }
const leaf = (v: number): Node2 => ({ next: null, kids: {}, list: [], v });
const tree = leaf(1);
tree.next = leaf(2);
tree.next.next = leaf(3);
tree.kids["a"] = leaf(4);
tree.kids["a"].kids["b"] = leaf(5);
tree.list.push(leaf(6));
function nth(from: Node2, n: number): number {
  let at: Node2 | null = from;
  for (let i = 0; i < n; i++) {
    at = at.next;
    if (!at) return -1;
  }
  return at.v;
}
console.log(nth(tree, 0), nth(tree, 2), nth(tree, 3));
function find(from: Node2, path: string): number {
  let at: Node2 | undefined = from;
  for (const c of path) {
    at = at.kids[c];
    if (!at) return -1;
  }
  return at.v;
}
console.log(find(tree, ""), find(tree, "ab"), find(tree, "ax"));
function first(from: Node2, path: number[]): number {
  let at: Node2 | undefined = from;
  for (const c of path) {
    at = at?.list[c];
    if (!at) return -1;
  }
  return at.v;
}
console.log(first(tree, [0]), first(tree, [0, 0]), first(tree, [7]));
function last(from: Node2 | null): string {
  let at: Node2 | null = from;
  let seen = "";
  if (at === null) return "none";
  while (seen.length < 6) {
    seen += at ? at.v : "-";
    at = at ? at.next : null;
  }
  return seen;
}
console.log(last(tree), last(null));
function skip(from: Node2): string {
  let at: Node2 | null = from;
  let out = "";
  for (let i = 0; i < 5; i++) {
    if (i === 1) continue;
    if (!at) { out += "!"; break; }
    out += at.v;
    at = at.next;
  }
  return out;
}
console.log(skip(tree));
let kind: string | number = 1;
for (let i = 0; i < 3; i++) {
  console.log(typeof kind, kind);
  kind = i === 0 ? "one" : i;
}

// Comparing elements that need not be there.
const grid = ["..#", "##."].map((l) => [...l]);
const at = (x: number, y: number) => grid[y]?.[x] === "#";
console.log(at(2, 0), at(0, 0), at(-1, 0), at(0, -1), at(9, 0), at(0, 9), at(0.5, 0));
const nums = [0, 1, 2];
const is = (i: number) => [nums[i] === 0, nums[i] !== 0, nums[i] === 1, nums[i] !== 1];
console.log(is(0), is(1), is(5), is(-1));
const words = ["", "a"];
console.log(words[0] === "", words[3] === "", words[3] !== "", words[3] === "a");
console.log(grid[0]?.[1], grid[4]?.[1], grid[0]?.[8], grid[0]?.[1].length, nums?.[7] ?? "none");

// Arrows that name themselves, with defaults and without a result.
const visit = (n: Node2 | null, out: number[], depth = 0) => {
  if (!n) return;
  out.push(n.v * 10 + depth);
  visit(n.next, out, depth + 1);
};
const seen: number[] = [];
visit(tree, seen);
console.log(seen);

// An array as a tuple, and tuples with optional elements.
const [r, g, b] = "1,2,3".split(",").map(Number) as [number, number, number];
console.log(r + g + b, [4, 5].map((x) => x * 2) as [number, number]);
type Op = [name: string, arg?: number];
const ops: Op[] = [["push", 4], ["pop"]];
for (const [op, arg = 0] of ops) console.log(op, arg + 1);
for (const [op, arg] of ops) console.log(op, arg);

// `Pick` of a record.
function pick<T extends Record<string, number>, K extends keyof T>(o: T, ks: K[]): Pick<T, K> {
  const out = {} as Pick<T, K>;
  for (const k of ks) out[k] = o[k];
  return out;
}
const three: Record<string, number> = { a: 1, b: 2, c: 3 };
console.log(pick(three, ["a", "c"]));

// A literal as the argument of a generic object type.
interface Action<K extends string, P> { type: K; payload: P }
type Act = Action<"add", string> | Action<"drop", number>;
function run(xs: string[], a: Act): string[] {
  switch (a.type) {
    case "add": return [...xs, a.payload.toUpperCase()];
    case "drop": return xs.filter((_, i) => i !== a.payload);
  }
}
console.log(run(run(["x"], { type: "add", payload: "y" }), { type: "drop", payload: 0 }));

// The value of an assignment.
const groups = new Map<string, Map<string, number>>();
function put(a: string, b: string, n: number) {
  let m = groups.get(a);
  if (!m) groups.set(a, (m = new Map()));
  m.set(b, n);
}
put("a", "x", 1);
put("a", "y", 2);
console.log(groups);

// Functions of the language as values.
console.log([1.5, 2.5].map(Math.floor), [3, 9, 4].reduce((a, c) => Math.max(a, c)), ["1", "x"].map(Number.parseFloat));
const folds: { [k: string]: (...xs: number[]) => number } = { max: Math.max, min: Math.min };
for (const k in folds) console.log(k, folds[k](3, 1, 2));
console.log([1, 2.5, "a"].filter(Number.isInteger), [[1], 2].map(Array.isArray), [65, 66].map((c) => String.fromCharCode(c)));
const pow: (a: number, b: number) => number = Math.pow;
console.log(pow(2, 10), typeof Math.max, Math.max.apply(null, [1, 5]));

// Defaults that are functions.
class Heap {
  constructor(private before: (a: number, b: number) => number = (a, b) => a - b) {}
  top(xs: number[]) { return [...xs].sort(this.before)[0]; }
}
console.log(new Heap().top([3, 1, 2]), new Heap((a, b) => b - a).top([3, 1, 2]));

// Getters and setters for the fields of an interface.
interface Sized { size: number; name?: string }
class Three { get size() { return 3; } }
class Stored {
  #n = 1;
  get size(): number { return this.#n; }
  set size(n) { this.#n = n * 2; }
  get name() { return "stored"; }
}
class Field { size = 7; }
const all: Sized[] = [new Three(), new Stored(), new Field(), { get size() { return 9; } }];
all[1].size = 5;
all[2].size += 1;
for (const s of all) console.log(s.size, s.name);
function signal<T>(start: T): { value: T } {
  let now = start;
  return { get value() { return now; }, set value(v: T) { now = v; } };
}
const sig = signal("x");
sig.value += "y";
console.log(sig.value, sig.value.repeat(2));

// Lists that need not be there.
const edges: { [k: string]: string[] } = { a: ["b", "c"] };
for (const k of ["a", "z"]) for (const e of edges[k] ?? []) console.log(k, e);
const costs = new Map([["a", new Map([["b", 2]])]]);
for (const k of ["a", "z"]) for (const [to, cost] of costs.get(k) ?? []) console.log(k, to, cost);
outer: for (const e of edges["a"] ?? []) {
  for (const f of ["b", "c"]) if (e === f) continue outer;
  console.log("not reached");
}

// Methods of a union of objects.
class Cat { constructor(public n: number) {} speak(times: number) { return "meow ".repeat(times).trim() + this.n; } id() { return this.n; } }
class Dog { speak(times: number) { return "woof ".repeat(times).trim(); } id() { return "dog"; } }
const pets: (Cat | Dog)[] = [new Cat(1), new Dog()];
let calls = 0;
for (const p of pets) console.log(p.speak(++calls), p.id());
console.log(calls);
console.log(Number.isInteger("a" as string | number), Number.isNaN("x" as unknown), Number.isFinite(1 as unknown), Number.isSafeInteger(null as number | null));

// Loops that must not keep a narrowed type.
function labelled(n: number): string {
  let s: string | number = "a";
  let out = "";
  outer: for (let i = 0; i < n; i++) {
    out += typeof s === "string" ? s.length : "n" + s;
    for (let j = 0; j < 2; j++) {
      s = j + 5;
      if (i === 1) continue outer;
    }
    s = "bb";
  }
  return out + s;
}
console.log(labelled(4));
function cleared(n: number): string {
  let s: string | null = "a";
  let out = "";
  const clear = () => { s = null; };
  for (let i = 0; i < n; i++) {
    out += s === null ? "null" : s.length;
    s = "ccc";
    if (i === 1) clear();
  }
  return out;
}
console.log(cleared(4));
function tried(xs: (string | null)[]): string {
  let s: string | null = "a", out = "";
  let i = 0;
  do { out += s!.length; s = xs[i]; if (s === null) return out; try { if (i === 1) { s = null; throw new Error("x"); } } catch { s = s ?? "caught"; } i++; } while (i < xs.length);
  return out + s.length;
}
console.log(tried(["b", "cc", "d"]), tried(["b", null]));
