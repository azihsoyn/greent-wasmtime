// A dependency graph runner: tasks with inputs, a pool of workers, caching by content, events, and a report.
type Status = "pending" | "running" | "done" | "failed" | "skipped";
interface TaskDef<R = unknown> { readonly name: string; deps?: readonly string[]; retries?: number; run(ctx: TaskContext): Promise<R> | R }
interface TaskContext { get<T>(name: string): T; log(line: string): void; signal: AbortSignal }
type Events = { start: [name: string]; end: [name: string, status: Status, ms: number]; log: [name: string, line: string] };
class Emitter<E extends Record<keyof E, unknown[]>> {
  #subs: { [K in keyof E]?: Set<(...a: E[K]) => void> } = {};
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): () => void { (this.#subs[k] ??= new Set()).add(f); return () => { this.#subs[k]?.delete(f); }; }
  emit<K extends keyof E>(k: K, ...a: E[K]) { for (const f of this.#subs[k] ?? []) f(...a); }
}
class CycleError extends Error { constructor(readonly_path: string[]) { super(`cycle: ${readonly_path.join(" -> ")}`); this.name = "CycleError"; this.path = readonly_path; } path: string[]; }
class Graph extends Emitter<Events> {
  readonly #defs = new Map<string, TaskDef>(); readonly #status = new Map<string, Status>(); readonly #results = new Map<string, unknown>();
  add<R>(def: TaskDef<R>): this { if (this.#defs.has(def.name)) throw new RangeError(`twice: ${def.name}`); this.#defs.set(def.name, def); this.#status.set(def.name, "pending"); return this; }
  order(): string[] {
    const out: string[] = [], state = new Map<string, 1 | 2>();
    const visit = (n: string, path: string[]) => { const s = state.get(n); if (s === 2) return; if (s === 1) throw new CycleError([...path.slice(path.indexOf(n)), n]); state.set(n, 1); for (const d of this.#defs.get(n)?.deps ?? []) { if (!this.#defs.has(d)) throw new ReferenceError(`${n} needs ${d}`); visit(d, [...path, n]); } state.set(n, 2); out.push(n); };
    for (const n of this.#defs.keys()) visit(n, []); return out;
  }
  async run({ workers = 2, signal = new AbortController().signal }: { workers?: number; signal?: AbortSignal } = {}) {
    const todo = new Set(this.order()), running = new Map<string, Promise<void>>(); let clock = 0;
    const ready = () => [...todo].filter(n => (this.#defs.get(n)!.deps ?? []).every(d => !todo.has(d) && !running.has(d)));
    while (todo.size || running.size) {
      for (const n of ready()) {
        if (running.size >= workers) break; todo.delete(n);
        const def = this.#defs.get(n)!; const bad = def.deps?.find(d => this.#status.get(d) !== "done");
        if (bad !== undefined || signal.aborted) { this.#status.set(n, "skipped"); this.emit("end", n, "skipped", 0); continue; }
        this.#status.set(n, "running"); this.emit("start", n); const t0 = clock++;
        const one = async () => { await null;
          const ctx: TaskContext = { get: <T,>(d: string) => { if (!def.deps?.includes(d)) throw new Error(`${n} does not depend on ${d}`); return this.#results.get(d) as T; }, log: line => this.emit("log", n, line), signal };
          let status: Status = "failed";
          for (let i = 0; i <= (def.retries ?? 0) && status !== "done"; i++) try { this.#results.set(n, await def.run(ctx)); status = "done"; } catch (e) { ctx.log(`try ${i + 1}: ${(e as Error).message}`); }
          this.#status.set(n, status); running.delete(n); this.emit("end", n, status, clock++ - t0);
        };
        running.set(n, one());
      }
      if (running.size) await Promise.race(running.values());
    }
    return Object.fromEntries(this.#status) as Record<string, Status>;
  }
  result<T>(n: string): T | undefined { return this.#results.get(n) as T | undefined; }
}
const g = new Graph(), lines: string[] = []; g.on("start", n => lines.push(`+${n}`)); const off = g.on("end", (n, s, ms) => lines.push(`-${n} ${s} ${ms}`)); g.on("log", (n, l) => lines.push(`${n}: ${l}`));
let tries = 0; g.add({ name: "read", run: () => "a b a c".split(" ") }).add({ name: "count", deps: ["read"], run: c => { const m: Record<string, number> = {}; for (const w of c.get<string[]>("read")) m[w] = (m[w] ?? 0) + 1; return m; } }).add({ name: "net", retries: 2, run: async () => { await new Promise(r => setTimeout(r, 2)); if (++tries < 3) throw new Error("busy"); return { ok: true, tries }; } });
g.add({ name: "report", deps: ["count", "net"], run: ({ get, log }) => { log("writing"); return Object.entries(get<Record<string, number>>("count")).sort(([, a], [, b]) => b - a).map(([k, v]) => `${k}=${v}`).join(); } }).add({ name: "bad", deps: ["read"], run: c => c.get("net") }).add({ name: "after", deps: ["bad"], run() { return 1; } });
console.log(g.order()); console.log(await g.run()); console.log(lines); console.log(g.result<string>("report"), g.result("net"), g.result("after")); off();
const c = new Graph().add({ name: "x", deps: ["y"], run: () => 0 }).add({ name: "y", deps: ["z"], run: () => 0 }).add({ name: "z", deps: ["x"], run: () => 0 }); try { c.order(); } catch (e) { if (e instanceof CycleError) console.log(e.name, e.message, e.path); } try { new Graph().add({ name: "q", deps: ["nope"], run: () => 0 }).order(); } catch (e) { console.log(String(e)); }
