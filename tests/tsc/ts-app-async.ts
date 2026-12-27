// Async: a pool, retries, a cache with expiry, an async iterator and abort.
const sleep = (ms: number, signal?: AbortSignal) => new Promise<void>((res, rej) => {
  const id = setTimeout(res, ms);
  signal?.addEventListener("abort", () => { clearTimeout(id); rej(signal.reason); }, { once: true });
});
async function pool<T, R>(items: readonly T[], size: number, f: (x: T, i: number) => Promise<R>): Promise<R[]> {
  const out = new Array<R>(items.length);
  let next = 0;
  const worker = async () => { while (next < items.length) { const i = next++; out[i] = await f(items[i], i); } };
  await Promise.all(Array.from({ length: Math.min(size, items.length) }, worker));
  return out;
}
class RetryError extends AggregateError { override name = "RetryError"; }
async function retry<T>(f: (attempt: number) => Promise<T>, { times = 3, delay = 1 }: { times?: number; delay?: number } = {}): Promise<T> {
  const errors: unknown[] = [];
  for (let i = 1; i <= times; i++) {
    try { return await f(i); } catch (e) { errors.push(e); await sleep(delay * i); }
  }
  throw new RetryError(errors, `failed ${times} times`);
}
class Cache<K, V> {
  #m = new Map<K, { v: Promise<V>; at: number }>();
  hits = 0;
  constructor(private_: (k: K) => Promise<V>) { this.load = private_; }
  private load: (k: K) => Promise<V>;
  get(k: K, now: number): Promise<V> {
    const e = this.#m.get(k);
    if (e && now - e.at < 10) { this.hits++; return e.v; }
    const v = this.load(k);
    this.#m.set(k, { v, at: now });
    return v;
  }
}
async function* pages(n: number): AsyncGenerator<number[], string> {
  for (let i = 0; i < n; i++) { await sleep(1); yield [i * 2, i * 2 + 1]; }
  return "end";
}
async function main() {
  let active = 0, most = 0;
  const r = await pool([5, 1, 3, 2], 2, async (x, i) => { active++; most = Math.max(most, active); await sleep(x); active--; return `${i}:${x * x}`; });
  console.log(r, most);
  console.log(await retry(async (n) => { if (n < 3) throw new Error("no " + n); return "ok" + n; }));
  try { await retry(async () => { throw new TypeError("bad"); }, { times: 2 }); }
  catch (e) { if (e instanceof RetryError) console.log(e.name, e.message, e.errors.length, e.errors.map((x) => (x as Error).message)); }
  const c = new Cache<string, number>(async (k) => k.length);
  console.log(await c.get("abc", 0), await c.get("abc", 5), await c.get("abc", 20), c.hits);
  const all: number[] = [];
  for await (const p of pages(3)) all.push(...p);
  console.log(all);
  const ac = new AbortController();
  setTimeout(() => ac.abort(new Error("stop")), 2);
  await sleep(1000, ac.signal).catch((e: Error) => console.log("aborted", e.message));
  const settled = await Promise.allSettled([1, Promise.reject(new Error("x")), sleep(1).then(() => "s")]);
  console.log(settled.map((s) => s.status === "fulfilled" ? s.value : (s.reason as Error).message));
  console.log(await Promise.any([sleep(5).then(() => "slow"), sleep(1).then(() => "fast")]), await Promise.race([sleep(9), "now"]));
}
main().finally(() => console.log("done"));
