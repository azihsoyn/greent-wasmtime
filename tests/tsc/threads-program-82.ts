import { Channel, Mutex, go } from "greent:threads";

// A typed event bus, a bounded cache and a scheduler with priorities.
type Events = { start: [id: number]; done: [id: number, ms: number]; fail: [id: number, why: Error] };
class Bus<E extends { [K in keyof E]: unknown[] }> {
  private readonly on_: { [K in keyof E]?: Set<(...a: E[K]) => void> } = {};
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): () => void {
    const all = (this.on_[k] ??= new Set());
    all.add(f);
    return () => void all.delete(f);
  }
  emit<K extends keyof E>(k: K, ...a: E[K]): number {
    const all = this.on_[k];
    all?.forEach((f) => f(...a));
    return all?.size ?? 0;
  }
}

type Task<T> = { id: number; prio: number; run: () => T | Promise<T>; after?: readonly number[] };
class Scheduler<T> {
  readonly bus = new Bus<Events>();
  #lock = new Mutex();
  #out = new Map<number, PromiseSettledResult<T>>();
  constructor(limit: number) { this.limit = limit; }
  private readonly limit: number;
  async all(tasks: Task<T>[]): Promise<Map<number, PromiseSettledResult<T>>> {
    const left = new Map(tasks.map((t) => [t.id, new Set(t.after ?? [])] as const));
    const byId = new Map(tasks.map((t) => [t.id, t]));
    while (left.size > 0) {
      const ready = [...left].filter(([, need]) => need.size === 0).map(([id]) => byId.get(id)!).sort((a, b) => b.prio - a.prio || a.id - b.id);
      if (ready.length === 0) throw new Error(`cycle: ${[...left.keys()].sort((a, b) => a - b)}`);
      for (let i = 0; i < ready.length; i += this.limit) {
        const batch = ready.slice(i, i + this.limit);
        const results = await Promise.allSettled(batch.map((t) => go(async () => t.run())));
        for (const [j, r] of results.entries()) {
          const { id } = batch[j]!;
          await this.#lock.run(async () => { this.#out.set(id, r); });
          if (r.status === "fulfilled") this.bus.emit("done", id, 0);
          else this.bus.emit("fail", id, r.reason instanceof Error ? r.reason : new Error(String(r.reason)));
        }
      }
      for (const t of ready) {
        left.delete(t.id);
        for (const need of left.values()) need.delete(t.id);
      }
    }
    return this.#out;
  }
}

const fib = (n: number): number => (n < 2 ? n : fib(n - 1) + fib(n - 2));
const s = new Scheduler<number>(3);
const log: string[] = [];
s.bus.on("done", (id) => log.push(`+${id}`));
const off = s.bus.on("fail", (id, why) => log.push(`-${id}:${why.message}`));
const tasks: Task<number>[] = Array.from({ length: 8 }, (_, i) => ({ id: i, prio: i % 3, run: () => fib(15 + i), after: i > 4 ? [i - 4, i - 5] : undefined }));
tasks[3] = { id: 3, prio: 9, run: async () => { throw new RangeError("three"); } };
const out = await s.all(tasks);
console.log(log.join(" "));
console.log([...out].sort(([a], [b]) => a - b).map(([id, r]) => `${id}=${r.status === "fulfilled" ? r.value : r.reason}`).join(", "));
off();
await new Scheduler<number>(2).all([{ id: 1, prio: 0, run: () => 1, after: [2] }, { id: 2, prio: 0, run: () => 2, after: [1] }]).catch((e: Error) => console.log(e.message));

class SharedCache<K, V> {
  private map = new Map<K, V>();
  private lock = new Mutex();
  hits = 0;
  constructor(max: number, make: (k: K) => V) { this.max = max; this.make = make; }
  private max: number;
  private make: (k: K) => V;
  get(k: K): Promise<V> {
    return this.lock.run(async () => {
      let v = this.map.get(k);
      if (v !== undefined) { this.hits++; this.map.delete(k); } else v = this.make(k);
      this.map.set(k, v);
      if (this.map.size > this.max) this.map.delete(this.map.keys().next().value!);
      return v;
    });
  }
  get size() { return this.map.size; }
}
const cache = new SharedCache<string, { text: string; n: number }>(4, (k) => ({ text: k.repeat(2), n: k.length }));
const got = await Promise.all(Array.from({ length: 6 }, (_, t) => go(async () => { let n = 0; for (let i = 0; i < 50; i++) n += (await cache.get("k" + ((i * (t + 1)) % 4))).n; return n; })));
console.log(got.reduce((a, b) => a + b, 0), cache.size, cache.hits);

const ping = new Channel<{ n: number; reply: Channel<number> }>(1);
const server = go(async () => { let served = 0; for (;;) { const { value, done } = await ping.recv(); if (done || !value) return served; await value.reply.send(value.n ** 2); served++; } });
const ask = async (n: number) => { const reply = new Channel<number>(1); await ping.send({ n, reply }); return (await reply.recv()).value!; };
console.log(await Promise.all([1, 2, 3, 4].map((n) => go(() => ask(n)))));
ping.close();
console.log(await server);
