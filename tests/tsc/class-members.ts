class Counter {
  static made = 0;
  static readonly LIMIT: number = 3;
  static make(start: number = 10): Counter { this.made++; return new Counter(start, "c" + Counter.made); }
  hits = 0;
  constructor(private value: number, readonly label: string = "none") {}
  add(by: number = 1): number { this.hits++; this.value += by; return this.value; }
}
const k = Counter.make();
console.log(k.add(), k.add(5), k.hits, k.label, Counter.made, Counter.LIMIT);
console.log(new Counter(1).label);
class Base { constructor(public id: number) {} }
class Sub extends Base {
  tag = "sub";
  constructor(id: number, public extra: string) { super(id * 2); this.tag += this.extra; }
}
const s = new Sub(4, "!");
console.log(s.id, s.tag, s.extra);
enum Color { Red, Green = 5, Blue }
enum Mode { On = "on", Off = "off" }
enum Bits { A = 1 << 0, B = 1 << 2, AB = A | B }
function show(c: Color): string {
  switch (c) { case Color.Red: return "r"; case Color.Green: return "g"; default: return "b"; }
}
console.log(show(Color.Red), show(Color.Green), show(Color.Blue), Color.Blue, Bits.AB, Color[5]);
const mode: Mode = Mode.Off;
console.log(mode, mode === Mode.Off);
const fib = function f(n: number): number { return n < 2 ? n : f(n - 1) + f(n - 2); };
console.log(fib(15));
