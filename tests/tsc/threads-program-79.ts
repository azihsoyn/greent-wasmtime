// A scheduler of cron entries, a differ of JSON documents, a matcher of routes with typed parameters, and an inverted index, run on threads.
import { go, Mutex, Channel } from "greent:threads";
import { EventEmitter } from "node:events";

type Field = { readonly any: true } | { readonly any: false; readonly of: ReadonlySet<number> };
const FIELDS = [["minute", 0, 59], ["hour", 0, 23], ["day", 1, 31], ["month", 1, 12], ["weekday", 0, 6]] as const;
type Name = (typeof FIELDS)[number][0];
type Cron = { [K in Name]: Field };

function parseCron(src: string): Cron {
  const parts = src.trim().split(/\s+/);
  if (parts.length !== FIELDS.length) throw new SyntaxError(`expected ${FIELDS.length} fields, got ${parts.length}`);
  const out: Partial<Cron> = {};
  FIELDS.forEach(([name, lo, hi], i) => {
    const text = parts[i]!;
    if (text === "*") { out[name] = { any: true }; return; }
    const of = new Set<number>();
    for (const piece of text.split(",")) {
      const m = /^(?:(\d+)(?:-(\d+))?|\*)(?:\/(\d+))?$/.exec(piece);
      if (!m) throw new SyntaxError(`${name}: cannot read "${piece}"`);
      const [, a, b, step] = m;
      const from = a === undefined ? lo : Number(a);
      const to = b !== undefined ? Number(b) : a === undefined || step !== undefined ? hi : from;
      if (from < lo || to > hi || from > to) throw new RangeError(`${name}: ${piece} is not in ${lo}-${hi}`);
      for (let v = from; v <= to; v += Number(step ?? 1)) of.add(v);
    }
    out[name] = { any: false, of };
  });
  return out as Cron;
}
const allows = (f: Field, v: number) => f.any || f.of.has(v);
function next(c: Cron, after: Date): Date {
  const d = new Date(after);
  d.setUTCSeconds(0, 0);
  d.setUTCMinutes(d.getUTCMinutes() + 1);
  for (let n = 0; n < 500_000; n++) {
    if (!allows(c.month, d.getUTCMonth() + 1)) { d.setUTCMonth(d.getUTCMonth() + 1, 1); d.setUTCHours(0, 0); continue; }
    if (!allows(c.day, d.getUTCDate()) || !allows(c.weekday, d.getUTCDay())) { d.setUTCDate(d.getUTCDate() + 1); d.setUTCHours(0, 0); continue; }
    if (!allows(c.hour, d.getUTCHours())) { d.setUTCHours(d.getUTCHours() + 1, 0); continue; }
    if (allows(c.minute, d.getUTCMinutes())) return d;
    d.setUTCMinutes(d.getUTCMinutes() + 1);
  }
  throw new Error("never");
}

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type Change = { op: "add"; path: string; value: Json } | { op: "remove"; path: string } | { op: "replace"; path: string; value: Json; old: Json };
const isObject = (j: Json): j is { [key: string]: Json } => typeof j === "object" && j !== null && !Array.isArray(j);
function* diff(a: Json, b: Json, path = ""): Generator<Change, number> {
  if (a === b) return 0;
  let n = 0;
  if (isObject(a) && isObject(b)) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const p = `${path}/${k.replaceAll("~", "~0").replaceAll("/", "~1")}`;
      if (!Object.hasOwn(b, k)) { yield { op: "remove", path: p }; n++; }
      else if (!Object.hasOwn(a, k)) { yield { op: "add", path: p, value: b[k]! }; n++; }
      else n += yield* diff(a[k]!, b[k]!, p);
    }
    return n;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    const m = Math.min(a.length, b.length);
    for (let i = 0; i < m; i++) n += yield* diff(a[i]!, b[i]!, `${path}/${i}`);
    for (let i = a.length - 1; i >= m; i--) { yield { op: "remove", path: `${path}/${i}` }; n++; }
    for (const [i, value] of b.slice(m).entries()) { yield { op: "add", path: `${path}/${m + i}`, value }; n++; }
    return n;
  }
  yield { op: "replace", path, value: b, old: a };
  return 1;
}
function patch(doc: Json, changes: Iterable<Change>): Json {
  let root = structuredClone(doc);
  for (const c of changes) {
    const keys = c.path.split("/").slice(1).map((k) => k.replaceAll("~1", "/").replaceAll("~0", "~"));
    const last = keys.pop();
    if (last === undefined) { if (c.op !== "remove") root = c.value; continue; }
    let at: Json = root;
    for (const k of keys) at = Array.isArray(at) ? at[Number(k)]! : isObject(at) ? at[k]! : null;
    if (Array.isArray(at)) {
      if (c.op === "remove") at.splice(Number(last), 1);
      else if (c.op === "add") at.splice(Number(last), 0, c.value);
      else at[Number(last)] = c.value;
    } else if (isObject(at)) {
      if (c.op === "remove") delete at[last]; else at[last] = c.value;
    }
  }
  return root;
}

