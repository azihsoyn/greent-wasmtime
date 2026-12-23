// JSON, `any`, and an `unknown` where a type is expected.

console.log(JSON.stringify({ a: 1, b: "x\n\"\\", c: [1, 2.5, -0, NaN, 1e21], d: null, e: undefined, f: true }));
console.log(JSON.stringify([]), JSON.stringify({}), JSON.stringify("é\u0007\u2028\ud800😀"), JSON.stringify(null), JSON.stringify(undefined));
console.log(JSON.stringify({ a: [], b: {}, c: [1, { d: [2] }] }, null, 2));
console.log(JSON.stringify([1, [2, 3]], null, "--"), JSON.stringify([undefined, () => 1]));
console.log(JSON.stringify({ a: 1, b: 2, c: { a: 3, d: 4 } }, ["a", "c"]));
console.log(JSON.stringify({ a: 1, b: "s", c: [1, 2] }, (k, v) => typeof v === "number" ? v * 2 : v));
console.log(JSON.stringify(new Map([[1, 2]])), JSON.stringify(new Set([1])));
class Temp {
  deg: number;
  constructor(deg: number) { this.deg = deg; }
  toJSON(): string { return this.deg + "C"; }
}
class Plain { x: number = 1; y: string = "y"; sum(): number { return this.x; } }
console.log(JSON.stringify({ t: new Temp(20), p: new Plain() }), JSON.stringify([new Temp(1)]));

interface Item { id: number; name: string; tags: string[]; price?: number }
interface Order { items: Item[]; paid: boolean; note: string | null; at: [number, number]; by: Record<string, number> }
const text = `{ "items": [{"id": 1, "name": "pen", "tags": ["a", "b"]}, {"id": 2.5, "name": "ink", "tags": [], "price": 3e2}],
  "paid": true, "note": null, "at": [3, 4], "by": {"z": 1, "2": 2} }`;
const order: Order = JSON.parse(text);
console.log(order.items.length, order.items[1].id + 1, order.items[0].tags.join("+"), order.items[0].price, order.items[1].price);
console.log(order.paid, order.note, order.at[0] + order.at[1], order.by);
let ids = 0;
for (const it of order.items) ids += it.id;
console.log(ids, (JSON.parse("[1,2,3]") as number[]).map(x => x * 2), JSON.parse("[[1],[2]]") as number[][]);
function read(s: string): Item { return JSON.parse(s); }
console.log(read('{"id":7,"name":"n","tags":["t"]}').name);

type Shape = { kind: "circle"; r: number } | { kind: "box"; w: number; h: number };
const shapes: Shape[] = JSON.parse('[{"kind":"box","w":2,"h":3},{"kind":"circle","r":1}]');
for (const s of shapes) console.log(s.kind === "box" ? s.w * s.h : s.r);
interface Tree { v: number; kids: Tree[]; up?: Tree }
const tree: Tree = JSON.parse('{"v":1,"kids":[{"v":2,"kids":[]},{"v":3,"kids":[{"v":4,"kids":[]}]}]}');
const total = (t: Tree): number => t.kids.reduce((s, k) => s + total(k), t.v);
console.log(total(tree), JSON.stringify(tree));

const any: any = JSON.parse(text);
console.log(any.items[0].name, any.items.length, any.at[1], any.none, any["paid"], any.items[1].tags.length);
const n: number = any.items[1].id;
console.log(n * 2, typeof any.items, any.note === null, any.by.z === 1);
if (typeof any.paid === "boolean") console.log("paid");
console.log(any);
console.log(JSON.parse('{"a":{"b":[1,2]}}', (k, v) => typeof v === "number" ? v + 1 : v));
console.log(JSON.parse(' "\\u00e9\\n\\/" '), JSON.parse("-0"), JSON.parse("1.5e-3"), JSON.parse("12345678901234567890"), JSON.parse("true"));

const bad = ["", "{", "[1,]", "[1 2]", '{"a" 1}', '{"a":1,}', "{a:1}", '"abc', '"\\x"', '"\\u12g4"', "01", "1.", "1e", "-", "-x", "tru", "nul", "undefined",
  "[1] 2", '"a\nb"', "'a'", '{"a":1 "b"}', "[1,\n 2,\n x]", "NaN", "[" + "1,".repeat(30) + "x," + "1,".repeat(30) + "1]", '["a" 3', "+1", '{"a":}', "\n\n  }"];
for (const b of bad) {
  try { console.log(JSON.parse(b)); } catch (e) { if (e instanceof SyntaxError) console.log(e.name + ": " + e.message); }
}
interface Loop { self?: Loop }
const loop: Loop = {};
loop.self = loop;
try { JSON.stringify(loop); } catch (e) { console.log(e instanceof TypeError); }
try { const u: any = undefined; console.log(u.x); } catch (e) { if (e instanceof TypeError) console.log(e.message); }
const copy = JSON.parse(JSON.stringify(order)) as Order;
copy.items[0].name = "changed";
console.log(order.items[0].name, copy.items[0].name, JSON.stringify(copy) === JSON.stringify(order));
