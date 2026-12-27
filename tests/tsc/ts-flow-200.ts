// Dates in intervals, a priority queue and a scheduler of jobs with retries.
class Heap<T> {
  private items: T[] = [];
  private readonly less: (a: T, b: T) => boolean;
  constructor(less: (a: T, b: T) => boolean, items: Iterable<T> = []) { this.less = less; for (const i of items) this.push(i); }
  get size() { return this.items.length; }
  push(...xs: T[]): number { for (const x of xs) { this.items.push(x); this.#up(this.items.length - 1); } return this.size; }
  pop(): T | undefined {
    const [top] = this.items, end = this.items.pop();
    if (this.items.length && end !== undefined) { this.items[0] = end; this.#down(0); }
    return top;
  }
  #up(i: number) { while (i > 0) { const p = (i - 1) >> 1; if (!this.less(this.items[i], this.items[p])) break; [this.items[i], this.items[p]] = [this.items[p], this.items[i]]; i = p; } }
  #down(i: number) { for (;;) { let m = i; for (const c of [2 * i + 1, 2 * i + 2]) if (c < this.items.length && this.less(this.items[c], this.items[m])) m = c; if (m === i) return; [this.items[i], this.items[m]] = [this.items[m], this.items[i]]; i = m; } }
  *drain(): Generator<T, number> { let n = 0; for (let x = this.pop(); x !== undefined; x = this.pop()) { yield x; n++; } return n; }
}
type Outcome = { ok: true; value: unknown } | { ok: false; error: Error; retry: boolean };
interface Job { id: string; at: number; tries?: number; priority: 1 | 2 | 3; run(clock: Clock): Outcome }
class Clock { now = 0; advance(to: number) { if (to < this.now) throw new RangeError(`cannot go back to ${to}`); this.now = to; return this; } format() { return new Date(Date.UTC(2024, 0, 1) + this.now * 1000).toISOString().slice(11, 19); } }
const succeed = (value: unknown = null): Outcome => ({ ok: true, value });
const fail = (message: string, retry = true): Outcome => ({ ok: false, error: new Error(message, { cause: { retry } }), retry });
class Scheduler {
  static readonly LIMIT = 3;
  readonly clock = new Clock();
  #queue = new Heap<Job>((a, b) => a.at - b.at < 0 || (a.at === b.at && a.priority < b.priority));
  #stats: Record<"done" | "failed" | "retried", number> = { done: 0, failed: 0, retried: 0 };
  readonly history: [time: string, id: string, note?: string][] = [];
  add(job: Omit<Job, "priority"> & Partial<Pick<Job, "priority">>): this { this.#queue.push({ priority: 2, ...job }); return this; }
  every(id: string, step: number, times: number, run: (n: number) => void) { for (let n = 1; n <= times; n++) this.add({ id: `${id}#${n}`, at: n * step, run: () => (run(n), succeed(n)) }); return this; }
  start() {
    for (const job of this.#queue.drain()) {
      const outcome = job.run(this.clock.advance(Math.max(job.at, this.clock.now)));
      if (outcome.ok) { this.#stats.done++; this.history.push(outcome.value === null ? [this.clock.format(), job.id] : [this.clock.format(), job.id, String(outcome.value)]); continue; }
      const { tries = 1 } = job, { error: { message, cause }, retry } = outcome;
      if (retry && tries < Scheduler.LIMIT) { this.#stats.retried++; this.add({ ...job, at: this.clock.now + 2 ** tries * 10, tries: tries + 1 }); }
      else this.#stats.failed++;
      this.history.push([this.clock.format(), job.id, `${message} ${JSON.stringify(cause)} (${tries})`]);
    }
    return { ...this.#stats };
  }
}
const s = new Scheduler(); let ticks = 0, down = 2;
s.add({ id: "backup", at: 95, priority: 1, run: (c) => succeed(c.format()) }).add({ id: "mail", at: 5, run: () => (down-- > 0 ? fail("no route") : succeed("sent")) }).add({ id: "bad", at: 5, priority: 1, run: () => fail("broken", false) }).add({ id: "never", at: 60, priority: 3, run: () => fail("busy") }).every("tick", 30, 4, (n) => { ticks += n; });
console.log(s.start(), ticks); for (const [time, id, note = "-"] of s.history) console.log(time, id.padEnd(8), note);
try { s.clock.advance(1); } catch (e) { if (e instanceof RangeError) console.log(e.name, e.message); }
const h = new Heap<string>((a, b) => a.length < b.length || (a.length === b.length && a < b), "the quick brown fox jumps over a lazy dog".split(" "));
const it = h.drain(); let r = it.next(); const words: string[] = []; while (!r.done) { words.push(r.value); r = it.next(); } console.log(words, r.value, h.size);
