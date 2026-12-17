// Unions: typeof, instanceof and null tests narrow them; mixed conditional
// arms, arrays of unions, printing and truthiness.
function describe(x: number | string | boolean): string {
  if (typeof x === "number") return `number ${x * 2}`;
  if (typeof x === "string") return `string of ${x.length}`;
  return x ? "yes" : "no";
}
console.log(describe(21), describe("hello"), describe(true), describe(false));
function len(s: string | null): number {
  if (s === null) return -1;
  return s.length;
}
console.log(len(null), len("abc"));
let v: number | string = 5;
console.log(v, typeof v);
v = "five";
console.log(v, typeof v);
const items: (number | string)[] = [1, "two", 3.5, "four"];
let sum = 0;
let text = "";
for (let i = 0; i < items.length; i++) {
  const it = items[i];
  if (typeof it === "number") sum += it;
  else text = text + it;
}
console.log(sum, text);
class Cat { name: string; constructor(n: string) { this.name = n; } }
class Dog { barks: number; constructor(b: number) { this.barks = b; } }
function pet(p: Cat | Dog): string {
  if (p instanceof Cat) return "cat " + p.name;
  return "dog " + p.barks;
}
console.log(pet(new Cat("tama")), pet(new Dog(3)));
function maybe(n: number): number | null {
  return n > 0 ? n : null;
}
const m = maybe(4);
const z = maybe(-1);
console.log(m, z, m !== null && m > 3, z === null);
const u: number | string | null = null;
console.log(u ? "t" : "f", typeof u);
function pick(flag: boolean): number | string {
  if (flag) return 1;
  return "one";
}
const a = pick(true);
const b = pick(false);
console.log(typeof a === "number" && a + 1 === 2, typeof b !== "number" && b.length === 3);
