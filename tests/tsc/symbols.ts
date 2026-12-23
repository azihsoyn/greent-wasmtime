// `symbol` and `unique symbol`.
const id: unique symbol = Symbol("id");
interface Named { [id]: number; name: string }
class Thing implements Named { [id] = 4; name = "t"; }
function read(n: Named): number { return n[id]; }
console.log(read(new Thing()), read({ [id]: 5, name: "o" }));
const a: symbol = Symbol("a"), b: symbol = Symbol("a");
console.log(a === b, a === a, a.toString(), a.description, typeof a, Symbol.for("x") === Symbol.for("x"));
function show(x: symbol | string | number): string { return typeof x === "symbol" ? "symbol " + (x.description ?? "") : typeof x; }
console.log(show(a), show("s"), show(1));
const names = new Map<symbol, string>([[a, "first"], [b, "second"]]);
console.log(names.get(a), names.get(b), a);
function any(x: unknown): string { return typeof x === "symbol" ? "symbol" : typeof x === "object" ? "object" : "other"; }
console.log(any(a), any({}), any([1]), any(null), any(1));
