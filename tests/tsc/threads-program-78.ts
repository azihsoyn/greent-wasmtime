// A build system with a dependency graph, a key-value store with a write-ahead log and snapshots, a matcher for globs, and a histogram with percentiles, run on threads.
import { go, Mutex, Channel } from "greent:threads";
import { createHash } from "node:crypto";

type Target = { name: string; deps: string[]; cost: number };
type Status = { state: "ok"; hash: string; ms: number } | { state: "skipped"; because: string } | { state: "failed"; error: Error };

class Graph {
  readonly #targets = new Map<string, Target>();
  add(name: string, deps: string[] = [], cost = 1): this {
    if (this.#targets.has(name)) throw new Error(`duplicate target ${name}`);
    this.#targets.set(name, { name, deps, cost });
    return this;
  }
  get names(): string[] { return [...this.#targets.keys()]; }
  get(name: string): Target {
    const t = this.#targets.get(name);
    if (!t) throw new RangeError(`no target ${name}`);
    return t;
  }
  levels(): string[][] {
    const depth = new Map<string, number>();
    const visit = (n: string, path: readonly string[]): number => {
      if (path.includes(n)) throw new Error(`cycle: ${[...path, n].join(" -> ")}`);
      const known = depth.get(n);
      if (known !== undefined) return known;
      const d = Math.max(-1, ...this.get(n).deps.map((x) => visit(x, [...path, n]))) + 1;
      depth.set(n, d);
      return d;
    };
    for (const n of this.names) visit(n, []);
    const out: string[][] = [];
    for (const [n, d] of depth) (out[d] ??= []).push(n);
    return out.map((l) => l.toSorted());
  }
}

const digest = (s: string, n = 8) => createHash("sha256").update(s).digest("hex").slice(0, n);

async function build(g: Graph, workers: number, breaks: ReadonlySet<string>): Promise<Map<string, Status>> {
  const done = new Map<string, Status>();
  const lock = new Mutex();
  for (const level of g.levels()) {
    const queue = new Channel<Target>(level.length);
    for (const n of level) await queue.send(g.get(n));
    queue.close();
    const work = async () => {
      for (let r = await queue.recv(); !r.done; r = await queue.recv()) {
        const { name, deps, cost } = r.value;
        const before = await lock.run(() => deps.map((d) => [d, done.get(d)!] as const));
        const bad = before.find(([, s]) => s.state !== "ok");
        let status: Status;
        if (bad) status = { state: "skipped", because: bad[0] };
        else {
          try {
            if (breaks.has(name)) throw new TypeError(`${name} does not compile`);
            let h = name + before.map(([d, s]) => (s.state === "ok" ? d + s.hash : "")).join();
            for (let i = 0; i < cost * 3; i++) h = digest(h, 16);
            status = { state: "ok", hash: h.slice(0, 6), ms: cost * 10 };
          } catch (e) {
            status = { state: "failed", error: e instanceof Error ? e : new Error(String(e)) };
          }
        }
        await lock.run(() => void done.set(name, status));
      }
    };
    await Promise.all(Array.from({ length: workers }, () => go(work)));
  }
  return new Map(done);
}

type Op<V> = { op: "put"; k: string; v: V; at: number } | { op: "del"; k: string; at: number };
class Store<V> {
  #log: Op<V>[] = [];
  #snap: { upto: number; data: Record<string, V> } = { upto: 0, data: {} };
  #data = new Map<string, V>();
  #clock = 0;
  readonly #lock = new Mutex();
  async put(k: string, v: V): Promise<number> {
    return this.#lock.run(() => { const at = ++this.#clock; this.#log.push({ op: "put", k, v, at }); this.#data.set(k, v); return at; });
  }
  async del(k: string): Promise<boolean> {
    return this.#lock.run(() => { if (!this.#data.delete(k)) return false; this.#log.push({ op: "del", k, at: ++this.#clock }); return true; });
  }
  async update(k: string, f: (old: V | undefined) => V): Promise<V> {
    return this.#lock.run(() => { const v = f(this.#data.get(k)); this.#log.push({ op: "put", k, v, at: ++this.#clock }); this.#data.set(k, v); return v; });
  }
  async compact(): Promise<number> {
    return this.#lock.run(() => { const n = this.#log.length; this.#snap = { upto: this.#clock, data: Object.fromEntries(this.#data) }; this.#log.length = 0; return n; });
  }
  replay(): Map<string, V> {
    const m = new Map(Object.entries(this.#snap.data));
    for (const o of this.#log) {
      if (o.at <= this.#snap.upto) continue;
      switch (o.op) {
        case "put": m.set(o.k, o.v); break;
        case "del": m.delete(o.k); break;
        default: { const never: never = o; throw new Error(`${never}`); }
      }
    }
    return m;
  }
  async view(): Promise<[string, V][]> { return this.#lock.run(() => [...this.#data].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))); }
}

type Glob = ({ t: "lit"; s: string } | { t: "any"; deep: boolean } | { t: "one" } | { t: "set"; chars: Set<string>; not: boolean } | { t: "alt"; of: Glob[] })[];
function parseGlob(src: string): Glob {
  let i = 0;
  const seq = (end: string): Glob => {
    const out: Glob = [];
    let lit = "";
    const flush = () => { if (lit) out.push({ t: "lit", s: lit }); lit = ""; };
    while (i < src.length && !end.includes(src[i]!)) {
      const c = src[i++]!;
      if (c === "*") { flush(); const deep = src[i] === "*"; if (deep) i++; out.push({ t: "any", deep }); }
      else if (c === "?") { flush(); out.push({ t: "one" }); }
      else if (c === "[") {
        flush();
        const not = src[i] === "!" && !!++i;
        const chars = new Set<string>();
        for (; src[i] !== "]"; i++) {
          if (src[i + 1] === "-" && src[i + 2] !== "]") { for (let k = src.charCodeAt(i); k <= src.charCodeAt(i + 2); k++) chars.add(String.fromCharCode(k)); i += 2; } else chars.add(src[i]!);
        }
        i++;
        out.push({ t: "set", chars, not });
      } else if (c === "{") {
        flush();
        const of: Glob[] = [];
        do of.push(seq(",}")); while (src[i++] === ",");
        out.push({ t: "alt", of });
      } else lit += c;
    }
    flush();
    return out;
  };
  return seq("");
}
function matches(g: Glob, s: string, gi = 0, si = 0, then: (si: number) => boolean = (n) => n === s.length): boolean {
  const p = g[gi];
  if (!p) return then(si);
  const next = (n: number) => matches(g, s, gi + 1, n, then);
  switch (p.t) {
    case "lit": return s.startsWith(p.s, si) && next(si + p.s.length);
    case "one": return si < s.length && s[si] !== "/" && next(si + 1);
    case "set": return si < s.length && p.chars.has(s[si]!) !== p.not && next(si + 1);
    case "alt": return p.of.some((o) => matches(o, s, 0, si, next));
    case "any": for (let n = si; ; n++) { if (next(n)) return true; if (n >= s.length || (!p.deep && s[n] === "/")) return false; }
  }
}

class Histogram {
  static readonly bounds: readonly number[] = Array.from({ length: 12 }, (_, i) => 2 ** i);
  readonly counts = new Uint32Array(Histogram.bounds.length + 1);
  total = 0;
  record(v: number) { const i = Histogram.bounds.findIndex((b) => v <= b); this.counts[i < 0 ? this.counts.length - 1 : i]!++; this.total++; }
  merge(o: Histogram): this { o.counts.forEach((n, i) => { this.counts[i]! += n; }); this.total += o.total; return this; }
  percentile(p: number): number { let left = Math.ceil((p / 100) * this.total); for (const [i, n] of this.counts.entries()) if ((left -= n) <= 0) return Histogram.bounds[i] ?? Infinity; return NaN; }
  toJSON() { return { total: this.total, p50: this.percentile(50), p99: this.percentile(99) }; }
}

const g = new Graph().add("util").add("core", ["util"], 3).add("net", ["util"], 2).add("ui", ["core"], 2).add("app", ["ui", "net"], 4).add("tests", ["app", "core"]);
console.log(g.levels());
for (const bad of [new Set<string>(), new Set(["net"])]) {
  const r = await build(g, 3, bad);
  for (const n of g.names) {
    const s = r.get(n)!;
    console.log(n.padEnd(6), s.state === "ok" ? `${s.hash} ${s.ms}ms` : s.state === "failed" ? `${s.error.name}: ${s.error.message}` : `waits for ${s.because}`);
  }
}
try { new Graph().add("a", ["b"]).add("b", ["c"]).add("c", ["a"]).levels(); } catch (e) { console.log((e as Error).message); }
try { new Graph().add("a", ["zz"]).levels(); } catch (e) { console.log(e instanceof RangeError, (e as Error).message); }

const store = new Store<{ n: number; tags?: string[] }>();
await Promise.all([1, 2, 3, 4].map((w) => go(async () => {
  for (let i = 0; i < 50; i++) await store.update(`k${i % 5}`, (o) => ({ ...o, n: (o?.n ?? 0) + w }));
})));
console.log(await store.view(), await store.compact());
await store.put("k9", { n: 1, tags: ["new"] });
console.log(await store.del("k0"), await store.del("nope"));
const again = store.replay();
console.log(again.size, again.get("k9"), JSON.stringify([...again]) === JSON.stringify([...again].sort(([a], [b]) => a.localeCompare(b))));

const files = ["src/a.ts", "src/b/c.ts", "src/b/c.test.ts", "README.md", "docs/x1.md", "docs/xy.md"];
const globs = ["src/*.ts", "src/**.ts", "**/*.{test.ts,md}", "docs/x[0-9].md", "docs/x[!0-9].md", "?????*"];
const found = await Promise.all(globs.map((p) => go(async () => { const m = parseGlob(p); return [p, files.filter((f) => matches(m, f))] as const; })));
for (const [p, fs] of found) console.log(p.padEnd(20), fs.join(" ") || "-");

const parts = await Promise.all(Array.from({ length: 4 }, (_, w) => go(async () => { const h = new Histogram(); let x = w + 1; for (let i = 0; i < 5000; i++) { x = (x * 48271) % 2147483647; h.record(x % (100 * (w + 1))); } return h; })));
const all = parts.reduce((a, b) => a.merge(b), new Histogram());
console.log(JSON.stringify({ all, parts: parts.map((p) => p.percentile(90)) }));
