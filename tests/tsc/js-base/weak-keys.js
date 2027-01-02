// Functions, classes and arrays as keys: each has a number of its own.
const weak = new WeakMap(), map = new Map(), set = new Set();
const keys = [];
for (let i = 0; i < 300; i++) {
  class Made { constructor() { this.i = i; } }
  keys.push(() => i, [i], Made, { i }, function named() { return i; });
}
keys.forEach((k, i) => { weak.set(k, i); map.set(k, i); set.add(k); });
console.log(map.size, set.size, keys.every((k, i) => weak.get(k) === i && map.get(k) === i && set.has(k)));
console.log(map.get([1]), map.has(() => 1), weak.has({ i: 1 }));
keys.forEach((k, i) => { if (i % 3 === 0) { weak.delete(k); map.delete(k); } });
console.log(map.size, keys.filter((k) => weak.has(k)).length);
// A function keeps its number as a method, bound or given on.
const o = { f() { return this; } }, f = o.f;
map.set(f, "f");
const same = (g) => map.get(g);
console.log(same(o.f), same(f), same(f.bind(o)), [f].map(same));
const list = [1]; list.name = "x"; map.set(list, 1); list.push(2);
console.log(map.get(list), list.name);
