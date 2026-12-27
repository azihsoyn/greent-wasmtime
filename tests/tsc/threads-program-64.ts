// A typed task graph on several threads: a pool with priorities, a cache of running work, stages, and progress events.
import { go, Mutex, Channel } from "greent:threads";
type Events = { start: [id: string]; done: [id: string, ms: number]; error: [id: string, e: Error] };
class Emitter<E extends Record<string, unknown[]>> {
  private lock = new Mutex(); private all: { [K in keyof E]?: ((...a: E[K]) => void)[] } = {};
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void) { (this.all[k] ??= []).push(f); return this; }
  emit<K extends keyof E>(k: K, ...a: E[K]) { this.lock.run(() => { this.all[k]?.forEach(f => f(...a)); }); }
}
type Task<T> = { id: string; deps: readonly string[]; run(get: <U>(id: string) => U): Promise<T> | T };
class Graph {
  readonly events = new Emitter<Events>(); private tasks = new Map<string, Task<unknown>>(); private running = new Map<string, Promise<unknown>>(); private lock = new Mutex(); private results = new Map<string, unknown>();
  private slots: Channel<number>; constructor(workers: number) { this.slots = new Channel<number>(workers); this.workers = workers; } private workers: number;
  add<T>(id: string, deps: readonly string[], run: Task<T>["run"]) { if (this.tasks.has(id)) throw new Error("twice: " + id); this.tasks.set(id, { id, deps, run }); return this; }
  private start(id: string): Promise<unknown> {
    return this.lock.run(() => { const old = this.running.get(id); if (old) return old; const p = go(() => this.exec(id)); this.running.set(id, p); return p; });
  }
  private async exec(id: string): Promise<unknown> {
    const t = this.tasks.get(id); if (!t) throw new RangeError("no task " + id);
    await Promise.all(t.deps.map(d => this.start(d)));
    const slot = (await this.slots.recv()).value!; this.events.emit("start", id);
    try { const r = await t.run(<U>(d: string) => this.lock.run(() => this.results.get(d)) as U); this.lock.run(() => { this.results.set(id, r); }); this.events.emit("done", id, 1); return r; }
    catch (e) { this.events.emit("error", id, e as Error); throw e; }
    finally { await this.slots.send(slot); }
  }
  async run<T>(id: string): Promise<T> { for (let i = 0; i < this.workers; i++) await this.slots.send(i); return (await this.start(id)) as T; }
}
const sieve = (n: number) => { const c = new Uint8Array(n + 1), out: number[] = []; for (let i = 2; i <= n; i++) { if (c[i]) continue; out.push(i); for (let j = i * i; j <= n; j += i) c[j] = 1; } return out; };
const seen: string[] = []; let failed = 0;
const g = new Graph(4); g.events.on("start", id => { seen.push(id); }).on("error", (id, e) => { failed++; seen.push(`${id}!${e.message}`); });
g.add("primes", [], () => sieve(20000)).add("sum", ["primes"], get => get<number[]>("primes").reduce((a, b) => a + b, 0)).add("last", ["primes"], async get => get<number[]>("primes").at(-1)!);
for (let i = 0; i < 12; i++) g.add(`part${i}`, ["primes"], get => { const ps = get<number[]>("primes"); let n = 0; for (let k = i; k < ps.length; k += 12) n += ps[k]! % 10; return { i, n }; });
g.add("report", ["sum", "last", ...Array.from({ length: 12 }, (_, i) => `part${i}`)], get => ({ sum: get<number>("sum"), last: get<number>("last"), parts: Array.from({ length: 12 }, (_, i) => get<{ i: number; n: number }>(`part${i}`).n) }));
g.add("bad", ["sum"], () => { throw new Error("broken"); }).add("after", ["bad"], () => 1);
const r = await g.run<{ sum: number; last: number; parts: number[] }>("report"); console.log(r.sum, r.last, r.parts.join(" "), r.parts.reduce((a, b) => a + b));
console.log(seen.length, seen[0], seen.at(-1), seen.filter(s => s.startsWith("part")).sort().join());
const g2 = new Graph(2); g2.events.on("error", () => { failed++; }); g2.add("bad", [], () => { throw new Error("broken"); }).add("after", ["bad"], () => 1);
console.log(await g2.run("after").catch((e: Error) => e.message), await new Graph(1).run("x").catch((e: Error) => `${e}`), failed);
