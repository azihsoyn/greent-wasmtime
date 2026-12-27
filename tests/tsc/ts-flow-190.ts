// A build tool: a graph of rules, globs, a virtual file system and a cache of hashes.
type Path = `/${string}`;
class VFS {
  #files = new Map<Path, { text: string; time: number }>(); #time = 0; reads = 0;
  write(p: Path, text: string) { this.#files.set(p, { text, time: ++this.#time }); }
  read(p: Path) { this.reads++; const f = this.#files.get(p); if (!f) throw Object.assign(new Error(`ENOENT: ${p}`), { code: "ENOENT" as const, path: p }); return f.text; }
  glob(pattern: string): Path[] { const re = new RegExp("^" + pattern.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*\*\/|\*/g, (m) => (m === "*" ? "[^/]*" : "(?:.*/)?")) + "$"); return [...this.#files.keys()].filter((p) => re.test(p)).sort(); }
}
const hash = (s: string) => { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193); return (h >>> 0).toString(16).padStart(8, "0"); };
interface Rule<In extends string = string> { out: Path; inputs: Record<In, Path | Path[]>; make(x: Record<In, string[]>, ctx: { out: Path }): string | Promise<string> }
const rule = <const In extends string>(r: Rule<In>): Rule => r as unknown as Rule;
type Outcome = { out: Path; status: "built" | "cached" | "failed"; error?: string };
class Builder {
  private cache = new Map<Path, string>(); private rules = new Map<Path, Rule>();
  readonly fs: VFS;
  constructor(fs: VFS, rules: Iterable<Rule>) { this.fs = fs; for (const r of rules) this.rules.set(r.out, r); }
  async build(target: Path, done = new Map<Path, Outcome>(), stack: Path[] = []): Promise<Map<Path, Outcome>> {
    if (done.has(target)) return done;
    if (stack.includes(target)) throw new Error(`cycle: ${[...stack, target].join(" -> ")}`);
    const r = this.rules.get(target); if (!r) return done;
    const inputs = Object.entries(r.inputs).map(([k, v]) => [k, Array.isArray(v) ? v : [v]] as const);
    for (const [, ps] of inputs) for (const p of ps) await this.build(p, done, [...stack, target]);
    const bad = inputs.flatMap(([, ps]) => ps).find((p) => done.get(p)?.status === "failed");
    if (bad) { done.set(target, { out: target, status: "failed", error: `needs ${bad}` }); return done; }
    try {
      const texts = Object.fromEntries(inputs.map(([k, ps]) => [k, ps.map((p) => this.fs.read(p))]));
      const key = hash(JSON.stringify(texts));
      if (this.cache.get(target) === key) { done.set(target, { out: target, status: "cached" }); return done; }
      this.fs.write(target, await r.make(texts, { out: target })); this.cache.set(target, key); done.set(target, { out: target, status: "built" });
    } catch (e) { const { message, code } = e as Error & { code?: string }; done.set(target, { out: target, status: "failed", error: code ? `[${code}] ${message}` : message }); }
    return done;
  }
}
const fs = new VFS();
fs.write("/src/a.txt", "hello"); fs.write("/src/lib/b.txt", "world"); fs.write("/src/c.md", "# doc");
const b = new Builder(fs, [
  rule({ out: "/out/all.txt", inputs: { parts: fs.glob("/src/**/*.txt") }, make: ({ parts }) => parts.join(" ").toUpperCase() }),
  rule({ out: "/out/doc.html", inputs: { md: "/src/c.md" }, make: async ({ md: [t] }) => t.replace(/^# (.*)$/m, "<h1>$1</h1>") }),
  rule({ out: "/out/bundle", inputs: { text: "/out/all.txt", html: "/out/doc.html" }, make: ({ text, html }, { out }) => `${out}|${text[0]}|${html[0]}` }),
  rule({ out: "/out/bad", inputs: { x: "/nope" }, make: () => "" }), rule({ out: "/out/worse", inputs: { x: "/out/bad" }, make: () => "" }),
  rule({ out: "/c1", inputs: { x: "/c2" }, make: () => "" }), rule({ out: "/c2", inputs: { x: "/c1" }, make: () => "" }),
]);
const show = (m: Map<Path, Outcome>) => [...m.values()].map((o) => `${o.out}=${o.status}${o.error ? ` (${o.error})` : ""}`).join("; ");
console.log(fs.glob("/src/**/*.txt"), fs.glob("/src/*"));
console.log(show(await b.build("/out/bundle"))); console.log(fs.read("/out/bundle"));
console.log(show(await b.build("/out/bundle"))); fs.write("/src/a.txt", "bye"); console.log(show(await b.build("/out/bundle")), fs.read("/out/bundle"));
console.log(show(await b.build("/out/worse"))); await b.build("/c1").catch((e: Error) => console.log(e.message)); console.log(fs.reads);
