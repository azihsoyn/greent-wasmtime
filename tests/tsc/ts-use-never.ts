const nope = (x: never): never => { throw new Error("no " + x); };
function f(k: "a" | "b"): string { switch (k) { case "a": return "A"; case "b": return "B"; default: return nope(k); } }
console.log(f("a")); const g = (x: number): number => x > 0 ? x : nope(x as never); console.log(g(1)); try { g(-1); } catch (e) { console.log((e as Error).message); }
class A { fail(m: string): never { throw new Error(m); } get(n: number): number { if (n) return n; return this.fail("zero"); } } try { console.log(new A().get(2)); new A().get(0); } catch (e) { console.log((e as Error).message); }
