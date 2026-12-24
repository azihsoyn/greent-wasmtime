// Tuples as arrays, arrays of functions, `Object.assign`, `fromEntries` and `groupBy`.
const t: [number, string, boolean] = [1, "a", true]; console.log(t.length, t.map((x) => typeof x).join(), t.includes("a"), t.indexOf(1), t.slice(1), t.join("-"));
let n = 0; function mk(): [number, number] { n++; return [3, 4]; } console.log(mk().map((x) => x * 2), mk().reduce((a, b) => a + b, 0), n); for (const x of mk()) console.log(x);
const fs = [(x: number): number => x + 1, (x: number): string => "s" + x]; for (const f of fs) console.log(f(2)); const gs = [(): number => 1, (x: number): number => x]; console.log(gs.map((g) => g(5)));
interface O { a: number; b?: string; c: boolean; } const o: O = { a: 1, b: "y", c: true }; const p: Partial<O> = { b: "z" }; const q = Object.assign(o, p, { a: 7 }); console.log(q, q === o); console.log(Object.assign({}, o, { c: false }), o);
class P { x = 1; y = 2; constructor(i: Partial<P>) { Object.assign(this, i); } } console.log(new P({ y: 9 }));
console.log(Object.fromEntries(new Map([["a", 1], ["b", 2]])), Object.entries(Object.groupBy([1, 2, 3, 4], (x) => x % 2 ? "odd" : "even")));
const pair: [string, number] = ["k", 2]; console.log([...pair, true], [...mk(), 5]);
