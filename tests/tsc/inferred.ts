// Return types that are not written, rest parameters, spread arguments, `**`.
function add(a: number, b: number) { return a + b; }
function name(n: number) { if (n > 1) return "many"; return "one"; }
function maybe(n: number) { if (n > 0) return n; return undefined; }
function mixed(n: number) { return n > 0 ? n : "none"; }
function nothing(s: string) { console.log("nothing", s); }
function point(x: number, y: number) { return { x, y, far: x * x + y * y > 25 }; }
function list(n: number) { const out: number[] = []; for (let i = 0; i < n; i++) out.push(i * i); return out; }
function later(n: number) { return helper(n) + 1; }
function helper(n: number) { return n * 2; }
class Counter {
  n = 0;
  up() { this.n++; return this; }
  value() { return this.n; }
  label() { return "n=" + this.value(); }
}
class Loud extends Counter { label() { return super.label() + "!"; } }
console.log(add(1, 2), name(1), name(2), maybe(1) ?? "no", maybe(-1) ?? "no", mixed(3), mixed(-3), later(4));
nothing("here");
const p = point(3, 5);
console.log(p.x, p.y, p.far, list(5).join());
console.log(new Counter().up().up().value(), new Loud().up().label());

function sum(...xs: number[]) { let s = 0; for (const x of xs) s += x; return s; }
function tag(first: string, ...rest: string[]) { return first + "(" + rest.join("|") + ")" + rest.length; }
class Bag {
  items: string[];
  constructor(...items: string[]) { this.items = items; }
  add(...more: string[]) { this.items.push(...more); return this.items.length; }
}
const some = [4, 5, 6];
console.log(sum(), sum(1), sum(1, 2, 3), sum(...some), sum(1, ...some, 2, ...some));
console.log(tag("a"), tag("a", "b"), tag("a", "b", "c", "d"), tag("x", ...["y", "z"]));
const bag = new Bag("p", "q");
console.log(bag.add("r"), bag.add("s", "t"), bag.add(), bag.items.join(""));
const total = (...xs: number[]) => xs.reduce((a, b) => a + b, 0);
console.log(total(), total(1, 2), total(...some), Math.max(...some), Math.min(3, ...some));

let e = 3;
e **= 2;
console.log(2 ** 10, 2 ** -1, e, 2 ** 3 ** 2, (-2) ** 3, 0 ** 0, NaN ** 0, 1 ** Infinity);
