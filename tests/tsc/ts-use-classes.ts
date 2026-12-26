// Class hierarchies: abstract, static, accessors, symbols, comparison, toJSON.
abstract class Shape { static #n = 0; readonly id = ++Shape.#n; abstract area(): number; get label(): string { return `${this.constructor.name}#${this.id}`; } toJSON() { return { type: this.constructor.name, area: +this.area().toFixed(3) }; } static compare(a: Shape, b: Shape) { return a.area() - b.area(); } }
class Circle extends Shape { r: number; constructor(r: number) { super(); this.r = r; } area() { return Math.PI * this.r ** 2; } }
class Rect extends Shape { protected w: number; protected h: number; constructor(w: number, h: number) { super(); this.w = w; this.h = h; } area() { return this.w * this.h; } override get label() { return super.label + ` ${this.w}x${this.h}`; } }
class Square extends Rect { constructor(s: number) { super(s, s); } set side(s: number) { this.w = this.h = s; } get side() { return this.w; } }
const shapes: Shape[] = [new Circle(1), new Rect(2, 3), new Square(1.5)];
console.log(shapes.map((s) => s.label), JSON.stringify(shapes)); shapes.sort(Shape.compare); console.log(shapes.map((s) => s.id));
const sq = shapes.find((s): s is Square => s instanceof Square); if (sq) { sq.side = 4; sq.side += 1; console.log(sq.area(), sq.side); }
class Money { readonly cents: bigint; constructor(c: bigint) { this.cents = c; } static of(n: number) { return new Money(BigInt(Math.round(n * 100))); } plus(o: Money) { return new Money(this.cents + o.cents); } [Symbol.toPrimitive](hint: string) { return hint === "number" ? Number(this.cents) / 100 : `$${this.cents / 100n}.${String(this.cents % 100n).padStart(2, "0")}`; } }
const m = Money.of(1.25).plus(Money.of(2.8)); console.log(`${m}`, +m, m > Money.of(4));
class Range { constructor(from: number, to: number, step = 1) { this.from = from; this.to = to; this.step = step; } from: number; to: number; step: number; *[Symbol.iterator]() { for (let i = this.from; this.step > 0 ? i < this.to : i > this.to; i += this.step) yield i; } get [Symbol.toStringTag]() { return "Range"; } }
console.log([...new Range(0, 5, 2)], Math.max(...new Range(3, 0, -1)), String(new Range(0, 1)), Array.from(new Range(0, 3), (x) => x * x));
interface Visitor<R> { circle(c: Circle): R; rect(r: Rect): R } const visit = <R>(s: Shape, v: Visitor<R>): R => s instanceof Circle ? v.circle(s) : v.rect(s as Rect);
console.log(shapes.map((s) => visit(s, { circle: (c) => "r" + c.r, rect: (r) => "a" + r.area() })));
class Registry { private static instance?: Registry; private items = new Map<string, () => Shape>(); static get(): Registry { return (this.instance ??= new Registry()); } add(name: string, f: () => Shape) { this.items.set(name, f); return this; } make(name: string) { const f = this.items.get(name); if (!f) throw new Error("no " + name); return f(); } }
Registry.get().add("unit", () => new Square(1)); console.log(Registry.get().make("unit").area(), Registry.get() === Registry.get());
const { area } = { area: (s: Shape) => s.area() }; console.log(area(shapes[0]).toPrecision(3), Object.getPrototypeOf(sq) === Square.prototype, new Square(2) instanceof Shape);
