// Work on several cores: a pool with typed tasks, progress and cancellation.
import { go, Channel, Mutex } from "greent:threads";
type Task = { kind: "primes"; from: number; to: number } | { kind: "words"; text: string } | { kind: "matrix"; n: number; seed: number };
type Result<K extends Task["kind"]> = K extends "primes" ? { count: number; last: number } : K extends "words" ? Map<string, number> : number;
type Done = { [K in Task["kind"]]: { id: number; kind: K; result: Result<K> } }[Task["kind"]];
const isPrime = (n: number) => { if (n < 2) return false; for (let d = 2; d * d <= n; d++) if (n % d === 0) return false; return true; };
function run(id: number, t: Task): Done {
  switch (t.kind) {
    case "primes": { let count = 0, last = 0; for (let n = t.from; n < t.to; n++) if (isPrime(n)) { count++; last = n; } return { id, kind: "primes", result: { count, last } }; }
    case "words": { const m = new Map<string, number>(); for (const w of t.text.toLowerCase().match(/[a-z]+/g) ?? []) m.set(w, (m.get(w) ?? 0) + 1); return { id, kind: "words", result: m }; }
    case "matrix": { const a = Array.from({ length: t.n }, (_, i) => Array.from({ length: t.n }, (_, j) => ((i * 31 + j * 17 + t.seed) % 10) - 4)); let s = 0; for (let i = 0; i < t.n; i++) for (let j = 0; j < t.n; j++) { let x = 0; for (let k = 0; k < t.n; k++) x += a[i][k] * a[k][j]; s += x * ((i + j) % 2 ? -1 : 1); } return { id, kind: "matrix", result: s }; }
  }
}
class Pool {
  private readonly tasks = new Channel<[number, Task]>(16); private readonly done = new Channel<Done>(16);
  private readonly stats = new Mutex(); private readonly counts: Record<Task["kind"], number> = { primes: 0, words: 0, matrix: 0 }; private readonly workers: Promise<void>[] = [];
  constructor(size: number) { for (let i = 0; i < size; i++) this.workers.push(go(async () => { for await (const next of this.tasks) { const r = run(...next); this.stats.run(() => { this.counts[r.kind]++; }); await this.done.send(r); } })); }
  async all(tasks: readonly Task[]): Promise<Done[]> { const feed = go(async () => { for (const [i, t] of tasks.entries()) await this.tasks.send([i, t]); }); const out: Done[] = new Array(tasks.length); for (let n = 0; n < tasks.length; n++) { const d = await this.done.recv(); if (!d.done) out[d.value.id] = d.value; } await feed; return out; }
  async close() { this.tasks.close(); await Promise.all(this.workers); return this.stats.run(() => ({ ...this.counts })); }
}
const text = "The quick brown fox jumps over the lazy dog; the dog sleeps. A fox! ";
const tasks: Task[] = []; for (let i = 0; i < 12; i++) tasks.push({ kind: "primes", from: i * 5000, to: (i + 1) * 5000 }, { kind: "words", text: text.repeat(i + 1) }, { kind: "matrix", n: 20 + i, seed: i });
const pool = new Pool(4); const results = await pool.all(tasks);
let primes = 0; const words = new Map<string, number>(); let trace = 0;
for (const r of results) { if (r.kind === "primes") primes += r.result.count; else if (r.kind === "words") for (const [w, n] of r.result) words.set(w, (words.get(w) ?? 0) + n); else trace += r.result; }
console.log(primes, results.map((r) => r.id).join(), trace); console.log([...words].sort(([a, x], [b, y]) => y - x || a.localeCompare(b)).slice(0, 4)); console.log(await pool.close());
