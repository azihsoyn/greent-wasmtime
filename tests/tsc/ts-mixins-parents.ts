type Ctor<T> = new (...args: any[]) => T;
abstract class Shape { constructor(readonly_: string, public_ = -1, ...tags: string[]) { this.id = readonly_ + public_; this.tags = tags; } id: string; tags: string[]; abstract area(): number; describe() { return `${this.id}:${this.area()}:${this.tags.join("|")}`; } }
class Sq extends Shape { side = 3; area() { return this.side ** 2; } }
const Scaled = <T extends Ctor<Sq>>(B: T) => class Scaled extends B { factor: number; constructor(...args: any[]) { super(...args); this.factor = 2; } area() { return super.area() * this.factor; } };
const Counted = <T extends Ctor<Sq>>(B: T) => class extends B { static made = 0; calls = 0; describe() { this.calls++; return super.describe() + "#" + this.calls; } };
class Big extends Counted(Scaled(Sq)) { constructor(n: string) { super(n, 5, "a", "b"); this.side = 4; } }
const b = new Big("q"); console.log(b.describe(), b.describe(), b.calls, b.factor);
const S1 = Scaled(Sq); const xs: Shape[] = [new S1("s"), new Sq("t", 2), b]; console.log(xs.map((x) => x.describe()).join(" "), xs[0] instanceof S1, xs[1] instanceof S1);
