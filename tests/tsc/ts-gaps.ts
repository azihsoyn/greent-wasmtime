// Names of the language after `typeof`, raw strings of templates, and
// defaults of parameters that are taken apart.
declare const window: any;
console.log(typeof Uint8Array, typeof Map, typeof Promise, typeof JSON, typeof globalThis);
if (typeof Uint8Array !== "undefined") console.log(new Uint8Array(3).length);
if (typeof window !== "undefined") {
  window.alert("browser");
} else {
  console.log("no window");
}
const place = typeof window === "undefined" ? "server" : window.location.href;
console.log(place);
const has = typeof document !== "undefined" && document.title === "x";
console.log(has);
function kind(Map: number): string {
  return typeof Map;
}
console.log(kind(1));
class Own {}
console.log(typeof Own, typeof Own === "function", new Own());

function show(s: TemplateStringsArray, ...v: unknown[]): string {
  return s.raw.join("|") + " " + s.join("|") + " " + v.join(",");
}
console.log(show`a${1}\n${"b"}`);
function list<T>(s: TemplateStringsArray, ...v: T[]): T[] {
  return v;
}
console.log(list<number>`${1} and ${2}`);
const seen = new Map<TemplateStringsArray, number>();
function once(s: TemplateStringsArray): number {
  const n = (seen.get(s) ?? 0) + 1;
  seen.set(s, n);
  return n;
}
for (let i = 0; i < 3; i++) console.log(once`x`, once`x`);
const dedent = (s: TemplateStringsArray, ...v: (string | number)[]) => String.raw({ raw: s.raw }, ...v).trim();
console.log(dedent`  a ${1} \t b `);
const same = (s: TemplateStringsArray, ...v: unknown[]) => String.raw(s, ...v);
console.log(same`\u0041${1}\n${2}`, String.raw({ raw: ["x", "y", "z"] }, 0, 1, 2));

function area({ w = 1, h = 2 }: { w?: number; h?: number } = {}): number {
  return w * h;
}
console.log(area(), area({ w: 3 }), area({ w: 3, h: 3 }));
function deep({ a = 1, b: { c = 2, d } = {} }: { a?: number; b?: { c?: number; d?: string } } = {}): string {
  return `${a} ${c} ${d}`;
}
console.log(deep(), deep({ a: 5 }), deep({ b: { c: 7, d: "x" } }));
function first([x = 1, y = 2]: number[] = []): number {
  return x + y;
}
console.log(first(), first([5]), first([5, 6]));
interface Options {
  name?: string;
  tags?: string[];
}
class Item {
  text: string;
  constructor({ name = "none", tags = [] }: Options = {}) {
    this.text = name + tags.join("");
  }
}
console.log(new Item().text, new Item({ tags: ["a", "b"] }).text);
const make = ({ name = "x" }: Options = {}): string => name;
console.log(make(), make({ name: "y" }));
const { name = "?", tags: [head = "-"] = [] }: Options = { name: "n" };
console.log(name, head);
