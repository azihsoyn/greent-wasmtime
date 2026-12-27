// A typed router, middleware and a small template engine.
type Method = "GET" | "POST";
interface Req { method: Method; path: string; params: Record<string, string>; query: URLSearchParams; body?: unknown; user?: { id: number; roles: string[] } }
interface Res { status: number; headers: Map<string, string>; body: string }
type Handler = (req: Req) => Res | Promise<Res>;
type Middleware = (next: Handler) => Handler;
const json = (data: unknown, status = 200): Res => ({ status, headers: new Map([["content-type", "application/json"]]), body: JSON.stringify(data) });
class HttpError extends Error { readonly status: number; constructor(status: number, message: string, options?: ErrorOptions) { super(message, options); this.status = status; } }
class Router {
  #routes: { method: Method; re: RegExp; names: string[]; handler: Handler }[] = [];
  #mw: Middleware[] = [];
  use(...m: Middleware[]) { this.#mw.push(...m); return this; }
  add(method: Method, pattern: string, handler: Handler) {
    const names: string[] = [];
    const re = new RegExp("^" + pattern.replace(/:(\w+)/g, (_, n: string) => { names.push(n); return "([^/]+)"; }) + "$");
    this.#routes.push({ method, re, names, handler });
    return this;
  }
  async handle(method: Method, url: string, body?: unknown): Promise<Res> {
    const u = new URL(url, "http://localhost");
    const base: Handler = (req) => {
      for (const { method, re, names, handler } of this.#routes) {
        const m = method === req.method && re.exec(req.path);
        if (!m) continue;
        const params = Object.fromEntries(names.map((n, i) => [n, decodeURIComponent(m[i + 1])] as const));
        return handler({ ...req, params });
      }
      throw new HttpError(404, `no route for ${req.method} ${req.path}`);
    };
    const run = this.#mw.reduceRight<Handler>((next, m) => m(next), base);
    try { return await run({ method, path: u.pathname, params: {}, query: u.searchParams, body }); }
    catch (e) { if (e instanceof HttpError) return json({ error: e.message, cause: e.cause instanceof Error ? e.cause.message : undefined }, e.status); throw e; }
  }
}
const lines: string[] = [];
const logger: Middleware = (next) => async (req) => { const r = await next(req); lines.push(`${req.method} ${req.path} ${r.status}`); return r; };
const auth: Middleware = (next) => (req) => next(req.query.has("user") ? { ...req, user: { id: Number(req.query.get("user")), roles: ["admin"] } } : req);
const app = new Router().use(logger, auth)
  .add("GET", "/users/:id/posts/:post", ({ params: { id, post }, user }) => json({ id: +id, post, by: user?.id ?? null }))
  .add("POST", "/echo", async (req) => { if (req.body == null) throw new HttpError(400, "empty", { cause: new Error("no body") }); return json(req.body, 201); });
const show = (r: Res) => console.log(r.status, r.headers.get("content-type"), r.body);
const render = (t: string, data: Record<string, unknown>): string => t.replace(/{{\s*([\w.]+)\s*(?:\|\s*(\w+))?\s*}}/g, (_, path: string, filter?: string) => {
  const v = path.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown> | undefined)?.[k], data);
  const s = String(v ?? "");
  switch (filter) { case "upper": return s.toUpperCase(); case "json": return JSON.stringify(v); default: return s; }
});
(async () => {
  show(await app.handle("GET", "/users/7/posts/a%20b?user=3"));
  show(await app.handle("GET", "/users/7/posts/x"));
  show(await app.handle("POST", "/echo", { a: [1, null] }));
  show(await app.handle("POST", "/echo"));
  show(await app.handle("GET", "/nope").catch(() => json("?", 500)));
  console.log(lines);
  console.log(render("Hi {{ user.name | upper }}, {{n}} {{ list|json }} {{missing.x}}!", { user: { name: "ann" }, n: 3, list: [1, 2] }));
})();
