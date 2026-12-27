// A build graph run on several threads: hashes, a cache, typed events, and errors that stop what depends on them.
import { go, Channel, Mutex } from "greent:threads";
interface Target<T = unknown> { readonly name: string; readonly deps: readonly Target<any>[]; run(inputs: readonly any[]): T | Promise<T> }
const target = <T,>(name: string, deps: readonly Target<any>[], run: (...inputs: any[]) => T | Promise<T>): Target<T> => ({ name, deps, run: (inputs) => run(...inputs) });
type Event = { type: "start"; name: string } | { type: "done"; name: string; value: unknown; cached: boolean } | { type: "failed"; name: string; error: Error } | { type: "skipped"; name: string; because: string };
class SkippedError extends Error { readonly because: string; constructor(because: string) { super(`skipped because of ${because}`); this.because = because; } }
const fnv = (s: string) => { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193); } return (h >>> 0).toString(16).padStart(8, "0"); };
class Builder {
  private readonly lock = new Mutex(); private readonly running = new Map<string, Promise<unknown>>(); private readonly cache: Map<string, unknown>; private readonly events: Channel<Event>;
  constructor(events: Channel<Event>, cache: Map<string, unknown>) { this.events = events; this.cache = cache; }
  build<T>(t: Target<T>): Promise<T> { return this.lock.run(() => { let p = this.running.get(t.name) as Promise<T> | undefined; if (!p) { p = go(() => this.make(t)); this.running.set(t.name, p); } return p; }); }
  private async make<T>(t: Target<T>): Promise<T> {
    const inputs = await Promise.allSettled(t.deps.map((d) => this.build(d))); const at = inputs.findIndex((r) => r.status === "rejected");
    if (at >= 0) { const r = inputs[at] as PromiseRejectedResult; const because = r.reason instanceof SkippedError ? r.reason.because : t.deps[at].name; await this.events.send({ type: "skipped", name: t.name, because }); throw new SkippedError(because); }
    const values = inputs.map((r) => (r as PromiseFulfilledResult<unknown>).value); const key = fnv(t.name + JSON.stringify(values)); await this.events.send({ type: "start", name: t.name });
    const hit = this.lock.run(() => (this.cache.has(key) ? { value: this.cache.get(key) as T } : null)); if (hit) { await this.events.send({ type: "done", name: t.name, value: hit.value, cached: true }); return hit.value; }
    try { const value = await t.run(values); this.lock.run(() => this.cache.set(key, value)); await this.events.send({ type: "done", name: t.name, value, cached: false }); return value; } catch (e) { await this.events.send({ type: "failed", name: t.name, error: e as Error }); throw e; }
  }
}
const src = target("src", [], () => Array.from({ length: 400 }, (_, i) => `let v${i} = ${i * 7919 % 101} + ${i};`));
const tokens = target("tokens", [src], (lines: string[]) => lines.map((l) => l.match(/\w+|[^\s\w]/g)!.length));
const parts = Array.from({ length: 6 }, (_, k) => target(`part${k}`, [src], (lines: string[]) => { let sum = 0; for (let r = 0; r < 20; r++) for (let i = k; i < lines.length; i += 6) { const [, a, b] = /= (\d+) \+ (\d+)/.exec(lines[i])!; sum = (sum * 31 + Number(a) * Number(b)) % 1000003; } return sum; }));
const link = target("link", parts, (...ns: number[]) => ns.reduce((a, b) => a ^ b, 0)); const lint = target("lint", [src], (lines: string[]) => { const long = lines.findIndex((l) => l.length > 18); if (long >= 0) throw new RangeError(`line ${long + 1} is too long`); return "ok"; });
const docs = target("docs", [lint, tokens], (a: string, n: number[]) => a + n.length); const site = target("site", [docs, link], (d: string, l: number) => `${d}${l}`); const size = target("size", [tokens, link], async (t: number[], l: number) => ({ tokens: t.reduce((a, b) => a + b, 0), hash: fnv(String(l)) }));
const cache = new Map<string, unknown>();
for (const round of [1, 2]) {
  const events = new Channel<Event>(4), seen: Event[] = []; const reader = go(async () => { for await (const e of events) seen.push(e); }); const b = new Builder(events, cache); const [s, z] = await Promise.allSettled([b.build(site), b.build(size)]); events.close(); await reader;
  const by = Map.groupBy(seen, (e) => e.type); const names = (t: Event["type"]) => (by.get(t) ?? []).map((e) => e.name).sort().join(); console.log(round, names("done"), "|", names("failed"), "|", names("skipped"));
  console.log(seen.filter((e) => e.type === "done" && e.cached).length, s.status, s.status === "rejected" ? (s.reason as Error).message : s.value, z.status === "fulfilled" ? z.value : "-");
  for (const e of seen) if (e.type === "failed") console.log(`${e.error.name}: ${e.error.message}`); const order = new Map(seen.map((e, i) => [`${e.type} ${e.name}`, i])); console.log(order.get("done src")! < order.get("start link")!, parts.every((p) => order.get(`done ${p.name}`)! < order.get("start link")!));
}
