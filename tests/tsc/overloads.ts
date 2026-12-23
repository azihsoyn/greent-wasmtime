// Overloads: the call's arguments choose the result type.
export function f(a: string): string;
export function f(a: number, b: number): number;
export function f(a: string | number, b?: number): string | number { return typeof a === "string" ? a + "!" : a + (b ?? 0); }
console.log(f("x").length, f(1, 2) + 1);
class Point { constructor(public_: number) { this.x = public_; } x: number; }
function make(kind: "point"): Point;
function make(kind: "list", n: number): number[];
function make(kind: string, n?: number): Point | number[] { if (kind === "point") return new Point(7); return [n ?? 0, 1]; }
console.log(make("point").x, make("list", 4).length, make("list", 4)[0]);
class Emitter {
  private fs: ((x: string) => void)[] = [];
  on(name: "data", f: (x: string) => void): this;
  on(name: "end", f: () => void): this;
  on(name: string, f: (x: string) => void): this { this.fs.push((x) => { if (x.startsWith(name)) f(x); }); return this; }
  get(i: number): number;
  get(i: string): string;
  get(i: number | string): number | string { return typeof i === "number" ? i + this.fs.length : i + "?"; }
  emit(x: string): void { for (const f of this.fs) f(x); }
}
const e = new Emitter(); e.on("data", (x) => console.log("data", x.length)).on("end", () => console.log("end")); e.emit("data1"); e.emit("end");
console.log(e.get(1) * 2, e.get("a").toUpperCase());
function log(x: string): void; function log(x: number): void; function log(x: string | number): void { console.log("log", x); } log("a"); log(3);
function opt(x: number, more?: string): string; function opt(x: string): number; function opt(x: number | string, more?: string): string | number { return typeof x === "number" ? x + (more ?? "-") : x.length; }
console.log(opt(1).length, opt(1, "ab"), opt("abc") + 1);
function first(...xs: number[]): number; function first(...xs: string[]): string; function first(...xs: (number | string)[]): number | string { return xs[0]; }
console.log(first(3, 4) + 1, first("a", "b") + "z");
class Named extends Emitter { name: string = "n"; } console.log(new Named().on("data", (x) => {}).name);
