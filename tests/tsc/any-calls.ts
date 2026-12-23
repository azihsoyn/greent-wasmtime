// Calls of functions that are `any`, and methods of objects and promises.
const f: any = (a: number, b: number) => a + b;
const g: any = (s: string) => s + "!";
const h: any = (...r: number[]) => r.length;
console.log(f(1, 2), g("hi"), h(1, 2, 3), f(1));
const o: any = { a: 1, hi: (n: number) => n * 2 };
console.log(o.hi(21));
o.b = "new"; o.a += 5; o["c d"] = [1];
console.log(JSON.stringify(o), Object.keys(o));
delete o.a;
console.log("a" in o, Object.entries(o).length, Object.values(o).length);
const c: any = { ...o, z: 1 };
console.log(c.b, c.z);
try { (5 as any)(); } catch (e) { console.log(e instanceof TypeError); }
try { let u: any = undefined; u.x = 1; } catch (e) { console.log((e as Error).message); }
function twice(k: any, x: any): any { return k(k(x)); }
console.log(twice((x: any) => x + 1, 5), twice((x: number) => x * 2, 5));
function apply(f: any, ...xs: any[]): any { return f(...xs); }
console.log(apply((a: any, b: any) => a * b, 3, 4));
function outer(n: number): number { return n + 1; }
const t: any = { f: outer, g: [outer, (x: any) => x + "!"] };
console.log(t.f(1), t.g[0](5), t.g[1]("a"), t.g.map((h: any) => h(2)));
const cb: any = (k: string, done: (r: string) => void) => done(k + k);
cb("z", (r: string) => console.log("got", r));
const p: any = Promise.resolve(5); p.then((v: any) => console.log("p", v));
async function run(): Promise<any> { const v: any = await p; return v + 1; }
run().then((v) => console.log(v));
const m: any = { count: 0, add(n: number) { this.count += n; return this.count; } };
console.log(m.add(2), m.add(3), m.count);
try { t.nope.deep; } catch (e) { console.log((e as Error).message); }
try { t.nope(); } catch (e) { console.log(e instanceof TypeError); }
