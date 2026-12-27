// Lists of instances that are kept as lists of those of `any`.
interface Job<V> { readonly name: string; readonly deps: readonly Job<any>[]; run(inputs: any[]): V }
const job = <V,>(name: string, deps: readonly Job<any>[], run: (inputs: any[]) => V): Job<V> => ({ name, deps, run });
const one = job("one", [], () => 1), two = job("two", [one], (n) => "x" + n[0]);
const parts = [1, 2, 3].map((i) => job("part" + i, [], () => i)), sum = job("sum", parts, (n) => n.reduce((a: number, b: number) => a + b, 0));
const go = (t: Job<any>): any => t.run(t.deps.map(go));
console.log(go(two), go(sum), sum.deps.map((d) => d.name));
class Cell<V> { readonly name: string; readonly run: () => V; constructor(name: string, run: () => V) { this.name = name; this.run = run; } }
const cells = [1, 2].map((i) => new Cell("c" + i, () => i)); const all = (cs: readonly Cell<any>[]) => cs.map((c) => c.run()); console.log(all(cells), all([new Cell("s", () => "x")]));
const kept: { xs: readonly unknown[] }[] = []; const keep = (xs: readonly unknown[]) => { kept.push({ xs }); return xs.length; }; const numbers = [1, 2]; keep(numbers); console.log(kept[0].xs, keep([true]));
const held = <V,>(d: readonly Job<any>[], v: V) => ({ d, v }); console.log(held(parts, 1).d.map((t) => t.run([])), held(parts, "v").v);
interface Named<V> { readonly name: string; run(): V } const byName = new Map<string, Named<any>>(); const add = <V,>(t: Named<V>): Named<V> => { byName.set(t.name, t); return t; };
const n = add({ name: "n", run: () => 4 }); add({ name: "s", run: () => "q" }); console.log(byName.get("n") === n, byName.get("s")!.run(), n.run() + 1);
