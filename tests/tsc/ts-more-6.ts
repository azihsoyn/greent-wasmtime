// Tuples, wider arrays and keys.
const t: [number, string] = [1, "a"]; console.log(Object.values(t), Object.entries([5, 6]), Object.keys(t));
type Shape = { kind: "c"; r: number } | { kind: "s"; w: number }; const cs = [{ kind: "c" as const, r: 1 }, { kind: "c" as const, r: 2 }]; const shapes: Shape[] = [...cs, { kind: "s", w: 3 }]; console.log(shapes.length);
const nums = [3, 1, 2]; const mixed: (number | string)[] = [...nums, "z"]; console.log(mixed, nums.concat([9]));
const byKind = Object.groupBy(shapes, (s) => s.kind); console.log(byKind.c?.length, Object.keys(byKind)); const [first = 7, ...rest] = nums.filter((n) => n > 5); console.log(first, rest);
const pairs = nums.map((n, i): [string, number] => [`k${i}`, n]); const o = Object.fromEntries(pairs); console.log(o, new Map(pairs).get("k1")); const { k0, ...more } = o; console.log(k0, more);
const cmp = <T,>(...ks: ((t: T) => number | string)[]) => (a: T, b: T) => { for (const k of ks) { const x = k(a), y = k(b); if (x < y) return -1; if (x > y) return 1; } return 0; };
console.log([{ n: "b", v: 1 }, { n: "a", v: 1 }, { n: "c", v: 0 }].sort(cmp((x) => x.v, (x) => x.n)).map((x) => x.n).join(""));
