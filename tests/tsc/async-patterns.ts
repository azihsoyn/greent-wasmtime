async function f() {
  const t = setInterval(() => { k++; if (k === 2) { clearInterval(t); console.log("stopped", k); } }, 1);
  let k = 0;
  await new Promise((r) => setTimeout(r, 300));
  return k;
}
f().then(console.log);
interface Task { id: number; run: () => Promise<string>; }
class Pool {
  active = 0; max = 0;
  private waiting: (() => void)[] = [];
  limit: number;
  constructor(limit: number) { this.limit = limit; }
  async acquire(): Promise<void> {
    if (this.active >= this.limit) await new Promise<void>((resolve) => { this.waiting.push(resolve); });
    this.active++; this.max = Math.max(this.max, this.active);
  }
  release(): void { this.active--; const next = this.waiting.shift(); if (next) next(); }
  async run<T>(job: () => Promise<T>): Promise<T> { await this.acquire(); try { return await job(); } finally { this.release(); } }
}
async function pool() {
  const p = new Pool(2);
  const tasks: Task[] = [1, 2, 3, 4, 5].map((id) => ({ id, run: async () => { await new Promise<void>((r) => setTimeout(r, 2)); return "task " + id; } }));
  const out = await Promise.all(tasks.map((t) => p.run(t.run)));
  console.log(out, p.max);
}
class Emitter<T> {
  private hs: ((x: T) => void | Promise<void>)[] = [];
  on(h: (x: T) => void | Promise<void>): void { this.hs.push(h); }
  async emit(x: T): Promise<void> { for (const h of this.hs) await h(x); }
}
async function retry<T>(f: (n: number) => Promise<T>, times: number): Promise<T> {
  let last: unknown;
  for (let i = 0; i < times; i++) { try { return await f(i); } catch (e) { last = e; } }
  throw last;
}
type Result<T> = { ok: true; value: T } | { ok: false; error: string };
async function safe<T>(p: Promise<T>): Promise<Result<T>> {
  try { return { ok: true, value: await p }; } catch (e) { return { ok: false, error: e instanceof Error ? e.message : String(e) }; }
}
(async () => {
  await pool();
  const e = new Emitter<number>();
  e.on((x) => console.log("sync", x));
  e.on(async (x) => { await null; console.log("async", x); });
  await e.emit(7);
  console.log(await retry(async (n) => { if (n < 2) throw new Error("no " + n); return n * 10; }, 5));
  const r = await safe(retry<number>(async (n) => { throw new Error("never " + n); }, 2));
  if (r.ok) console.log(r.value); else console.log(r.error);
  console.log(await safe(Promise.resolve([1, 2])));
  const m = new Map<string, Promise<number>>();
  m.set("a", Promise.resolve(1));
  console.log(await m.get("a"), await m.get("b"));
  let chain = Promise.resolve(0);
  for (let i = 1; i <= 4; i++) chain = chain.then((s) => s + i);
  console.log(await chain);
  const { a, b = 5 } = await (async (): Promise<{ a: number; b?: number }> => ({ a: 1 }))();
  console.log(a, b);
  const xs = [3, 1, 2];
  xs.sort((p, q) => p - q);
  for (const x of xs) { if (x === 2) continue; await null; console.log("x", x); }
  const v = await Promise.reject(new Error("r")).catch(() => "recovered");
  console.log(v);
  console.log(typeof f(), f() instanceof Promise);
})();
