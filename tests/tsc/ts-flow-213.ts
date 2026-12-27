// A dependency injector, middleware with a typed context, and retries with fake time.
type Ctor<T> = new (...args: any[]) => T; class Token<T> { readonly name: string; declare readonly type: T; constructor(name: string) { this.name = name; } toString() { return `Token(${this.name})`; } }
type Key<T> = Token<T> | Ctor<T>; interface Provider<T> { make: (c: Container) => T; scope: "single" | "each" }
const nameOf = (k: Key<unknown>) => (k instanceof Token ? k.name : k.name);
class Container { private readonly providers = new Map<Key<any>, Provider<any>>(); private readonly made = new Map<Key<any>, unknown>(); private readonly path: string[] = []; private readonly parent?: Container;
  constructor(parent?: Container) { this.parent = parent; }
  bind<T>(key: Key<T>, make: (c: Container) => T, scope: Provider<T>["scope"] = "single"): this { this.providers.set(key, { make, scope }); return this; }
  get<T>(key: Key<T>): T { if (this.made.has(key)) return this.made.get(key) as T; const p = this.providers.get(key) as Provider<T> | undefined; if (!p) { if (this.parent) return this.parent.get(key); throw new Error(`nothing provides ${nameOf(key)}${this.path.length ? ` (for ${this.path.join(" > ")})` : ""}`); } if (this.path.includes(nameOf(key))) throw new Error(`cycle: ${[...this.path, nameOf(key)].join(" > ")}`); this.path.push(nameOf(key)); try { const v = p.make(this); if (p.scope === "single") this.made.set(key, v); return v; } finally { this.path.pop(); } }
  child() { return new Container(this); }
}
interface Clock { now(): number; sleep(ms: number): Promise<void> } class FakeClock implements Clock { t = 0; readonly slept: number[] = []; now() { return this.t; } async sleep(ms: number) { this.slept.push(ms); this.t += ms; } }
const CLOCK = new Token<Clock>("clock"), LIMIT = new Token<number>("limit");
type Next<C> = () => Promise<void>; type Middleware<C> = (ctx: C, next: Next<C>) => Promise<void> | void;
function compose<C extends object>(...all: Middleware<C>[]): (ctx: C) => Promise<C> { return async (ctx) => { let last = -1; const run = async (i: number): Promise<void> => { if (i <= last) throw new Error("next() called twice"); last = i; const m = all[i]; if (m) await m(ctx, () => run(i + 1)); }; await run(0); return ctx; }; }
interface Ctx { path: string; user?: { id: number; roles: Set<string> }; status: number; body: unknown; log: string[] }
class HttpError extends Error { override name = "HttpError"; readonly status: number; readonly extra: Readonly<Record<string, unknown>>; constructor(status: number, message: string, extra: Record<string, unknown> = {}) { super(message); this.status = status; this.extra = extra; } }
async function retry<T>(f: (n: number) => Promise<T>, { times, base = 10, clock, when = () => true }: { times: number; base?: number; clock: Clock; when?: (e: unknown) => boolean }): Promise<T> { for (let n = 1; ; n++) { try { return await f(n); } catch (e) { if (n >= times || !when(e)) throw e; await clock.sleep(base * 2 ** (n - 1)); } } }
class Users { private readonly clock: Clock; private readonly limit: number; calls = 0; constructor(clock: Clock, limit: number) { this.clock = clock; this.limit = limit; } async find(id: number) { this.calls++; if (this.calls % 3 !== 0) throw new HttpError(503, "busy", { at: this.clock.now() }); if (id > this.limit) throw new HttpError(404, `no user ${id}`); return { id, roles: new Set(id === 1 ? ["admin", "dev"] : ["dev"]) }; } }
const root = new Container().bind(CLOCK, () => new FakeClock()).bind(LIMIT, () => 5).bind(Users, (c) => new Users(c.get(CLOCK), c.get(LIMIT)));
const timing: Middleware<Ctx> = async (ctx, next) => { const c = root.get(CLOCK), t = c.now(); await next(); ctx.log.push(`${ctx.path} ${ctx.status} ${c.now() - t}ms`); };
const errors: Middleware<Ctx> = async (ctx, next) => { try { await next(); } catch (e) { if (e instanceof HttpError) { ctx.status = e.status; ctx.body = { error: e.message, ...e.extra }; } else throw e; } };
const auth = (role: string): Middleware<Ctx> => async (ctx, next) => { const id = Number(/^\/(\d+)/.exec(ctx.path)?.[1] ?? NaN); if (Number.isNaN(id)) throw new HttpError(400, "bad id", { path: ctx.path }); ctx.user = await retry(() => root.get(Users).find(id), { times: 3, clock: root.get(CLOCK), when: (e) => e instanceof HttpError && e.status === 503 }); if (!ctx.user.roles.has(role)) throw new HttpError(403, "forbidden", { need: role, has: [...ctx.user.roles] }); await next(); };
const app = compose<Ctx>(timing, errors, auth("admin"), (ctx) => { ctx.status = 200; ctx.body = `hello ${ctx.user!.id}`; });
for (const path of ["/1", "/2", "/9", "/x"]) { const { status, body, log, user } = await app({ path, status: 0, body: null, log: [] }); console.log(status, body, log, user?.roles.size); }
console.log((root.get(CLOCK) as FakeClock).slept, root.get(Users).calls, root.child().get(LIMIT), String(CLOCK));
class A { readonly b: B; constructor(b: B) { this.b = b; } } class B { readonly a: A; constructor(a: A) { this.a = a; } } const bad = new Container().bind(A, (c) => new A(c.get(B))).bind(B, (c) => new B(c.get(A)));
for (const f of [() => bad.get(A), () => bad.child().get(CLOCK), () => new Container().bind(A, (c) => new A(c.get(B))).get(A)]) try { f(); } catch (e) { console.log((e as Error).message); }
await compose<{ n: number }>(async (c, next) => { c.n++; await next(); await next(); })({ n: 0 }).catch((e: Error) => console.log(e.message));
