// `get` of maps that hold numbers, where a number is asked for or `undefined`
// is told from it.
const m = new Map<number, number>([[1, 10], [2, 0], [3, NaN], [4, -0], [5, 2 ** 40], [NaN, 7], [0.5, 8]]);
for (const k of [1, 2, 3, 4, 5, 6, NaN, 0.5, -1]) {
  console.log(k, m.get(k) ?? -1, (m.get(k) ?? 0) + 1, m.get(k) || 99, m.get(k) === undefined, m.get(k) !== undefined, m.get(k) == null, m.get(k) === 0, m.get(k) === m.get(k));
}
console.log(Object.is(m.get(4) ?? 1, -0), m.get(1)! + 1, m.get(1), m.get(9), typeof m.get(1), typeof m.get(9), String(m.get(9)), `${m.get(2)}`);
const words = new Map<string, number>();
for (const w of "a b a c b a".split(" ")) words.set(w, (words.get(w) ?? 0) + 1);
console.log([...words], words.get("a" + "") ?? "none", words.get("zz") ?? "none");
if (words.get("a")) console.log("a is there");
if (!words.get("q")) console.log("q is not");
const v = words.get("a"); console.log(v === undefined ? "no" : v.toFixed(1), v);
const f = (k: string): number | undefined => words.get(k); console.log(f("b"), f("x"), f("x") ?? 5);
class Counts extends Map<string, number> { get(k: string): number { return super.get(k) ?? 0; } }
const c: Map<string, number> = new Counts([["a", 3]]); console.log(c.get("a") ?? "none", c.get("b") ?? "none");
const maybe = new Map<string, number | undefined>([["u", undefined], ["n", 1]]); console.log(maybe.get("u") ?? 4, maybe.get("n") ?? 4);
const nulls = new Map<string, number | null>([["u", null], ["n", 1]]); console.log(nulls.get("u") === undefined, nulls.get("u") ?? 4);
let i = 0; const key = (): number => ++i; console.log(m.get(key()) ?? m.get(key()) ?? 3, i, m.get(7 | 0) ?? m.get(2) ?? 3);
const o = { m: m as Map<number, number> | undefined }; console.log(o.m?.get(1) ?? 2, o.m?.get(77) ?? 2);
