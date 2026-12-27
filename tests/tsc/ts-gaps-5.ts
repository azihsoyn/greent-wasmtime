// More forms that longer programs use: results with `never`, generic
// functions in functions, groups of matches, spreads of what may not be there.

// `Result<T, never>` and `Result<never, E>`.
type Result<T, E = string> = { ok: true; value: T } | { ok: false; error: E };
const ok = <T>(value: T): Result<T, never> => ({ ok: true, value });
const err = <E>(error: E): Result<never, E> => ({ ok: false, error });
function parseAge(s: string): Result<number> {
  const n = Number(s);
  return Number.isNaN(n) ? err(`bad: ${s}`) : n < 0 ? err("negative") : ok(n);
}
function map<T, U, E>(r: Result<T, E>, f: (t: T) => U): Result<U, E> { return r.ok ? ok(f(r.value)) : r; }
for (const s of ["12", "x", "-1"]) {
  const r = map(parseAge(s), (n) => n * 2);
  console.log(r.ok ? r.value : r.error);
}
const done: Result<void> = { ok: true, value: undefined };
console.log(done.ok, parseAge("5"));

// Generic functions in functions.
async function main() {
  const either = <T>(p: Promise<T>, d: T) => Promise.race([p, new Promise<T>((r) => r(d))]);
  function twice<T>(x: T): T[] { return [x, x]; }
  const both = <A, B>(a: A, b: B): [A, B] => [a, b];
  console.log(await either(Promise.resolve(4), 5), twice("a"), twice(1), both(1, "b"));
}
main();

// Groups that took no part in a match.
type Tok = { type: "num"; v: number } | { type: "op"; v: string };
function* lex(s: string): Generator<Tok> {
  const re = /\s*(?:(\d+)|(.))/gy;
  let m: RegExpExecArray | null;
  while ((m = re.exec(s)) !== null) {
    const [, num, op] = m;
    if (num !== undefined) yield { type: "num", v: +num };
    else yield { type: "op", v: op };
  }
}
console.log([...lex("1 + 23")]);
for (const s of ["a 1", "a"]) {
  const m = /^(\w)(?: (\d))?$/.exec(s) ?? /^(\w)$/.exec(s);
  if (!m) continue;
  const [, name, digit = "none"] = m;
  const second = m[2];
  console.log(name, digit, second ? "there" : "not there");
}

// Spreads of what may not be there.
const spread = (b: string, n: number, z?: { q: number }) => ({ a: 1, ...(b && { b }), ...(n > 1 && { n }), ...z, ...(z ? { half: z.q / 2 } : {}) });
console.log(spread("", 1), spread("x", 2, { q: 4 }));
const maybe = (b: boolean) => (b ? { x: 1, y: 2 } : { x: 3 });
console.log(maybe(true).x + maybe(false).x, maybe(false), maybe(true).y, maybe(false).y);
interface Opts { size?: number; name?: string }
const withDefaults = (o?: Opts) => ({ size: 1, name: "none", ...o });
console.log(withDefaults(), withDefaults({ size: 2 }));

// Stores by a key that is not known.
interface Point { x: number; y: number; label: string }
const p: Point = { x: 1, y: 2, label: "p" };
const axes: ("x" | "y")[] = ["x", "y"];
for (const k of axes) p[k] += 10;
for (const k of axes) p[k] = p[k] * 2;
p[axes[0]]++;
console.log(p, p[axes[1]]--, p.y);
function set<T, K extends keyof T>(o: T, k: K, v: T[K]): T { o[k] = v; return o; }
console.log(set(p, "label", "q"), set(p, "x", 0.5));
const opts: Opts = { size: 1, name: "n" };
delete opts.size;
console.log(opts, "name" in opts);
type State = "idle" | "busy";
const visits: { [K in State]?: number } = {};
for (const s of ["idle", "busy", "idle"] as State[]) visits[s] = (visits[s] ?? 0) + 1;
console.log(visits);
const names: Record<State, string> = { idle: "I", busy: "B" };
for (const [k, v] of Object.entries(names) as [State, string][]) console.log(k, v, visits[k]);

// Defaults whose types come from what they compute.
const range = (a: number, b = 0, s = Math.sign(b - a) || 1) => {
  const out: number[] = [];
  for (let i = a; s > 0 ? i < b : i > b; i += s) out.push(i);
  return out;
};
console.log(range(0, 3), range(3), range(0, 10, 4));
function pad(s: string, n = s.length + 2, c = "-".toUpperCase(), wide = n > 4) { return s.padEnd(n, c) + wide; }
console.log(pad("ab"), pad("abc"), pad("a", 5, "*"));
const uniq = <T, K = T>(xs: T[], by: (x: T) => K = (x) => x as unknown as K) => [...new Map(xs.map((x) => [by(x), x])).values()];
console.log(uniq([1, 2, 2, 3]), uniq([{ id: 1, n: "a" }, { id: 1, n: "b" }], (x) => x.id));

// Fields declared again.
abstract class Shape { abstract readonly kind: string; describe() { return `a ${this.kind}`; } }
class Circle extends Shape { readonly kind = "circle"; }
class Rect extends Shape { readonly kind: string = "rect"; }
class Square extends Rect { override readonly kind = "square"; sides = 4; }
for (const s of [new Circle(), new Rect(), new Square()]) console.log(s.describe(), s);

// Functions in arguments whose types come from other arguments.
interface Column<T> { key: keyof T; format?: (v: T[keyof T]) => string }
function rows<T>(xs: T[], cols: Column<T>[]): string[] {
  return xs.map((x) => cols.map((c) => (c.format ? c.format(x[c.key]) : String(x[c.key]))).join("|"));
}
console.log(rows([{ n: "a", p: 1 }, { n: "b", p: 2.5 }], [{ key: "n" }, { key: "p", format: (v) => (v as number).toFixed(2) }]));
type Factory<T> = (b: Box) => T;
class Name<T> { declare readonly type: T; constructor(readonly name: string) {} }
class Box {
  private made = new Map<string, unknown>();
  bind<T>(n: Name<T>, f: Factory<T>): this { this.made.set(n.name, f(this)); return this; }
  get<T>(n: Name<T>): T { return this.made.get(n.name) as T; }
}
const COUNT = new Name<number>("count"), TEXT = new Name<string>("text");
const box = new Box().bind(COUNT, () => 2).bind(TEXT, (b) => "x".repeat(b.get(COUNT)));
console.log(box.get(COUNT) + 1, box.get(TEXT).length);
function zip<A, B>(a: A[], b: B[]): [A, B][] {
  return Array.from({ length: Math.min(a.length, b.length) }, (_, i) => [a[i], b[i]]);
}
console.log(zip([1, 2, 3], ["a", "b"]));

// The end of a list.
const list = [{ v: 1 }];
const words = ["a", ""];
const at = (i: number) => { const x = list[i]; if (!x) return "none"; return x.v; };
const word = (i: number) => { const w = words[i]; if (!w) return `no ${w}`; return w.toUpperCase(); };
console.log(at(0), at(1), word(0), word(1), word(2));
