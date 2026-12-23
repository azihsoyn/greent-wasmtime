// Objects used as dictionaries, `in`, `delete`, `for...in`, `Object.keys` and
// the like, `...rest` of objects, and types made from others.

const words = "the cat and the dog and the bird".split(" ");
const counts: Record<string, number> = {};
for (const w of words) counts[w] = (counts[w] || 0) + 1;
console.log(counts);
for (const k in counts) console.log(k, counts[k]);
console.log(Object.keys(counts).length, Object.values(counts), Object.entries(counts));

// Keys that are integers come first, in their order.
const mixed: { [k: string]: string } = { b: "B", 10: "ten", a: "A", 2: "two", "01": "x" };
mixed[7] = "seven";
mixed.c = "C";
console.log(mixed, Object.keys(mixed).join());
console.log("a" in mixed, "z" in mixed, 7 in mixed);
console.log(delete mixed.a, "a" in mixed, mixed.a, mixed);
mixed.a = "again";
console.log(Object.keys(mixed).join());

// What is not there.
const found = counts["cat"];
if (found !== undefined) console.log("found", found);
const lost = counts["fish"];
if (lost === undefined) console.log("lost");
console.log(counts["fish"] ?? -1, counts["fish"] === undefined, counts.dog === undefined);

interface Groups { [first: string]: string[] }
const groups: Groups = {};
for (const w of words) {
  const g = groups[w[0]];
  if (g) g.push(w); else groups[w[0]] = [w];
}
console.log(groups);
const more: Groups = {};
for (const w of words) (more[w[0]] ??= []).push(w);
console.log(more, groups["q"]?.length);

counts.the += 10;
counts.cat++;
--counts.dog;
const was = counts.bird++;
console.log(counts, was, counts.bird);

function memo(n: number, seen: Record<number, number>): number {
  if (n < 2) return n;
  if (n in seen) return seen[n];
  const v = memo(n - 1, seen) + memo(n - 2, seen);
  seen[n] = v;
  return v;
}
console.log(memo(70, {}));

// Records in literals, spread and copied.
const key = "dyn" + 1;
const made = { [key]: 1, two: 2 };
console.log(made, { ...made, two: 3 }, { ...counts, extra: 0 });
const back = Object.fromEntries(Object.entries(made).map(([k, v]): [string, number] => [k, v * 2]));
console.log(back);
const { two, ...others } = made;
console.log(two, others);

// Objects with known fields.
interface Point { x: number; y: number; label?: string }
const p: Point = { x: 1, y: 2 };
const q: Point = { x: 3, y: 4, label: "q" };
console.log(Object.keys(p), Object.keys(q), "label" in p, "label" in q, "x" in p);
const size = { width: 3, height: 4.5 };
console.log(Object.keys(size), Object.values(size), Object.entries(size));
let sum = 0;
for (const k in size) sum += size[k as keyof typeof size];
console.log(sum);
const { x, ...rest } = q;
console.log(x, rest);
const { ["y"]: yy, label: l = "none" } = p;
console.log(yy, l);
for (const i in [5, 6, 7]) console.log(i);
for (const k in size) { if (k === "height") continue; console.log(k); }

function get<K extends keyof Point>(o: Point, k: K): Point[K] { return o[k]; }
console.log(get(q, "x"), get(q, "label"), get(p, "label"));

type Shape = { kind: "circle"; r: number } | { kind: "box"; w: number; h: number };
function area(s: Shape): number { return "r" in s ? 3 * s.r * s.r : s.w * s.h; }
console.log(area({ kind: "circle", r: 2 }), area({ kind: "box", w: 2, h: 5 }));

type Named = Pick<Point, "x" | "label">;
type Bare = Omit<Point, "label">;
const n: Named = { x: 9 };
const b: Bare = { x: 1, y: 1 };
function update(at: Point, with_: Partial<Point>): Point { return { ...at, ...with_ }; }
const full: Required<Point> = { x: 0, y: 0, label: "full" };
console.log(n, b, update(q, { y: 40 }), full);
const xs: Point["x"][] = [1, 2];
const nn: NonNullable<string | null> = "nn";
console.log(xs, nn);

// Elements that may not be there.
const list = [1, 2, 3];
console.log(list[5] === undefined, list[1] === undefined, list[9] ?? "no", list[0] || 7);
const at5 = list[5];
if (at5 === undefined) console.log("past the end");
let i = 0, total = 0;
while (list[i]) total += list[i++];
console.log(total);

const nested: Record<string, Record<string, boolean>> = { a: { b: true } };
nested.c = {};
nested.c.d = false;
nested["a"]["e"] = true;
console.log(nested, nested.a.b && !nested.c.d);
const handlers: Record<string, (n: number) => number> = { double: n => n * 2, inc(n) { return n + 1; } };
console.log(handlers.double(4), handlers["inc"](4), Object.keys(handlers));
const either: Record<string, number | string> = { a: 1, b: "x" };
for (const [k, v] of Object.entries(either)) console.log(k, typeof v, v);
const target: Record<string, number> = { a: 1 };
Object.assign(target, { b: 2 }, { a: 3 });
console.log(target);
const flags = [true, false], names = ["", "n"];
console.log(flags[1] ?? true, flags[2] ?? true, names[0] ?? "d", names[3] ?? "d", names[0] || "e");
console.log(flags[1] !== undefined, flags[7] !== undefined, names[2] === undefined, list[8] == null, list[0] != null);
let calls = 0;
const next = (): number => ++calls;
console.log(list[next()] ?? next(), calls, list[next() + 5] ?? next(), calls);
list[7] ?? next();
console.log(calls);
