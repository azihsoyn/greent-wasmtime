// An event bus, a scheduler with fake time, retries with backoff, and a rate limiter.
type Events = { tick: [now: number]; job: [id: string, ok: boolean, tries: number]; idle: [] };
class Bus<E extends Record<string, unknown[]>> {
  private on_: { [K in keyof E]?: Set<(...a: E[K]) => void> } = {};
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): () => void { (this.on_[k] ??= new Set()).add(f); return () => { this.on_[k]?.delete(f); }; }
  once<K extends keyof E>(k: K): Promise<E[K]> { return new Promise(r => { const off = this.on(k, (...a) => { off(); r(a); }); }); }
  emit<K extends keyof E>(k: K, ...a: E[K]) { const fs = this.on_[k]; fs?.forEach(f => f(...a)); return fs?.size ?? 0; }
}
class Clock {
  now = 0; private queue: { at: number; seq: number; run: () => void }[] = []; private seq = 0;
  after(ms: number, run: () => void) { const e = { at: this.now + ms, seq: this.seq++, run }; this.queue.push(e); this.queue.sort((a, b) => a.at - b.at || a.seq - b.seq); return { cancel: () => { const i = this.queue.indexOf(e); if (i >= 0) this.queue.splice(i, 1); return i >= 0; } }; }
  sleep = (ms: number) => new Promise<void>(r => this.after(ms, r));
  async run(until = Infinity) { while (this.queue.length && this.queue[0]!.at <= until) { const { at, run } = this.queue.shift()!; this.now = at; run(); for (let i = 0; i < 20; i++) await null; } }
}
interface RetryOptions { tries?: number; base?: number; factor?: number; when?(e: unknown): boolean }
async function retry<T>(clock: Clock, f: (n: number) => Promise<T>, { tries = 3, base = 100, factor = 2, when = () => true }: RetryOptions = {}): Promise<T> {
  for (let n = 1; ; n++) { try { return await f(n); } catch (e) { if (n >= tries || !when(e)) throw e; await clock.sleep(base * factor ** (n - 1)); } }
}
class Limiter {
  private free: number; private waiting: (() => void)[] = []; max = 0; private used = 0;
  constructor(n: number) { this.free = n; }
  async with<T>(f: () => Promise<T>): Promise<T> { if (this.free > 0) this.free--; else await new Promise<void>(r => this.waiting.push(r)); this.max = Math.max(this.max, ++this.used); try { return await f(); } finally { this.used--; const w = this.waiting.shift(); if (w) w(); else this.free++; } }
}
const clock = new Clock(), bus = new Bus<Events>(), limit = new Limiter(2), log: string[] = [];
bus.on("job", (id, ok, tries) => log.push(`${clock.now} ${id} ${ok ? "ok" : "failed"} after ${tries}`));
const first = bus.once("job"); class Fatal extends Error { override name = "Fatal"; }
const work = async (id: string, fails: number, ms: number) => { let tries = 0; try { const r = await limit.with(() => retry(clock, async n => { tries = n; await clock.sleep(ms); if (id === "d") throw new Fatal("no " + id); if (n <= fails) throw new Error(`${id}#${n}`); return id.toUpperCase(); }, { tries: 4, when: e => !(e instanceof Fatal) })); bus.emit("job", id, true, tries); return r; } catch (e) { bus.emit("job", id, false, tries); throw e; } };
const all = Promise.allSettled([work("a", 0, 50), work("b", 2, 10), work("c", 9, 5), work("d", 0, 1), work("e", 1, 30)]);
const t = clock.after(5, () => log.push("never")); console.log(t.cancel(), t.cancel()); await clock.run();
console.log(log.join("\n")); console.log((await all).map(r => (r.status === "fulfilled" ? r.value : r.reason instanceof Error ? `${r.reason.name}:${r.reason.message}` : "?")).join(" "), limit.max, await first, bus.emit("idle"));