type Params<P extends string> = P extends `${string}:${infer N}/${infer R}` ? { [K in N]: string } & Params<R> : P extends `${string}:${infer N}` ? { [K in N]: string } : {};
type Handler<P extends string> = (params: Params<P>, query: URLSearchParams) => string | Promise<string>;
class Router {
  readonly #routes: { re: RegExp; names: string[]; run: (p: Record<string, string>, q: URLSearchParams) => string | Promise<string> }[] = [];
  on<P extends string>(path: P, h: Handler<P>): this {
    const names: string[] = [];
    const re = new RegExp("^" + path.replace(/:(\w+)/g, (_, n: string) => { names.push(n); return "([^/]+)"; }) + "$");
    this.#routes.push({ re, names, run: h as unknown as (p: Record<string, string>, q: URLSearchParams) => string | Promise<string> });
    return this;
  }
  async handle(url: string): Promise<{ status: number; body: string }> {
    const { pathname, searchParams } = new URL(url, "http://localhost");
    for (const { re, names, run } of this.#routes) {
      const m = re.exec(pathname);
      if (!m) continue;
      try {
        return { status: 200, body: await run(Object.fromEntries(names.map((n, i) => [n, decodeURIComponent(m[i + 1]!)])), searchParams) };
      } catch (e) {
        return { status: 500, body: e instanceof Error ? e.message : String(e) };
      }
    }
    return { status: 404, body: `no route for ${pathname}` };
  }
}

class Index extends EventEmitter {
  readonly #words = new Map<string, Map<number, number>>();
  readonly #lock = new Mutex();
  docs = 0;
  static words(text: string): string[] { return text.toLowerCase().match(/\p{L}+/gu) ?? []; }
  async add(id: number, text: string): Promise<void> {
    const counts = Index.words(text).reduce((m, w) => m.set(w, (m.get(w) ?? 0) + 1), new Map<string, number>());
    await this.#lock.run(() => {
      this.docs++;
      for (const [w, n] of counts) {
        let posting = this.#words.get(w);
        if (!posting) this.#words.set(w, (posting = new Map()));
        posting.set(id, n);
      }
    });
  }
  search(q: string): { id: number; score: number }[] {
    const scores: Record<number, number> = {};
    for (const w of new Set(Index.words(q))) {
      const hits = this.#words.get(w);
      if (!hits) { this.emit("miss", w); continue; }
      const idf = Math.log(1 + this.docs / hits.size);
      hits.forEach((n, id) => { scores[id] = (scores[id] ?? 0) + n * idf; });
    }
    return Object.entries(scores).map(([id, s]) => ({ id: +id, score: Math.round(s * 1000) / 1000 })).sort((a, b) => b.score - a.score || a.id - b.id);
  }
}

const start = new Date(Date.UTC(2026, 1, 27, 22, 58, 30));
const crons = ["*/15 * * * *", "0 9 * * 1-5", "30 23 28,29 2 *", "0 0 1 */3 *", "61 * * * *", "* * *", "5-x * * * *"];
const times = await Promise.all(crons.map((c) => go(async () => {
  try {
    const cron = parseCron(c);
    const out: string[] = [];
    for (let d = start, i = 0; i < 3; i++) out.push((d = next(cron, d)).toISOString().slice(0, 16));
    return out.join(" ");
  } catch (e) {
    return `${(e as Error).name}: ${(e as Error).message}`;
  }
})));
crons.forEach((c, i) => console.log(c.padEnd(16), times[i]));

const before: Json = { name: "x", tags: ["a", "b", "c"], "a/b": { "~": 1, deep: [[1], [2, 3]] }, gone: null };
const after: Json = { name: "y", tags: ["a", "c"], "a/b": { "~": 2, deep: [[1, 9], [2]] }, more: { ok: true } };
const changes: Change[] = [];
const it = diff(before, after);
let step = it.next();
for (; !step.done; step = it.next()) changes.push(step.value);
console.log(step.value, changes.map((c) => `${c.op[0]}${c.path}`).join(" "));
const patched = patch(before, changes);
console.log(JSON.stringify(patched), [...diff(patched, after)].length, before.tags);

const router = new Router()
  .on("/users/:id", ({ id }, q) => `user ${id}${q.has("full") ? " in full" : ""}`)
  .on("/users/:id/posts/:post", async (p) => { await null; if (p.post === "0") throw new RangeError("posts start at 1"); return `${p.id}:${p.post}`; })
  .on("/health", () => "ok");
const urls = ["/users/a%20b?full", "/users/7/posts/3", "/users/7/posts/0", "/health", "/nope/x"];
const replies = await Promise.all(urls.map((u) => go(() => router.handle(u))));
replies.forEach(({ status, body }, i) => console.log(status, urls[i], "->", body));

const index = new Index();
const misses: string[] = [];
index.on("miss", (w: string) => misses.push(w));
const jobs = new Channel<[number, string]>(4);
const texts = ["The quick brown fox", "A lazy dog and a quick cat", "Émile saw the fox, the fox saw Émile", "nothing here"];
const workers = Array.from({ length: 3 }, () => go(async () => { for await (const [id, text] of jobs) await index.add(id, text); }));
for (const [i, t] of texts.entries()) await jobs.send([i, t]);
jobs.close();
await Promise.all(workers);
for (const q of ["quick fox", "émile", "the dog zebra"]) console.log(q, index.search(q));
console.log(misses, index.docs, index.listenerCount("miss"));
