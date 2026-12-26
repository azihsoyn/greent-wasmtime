const o = Object.freeze({ a: 1, b: { c: 2 } });
console.log(Object.isFrozen(o), Object.isFrozen(o.b), Object.isFrozen({}), Object.isFrozen(5), Object.isSealed(o));
console.log(Object.isExtensible(o), Object.isExtensible({}), Object.isExtensible("a"));
const s = Object.seal({ a: 1 });
s.a = 5;
console.log(s, Object.isFrozen(s), Object.isSealed(s), Object.isFrozen(Object.preventExtensions({})));
class Point { constructor() { this.x = 1; Object.freeze(this); } }
console.log(Object.isFrozen(new Point()), Object.isFrozen(Object.freeze([1, 2])));
function deep(x) {
  for (const k of Object.keys(x)) if (typeof x[k] === "object") deep(x[k]);
  return Object.freeze(x);
}
const d = deep({ a: { b: [1] } });
console.log(Object.isFrozen(d.a.b), d);
const Color = Object.freeze({ RED: "r", BLUE: "b" });
for (const k in Color) console.log(k, Color[k]);
console.log(Object.values(Color).includes("b"), "RED" in Color, Color.GREEN);
const f = Object.freeze({ up: (x) => x + 1, down: (x) => x - 1 });
console.log(f.up(1), f["down"](1), Object.freeze(new Map([[1, 2]])).get(1));
const holes = [1, , 3];
console.log(holes[1], holes.length, holes[2], [, 2].join("-"));
