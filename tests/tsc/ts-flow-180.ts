// A task scheduler with dependencies, priorities and events.
type Id = string & { readonly __brand: "id" };
const id = (s: string) => s as Id;
interface Task<R = unknown> { readonly id: Id; deps: Id[]; priority?: number; run(ctx: Context): Promise<R> | R }
interface Context { get<T>(id: Id): T; log(msg: string): void }
type Events = { start: [id: Id]; done: [id: Id, ms: number]; fail: [id: Id, error: Error] };
class Bus<E extends Record<string, unknown[]>> {
  #on = new Map<keyof E, Set<(...a: any[]) => void>>();
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): () => void {
    const s = this.#on.get(k) ?? new Set();
    s.add(f as (...a: any[]) => void);
    this.#on.set(k, s);
    return () => { s.delete(f as (...a: any[]) => void); };
  }
  emit<K extends keyof E>(k: K, ...a: E[K]) { for (const f of this.#on.get(k) ?? []) f(...a); }
}
class Scheduler {
  readonly bus = new Bus<Events>();
  private tasks = new Map<Id, Task>();
  private results = new Map<Id, unknown>();
  readonly lines: string[] = [];
  add<R>(t: Task<R>): this { if (this.tasks.has(t.id)) throw new Error(`twice: ${t.id}`); this.tasks.set(t.id, t); return this; }
  private order(): Task[] {
    const left = new Map([...this.tasks].map(([k, t]) => [k, t.deps.filter((d) => this.tasks.has(d)).length] as const));
    const out: Task[] = [];
    while (left.size) {
      const ready = [...left].filter(([, n]) => n === 0).map(([k]) => this.tasks.get(k)!);
      if (!ready.length) throw new Error("cycle: " + [...left.keys()].join(" -> "));
      ready.sort((a, b) => (b.priority ?? 0) - (a.priority ?? 0) || a.id.localeCompare(b.id));
      const next = ready[0];
      left.delete(next.id);
      out.push(next);
      for (const [k, n] of left) if (this.tasks.get(k)!.deps.includes(next.id)) left.set(k, n - 1);
    }
    return out;
  }
  async run(): Promise<Map<Id, unknown>> {
    const ctx: Context = { get: <T,>(id: Id) => this.results.get(id) as T, log: (m) => void this.lines.push(m) };
    for (const t of this.order()) {
      this.bus.emit("start", t.id);
      try { this.results.set(t.id, await t.run(ctx)); this.bus.emit("done", t.id, 1); }
      catch (e) { this.bus.emit("fail", t.id, e instanceof Error ? e : new Error(String(e))); }
    }
    return this.results;
  }
}
const s = new Scheduler();
const off = s.bus.on("start", (i) => console.log("start", i));
s.bus.on("done", (i, ms) => console.log("done", i, ms));
s.bus.on("fail", (i, e) => console.log("fail", i, e.message));
s.add({ id: id("sum"), deps: [id("a"), id("b")], run: (c) => c.get<number>(id("a")) + c.get<number>(id("b")) })
  .add({ id: id("a"), deps: [], run: async () => 2 })
  .add({ id: id("b"), deps: [], priority: 5, run: () => 3 })
  .add({ id: id("bad"), deps: [id("sum")], run(c) { c.log("will fail"); throw "oops"; } });
const r = await s.run();
off();
console.log(r, s.lines);
try { await new Scheduler().add({ id: id("x"), deps: [id("y")], run: () => 1 }).add({ id: id("y"), deps: [id("x")], run: () => 1 }).run(); } catch (e) { console.log((e as Error).message); }
try { s.add({ id: id("a"), deps: [], run: () => 0 }); } catch (e) { console.log(String(e)); }
