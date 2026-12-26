// Generic collections and type-level helpers in use.
type Entries<T> = { [K in keyof T]: [K, T[K]] }[keyof T][];
type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K] };
interface Config { host: string; port: number; tls: { on: boolean; cert: string | null }; tags: string[] }
const base: Config = { host: "h", port: 80, tls: { on: false, cert: null }, tags: ["a"] };
function configure(over: DeepPartial<Config>): Config { return { ...base, ...over, tls: { ...base.tls, ...over.tls }, tags: (over.tags as string[] | undefined) ?? base.tags }; }
console.log(configure({ port: 443, tls: { on: true } }), configure({}).tls === base.tls);
class LinkedList<T> implements Iterable<T> {
  private head: { v: T; next: LinkedList<T>["head"] } | null = null;
  length = 0;
  static from<U>(xs: Iterable<U>): LinkedList<U> { const l = new LinkedList<U>(); for (const x of xs) l.add(x); return l; }
  add(v: T): this { const n = { v, next: null }; if (!this.head) this.head = n; else { let c = this.head; while (c.next) c = c.next; c.next = n; } this.length++; return this; }
  map<U>(f: (v: T, i: number) => U): LinkedList<U> { const out = new LinkedList<U>(); let i = 0; for (const v of this) out.add(f(v, i++)); return out; }
  *[Symbol.iterator](): IterableIterator<T> { for (let c = this.head; c; c = c.next) yield c.v; }
}
const l = LinkedList.from([3, 1, 2]);
console.log([...l.map((x, i) => `${i}${x}`)], Math.max(...l), l.length, Array.from(l, (x) => x * 2));
const groupBy = <T, K extends PropertyKey>(xs: T[], key: (x: T) => K): Record<K, T[]> =>
  xs.reduce((acc, x) => { (acc[key(x)] ||= []).push(x); return acc; }, {} as Record<K, T[]>);
console.log(groupBy(["apple", "bob", "avocado", "cat"], (s) => s[0]), groupBy([1, 2, 3], (n) => (n % 2 ? "odd" : "even")));
const pipe = <A, B, C>(f: (a: A) => B, g: (b: B) => C) => (a: A): C => g(f(a));
const memo = <A extends unknown[], R>(f: (...a: A) => R) => { const m = new Map<string, R>(); return (...a: A): R => { const k = JSON.stringify(a); if (!m.has(k)) m.set(k, f(...a)); return m.get(k)!; }; };
let calls = 0;
const slow = memo((a: number, b: number) => { calls++; return a * b; });
console.log(pipe((s: string) => s.length, (n) => n > 2)("abc"), slow(2, 3), slow(2, 3), slow(3, 3), calls);
enum_: { const Dir = { Up: "UP", Down: "DOWN" } as const; type Dir = (typeof Dir)[keyof typeof Dir]; const flip = (d: Dir): Dir => d === Dir.Up ? Dir.Down : Dir.Up; console.log(flip("UP"), Object.values(Dir)); if (calls) break enum_; }
const point = { x: 1, y: 2 } satisfies Record<string, number>;
const keys = Object.keys(point) as (keyof typeof point)[];
console.log(keys.map((k) => point[k] * 2));
function assertIsString(x: unknown): asserts x is string { if (typeof x !== "string") throw new TypeError("not a string: " + typeof x); }
const u: unknown = "str"; assertIsString(u); console.log(u.toUpperCase());
try { assertIsString(5); } catch (e) { console.log((e as Error).message); }
