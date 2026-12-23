// What objects are to operators.
class M {
  constructor(v) { this.v = v; }
  valueOf() { return this.v; }
  toString() { return "M" + this.v; }
}
const a = new M(3), b = new M(5);
console.log(a + b, a < b, a >= b, a - 1, a * 2, a ** 2, +b, -a, a & 1, ~a);
console.log(`${a}`, String(a), a + "x", "x" + a, a == 3, 3 != a, a == new M(3), [a, b].join());
console.log(Math.max(a, b), [b, a].sort((x, y) => x - y).map(String), isNaN(a), Number(a));
let s = 0;
for (const x of [a, b]) s += x;
let i = a;
i++;
console.log(s, i);
class V { constructor(v) { this.v = v; } valueOf() { return this.v; } }
console.log(`${new V(1)}`, "t" + new V(1), new V("a") + "b", new V(true) + 1, new V(2) > new V(1), JSON.stringify(new V(1)));
// Object literals.
const o = { n: 4, valueOf() { return this.n; } }, p = { toString: () => "p" };
const q = { ...o, n: 6 };
console.log(o + 1, q * 2, `${o}`, p + 1, `${p}`, p == "p", { [p]: 1 }, new M(1) + o);
const nan = { valueOf: () => NaN };
console.log(nan < 1, nan == NaN, nan + 1, NaN == NaN);
// `Symbol.toPrimitive` is told what is wanted.
class T { constructor(v) { this.v = v; } [Symbol.toPrimitive](how) { return how === "number" ? this.v : how === "string" ? "s" + this.v : "d"; } }
const t = new T(2);
console.log(+t, `${t}`, t + "", t * 2, t < 3, String(t), Number(t), t == "d");
const how = { [Symbol.toPrimitive]: (h) => h };
console.log(`${how}`, how + "", how * 1, [how] + "");
// Dates, and objects with none of these.
console.log(new Date(9) - new Date(5), new Date(5) < new Date(9), {} + 1, {} < {}, [1] + 1);
