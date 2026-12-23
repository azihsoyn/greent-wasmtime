// `undefined`, `??`, `||` and `&&` as values, and `?.`.
class P {
  name: string;
  next: P | null = null;
  nick?: string;
  age?: number;
  f?: (x: number) => number;
  constructor(name: string) { this.name = name; }
  hello(x: number): string { return `${this.name} ${x}`; }
  hush(): void { console.log("hush", this.name); }
  list(): number[] { return [1, 2, 3]; }
}
let calls = 0;
function count(x: number): number { calls++; return x; }
let u: number | undefined;
console.log(u, u === undefined, u == null, typeof u, `${u}`);
u = 5;
console.log(u, u !== undefined, u != null, typeof u, `${u}`);
u = undefined;
console.log(u ?? 7, u || 8, u && 9, undefined, null, void 0);
let nu: string | null | undefined = null;
console.log(nu === null, nu === undefined, nu == undefined, nu ?? "none");
nu = "";
console.log(nu ?? "none", nu || "empty", nu === "", nu !== null);
// Truthiness and values of each type.
console.log(0 || 3, 2 || 3, 0 && 3, 2 && 3, -0 || NaN, "" || "s", "a" && "b", 1.5 && -0);
console.log(count(0) || count(4), count(1) && count(5), calls);
const p = new P("p");
const q: P | null = calls > 100 ? p : null;
console.log((q || p).name, (p && p.next) === null, (p && p.name.length) || 0, (q ?? p).name);
const mixed = calls > 0 && "yes";
console.log(mixed, calls > 100 && "yes", calls > 100 || 12);
// Conditions of mixed types.
if (p && p.name && !p.next) console.log("cond");
while (p.next || calls < 6) calls++;
console.log(calls);
// For their effect.
p && p.hush();
q && q.hush();
q || p.hush();
calls > 0 ? p.hush() : console.log("no");
u ?? count(1);
console.log(calls);
// Optional fields, parameters and results.
console.log(p.nick, p.age, p.nick ?? "nick", p.f === undefined);
p.nick = "pp"; p.age = 3; p.f = (x) => x * 2;
console.log(p.nick, p.age, p.nick.length, p.f(4));
function opt(a: number, b?: number, c?: string): string { return `${a} ${b} ${c === undefined ? "-" : c.length}`; }
console.log(opt(1), opt(1, 2), opt(1, undefined, "abc"));
const oc = (a: string, b?: number): number => a.length + (b ?? 100);
console.log(oc("ab"), oc("ab", 1));
function find(xs: string[], want: string): number | undefined {
  for (let i = 0; i < xs.length; i++) if (xs[i] === want) return i;
}
console.log(find(["a", "b"], "b"), find(["a"], "z"));
function early(x: number): string | undefined { if (x > 0) return; return "late"; }
console.log(early(1), early(0));
// Optional chaining.
p.next = new P("n");
console.log(p.next?.name, p.next?.next?.name, p.next?.next?.next?.name.length, q?.name);
console.log(p.next?.hello(count(1)), q?.hello(count(1)), calls);
console.log(q?.list()[0], p?.list()[1], p?.list().length, p.nick?.length);
p.next?.hush(); q?.hush();
let g: ((x: number) => number) | undefined;
console.log(g?.(count(1)), calls);
g = (x) => x + 1;
console.log(g?.(1), (p.next?.next?.name ?? "deep") + "!");
let arr: number[] | null = null;
console.log(arr?.[0], arr?.length);
if (p.next?.next?.name === undefined) console.log("nothing there");
// Assignments.
let w: number | undefined; w ??= 3; w ??= 4; let z = 0; z ||= 5; z &&= 6; p.age ??= 10;
console.log(w, z, p.age);
let bits = 5; bits |= 8; bits &= 12; bits ^= 1; bits <<= 28; console.log(bits); bits >>= 4; bits >>>= 1; console.log(bits);
bits = -1; bits >>>= 0; console.log(bits);
// Comparing unions with values.
function same(a: number | string | boolean | null | undefined, b: number | string | boolean | null | undefined): boolean { return a === b; }
console.log(same(1, 1), same(1, "1"), same("ab", "a" + "b"), same(NaN, NaN), same(-0, 0), same(null, undefined), same(true, true), same(true, 1), same(undefined, undefined));
function lit(x: number | string | undefined): string { if (x === "a") return x + "!"; if (x === 4) return `${x * 2}`; return x === undefined ? "none" : "other"; }
console.log(lit("a"), lit(4), lit("b"), lit(undefined));
let later: string;
if (calls > 0) later = "set"; else later = "unset";
console.log(later);
try { throw undefined; } catch (e) { console.log(e === undefined, typeof e); }
const us: (number | undefined)[] = [1, undefined, 3];
let sum = 0;
for (const x of us) sum += x ?? 10;
console.log(sum, us[1]);
