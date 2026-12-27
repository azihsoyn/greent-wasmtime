// Functions of type `any` where another function type is wanted.
type Listener = (...args: any[]) => any;
const inc: any = (s: number): number => s + 1;
const g: Listener = inc;
console.log(g(1), g === inc);
const say: any = (s: number, t: string): void => { console.log(s, t); };
const h: (...a: any[]) => void = say;
h(1, "x");
const pair: any = (a: string, b?: string): string => a + (b ?? "-");
const first: (a: string, ...more: string[]) => string = pair;
console.log(first("a"), first("a", "b"), first("a", "b", "c"));
const many: any = (...xs: number[]): number => xs.length;
const count: (a: number, ...b: number[]) => number = many;
console.log(count(1), count(1, 2, 3), many(1, 2));
class Bus {
  all: Listener[] = [];
  on(f: Listener): this { this.all.push(f); return this; }
  off(f: Listener): boolean { const n = this.all.length; this.all = this.all.filter((x) => x !== f); return this.all.length < n; }
  emit(...args: any[]): void { for (const f of this.all) f(...args); }
}
const bus = new Bus();
let n = 0;
const add: any = (x: number): void => { n += x; };
bus.on(add).on(say);
bus.emit(2, "two");
console.log(bus.off(add), bus.off(add), n);
bus.emit(3, "three");
console.log(n);
function call(f: unknown): unknown { return typeof f === "function" ? (f as Listener)(4, 5) : null; }
console.log(call(inc), call((a: number, b: number) => a * b), call(7));
try { const bad: any = () => { throw new Error("bad"); }; (bad as Listener)(1); } catch (e) { console.log((e as Error).message); }
