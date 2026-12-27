// A new `Map` or `Set` where one with wider types is wanted, and a `{}` that
// goes into a `WeakMap` beside a generator.
const m: Map<string, unknown> = new Map<string, number>([["a", 1]]);
m.set("b", "x");
console.log(m);
const size = (s: Set<string | number>) => s.add(1).size;
console.log(size(new Set<string>(["a"])));
const get = (): Map<string, number | undefined> => new Map<string, number>([["a", 1]]);
console.log(get().get("a"), get().get("b"), get().has("b"));
class Store { readonly byName: Map<string, unknown> = new Map<string, string>(); }
const s = new Store();
s.byName.set("n", 1).set("t", "text");
console.log(s.byName);

const range = function* (a: number, b: number) { for (let i = a; i < b; i++) yield i; };
const ws = new WeakMap<object, number>();
const k = {};
ws.set(k, 1);
console.log(ws.get(k), ws.has({}), [...range(0, 3)]);
