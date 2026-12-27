// A schema validator with inferred types, a query builder, a cache with several policies, a job graph and a small HTTP router, used from several threads.
import { go, Mutex, Channel } from "greent:threads";
import { createHash } from "node:crypto";

// ---- Schemas
type Issue = { path: (string | number)[]; message: string };
type Parsed<T> = { success: true; data: T } | { success: false; issues: Issue[] };
abstract class Schema<Out> {
  declare readonly _out: Out;
  abstract check(input: unknown, path: Issue["path"], issues: Issue[]): Out | undefined;
  parse(input: unknown): Out { const r = this.safeParse(input); if (r.success) return r.data; throw new ValidationError(r.issues); }
  safeParse(input: unknown): Parsed<Out> { const issues: Issue[] = [], data = this.check(input, [], issues); return issues.length ? { success: false, issues } : { success: true, data: data as Out }; }
  optional(): Schema<Out | undefined> { return new Wrapped<Out | undefined>((x, path, issues) => (x === undefined ? undefined : this.check(x, path, issues)), true); }
  default(value: Out): Schema<Out> { return new Wrapped<Out>((x, path, issues) => (x === undefined ? value : this.check(x, path, issues)), true); }
  refine(ok: (value: Out) => boolean, message = "invalid"): Schema<Out> { return new Wrapped<Out>((x, path, issues) => { const n = issues.length, v = this.check(x, path, issues); if (issues.length === n && !ok(v as Out)) issues.push({ path, message }); return v; }); }
  transform<U>(f: (value: Out) => U): Schema<U> { return new Wrapped<U>((x, path, issues) => { const n = issues.length, v = this.check(x, path, issues); return issues.length === n ? f(v as Out) : undefined; }); }
  get missing(): boolean { return false; }
}
class ValidationError extends Error {
  override readonly name = "ValidationError";
  readonly issues: readonly Issue[];
  constructor(issues: readonly Issue[]) { super(issues.map((i) => `${i.path.join(".") || "(root)"}: ${i.message}`).join("; ")); this.issues = issues; }
}
type Check<T> = (input: unknown, path: Issue["path"], issues: Issue[]) => T | undefined;
class Wrapped<T> extends Schema<T> {
  readonly #run: Check<T>; readonly #missing: boolean;
  constructor(run: Check<T>, missing = false) { super(); this.#run = run; this.#missing = missing; }
  check(input: unknown, path: Issue["path"], issues: Issue[]) { return this.#run(input, path, issues); }
  override get missing() { return this.#missing; }
}
const kindOf = (x: unknown) => (x === null ? "null" : Array.isArray(x) ? "array" : typeof x);
const basic = <T>(kind: string, is: (x: unknown) => x is T) => () => new Wrapped<T>((x, path, issues) => { if (is(x)) return x; issues.push({ path, message: `expected ${kind}, got ${kindOf(x)}` }); return undefined; });
type Shape = Record<string, Schema<any>>;
type OutOf<S extends Shape> = { [K in keyof S]: S[K]["_out"] };
const s = {
  string: basic("string", (x): x is string => typeof x === "string"),
  number: basic("number", (x): x is number => typeof x === "number" && !Number.isNaN(x)),
  boolean: basic("boolean", (x): x is boolean => typeof x === "boolean"),
  array: <T>(of: Schema<T>) => new Wrapped<T[]>((x, path, issues) => { if (!Array.isArray(x)) { issues.push({ path, message: `expected array, got ${kindOf(x)}` }); return undefined; } return x.map((v, i) => of.check(v, [...path, i], issues) as T); }),
  oneOf: <const V extends readonly string[]>(...values: V) => new Wrapped<V[number]>((x, path, issues) => { if (typeof x === "string" && values.includes(x)) return x as V[number]; issues.push({ path, message: `expected ${values.map((v) => `"${v}"`).join(" | ")}` }); return undefined; }),
  object: <S extends Shape>(shape: S) => new Wrapped<OutOf<S>>((x, path, issues) => {
    if (typeof x !== "object" || x === null || Array.isArray(x)) { issues.push({ path, message: `expected object, got ${kindOf(x)}` }); return undefined; }
    const out: Record<string, unknown> = {}, from = x as Record<string, unknown>, before = issues.length;
    for (const [k, schema] of Object.entries(shape)) { if (!(k in from) && !schema.missing) { issues.push({ path: [...path, k], message: "missing" }); continue; } const v = schema.check(from[k], [...path, k], issues); if (v !== undefined) out[k] = v; }
    return issues.length > before ? undefined : (out as OutOf<S>);
  }),
};
const User = s.object({ id: s.number(), name: s.string().refine((n) => n.length > 0, "empty"), role: s.oneOf("admin", "guest"), tags: s.array(s.string()).default([]), email: s.string().optional(), joined: s.string().transform((d) => new Date(d)) });
type User = (typeof User)["_out"];
const ann: User = User.parse({ id: 1, name: "ann", role: "admin", joined: "2026-01-02T03:04:05Z", extra: 1 });
console.log(ann.name.toUpperCase(), ann.joined.getUTCFullYear(), ann.tags.length, ann.email?.length, ann.role === "admin");
for (const bad of [{ id: "1", name: "", role: "boss", tags: ["a", 2], joined: "2026-01-01" }, null, { id: 1 }]) { const r = User.safeParse(bad); console.log(r.success ? r.data.name : r.issues.map((i) => `${i.path.join(".")}: ${i.message}`)); }
try { User.parse([]); } catch (e) { if (e instanceof ValidationError) console.log(e.name, e.message, e.issues.length); }

// ---- A query builder over arrays
type Op = "=" | "<" | ">" | "in" | "like";
type Value<T, O extends Op> = O extends "in" ? readonly T[] : T;
class Query<T extends object, R = T> {
  readonly #rows: readonly T[]; readonly #where: ((row: T) => boolean)[] = []; #order: ((a: T, b: T) => number)[] = []; #limit = Infinity; #pick: (row: T) => R;
  readonly #text: string[] = [];
  private constructor(rows: readonly T[], pick: (row: T) => R) { this.#rows = rows; this.#pick = pick; }
  static from<T extends object>(rows: readonly T[]) { return new Query<T>(rows, (r) => r); }
  where<K extends keyof T & string, O extends Op>(key: K, op: O, value: Value<T[K], O>): this {
    this.#text.push(`${key} ${op} ${JSON.stringify(value)}`);
    this.#where.push((row) => {
      const v = row[key];
      switch (op as Op) {
        case "=": return v === value; case "<": return v < (value as T[K]); case ">": return v > (value as T[K]);
        case "in": return (value as readonly T[K][]).includes(v);
        case "like": return new RegExp(`^${String(value).replaceAll("%", ".*")}$`, "i").test(String(v));
      }
    });
    return this;
  }
  orderBy<K extends keyof T>(key: K, way: "asc" | "desc" = "asc"): this { const sign = way === "asc" ? 1 : -1; this.#order.push((a, b) => (a[key] < b[key] ? -sign : a[key] > b[key] ? sign : 0)); return this; }
  limit(n: number): this { this.#limit = n; return this; }
  select<const K extends readonly (keyof T)[]>(...keys: K): Query<T, Pick<T, K[number]>> { const q = new Query<T, Pick<T, K[number]>>(this.#rows, (row) => Object.fromEntries(keys.map((k) => [k, row[k]])) as Pick<T, K[number]>); q.#where.push(...this.#where); q.#order = this.#order; q.#limit = this.#limit; q.#text.push(...this.#text); return q; }
  run(): R[] { return this.#rows.filter((r) => this.#where.every((w) => w(r))).sort((a, b) => { for (const c of this.#order) { const n = c(a, b); if (n) return n; } return 0; }).slice(0, this.#limit).map(this.#pick); }
  toString() { return `where ${this.#text.join(" and ") || "true"}`; }
}
interface City { name: string; country: string; people: number; coast: boolean }
const cities: City[] = [["Osaka", "JP", 2.7, true], ["Kyoto", "JP", 1.4, false], ["Lyon", "FR", 0.5, false], ["Nice", "FR", 0.3, true], ["Tokyo", "JP", 14, true]].map(([name, country, people, coast]) => ({ name, country, people, coast }) as City);
const big = Query.from(cities).where("country", "in", ["JP", "FR"]).where("people", ">", 0.4).orderBy("country").orderBy("people", "desc");
console.log(big.run().map((c) => c.name), `${big}`, big.select("name", "coast").limit(2).run());
console.log(Query.from(cities).where("name", "like", "%yo%").run().length, Query.from(cities).where("coast", "=", true).orderBy("name", "desc").select("name").run().map(({ name }) => name).join());

// ---- Caches
interface Cache<K, V> { get(key: K): V | undefined; set(key: K, value: V): this; readonly size: number }
abstract class Bounded<K, V> implements Cache<K, V> {
  protected readonly items = new Map<K, V>(); hits = 0; misses = 0;
  protected readonly max: number;
  constructor(max: number) { this.max = max; }
  protected abstract touch(key: K, fresh: boolean): void;
  protected abstract victim(): K | undefined;
  get(key: K) { const v = this.items.get(key); if (v === undefined) { this.misses++; return undefined; } this.hits++; this.touch(key, false); return v; }
  set(key: K, value: V) { if (!this.items.has(key) && this.items.size >= this.max) { const out = this.victim(); if (out !== undefined) this.items.delete(out); } const fresh = !this.items.has(key); this.items.set(key, value); this.touch(key, fresh); return this; }
  get size() { return this.items.size; }
  *[Symbol.iterator]() { yield* this.items.keys(); }
}
class Lru<K, V> extends Bounded<K, V> { protected touch(key: K) { const v = this.items.get(key)!; this.items.delete(key); this.items.set(key, v); } protected victim() { return this.items.keys().next().value; } }
class Lfu<K, V> extends Bounded<K, V> {
  readonly #uses = new Map<K, number>();
  protected touch(key: K, fresh: boolean) { this.#uses.set(key, fresh ? 1 : (this.#uses.get(key) ?? 0) + 1); }
  protected victim() { let least: K | undefined, n = Infinity; for (const k of this.items.keys()) { const u = this.#uses.get(k)!; if (u < n) [least, n] = [k, u]; } if (least !== undefined) this.#uses.delete(least); return least; }
}
const policies = { lru: (n: number) => new Lru<string, number>(n), lfu: (n: number) => new Lfu<string, number>(n) } as const;
for (const name of Object.keys(policies) as (keyof typeof policies)[]) {
  const c: Bounded<string, number> = policies[name](3);
  for (const k of "abcaadaebaf") c.get(k) ?? c.set(k, k.charCodeAt(0));
  console.log(name, [...c], c.hits, c.misses, c.size);
}
const memo = <A extends readonly unknown[], R>(f: (...a: A) => R, cache: Cache<string, R> = new Lru(100)) => Object.assign((...a: A): R => { const k = JSON.stringify(a); let v = cache.get(k); if (v === undefined) cache.set(k, (v = f(...a))); return v; }, { cache });
const paths = memo((r: number, c: number): number => (r === 0 || c === 0 ? 1 : paths(r - 1, c) + paths(r, c - 1)));
console.log(paths(16, 16), paths.cache.size);

// ---- A router with typed parameters
type Params<P extends string> = P extends `${infer _}:${infer Name}/${infer Rest}` ? { [K in Name | keyof Params<Rest>]: string } : P extends `${infer _}:${infer Name}` ? { [K in Name]: string } : {};
type Reply = { status: number; body?: unknown; headers?: Record<string, string> };
type Handler<P> = (req: { params: P; query: URLSearchParams; body: unknown }) => Reply | Promise<Reply>;
type Method = "GET" | "POST" | "DELETE";
class Router {
  readonly #routes: { method: Method; pattern: RegExp; names: string[]; handle: Handler<any> }[] = []; readonly #before: ((path: string) => Reply | void)[] = [];
  on<P extends string>(method: Method, path: P, handle: Handler<Params<P>>): this { const names: string[] = []; const pattern = new RegExp("^" + path.replace(/:(\w+)/g, (_, n: string) => { names.push(n); return "([^/]+)"; }) + "/?$"); this.#routes.push({ method, pattern, names, handle }); return this; }
  use(f: (path: string) => Reply | void): this { this.#before.push(f); return this; }
  async handle(method: Method, url: string, body?: unknown): Promise<Reply> {
    const { pathname, searchParams: query } = new URL(url, "http://localhost");
    for (const f of this.#before) { const r = f(pathname); if (r) return r; }
    let allowed = false;
    for (const { method: m, pattern, names, handle } of this.#routes) {
      const found = pattern.exec(pathname);
      if (!found) continue;
      if (m !== method) { allowed = true; continue; }
      try { return await handle({ params: Object.fromEntries(names.map((n, i) => [n, decodeURIComponent(found[i + 1]!)])), query, body }); } catch (e) { return e instanceof ValidationError ? { status: 422, body: e.issues.map(({ path, message }) => ({ at: path.join("."), message })) } : { status: 500, body: (e as Error).message }; }
    }
    return { status: allowed ? 405 : 404 };
  }
}
const users = new Map<number, User>([[1, ann]]), lock = new Mutex();
const NewUser = s.object({ name: s.string().refine((n) => /^\w+$/.test(n), "not a word"), role: s.oneOf("admin", "guest").default("guest") });
let nextId = 2;
const app = new Router()
  .use((path) => { if (path.startsWith("/private")) return { status: 403 }; })
  .on("GET", "/users/:id", ({ params: { id } }) => { const u = users.get(Number(id)); return u ? { status: 200, body: { name: u.name, role: u.role } } : { status: 404, body: `no user ${id}` }; })
  .on("GET", "/users", ({ query }) => ({ status: 200, body: [...users.values()].filter((u) => !query.has("role") || u.role === query.get("role")).length }))
  .on("POST", "/users", ({ body }) => { const u = NewUser.parse(body); return lock.run(() => { const id = nextId++; users.set(id, { ...u, id, tags: [], email: undefined, joined: new Date(0) }); return { status: 201, body: { id }, headers: { location: `/users/${id}` } }; }); })
  .on("DELETE", "/users/:id/tags/:tag", async ({ params }) => { const u = users.get(+params.id); await null; const at = u?.tags.indexOf(params.tag) ?? -1; if (!u || at < 0) return { status: 404 }; u.tags.splice(at, 1); return { status: 204 }; });
ann.tags.push("x y");
for (const [m, url, body] of [["GET", "/users/1"], ["GET", "/users/9/"], ["POST", "/users", { name: "bob" }], ["POST", "/users", { name: "b b", role: "x" }], ["DELETE", "/users/1/tags/x%20y"], ["DELETE", "/users/1/tags/z"], ["POST", "/users/1"], ["GET", "/private/a"], ["GET", "/none"], ["GET", "/users?role=guest"]] as [Method, string, unknown?][]) console.log(m, url, await app.handle(m, url, body));

// ---- A graph of jobs, run on threads
const jobs: Record<string, { needs?: string[]; cost: number }> = { fetch: { cost: 3 }, parse: { needs: ["fetch"], cost: 5 }, lint: { needs: ["parse"], cost: 2 }, types: { needs: ["parse"], cost: 7 }, bundle: { needs: ["types", "parse"], cost: 4 }, test: { needs: ["bundle"], cost: 6 }, ship: { needs: ["test", "lint"], cost: 1 } };
const done = new Map<string, Promise<string>>(), order = new Channel<string>();
const digest = (name: string, parts: string[], cost: number) => { let h = name + parts.join(); for (let i = 0; i < cost * 20; i++) h = createHash("sha256").update(h).digest("hex"); return h.slice(0, 8); };
const start = (name: string): Promise<string> => {
  let p = done.get(name);
  if (!p) { const { needs = [], cost } = jobs[name] ?? (() => { throw new Error(`no job ${name}`); })(); done.set(name, (p = Promise.all(needs.map(start)).then((parts) => go(() => { const d = digest(name, parts, cost); order.send(name); return d; })))); }
  return p;
};
console.log(await start("ship"));
order.close();
const seen: string[] = [];
for (let o = await order.recv(); !o.done; o = await order.recv()) seen.push(o.value);
console.log(seen.length, Object.entries(jobs).every(([n, { needs }]) => (needs ?? []).every((d) => seen.indexOf(d) < seen.indexOf(n))), await (async () => start("zip"))().catch(String));
const adds = await Promise.all(Array.from({ length: 4 }, (_, t) => go(async () => { const got: number[] = []; for (let i = 0; i < 25; i++) { const r = await app.handle("POST", "/users", { name: `u${t}_${i}` }); got.push(r.status); } return got.filter((g) => g === 201).length; })));
console.log(adds, users.size, new Set(users.keys()).size === nextId - 1);
