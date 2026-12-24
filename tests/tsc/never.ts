// Calls that never return, as a part of an expression.
function fail(m: string): never { throw new Error(m); }
const at = new Map<string, number>([["a", 1]]);
function get(k: string): number { return at.get(k) ?? fail("no " + k); }
function size(x: string | null): number { const s = x !== null ? x : fail("null"); return s.length; }
function first(xs: number[]): number { return xs.length === 0 ? fail("empty") : xs[0]; }
function name(o: { n?: string }): string { return o.n || fail("no name"); }
function pick(n: number): string { return n < 0 ? fail("low") : n > 9 ? fail("high") : "digit " + n; }
function check(x: number | string): number { typeof x === "number" || fail("not a number"); return typeof x === "number" ? x : 0; }
class Reader {
  private s: string; private i = 0;
  constructor(s: string) { this.s = s; }
  private error(m: string): never { throw new SyntaxError(m + " at " + this.i); }
  next(): string { return this.i < this.s.length ? this.s[this.i++] : this.error("end"); }
}
function attempt(f: () => unknown): void { try { console.log(f()); } catch (e) { console.log((e as Error).name, (e as Error).message); } }
const r = new Reader("x");
const all: (() => unknown)[] = [() => get("a"), () => get("b"), () => size("four"), () => size(null), () => first([7]), () => first([]), () => name({ n: "N" }), () => name({}), () => name({ n: "" }), () => pick(3), () => pick(-1), () => pick(10), () => check(4), () => check("4"), () => r.next(), () => r.next()];
for (const f of all) attempt(f);
