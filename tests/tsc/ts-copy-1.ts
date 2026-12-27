// Spreads and casts that must not lose anything.
interface One { a: number } interface Two extends One { b: string }
const two: Two = { a: 1, b: "x" }; const one: One = two;
console.log({ ...one }, JSON.stringify({ ...one, c: 1 }), Object.keys({ ...one }), Object.assign({}, one));
const strip = ({ a, ...rest }: Two) => rest; console.log(strip(two));
function copy<T extends object>(o: T): T { return { ...o }; } console.log(copy(two), copy(one));
const list: One[] = [two, { a: 2 }]; console.log(list.map((o) => ({ ...o, a: o.a + 1 })));
class P { x = 1; get y() { return 2; } m() { return this.x; } } class Q extends P { z = 3; } const p: P = new Q(); console.log({ ...p }, structuredClone(one));
