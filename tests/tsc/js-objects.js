function groupBy(list, key) { const out = {}; for (const x of list) { const k = key(x); (out[k] ||= []).push(x); } return out; }
const people = [{ name: "Ann", age: 30 }, { name: "Bob", age: 25 }, { name: "Cid", age: 30 }];
const g = groupBy(people, (p) => p.age);
console.log(g, Object.keys(g));
const { name, ...rest } = people[0]; console.log(name, rest);
const [a, b = 7, ...c] = [1, undefined, 3, 4]; console.log(a, b, c);
function f({ x, y = 2 }, ...more) { return x + y + more.length; }
console.log(f({ x: 1 }), f({ x: 1, y: 5 }, 1, 2));
const sum = people.map((p) => p.age).reduce((s, x) => s + x, 0); console.log(sum, `${name}!`);
let s = ""; for (let i = 0; i < 5; i++) s += i % 2 ? "-" : i; console.log(s);
people.sort((p, q) => p.age - q.age || p.name.localeCompare(q.name)); console.log(people.map((p) => p.name).join());
