// What objects are to operators, in typed code.
class Money {
  readonly cents: number;
  constructor(cents: number) { this.cents = cents; }
  [Symbol.toPrimitive](hint: string): string | number { return hint === "number" ? this.cents : `$${(this.cents / 100).toFixed(2)}`; }
}
const m = new Money(150);
console.log(`${m}`, +m, String(m), Number(m), "" + m, m < new Money(151), m >= new Money(151));
const xs: unknown[] = [new Money(5), 1];
console.log(String(xs[0]), `${xs[0]}`, Number(xs[0]), xs.join("|"), [new Money(7)].join());
class Sub extends Money {
  [Symbol.toPrimitive](hint: string): string | number { return "sub " + hint + super[Symbol.toPrimitive](hint); }
}
const s: Money = new Sub(1);
console.log(`${s}`, +s, s + "!");
class Hinted { [Symbol.toPrimitive](hint: "string" | "number" | "default"): string { return hint; } }
console.log(`${new Hinted()}`, +new Hinted(), new Hinted() + "", String(new Hinted()));

class V {
  n: number;
  constructor(n: number) { this.n = n; }
  valueOf(): number { return this.n; }
}
class W extends V { toString() { return `W${this.n}`; } }
const a = new V(2), b = new V(3), big = new V(2 ** 31 + 0.5);
console.log(a < b, a > b, a <= a, +a, Number(big), "" + a, `${a}`, a === a, +new V(-0), -b);
console.log("" + new W(5), `${new W(5)}`, new W(1) < a);
class Version {
  parts: number[];
  constructor(text: string) { this.parts = text.split(".").map(Number); }
  valueOf(): string { return this.parts.map((p) => String(p).padStart(4, "0")).join("."); }
}
console.log(new Version("1.10.0") > new Version("1.9.3"), new Version("2.0") < new Version("1.9"));
const o = { [Symbol.toPrimitive]: (hint: string) => hint.length, a: 1 };
console.log(+o, `${o}`);

class Two { x = 1; get [Symbol.toStringTag](): string { return "Two"; } }
class Three { readonly [Symbol.toStringTag] = "Three"; }
console.log(new Two(), String(new Two()), `${new Three()}`, new Two()[Symbol.toStringTag], JSON.stringify(new Three()));

// Methods of prototypes.
const tag = (x: unknown): string => Object.prototype.toString.call(x).slice(8, -1);
console.log([1, "a", null, undefined, [], {}, new Date(0), /x/, new Two(), new Map(), true, () => 1].map(tag).join());
const r: Record<string, number> = { a: 1 };
console.log(Object.prototype.hasOwnProperty.call(r, "a"), Object.prototype.hasOwnProperty.call(r, "toString"), Object.prototype.hasOwnProperty.call({ b: 1 }, "b"));
console.log(Array.prototype.slice.call([1, 2, 3], 1), Array.prototype.map.call("abc", (c) => c + c), Array.prototype.join.call([1, 2], "-"));

// The same for values of any type.
class Plain { k = 7; valueOf() { return this.k; } }
const any: any[] = [new V(4), new Plain(), o, new Version("1.2"), new Hinted(), new Date(5)];
console.log(any.map((x) => `${x}`.length > 20 ? "date" : `${x}`));
console.log(any[0] + any[1], any[0] < any[1], any[2] * 2, any[3] + "", any[4] + 1, any[5] - 1, Number(any[1]), any[0] == 4);
const empty = new Map();
empty.set("a", 1).set(2, [3]);
console.log(empty, empty.get("a"), new Set().add(1).size);
