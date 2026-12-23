// Interfaces implemented by classes, unions of object types, and literals
// typed by where they stand.
interface Eq<T> { equals(o: T): boolean; }
interface Show { show(): string; }
interface Both extends Eq<Num>, Show { readonly tag: "num"; }
class Num implements Both { tag: "num" = "num"; n: number; constructor(n: number) { this.n = n; } equals(o: Num): boolean { return this.n === o.n; } show(): string { return `Num(${this.n})`; } }
class Big extends Num { show(): string { return "Big" + super.show(); } }
const b: Both = new Big(4); const e: Eq<Num> = new Num(4);
console.log(b.show(), b.tag, e.equals(new Num(4)), b.equals(new Num(4.5)));
// Fewer parameters, another return type, optional members.
interface Listener { on(a: number, b: string): void; done?: () => string; level?: number; }
class A implements Listener { log: string = ""; on(a: number): number { this.log += a; return a; } }
class B implements Listener { level: number = 2; on(a: number, b: string, c?: number): void { console.log(a, b, c); } done: () => string = () => "B done"; }
const ls: Listener[] = [new A(), new B(), { on: (a, b) => { console.log("lit", a, b); } }, { on(a, b) { console.log("m", b, a, this.level); }, level: 7 }];
for (const l of ls) { l.on(1.5, "x"); console.log(l.level, l.done === undefined); if (l.done) console.log(l.done()); }
// Interfaces next to other members of a union.
interface Leaf { type: "leaf"; value: number; }
interface Node2 { type: "node"; kids: Tree[]; }
type Tree = Leaf | Node2;
function total(t: Tree): number { if (t.type === "leaf") return t.value; let s = 0; for (const k of t.kids) s += total(k); return s; }
const tree: Tree = { type: "node", kids: [{ type: "leaf", value: 1 }, { type: "node", kids: [{ type: "leaf", value: 2.5 }, { type: "leaf", value: -3 }] }] };
console.log(total(tree), tree.type);
function mixed(v: string | Show | number | null): string { if (v === null) return "null"; if (typeof v === "string") return v; if (typeof v === "object") return v.show(); return `${v + 1}`; }
console.log(mixed("s"), mixed(new Num(2)), mixed(1), mixed(null), mixed({ show: () => "lit" }));
function inst(v: Show | string): string { return v instanceof Num ? `n${v.n}` : typeof v === "string" ? v : v.show(); }
console.log(inst(new Num(3)), inst("t"), inst({ show: () => "o" }));
// Negated and combined tests of a field.
type Op = { op: "push"; v: number } | { op: "pop" } | { op: "add" } | { op: "jmp"; to: number };
function name(o: Op): string { if (!(o.op === "push" || o.op === "jmp")) return o.op; return o.op === "push" ? `push ${o.v}` : `jmp ${o.to}`; }
const prog: Op[] = [{ op: "push", v: 1 }, { op: "push", v: 2.5 }, { op: "add" }, { op: "jmp", to: 0 }, { op: "pop" }];
for (const o of prog) console.log(name(o));
function run(ops: Op[]): number { const st: number[] = []; for (const o of ops) { switch (o.op) { case "push": st.push(o.v); break; case "add": { const y = st.pop()!; const x = st.pop()!; st.push(x + y); break; } case "jmp": case "pop": break; } } return st.pop()!; }
console.log(run(prog));
type Num1 = { n: 1; a: string } | { n: 2; b: string }; function nn(v: Num1): string { return v.n === 1 ? v.a : v.b; } console.log(nn({ n: 1, a: "A" }), nn({ n: 2, b: "B" }));
// Literals typed by returns, arguments, arrays, conditions and closures.
type Opt = { w?: number; h?: number; cb?: (k: number) => number };
function area(o: Opt = {}): number { return (o.w ?? 1) * (o.h ?? 1) + (o.cb ? o.cb(1) : 0); }
console.log(area(), area({}), area({ w: 3 }), area({ h: 2, w: 2, cb: (k) => k + 0.5 }));
const mk = (k: number): Opt => ({ w: k }); console.log(mk(4).w, mk(4).h);
const pick = (c: boolean): Opt | null => c ? { w: 1 } : null; console.log(pick(true)?.w, pick(false)?.w, (pick(false) ?? { w: 9 }).w);
let cur: Opt = { w: 1 }; cur = { h: 2 }; console.log(cur.w, cur.h); cur.w = 5; console.log(area(cur));
// A closure in a field, reassigned; objects in closures.
const obj = { f: (x: number) => x + 1 }; const old = obj.f; obj.f = (x) => old(x) * 10; console.log(obj.f(1));
function counter(): { next: () => number; reset(): void } { let n = 0; return { next: () => ++n, reset() { n = 0; } }; }
const k = counter(); k.next(); k.next(); console.log(k.next()); k.reset(); console.log(k.next());
// Types that match each other both ways.
interface P1 { x: number; } interface P2 { x: number; }
let p1: P1 = { x: 1 }; let p2: P2 = { x: 2 }; const keep = p1; p1 = p2; p2 = keep; p1.x += 0.25; console.log(p1.x, p2.x, p1 === keep, p2 === keep);
abstract class Base implements Show { abstract show(): string; twice(): string { return this.show() + this.show(); } }
class Impl extends Base { show(): string { return "i"; } } const base: Show = new Impl(); console.log(base.show(), (base as Base).twice());
const list: Array<{ id: number; tags: string[] }> = [{ id: 1, tags: [] }, { id: 2, tags: ["a", "b"] }]; console.log(list[1].tags[1], list[0].tags.length);
type Dir = "up" | "down"; const step = (d: Dir): number => (d === "up" ? 1 : -1); const d: Dir = "down"; console.log(step(d), step("up"));
class Sq implements Show { side: number = 2; show(): string { return "sq"; } } class Sq2 extends Sq { extra: string = "e"; }
function side(v: Show, w: Sq): string { let s = ""; if (v instanceof Sq) { s += v.side; if (v instanceof Sq2) s += v.extra; } if (!(w instanceof Sq2)) return s + "|"; return s + w.extra + w.side; }
console.log(side(new Sq(), new Sq()), side(new Sq2(), new Sq2()), side({ show: () => "" }, new Sq2()));
