// A template language with a type checker, a spreadsheet with dependencies, a text index with ranking, and a rate-limited crawler, run on threads.
import { go, Mutex, Channel } from "greent:threads";

// ---- Expressions with types
type Type = { kind: "num" } | { kind: "str" } | { kind: "bool" } | { kind: "list"; of: Type } | { kind: "fn"; args: Type[]; result: Type };
type Expr =
  | { op: "lit"; value: number | string | boolean }
  | { op: "var"; name: string }
  | { op: "call"; fn: Expr; args: Expr[] }
  | { op: "bin"; sign: "+" | "-" | "*" | "<" | "=="; left: Expr; right: Expr }
  | { op: "if"; test: Expr; then: Expr; else: Expr }
  | { op: "list"; items: Expr[] };
const num: Type = { kind: "num" }, str: Type = { kind: "str" }, bool: Type = { kind: "bool" };
const show = (t: Type): string => { switch (t.kind) { case "list": return `[${show(t.of)}]`; case "fn": return `(${t.args.map(show).join(", ")}) -> ${show(t.result)}`; default: return t.kind; } };
const same = (a: Type, b: Type): boolean => a.kind === b.kind && (a.kind === "list" ? same(a.of, (b as typeof a).of) : a.kind === "fn" ? a.args.length === (b as typeof a).args.length && a.args.every((x, i) => same(x, (b as typeof a).args[i]!)) && same(a.result, (b as typeof a).result) : true);
class CheckError extends Error { constructor(readonly_: string, public_: Expr) { super(`${readonly_} in ${public_.op}`); this.at = public_; } readonly at: Expr; override name = "CheckError"; }
class Scope<T> {
  #own = new Map<string, T>(); readonly #outer: Scope<T> | null;
  constructor(outer: Scope<T> | null = null, init: Iterable<readonly [string, T]> = []) { this.#outer = outer; for (const [k, v] of init) this.#own.set(k, v); }
  get(name: string): T | undefined { return this.#own.get(name) ?? this.#outer?.get(name); }
  with(name: string, value: T): Scope<T> { return new Scope(this, [[name, value]]); }
}
const check = (e: Expr, env: Scope<Type>): Type => {
  switch (e.op) {
    case "lit": return typeof e.value === "number" ? num : typeof e.value === "string" ? str : bool;
    case "var": { const t = env.get(e.name); if (!t) throw new CheckError(`unknown ${e.name}`, e); return t; }
    case "call": { const f = check(e.fn, env); if (f.kind !== "fn") throw new CheckError(`${show(f)} is not a function`, e); if (f.args.length !== e.args.length) throw new CheckError(`expected ${f.args.length} arguments`, e); e.args.forEach((a, i) => { const t = check(a, env); if (!same(t, f.args[i]!)) throw new CheckError(`argument ${i + 1}: ${show(t)} is not ${show(f.args[i]!)}`, e); }); return f.result; }
    case "bin": { const [l, r] = [e.left, e.right].map((x) => check(x, env)) as [Type, Type]; if (!same(l, r)) throw new CheckError(`${show(l)} ${e.sign} ${show(r)}`, e); return e.sign === "<" || e.sign === "==" ? bool : e.sign === "+" && l.kind === "str" ? str : num; }
    case "if": { if (check(e.test, env).kind !== "bool") throw new CheckError("test is not bool", e); const [a, b] = [check(e.then, env), check(e.else, env)]; if (!same(a, b)) throw new CheckError(`${show(a)} or ${show(b)}`, e); return a; }
    case "list": { const [first, ...rest] = e.items.map((x) => check(x, env)); if (!first) throw new CheckError("empty list", e); const odd = rest.findIndex((t) => !same(t, first)); if (odd >= 0) throw new CheckError(`item ${odd + 1} is ${show(rest[odd]!)}`, e); return { kind: "list", of: first }; }
  }
};
type Val = number | string | boolean | Val[] | ((...a: Val[]) => Val);
const run = (e: Expr, env: Scope<Val>): Val => {
  switch (e.op) {
    case "lit": return e.value;
    case "var": return env.get(e.name)!;
    case "call": return (run(e.fn, env) as (...a: Val[]) => Val)(...e.args.map((a) => run(a, env)));
    case "bin": { const l = run(e.left, env), r = run(e.right, env); switch (e.sign) { case "+": return typeof l === "string" ? l + r : (l as number) + (r as number); case "-": return (l as number) - (r as number); case "*": return (l as number) * (r as number); case "<": return l < r; case "==": return l === r; } }
    case "if": return run(run(e.test, env) ? e.then : e.else, env);
    case "list": return e.items.map((x) => run(x, env));
  }
};
const lit = (value: number | string | boolean): Expr => ({ op: "lit", value }), v = (name: string): Expr => ({ op: "var", name });
const call = (fn: string, ...args: Expr[]): Expr => ({ op: "call", fn: v(fn), args });
const types = new Scope<Type>(null, [["len", { kind: "fn", args: [{ kind: "list", of: num }], result: num }], ["upper", { kind: "fn", args: [str], result: str }], ["n", num]]);
const values = new Scope<Val>(null, [["len", (xs) => (xs as Val[]).length], ["upper", (s) => (s as string).toUpperCase()], ["n", 4]]);
const programs: Expr[] = [
  { op: "bin", sign: "+", left: call("upper", lit("ab")), right: lit("c") },
  { op: "if", test: { op: "bin", sign: "<", left: v("n"), right: lit(5) }, then: call("len", { op: "list", items: [lit(1), v("n")] }), else: lit(0) },
  call("len", { op: "list", items: [lit("a")] }), call("n"), { op: "list", items: [lit(1), lit(2), lit("x")] }, { op: "bin", sign: "==", left: lit(true), right: v("zz") },
];
for (const p of programs) try { console.log(show(check(p, types)), run(p, values)); } catch (e) { if (!(e instanceof CheckError)) throw e; console.log(`${e.name}: ${e.message}`, Object.keys(e.at).length); }
console.log(show(types.with("f", { kind: "fn", args: [num, { kind: "list", of: bool }], result: str }).get("f")!));

// ---- A spreadsheet
type Cell = { formula: string; deps: Set<string>; value: number | Error };
class Sheet {
  readonly cells: Record<string, Cell> = {}; readonly #users: Map<string, Set<string>> = new Map(); recomputed = 0;
  set(at: string, formula: string): this {
    const cell = (this.cells[at] ??= { formula: "", deps: new Set(), value: 0 });
    for (const d of cell.deps) this.#users.get(d)?.delete(at);
    cell.formula = formula; cell.deps = new Set(formula.startsWith("=") ? formula.match(/[A-Z]\d+/g) : []);
    for (const d of cell.deps) { let u = this.#users.get(d); if (!u) this.#users.set(d, (u = new Set())); u.add(at); }
    for (const k of this.#order(at)) this.#compute(k);
    return this;
  }
  *#order(from: string): Generator<string> { const state: Record<string, 1 | 2> = {}, out: string[] = []; const visit = (k: string) => { if (state[k]) return; state[k] = 1; for (const u of this.#users.get(k) ?? []) visit(u); state[k] = 2; out.unshift(k); }; visit(from); yield* out; }
  #cyclic(at: string, seen = new Set<string>()): boolean { return [...(this.cells[at]?.deps ?? [])].some((d) => d === [...seen][0] || (!seen.has(d) && this.#cyclic(d, seen.size ? seen.add(d) : new Set([at, d])))); }
  #compute(at: string) {
    const cell = this.cells[at]; if (!cell) return;
    this.recomputed++;
    try { if (cell.deps.has(at) || this.#cyclic(at)) throw new RangeError("#CYCLE"); cell.value = cell.formula.startsWith("=") ? this.#eval(cell.formula.slice(1)) : Number(cell.formula); if (Number.isNaN(cell.value)) throw new TypeError("#VALUE"); }
    catch (e) { cell.value = e as Error; }
  }
  #read(at: string): number { const { value = 0 } = this.cells[at] ?? {}; if (value instanceof Error) throw value; return value; }
  #eval(src: string): number {
    const toks = src.match(/\d+(?:\.\d+)?|[A-Z]\d+(?::[A-Z]\d+)?|[A-Z]+(?=\()|[-+*/()]/g) ?? []; let i = 0;
    const sum = (): number => { let x = prod(); for (let t; (t = toks[i]) === "+" || t === "-"; ) { i++; const y = prod(); x = t === "+" ? x + y : x - y; } return x; };
    const prod = (): number => { let x = atom(); for (let t; (t = toks[i]) === "*" || t === "/"; ) { i++; const y = atom(); if (t === "/" && y === 0) throw new RangeError("#DIV/0"); x = t === "*" ? x * y : x / y; } return x; };
    const atom = (): number => { const t = toks[i++]; if (t === undefined) throw new SyntaxError("#PARSE"); if (t === "-") return -atom(); if (t === "(") { const x = sum(); if (toks[i++] !== ")") throw new SyntaxError("#PARSE"); return x; } if (/^\d/.test(t)) return +t; if (/^[A-Z]\d+$/.test(t)) return this.#read(t); if (toks[i] !== "(") throw new SyntaxError("#PARSE"); i++; const range = toks[i++]!.split(":"), xs = this.#range(range[0]!, range[1] ?? range[0]!); i++; return ({ SUM: () => xs.reduce((a, b) => a + b, 0), MAX: () => Math.max(...xs), AVG: () => xs.reduce((a, b) => a + b, 0) / xs.length } as Record<string, () => number>)[t]?.() ?? NaN; };
    const x = sum(); if (i < toks.length) throw new SyntaxError("#PARSE"); return x;
  }
  #range(a: string, b: string): number[] { const [c1, c2] = [a, b].map((x) => x.charCodeAt(0)) as [number, number], [r1, r2] = [a, b].map((x) => +x.slice(1)) as [number, number]; const out: number[] = []; for (let c = c1; c <= c2; c++) for (let r = r1; r <= r2; r++) out.push(this.#read(String.fromCharCode(c) + r)); return out; }
  toString() { return Object.entries(this.cells).sort(([a], [b]) => (a < b ? -1 : 1)).map(([k, { value }]) => `${k}=${value instanceof Error ? value.message : +value.toFixed(2)}`).join(" "); }
}
const sheet = new Sheet().set("A1", "2").set("A2", "3").set("B1", "=A1*A2+1").set("B2", "=(B1-A1)/2").set("C1", "=SUM(A1:A2)*B2");
console.log(`${sheet}`, sheet.recomputed); console.log(String(sheet.set("A1", "10"))); console.log(`${sheet.set("A2", "=C1")}`); console.log(`${sheet.set("A2", "=A1/0")}`); console.log(`${sheet.set("A2", "4").set("D1", "=NOPE(A1)").set("D2", "=1+")}`);

// ---- An index with ranking, built on threads
const docs = ["the quick brown fox jumps over the lazy dog", "a quick test of the search index", "dogs and foxes are quick, lazy animals", "search engines rank documents by terms", "the fox searches for the dog"];
const stem = (w: string) => w.toLowerCase().replace(/(?:es|s|ing)$/, "");
type Posting = { doc: number; count: number };
const index = new Map<string, Posting[]>(), guard = new Mutex();
await Promise.all(docs.map((text, doc) => go(async () => {
  const counts = new Map<string, number>(); for (const [w] of text.matchAll(/[a-z]+/gi)) counts.set(stem(w), (counts.get(stem(w)) ?? 0) + 1);
  await guard.run(() => { for (const [w, count] of counts) { const at = index.get(w); if (at) at.push({ doc, count }); else index.set(w, [{ doc, count }]); } });
})));
const search = (q: string) => { const score = new Float64Array(docs.length); for (const w of new Set(q.split(/\s+/).map(stem))) { const hits = index.get(w) ?? [], idf = Math.log(1 + docs.length / (hits.length || 1)); for (const { doc, count } of hits) score[doc]! += count * idf; } return Array.from(score, (s, doc) => ({ doc, s })).filter(({ s }) => s > 0).sort((a, b) => b.s - a.s || a.doc - b.doc).map(({ doc, s }) => `${doc}:${s.toFixed(3)}`); };
console.log(index.size, search("quick fox"), search("searching dog"), search("nothing"));

// ---- A crawler with at most two pages at once
const pages: Record<string, readonly string[]> = { "/": ["/a", "/b"], "/a": ["/", "/c", "/d"], "/b": ["/d"], "/c": [], "/d": ["/e", "/missing"], "/e": ["/a"] };
class Limiter { #free: number; readonly #waiting: (() => void)[] = []; peak = 0; #busy = 0; constructor(n: number) { this.#free = n; } async use<T>(f: () => Promise<T>): Promise<T> { if (this.#free === 0) await new Promise<void>((r) => this.#waiting.push(r)); else this.#free--; this.peak = Math.max(this.peak, ++this.#busy); try { return await f(); } finally { this.#busy--; const next = this.#waiting.shift(); if (next) next(); else this.#free++; } } }
const limit = new Limiter(2), seen = new Set<string>(), broken: string[] = [];
const fetchPage = async (url: string) => { await new Promise((r) => setTimeout(r, 1)); const links = pages[url]; if (!links) throw Object.assign(new Error(`404 ${url}`), { status: 404 as const }); return { url, links }; };
const crawl = async (url: string): Promise<number> => { if (seen.has(url)) return 0; seen.add(url); try { const { links } = await limit.use(() => fetchPage(url)); const below = await Promise.all(links.map(crawl)); return 1 + below.reduce((a, b) => a + b, 0); } catch (e) { if (e instanceof Error && "status" in e) { broken.push(`${e.message} (${e.status})`); return 0; } throw e; } };
console.log(await crawl("/"), [...seen].sort(), broken, limit.peak);
const out = new Channel<[string, number]>(); const workers = [1, 2, 3].map((n) => go(() => { let h = n; for (let i = 0; i < 1000; i++) h = (Math.imul(h, 31) + i) >>> 0; out.send([`w${n}`, h]); }));
await Promise.all(workers); out.close(); const got: [string, number][] = []; for (let m = await out.recv(); !m.done; m = await out.recv()) got.push(m.value!); console.log(Object.fromEntries(got.sort()));
