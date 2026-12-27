// A job queue with a typed registry, a cron parser, exponential backoff, dead letters, and a clock that a test moves.
import { EventEmitter } from "node:events";
interface Clock { now(): number; sleep(ms: number, signal?: AbortSignal): Promise<void> }
class TestClock implements Clock {
  #now: number; #waiting: { at: number; seq: number; go: () => void }[] = []; #seq = 0; constructor(start: string | number | Date) { this.#now = new Date(start).getTime(); }
  now() { return this.#now; }
  sleep(ms: number, signal?: AbortSignal) { return new Promise<void>((go, no) => { const w = { at: this.#now + ms, seq: this.#seq++, go }; this.#waiting.push(w); signal?.addEventListener("abort", () => { this.#waiting = this.#waiting.filter(x => x !== w); no(signal.reason); }, { once: true }); }); }
  async advance(ms: number) { const end = this.#now + ms; for (;;) { await new Promise<void>(r => setImmediate(r)); const next = this.#waiting.filter(w => w.at <= end).sort((a, b) => a.at - b.at || a.seq - b.seq)[0]; if (!next) break; this.#waiting.splice(this.#waiting.indexOf(next), 1); this.#now = next.at; next.go(); } this.#now = end; }
}
interface Jobs { mail: { to: string; body?: string }; resize: { file: string; sizes: number[] }; report: void }
type JobName = keyof Jobs; type Job = { [N in JobName]: { id: number; name: N; data: Jobs[N]; tries: number; runAt: number } }[JobName];
type Handler<N extends JobName> = (data: Jobs[N], job: { id: number; tries: number }) => Promise<unknown> | unknown;
class Queue extends EventEmitter {
  private handlers: { [N in JobName]?: Handler<N> } = {}; private pending: Job[] = []; readonly dead: Job[] = []; private ids = 0; private readonly clock: Clock; private readonly opts: Required<{ tries?: number; base?: number }>;
  constructor(clock: Clock, { tries = 3, base = 100 }: { tries?: number; base?: number } = {}) { super(); this.clock = clock; this.opts = { tries, base }; }
  handle<N extends JobName>(name: N, h: Handler<N>) { (this.handlers as Record<string, unknown>)[name] = h; return this; }
  add<N extends JobName>(name: N, ...[data, delay = 0]: Jobs[N] extends void ? [data?: undefined, delay?: number] : [data: Jobs[N], delay?: number]) { const job = { id: ++this.ids, name, data, tries: 0, runAt: this.clock.now() + delay } as unknown as Job; this.pending.push(job); return job.id; }
  async work(until: number): Promise<number> {
    let done = 0; while (this.clock.now() < until) {
      const at = this.pending.findIndex(j => j.runAt <= this.clock.now()); if (at < 0) { await this.clock.sleep(50); continue; }
      const [job] = this.pending.splice(at, 1) as [Job]; const h = this.handlers[job.name] as Handler<JobName> | undefined;
      try { if (!h) throw new Error(`no handler for ${job.name}`); job.tries++; const result = await h(job.data as never, { id: job.id, tries: job.tries }); done++; this.emit("done", job, result); }
      catch (e) { if (!h || job.tries >= this.opts.tries) { this.dead.push(job); this.emit("dead", job, e); } else { job.runAt = this.clock.now() + this.opts.base * 2 ** (job.tries - 1); this.pending.push(job); this.emit("retry", job, job.runAt); } }
    } return done;
  }
}
const cron = (spec: string) => { const names = ["minute", "hour", "day", "month", "weekday"] as const, ranges: Record<(typeof names)[number], [number, number]> = { minute: [0, 59], hour: [0, 23], day: [1, 31], month: [1, 12], weekday: [0, 6] }; const parts = spec.split(" "); const sets = names.map((n, i) => { const [lo, hi] = ranges[n]; const out = new Set<number>(); for (const p of parts[i]!.split(",")) { const [, a, b, step] = /^(\*|\d+)(?:-(\d+))?(?:\/(\d+))?$/.exec(p) ?? []; if (a === undefined) throw new Error(`${n}: ${p}`); const from = a === "*" ? lo : +a, to = b ? +b : a === "*" || step ? hi : from; for (let x = from; x <= to; x += step ? +step : 1) out.add(x); } return out; }); return (after: Date) => { const d = new Date(after); d.setUTCSeconds(0, 0); do d.setUTCMinutes(d.getUTCMinutes() + 1); while (![d.getUTCMinutes(), d.getUTCHours(), d.getUTCDate(), d.getUTCMonth() + 1, d.getUTCDay()].every((v, i) => sets[i]!.has(v))); return d; }; };
const clock = new TestClock("2026-01-05T09:58:30Z"), q = new Queue(clock, { tries: 3 }), log: string[] = []; const t0 = clock.now(), note = (s: string) => { log.push(`${clock.now() - t0}ms ${s}`); };
q.on("done", (j: Job, r: unknown) => note(`done ${j.name}#${j.id} ${JSON.stringify(r)}`)).on("retry", (j: Job, at: number) => note(`retry ${j.name}#${j.id} at ${at - t0}`)).on("dead", (j: Job, e: Error) => note(`dead ${j.name}#${j.id} ${e.message}`));
q.handle("mail", async ({ to, body = "(empty)" }, { tries }) => { await clock.sleep(10); if (to === "bad") throw new Error("bounced"); if (to === "slow" && tries < 2) throw new Error("later"); return `${to}:${body.length}`; }).handle("resize", ({ file, sizes }) => sizes.map(s => `${file}@${s}`));
q.add("mail", { to: "ann", body: "hello" }); q.add("mail", { to: "slow" }); q.add("mail", { to: "bad" }); q.add("resize", { file: "a.png", sizes: [1, 2] }, 120); q.add("report", undefined, 200);
const running = q.work(t0 + 1000); await clock.advance(2000); console.log(await running, q.dead.map(j => `${j.name}/${j.tries}`)); console.log(log.join("\n"));
for (const s of ["*/15 * * * *", "0 9-17 * * 1", "30 6 29 2 *"]) { const next = cron(s); let d = new Date(clock.now()); console.log(s.padEnd(14), [1, 2, 3].map(() => (d = next(d)).toISOString().slice(0, 16)).join(" ")); } try { cron("x * * * *"); } catch (e) { console.log((e as Error).message); }
const ac = new AbortController(); const s = clock.sleep(1e6, ac.signal).catch((e: Error) => e.name); ac.abort(); console.log(await s);
