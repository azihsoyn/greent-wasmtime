// `go` of `greent:threads`. Node has no such module: `threads.out` is written by hand.
import { go } from "greent:threads";
function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
let total = 0;
const seen: number[] = [];
const all = await Promise.all([20, 21, 22, 23].map((n) => go(() => { const r = fib(n); return { n, r, text: "fib " + n }; })));
for (const x of all) { total += x.r; seen.push(x.n); }
console.log(all, total, seen);
try { await go(() => { if (total > 0) throw new Error("no"); return 1; }); } catch (e) { console.log((e as Error).message); }
console.log(await go(async () => { await new Promise<void>((r) => setTimeout(r, 5)); return "later"; }));
class Node2 { left: Node2 | null = null; right: Node2 | null = null; text: string; constructor(t: string) { this.text = t; } }
function tree(d: number, t: string): Node2 { const n = new Node2(t + d); if (d > 0) { n.left = tree(d - 1, t); n.right = tree(d - 1, t); } return n; }
function count(n: Node2 | null): number { return n === null ? 0 : 1 + n.text.length * 0 + count(n.left) + count(n.right); }
const kept = tree(12, "main");
let bad = 0;
for (let round = 0; round < 5; round++) {
  const all = await Promise.all(Array.from({ length: 40 }, (_, i) => go(() => { let s = 0; for (let k = 0; k < 20; k++) s += count(tree(10, "t" + i)); return s + count(kept); })));
  for (const x of all) if (x !== 20 * 2047 + 8191) bad++;
}
console.log("trees", bad);
let sum = 0;
const many: Promise<number>[] = [];
for (let i = 0; i < 5000; i++) many.push(go(() => i * 2));
for (const p of many) sum += await p;
console.log("many", sum);
async function nest(d: number): Promise<number> { if (d === 0) return 1; const [a, b] = await Promise.all([go(() => nest(d - 1)), go(() => nest(d - 1))]); return a + b; }
console.log("nested", await nest(8));
const words = ["pear", "fig", "apple"];
const maps = await Promise.all([1, 2, 3, 4].map((k) => go(() => { const m = new Map<string, number>(); for (let i = 0; i < 2000; i++) { const w = words[i % 3] + (i % 7); m.set(w, (m.get(w) ?? 0) + k); } return [...m.keys()].sort().join() + "|" + JSON.stringify({ k, d: [k / 3] }); })));
console.log("maps", new Set(maps.map((m) => m.split("|")[0])).size, maps.map((m) => m.split("|")[1]));
