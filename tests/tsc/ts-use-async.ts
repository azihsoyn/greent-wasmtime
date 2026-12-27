// Async: retry, a semaphore, a typed emitter, abortable work, a stream of lines.
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function retry<T>(f: (n: number) => Promise<T>, { times = 3, wait = 1 }: { times?: number; wait?: number } = {}): Promise<T> {
  let last: unknown;
  for (let n = 1; n <= times; n++) { try { return await f(n); } catch (e) { last = e; await sleep(wait * n); } }
  throw new Error(`gave up after ${times}`, { cause: last });
}
class Semaphore {
  #free: number; #waiting: (() => void)[] = [];
  constructor(n: number) { this.#free = n; }
  async use<T>(f: () => Promise<T> | T): Promise<T> {
    if (this.#free > 0) this.#free--; else await new Promise<void>((r) => this.#waiting.push(r));
    try { return await f(); } finally { const next = this.#waiting.shift(); if (next) next(); else this.#free++; }
  }
}
interface Events { line: [text: string, n: number]; end: [] }
class Emitter<E extends Record<keyof E, unknown[]>> {
  #on: { [K in keyof E]?: ((...a: E[K]) => void)[] } = {};
  on<K extends keyof E>(k: K, f: (...a: E[K]) => void): this { (this.#on[k] ??= []).push(f); return this; }
  emit<K extends keyof E>(k: K, ...a: E[K]): boolean { const fs = this.#on[k]; fs?.forEach((f) => f(...a)); return !!fs?.length; }
}
async function* chunks(): AsyncGenerator<string> { for (const c of ["ab\nc", "d\n", "ef"]) { await sleep(1); yield c; } }
async function* lines(src: AsyncIterable<string>): AsyncGenerator<string> { let rest = ""; for await (const c of src) { const parts = (rest + c).split("\n"); rest = parts.pop() ?? ""; yield* parts; } if (rest) yield rest; }
async function main() {
  console.log(await retry(async (n) => { if (n < 3) throw new Error("no " + n); return "ok " + n; }));
  try { await retry(() => Promise.reject(new TypeError("bad")), { times: 2 }); } catch (e) { const { message, cause } = e as Error; console.log(message, cause instanceof TypeError && cause.message); }
  const sem = new Semaphore(2); let now = 0, most = 0;
  const out = await Promise.all([5, 1, 3, 2].map((ms, i) => sem.use(async () => { most = Math.max(most, ++now); await sleep(ms); now--; return i * 10; })));
  console.log(out, most);
  const em = new Emitter<Events>().on("line", (text, n) => console.log(n, text.toUpperCase())); em.on("end", () => console.log("end"));
  let n = 0; for await (const l of lines(chunks())) em.emit("line", l, ++n); console.log(em.emit("end"));
  const ac = new AbortController(); setTimeout(() => ac.abort(new Error("stop")), 2);
  const work = async (signal: AbortSignal) => { for (let i = 0; ; i++) { signal.throwIfAborted(); await sleep(1); if (i > 1000) return i; } };
  console.log(await work(ac.signal).catch((e: Error) => e.message));
  const rs = await Promise.allSettled([sleep(1).then(() => 1), Promise.reject(new Error("x"))]);
  console.log(rs.map((r) => (r.status === "fulfilled" ? r.value : (r.reason as Error).message)));
  console.log(await Promise.race([sleep(50).then(() => "slow"), sleep(1).then(() => "fast")]), await Promise.any([Promise.reject(1), Promise.resolve(2)]));
}
main().finally(() => console.log("finally"));
