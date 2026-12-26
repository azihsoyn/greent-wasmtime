// Strings as keys: joined late, joined of strings that were keys, and equal
// strings that are different objects.
const part = (n: number): string => "0123456789abcdefghijklmnopqrstuvwxyz".repeat(3) + n;
const m = new Map<string, number>();
const a = part(1), b = part(2);
m.set(a, 1);
m.set(b, 2);
const ab = a + b;
m.set(ab, 3);
console.log(m.get(a), m.get(b), m.get(ab), m.get(part(1) + part(2)), m.get(part(2) + part(1)));
// A key twice, then a part of more strings.
let deep = ab;
for (let i = 0; i < 50; i++) { deep = i % 2 ? deep + part(i) : part(i) + deep; m.set(deep, i); }
console.log(m.size, deep.length, m.get(deep), m.has(deep.slice(0, -1)), m.has(deep.slice(0) + ""));
let again = part(1) + part(2);
for (let i = 0; i < 50; i++) { again = i % 2 ? again + part(i) : part(i) + again; if (m.get(again) !== i) console.log("wrong", i); }
console.log(again === deep, again + "x" === deep + "x", again + "x" === deep + "y", (again + "x").slice(0, -1) === deep);
const mixed = new Map<string | number | boolean, string>([["1", "s"], [1, "n"], [true, "b"], ["", "empty"], [ab, "long"]]);
console.log(mixed.get("1"), mixed.get(1), mixed.get(true), mixed.get(""), mixed.get(part(1) + part(2)), mixed.get("true"));
const set = new Set<string>();
for (let k = 0; k < 3; k++) for (let i = 0; i < 1000; i++) set.add("k" + (i % 300));
console.log(set.size, set.has("k299"), set.has("k300"), set.delete("k" + 5), set.has("k5"));
console.log("ab" === "ab" + "", "ab" === "ac", "" === "", "a" === "", part(3) === part(3), part(3) === part(4));
