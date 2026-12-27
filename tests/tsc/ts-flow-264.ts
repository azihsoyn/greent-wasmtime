// Dependency injection with tokens, middleware with typed context, and a router whose handlers know their parameters.
class Token<T> { declare readonly _t: T; readonly name: string; constructor(name: string) { this.name = name; } }
type Factory<T> = (c: Container) => T;
class Container {
  private readonly factories = new Map<Token<unknown>, Factory<unknown>>(); private readonly made = new Map<Token<unknown>, unknown>(); private readonly making: string[] = []; private readonly parent?: Container;
  constructor(parent?: Container) { this.parent = parent; }
  bind<T>(t: Token<T>, f: Factory<T>): this { this.factories.set(t, f); return this; }
  get<T>(t: Token<T>): T {
    if (this.made.has(t)) return this.made.get(t) as T;
    const f = this.factories.get(t); if (!f) { if (this.parent) return this.parent.get(t); throw new Error(`nothing for ${t.name}`); }
    if (this.making.includes(t.name)) throw new Error([...this.making, t.name].join(" -> "));
    this.making.push(t.name); try { const v = f(this) as T; this.made.set(t, v); return v; } finally { this.making.pop(); }
  }
  child() { return new Container(this); }
}
interface Log { lines: string[]; info(m: string, extra?: Record<string, unknown>): void }
interface Users { byId(id: number): Promise<{ id: number; name: string } | undefined>; all(): AsyncIterable<{ id: number; name: string }> }
const T = { log: new Token<Log>("log"), users: new Token<Users>("users"), a: new Token<number>("a"), b: new Token<number>("b") } as const;
const root = new Container().bind(T.log, () => { const lines: string[] = []; return { lines, info: (m, extra) => { lines.push(extra ? `${m} ${JSON.stringify(extra)}` : m); } }; })
  .bind(T.users, c => { const log = c.get(T.log), rows = [{ id: 1, name: "ann" }, { id: 2, name: "bob" }]; return { async byId(id) { log.info("byId", { id }); return rows.find(r => r.id === id); }, async *all() { for (const r of rows) { await null; yield r; } } }; })
  .bind(T.a, c => c.get(T.b) + 1).bind(T.b, c => c.get(T.a) + 1);
type Params<P extends string> = P extends `${string}:${infer K}/${infer R}` ? { [k in K | keyof Params<R>]: string } : P extends `${string}:${infer K}` ? { [k in K]: string } : {};
interface Ctx<P = Record<string, string>> { method: string; path: string; params: P; user?: { id: number; name: string }; status: number; body: unknown }
type Next = () => Promise<void>; type Middleware = (ctx: Ctx, next: Next) => Promise<void> | void;
class App {
  private stack: Middleware[] = []; private routes: { method: string; re: RegExp; keys: string[]; run: (c: Ctx) => unknown }[] = [];
  use(...m: Middleware[]) { this.stack.push(...m); return this; }
  on<const P extends string>(method: "GET" | "POST", path: P, run: (c: Ctx<Params<P>>) => unknown) { const keys: string[] = []; const re = new RegExp("^" + path.replace(/:(\w+)/g, (_, k: string) => { keys.push(k); return "([^/]+)"; }) + "$"); this.routes.push({ method, re, keys, run: run as (c: Ctx) => unknown }); return this; }
  async handle(method: string, path: string): Promise<Pick<Ctx, "status" | "body">> {
    const ctx: Ctx = { method, path, params: {}, status: 404, body: null };
    const go = async (i: number): Promise<void> => {
      const m = this.stack[i]; if (m) { let called = false; await m(ctx, () => { if (called) throw new Error("next() twice"); called = true; return go(i + 1); }); return; }
      for (const r of this.routes) { const found = r.method === method ? r.re.exec(path) : null; if (!found) continue; ctx.params = Object.fromEntries(r.keys.map((k, n) => [k, decodeURIComponent(found[n + 1]!)])); ctx.status = 200; ctx.body = await r.run(ctx); return; }
    };
    await go(0); const { status, body } = ctx; return { status, body };
  }
}
const app = new App().use(async (c, next) => { const log = root.get(T.log); log.info(`> ${c.method} ${c.path}`); try { await next(); } catch (e) { c.status = 500; c.body = e instanceof Error ? e.message : String(e); } log.info(`< ${c.status}`); })
  .use(async (c, next) => { if (c.path.startsWith("/me")) c.user = await root.get(T.users).byId(2); await next(); })
  .on("GET", "/users/:id", async c => (await root.get(T.users).byId(+c.params.id)) ?? "nobody").on("GET", "/users/:id/posts/:post", c => `${c.params.post} of ${c.params.id}`).on("GET", "/me", c => c).on("GET", "/cycle", () => root.child().get(T.a))
  .on("GET", "/all", async () => { const names: string[] = []; for await (const { name } of root.get(T.users).all()) names.push(name); return names; });
for (const p of ["/users/1", "/users/9", "/users/7/posts/a%20b", "/cycle", "/all", "/none"]) { const r = await app.handle("GET", p); console.log(p, r.status, r.body); }
const me = (await app.handle("GET", "/me")).body as Ctx; console.log(me.user?.name, me.params, root.get(T.log).lines.length, root.get(T.log).lines.slice(0, 3)); await app.handle("POST", "/users/1").then(r => console.log(r));
