// Object literals, interfaces and object type aliases.
interface Point { x: number; y: number; }
type Named = { name: string; nick?: string };
const p: Point = { x: 1, y: 2 };
p.x += 0.5; p.y++;
console.log(p.x, p.y, p.x + p.y);
function dist(a: Point, b: Point): number { return Math.sqrt((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)); }
console.log(dist({ x: 0, y: 0 }, { y: 4, x: 3 }));
const n: Named = { name: "n" };
console.log(n.name, n.nick, n.nick ?? "none", n.nick?.length);
n.nick = "nn"; console.log(n.nick.length);
// Without a type.
const q = { a: 1, b: "two", c: true, d: { e: 5 }, "f": [1, 2] };
q.a = q.a + 0.25; q.d.e++;
console.log(q.a, q.b, q.c, q.d.e, q.f.length);
const x = 7, y = 8;
const s = { y, x };
console.log(s.x, s.y, dist(s, p));
function make(k: number): { k: number; twice: number } { return { k, twice: k * 2 }; }
console.log(make(4).twice, make(2.5).k);
// The order values are computed in.
function say(k: number): number { console.log("say", k); return k; }
const o: Point = { y: say(1), x: say(2) }; console.log(o.x, o.y);
// A class where an interface is expected.
interface Shape { name: string; area(): number; scale?(k: number): void; }
class Square implements Shape { name: string = "square"; side: number; constructor(s: number) { this.side = s; } area(): number { return this.side * this.side; } scale(k: number): void { this.side *= k; } }
class Tile extends Square { area(): number { return super.area() + 1; } }
class Circle implements Shape { r: number; name: string; constructor(r: number) { this.r = r; this.name = "circle"; } area(): number { return 3 * this.r * this.r; } }
const lit: Shape = { name: "lit", area: () => 42 };
const shapes: Shape[] = [new Square(2), new Circle(1.5), new Tile(3), lit, { name: "m", area() { return this.name.length; } }];
let total = 0;
for (const sh of shapes) { total += sh.area(); console.log(sh.name, sh.area()); }
console.log(total);
shapes[0].name = "renamed"; console.log(shapes[0].name, (shapes[0] as Square).side);
// Object types that match by their fields.
interface Named2 { name: string; }
function hello(v: Named2): string { return "hello " + v.name; }
console.log(hello(new Circle(1)), hello(n), hello(lit), hello({ name: "z" }), hello(shapes[2]));
interface Animal { name: string; } interface Dog extends Animal { bark(times: number): string; }
const dog: Dog = { name: "pochi", bark: (t) => "wan".repeat(t) };
const animal: Animal = dog;
console.log(dog.bark(2), animal.name); animal.name = "hachi"; console.log(dog.name);
// Numbers through open types.
class C { v: number = 1; get2(k: number): number { return k + this.v; } }
interface V { v: number; get2(k: number): number; }
const c = new C(); const v: V = c; v.v = 1.5; console.log(c.v, v.get2(0.25), v.v); v.v++; v.v *= 2; console.log(c.v);
// Recursive types.
type Tree = { value: number; left: Tree | null; right: Tree | null };
function sum(t: Tree | null): number { return t === null ? 0 : t.value + sum(t.left) + sum(t.right); }
console.log(sum({ value: 1, left: { value: 2, left: null, right: null }, right: { value: 3, left: null, right: { value: 4.5, left: null, right: null } } }));
// Discriminated unions.
type Fig = { kind: "circle"; r: number } | { kind: "rect"; w: number; h: number } | { kind: "none" };
function area(f: Fig): number {
  switch (f.kind) { case "circle": return 3 * f.r * f.r; case "rect": return f.w * f.h; default: return 0; }
}
function area2(f: Fig): string { if (f.kind === "none") return "none"; if (f.kind !== "circle") return `rect ${f.w}x${f.h}`; return "circle " + f.r; }
const figs: Fig[] = [{ kind: "circle", r: 2 }, { kind: "rect", w: 2, h: 3.5 }, { kind: "none" }];
for (const f of figs) console.log(f.kind, area(f), area2(f));
type Result = { ok: true; value: number } | { ok: false; error: string };
function div(a: number, b: number): Result { return b === 0 ? { ok: false, error: "div by 0" } : { ok: true, value: a / b }; }
function show(r: Result): string { if (r.ok) return "ok " + r.value; return "error " + r.error; }
console.log(show(div(1, 2)), show(div(1, 0)));
// Generic object types and aliases.
interface Box<T> { value: T; next?: Box<T>; } type Pair<A, B> = { a: A; b: B }; type Id = number | string; type Maybe<T> = T | undefined;
const b1: Box<number> = { value: 1, next: { value: 2 } }; const b2: Box<string> = { value: "s" };
function unbox<T>(b: Box<T>): T { return b.value; }
function swap<A, B>(q: Pair<A, B>): Pair<B, A> { return { a: q.b, b: q.a }; }
console.log(unbox(b1) + 1, unbox(b2) + "!", b1.next?.value, swap({ a: 1, b: "x" }).a, unbox({ value: 3 }));
const id: Id = "id"; let mb: Maybe<number>; console.log(id, mb); mb = 3; console.log(mb);
type Both = Point & { z: number }; const both: Both = { x: 1, y: 2, z: 3 }; console.log(both.z, dist(both, { x: 1, y: 2 }));
// Spreads.
const base = { x: 1, y: 2, label: "base" }; const over = { ...base, y: 5, extra: true }; console.log(over.x, over.y, over.label, over.extra);
const over2: Point = { x: 9, ...p }; console.log(over2.x, over2.y); p.x = 100; console.log(over2.x);
const opts: { a?: number; b?: number } = { b: 2 }; const all = { a: 10, b: 20, ...opts }; console.log(all.a, all.b);
// Objects with methods that use the object.
const counter = { n: 0, inc(): number { this.n++; return this.n; }, add(k: number): number { return this.n + k; } };
counter.inc(); counter.inc(); console.log(counter.n, counter.add(0.5));
const fns = { f: (a: number) => a + 1 }; console.log(fns.f(1));
console.log(p === p, over2 === p, typeof p);
let maybe: Point | null = null; console.log(maybe === null); maybe = { x: 1, y: 1 }; console.log(maybe.x);
const pts: Point[] = [{ x: 1, y: 2 }, { x: 3, y: 4 }]; pts.push({ x: 5, y: 6 }); let sx = 0; for (const pt of pts) sx += pt.x * pt.y; console.log(sx);
