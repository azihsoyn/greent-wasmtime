// `console.log` of objects, arrays, maps and sets; `unknown`; `String(x)`.
class Point { constructor(x: number, y: number) { this.x = x; this.y = y; } x: number; y: number; }
class Named { name = "n"; list: number[] = [1, 2]; at: Point | null = null; none: string | undefined = undefined; }
class Empty {}
class Node2 { value: number; next: Node2 | null = null; constructor(v: number) { this.value = v; } }
console.log({ a: 1, b: "x", c: true }, [1, 2, 3], ["a", "b'c", 'd"e\'f', "g\nh\\"], []);
console.log(new Point(1, -0), new Named(), new Empty(), [new Point(1, 2)], {});
console.log({ a: { b: { c: { d: 1 } } } }, [[1, [2, [3, [4]]]]], { f: { g: { h: [1] } } });
console.log([1.5, -0, NaN, Infinity], [true, false], [null, undefined, null], [[1], []], ["日本", "漢字かな", "a", "bb", "ccc", "d", "ｅ"]);
console.log(new Map([["a", 1], ["b", 2]]), new Set([1, 2]), new Map<string, number>(), new Set<string>(["x"]));
console.log(new Map([[new Point(1, 2), [1, 2]]]), { m: new Map([[1, { a: 1 }]]) });
const m = new Map([["a", 1], ["b", 2], ["c", 3]]); m.delete("b"); console.log(m, m.size);
const n = new Node2(1); n.next = new Node2(2); console.log(n); n.next.next = n; console.log(n, [n]);
console.log({ "a-b": 1, "1x": 2, $d: 3, _e: 4 });
const xs: number[] = [], ys: string[] = [];
for (let i = 0; i < 130; i++) { xs.push(i * i); if (i < 30) ys.push("item" + i * 37); }
console.log(xs, ys, xs.slice(0, 7), xs.slice(0, 6), new Set(xs));
console.log({ name: "a long enough name", other: "another long name", third: "third long name", n: 1 });
console.log({ name: "a long enough name", other: "another long name", third: "third long names", nn: 12 });
console.log([{ id: 1, tags: ["a", "b"], pos: new Point(3, 4) }, { id: 2, tags: ["a", "b"], pos: new Point(3, 4) }]);
console.log(`${[1, 2, 3]}`, "x" + [1, 2], String([1, [2, 3]]), "" + { a: 1 }, String([null, 1, undefined]), `${new Empty()}`);
const mixed: (number | string | Point)[] = [1, "a", new Point(5, 6)];
console.log(mixed, mixed[2], "text", mixed[1]);

function kind(u: unknown): string {
  if (typeof u === "string") return "string " + u.length;
  if (typeof u === "number") return "number " + (u + 1);
  if (u instanceof Point) return "point " + u.x;
  if (u === null) return "null";
  if (u) return typeof u + " true";
  return typeof u;
}
console.log(kind("abc"), kind(1), kind(new Point(7, 8)), kind(null), kind(undefined), kind(true), kind([1]), kind(false), kind(() => 1));
const all: unknown[] = [1, "s", null, undefined, [1], { a: 1 }];
console.log(all, all.length, all.includes("s"), all.indexOf(null));
console.log("%d items, %s and %i%%", 3.5, "x", "42.9px", "rest", [1]);
console.log("%s|%s|%s|%o|%O|%f|%c|%x", { a: { b: 1 } }, null, -0, 1, { b: 2 }, "1.5e1z", "css", 1);
console.log("100%", 1, "%d"); console.log("%d", "12"); console.log("%s"); console.log("a%", 1); console.log();
console.log(...[1, 2], "a", ...["b"]); console.info("info", [1]); console.debug("debug"); console.error("not in the output", [1]);
