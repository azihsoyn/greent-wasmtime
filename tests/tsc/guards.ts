// Functions that tell a type, and `Array.isArray`.
class Cat { name = "c"; meow(): string { return "meow"; } } class Dog { name = "d"; bark(): string { return "wau"; } }
type Animal = Cat | Dog; function isCat(a: Animal): a is Cat { return a instanceof Cat; }
const as: Animal[] = [new Cat(), new Dog()]; for (const a of as) { if (isCat(a)) console.log(a.meow()); else console.log(a.bark()); console.log(!isCat(a) ? a.bark() : a.meow()); }
console.log(as.filter(isCat).map((c) => c.meow()), as.filter((a): a is Dog => !isCat(a)).map((d) => d.bark()));
const xs = [1, null, 2, undefined, 0]; const ys = xs.filter((x) => x != null); console.log(ys.map((y) => y * 2)); const zs = xs.filter((x): x is number => typeof x === "number"); console.log(zs.length, zs[0].toFixed(1)); const ws = ["a", null, ""].filter((x) => x); console.log(ws.length, ws[0]?.length);
function isDefined<T>(x: T | null | undefined): x is T { return x !== null && x !== undefined; } const q: number | undefined = xs[0] ?? undefined; if (isDefined(q)) console.log(q + 1);
interface User { name: string; age?: number } function isUser(x: unknown): x is User { return typeof x === "object" && x !== null && "name" in x; }
const u: unknown = JSON.parse('{"name":"bob","age":4}'); if (isUser(u)) console.log(u.name.toUpperCase(), u.age); const n: unknown = 5; console.log(isUser(n));
function assert(x: unknown, m: string): asserts x { if (!x) throw new Error(m); } function assertString(x: unknown): asserts x is string { if (typeof x !== "string") throw new TypeError("not a string"); }
function len(x: string | null): number { assert(x !== null, "null"); return x.length; } console.log(len("abc")); try { len(null); } catch (e) { console.log((e as Error).message); }
function up(x: unknown): string { assertString(x); return x.toUpperCase(); } console.log(up("q")); try { up(1); } catch (e) { console.log((e as Error).message); }
class P { kind: "a" | "b"; v: string | number; constructor(k: "a" | "b", v: string | number) { this.kind = k; this.v = v; } private num(x: string | number): x is number { return typeof x === "number"; } get(): number { const v = this.v; return this.num(v) ? v + 1 : v.length; } } console.log(new P("a", 4).get(), new P("b", "xyz").get());
function sum(x: unknown): number { if (Array.isArray(x)) { let n = 0; for (const y of x) n += sum(y); return n; } return typeof x === "number" ? x : 0; } console.log(sum([1, [2, [3]], "a"]), sum(JSON.parse("[1,[2]]")));
console.log([3, 1, 2].toSorted(), [3, 1, 2].toSorted((a, b) => b - a), [1, 2].toReversed(), [1, 2, 3].with(-1, 9));
