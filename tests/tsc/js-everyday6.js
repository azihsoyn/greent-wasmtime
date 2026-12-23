// Methods read from a prototype.
class A { constructor() { this.v = 2; } add(x) { return this.v + x; } }
console.log(A.prototype.add.call({ v: 3 }, 1), A.prototype.add.apply(new A(), [4]), A.prototype.add.name);
class Other { constructor() { this.v = 7; } more() { return A.prototype.add.call(this, 1) + 1; } }
console.log(new Other().more());
// Fields that only subclasses have.
class Shape { describe() { return `${this.name} ${this.area()}`; } }
class Square extends Shape { constructor(s) { super(); this.name = "square"; this.s = s; } area() { return this.s ** 2; } }
class Dot extends Shape { constructor() { super(); this.name = "dot"; } area() { return 0; } }
console.log(new Square(2).describe(), new Dot().describe(), new Shape().name);
// The raw strings of templates.
const tag = (s, ...v) => s.raw.join("|") + v.join(",") + s.length;
console.log(tag`a${1}b\n${2}c`, String.raw`a\n${1}`);
const seen = [];
const same = (s) => { seen.push(s); return s; };
for (let i = 0; i < 2; i++) same`x${i}`;
console.log(seen[0] === seen[1], seen[0]);
// Sets.
const s = new Set([1, 2, 3]);
console.log(s.union(new Set([4])), s.intersection(new Set([2, 9])), s.difference(new Set([1])), s.symmetricDifference(new Set([3, 4])));
console.log(s.isSubsetOf(new Set([1, 2, 3, 4])), s.isSupersetOf(new Set([1])), s.isDisjointFrom(new Set([1])));
// Iterators.
function* numbers() { let i = 0; try { for (;;) yield i++; } finally { console.log("closed"); } }
console.log(numbers().filter((x) => x % 2).map((x) => x * x).drop(1).take(3).toArray());
console.log(numbers().find((x) => x > 4), numbers().some((x) => x > 2), new Set([1, 2]).values().every((x) => x > 0));
console.log([1, 2, 3].values().reduce((a, x) => a + x, 10), new Map([["a", 1]]).entries().map(([k, v]) => k + v).toArray());
// Others.
console.log(new WeakRef({ a: 1 }).deref().a, [3, 2, 1].toSpliced(0, 1), [3, 2, 1].toSpliced(1, 1, 5, 6));
console.log("%s is %d and %j%%", "Bob", 42, { a: [1, "x"] });
const { inspect } = require("util");
console.log(inspect({ a: { b: 1 } }, { depth: 0 }), inspect({ a: { b: { c: { d: {} } } } }, { depth: null }), inspect({ a: 1, b: 2 }, { breakLength: 5 }));
