class Shape { name: string; constructor(name: string) { this.name = name; } clone(): Shape { return new Shape(this.name); } same(o: Shape): boolean { return o.name === this.name; } area(scale: number): number | string { return "none"; } log(): void { console.log("shape", this.name); } }
class Sq extends Shape { side: number; constructor(side: number) { super("sq"); this.side = side; } clone(): Sq { return new Sq(this.side); } area(scale: number, unit?: string): number { return this.side * this.side * scale + (unit === undefined ? 0 : unit.length); } log(): number { console.log("sq", this.side); return this.side; } same(o: Shape | null): boolean { return o !== null && super.same(o); } }
class Tiny extends Sq { constructor() { super(1); } clone(): Tiny { return new Tiny(); } tiny(): string { return "tiny" + this.side; } }
const all: Shape[] = [new Shape("a"), new Sq(3), new Tiny()];
for (const s of all) { console.log(s.clone().name, s.area(2), s.same(all[1])); s.log(); }
const q = new Sq(4); console.log(q.clone().side, q.area(1, "cm"), q.area(1), q.same(null), q.log() + 1);
console.log(new Tiny().clone().tiny());
abstract class Node2 { abstract copy(): Node2; abstract size(): number | undefined; } class Leaf extends Node2 { v = 5; copy(): Leaf { return new Leaf(); } size(): number { return this.v; } }
const n: Node2 = new Leaf(); console.log(n.copy().size(), new Leaf().copy().v, n.size());
