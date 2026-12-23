// Patterns, functions in objects, and objects in classes and arrays.
function opts({ size = 10, name, deep: { v } = { v: 7 }, ...rest } = {}) { return [size, name, v, rest]; } console.log(opts(), opts({ size: 1, name: "n", other: 2 }), opts({ deep: { v: 1 } }));
function area({ w, h = w }) { return w * h; } console.log(area({ w: 3 }), area({ w: 3 }) + area({ w: 2 }));
function pt({ x, y }) { return x + y; } console.log(pt({ x: 1, y: 2 }), pt({ x: 3, y: 4 }));
const { x: x1, y: y1 = 5, z: z1 } = { x: 1, z: undefined }; console.log(x1, y1, z1);
const src = { a: 1, b: { c: [1, 2, 3] } }; const { a, b: { c: [first, , third] } } = src; console.log(a, first, third);
let { a: la, q: lq } = src; la = "text"; lq = 3; console.log(la, lq);
let m1, m2; ({ a: m1, b: m2 } = src); console.log(m1, m2); const holder = {}; ({ a: holder.a } = src); console.log(holder);
for (const { id, tag = "none" } of [{ id: 1 }, { id: 2 }]) console.log(id, tag); for (const { id, tag = "none" } of [{ id: 1, tag: "t" }, { id: 2, tag: undefined }]) console.log(id, tag);
for (const [k, { v }] of new Map([["one", { v: 1 }]])) console.log(k, v); for (const [i, j] of [[1, 2], [3, 4]]) console.log(i * j);
const counter = () => { let n = 0; return { inc: () => ++n, get: () => n }; }; const c1 = counter(), c2 = counter(); c1.inc(); c1.inc(); c2.inc(); console.log(c1.get(), c2.get());
const obj = { n: 1, add(k) { this.n += k; return this; }, twice: function () { return this.n * 2; } }; console.log(obj.add(2).add(3).n, obj.twice());
const table = { add: (a, b) => a + b, sub: (a, b) => a - b }; for (const op of ["add", "sub"]) console.log(table[op](5, 3)); console.log(table.add("a", 1));
class Body { constructor(x, y) { this.pos = { x, y }; this.vel = { x: 0, y: 0 }; this.meta = null; } step(dt) { this.pos.x += this.vel.x * dt; this.pos.y += this.vel.y * dt; return this; } }
const bd = new Body(1, 2); bd.vel.x = 3; bd.step(2); console.log(bd, bd.pos.x); bd.meta = { x: 1, y: "s" }; console.log(bd.meta.y, bd.pos.y);
let list = null; for (let i = 0; i < 4; i++) list = { value: i, next: list }; let sum = 0; for (let n = list; n; n = n.next) sum += n.value; console.log(sum, list.next.value, JSON.stringify(list));
const tree = { v: 1, kids: [{ v: 2, kids: [] }, { v: 3, kids: [{ v: 4, kids: [] }] }] }; const total = t => t.v + t.kids.reduce((s, k) => s + total(k), 0); console.log(total(tree)); tree.kids.push({ v: 10, kids: [] }); console.log(total(tree), tree);
const people = [{ name: "b", age: 3 }, { name: "a", age: 5 }, { name: "c", age: 1 }]; people.sort((p, q) => p.age - q.age); console.log(people.map(p => p.name).join(), people.find(p => p.age > 2).name, people.find(p => p.age > 9), people.filter(({ age }) => age > 1).length);
const byName = {}; for (const p of people) byName[p.name] = p; byName.a.age++; console.log(people[2].age, byName); console.log(people.reduce((m, p) => Math.max(m, p.age), 0), people.some(p => p.name === "zz"));
const self = { me: null, n: 1 }; self.me = self; console.log(self.me.me.n); const copy = structuredClone({ a: 1, d: [1, { z: 2 }] }); console.log(copy); console.log(JSON.parse(JSON.stringify(people[0])), people[0]);
async function as() { const { v } = await Promise.resolve({ v: 5 }); return { v: v + 1 }; } as().then(o => console.log(o.v, o));
console.log({ next: 1, then: 2, length: 3 }, Array.from({ length: 2 }, (_, i) => i));
