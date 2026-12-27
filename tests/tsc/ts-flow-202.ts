// A small HTTP-like router: middleware, typed parameters, cookies and errors.
type Method = "GET" | "POST" | "DELETE";
type Params<P extends string> = P extends `${string}:${infer N}/${infer R}` ? { [K in N | keyof Params<R>]: string } : P extends `${string}:${infer N}` ? { [K in N]: string } : {};
interface Req<P = {}> { method: Method; url: URL; params: P; headers: Map<string, string>; body?: unknown; state: Record<string, unknown> }
interface Res { status: number; headers: [string, string][]; body: string }
type Next = () => Promise<Res>;
type Middleware = (req: Req, next: Next) => Promise<Res> | Res;
type Handler<P> = (req: Req<P>) => Res | Promise<Res>;
class HttpError extends Error { readonly status: number; readonly details?: object; constructor(status: number, message: string, details?: object) { super(message); this.name = new.target.name; this.status = status; if (details) this.details = details; } static notFound(what: string) { return new HttpError(404, `${what} not found`); } }
const json = (data: unknown, status = 200, ...headers: [string, string][]): Res => ({ status, headers: [["content-type", "application/json"], ...headers], body: JSON.stringify(data) });
class Router {
  #routes: { method: Method; pattern: RegExp; names: string[]; handler: Handler<any> }[] = [];
  #stack: Middleware[] = [];
  use(...m: Middleware[]): this { this.#stack.push(...m); return this; }
  on<P extends string>(method: Method, path: P, handler: Handler<Params<P>>): this {
    const names: string[] = [];
    const source = path.replace(/:(\w+)/g, (_, name: string) => { names.push(name); return "([^/]+)"; });
    this.#routes.push({ method, pattern: new RegExp(`^${source}/?$`), names, handler }); return this;
  }
  async #dispatch(req: Req): Promise<Res> {
    const allowed = new Set<Method>();
    for (const { method, pattern, names, handler } of this.#routes) {
      const found = pattern.exec(req.url.pathname); if (!found) continue;
      if (method !== req.method) { allowed.add(method); continue; }
      return await handler({ ...req, params: Object.fromEntries(names.map((n, i) => [n, decodeURIComponent(found[i + 1])])) });
    }
    if (allowed.size) throw new HttpError(405, "Method Not Allowed", { allow: [...allowed].sort() });
    throw HttpError.notFound(req.url.pathname);
  }
  async handle(method: Method, url: string, init: { body?: unknown; headers?: Record<string, string> } = {}): Promise<Res> {
    const req: Req = { method, url: new URL(url, "http://local.test"), params: {}, headers: new Map(Object.entries(init.headers ?? {}).map(([k, v]) => [k.toLowerCase(), v])), body: init.body, state: {} };
    const run = (i: number): Promise<Res> => i < this.#stack.length ? Promise.resolve(this.#stack[i](req, () => run(i + 1))) : this.#dispatch(req);
    return run(0);
  }
}
const log: string[] = [];
const timing: Middleware = async (req, next) => { const start = log.length; const res = await next(); log.push(`${req.method} ${req.url.pathname}${req.url.search} -> ${res.status} (${log.length - start})`); return res; };
const errors: Middleware = async (_, next) => { try { return await next(); } catch (e) { if (e instanceof HttpError) return json({ error: e.message, ...e.details }, e.status); return json({ error: e instanceof Error ? `${e.name}: ${e.message}` : String(e) }, 500); } };
const cookies: Middleware = (req, next) => { req.state.cookies = Object.fromEntries((req.headers.get("cookie") ?? "").split(/;\s*/).filter(Boolean).map((c) => { const [k, ...v] = c.split("="); return [k, v.join("=")]; })); return next(); };
const auth: Middleware = (req, next) => { const { session } = req.state.cookies as { session?: string }; if (req.method !== "GET" && !session) throw new HttpError(401, "Log in"); req.state.user = session?.split(".")[0]; return next(); };
interface Note { id: number; text: string; tags: string[]; by?: string }
const notes = new Map<number, Note>(); let nextId = 1;
const app = new Router().use(timing, errors, cookies, auth)
  .on("GET", "/notes", ({ url }) => { const tag = url.searchParams.get("tag"), limit = Number(url.searchParams.get("limit") ?? 10); return json([...notes.values()].filter((n) => !tag || n.tags.includes(tag)).slice(0, limit)); })
  .on("POST", "/notes", ({ body, state }) => { const { text, tags = [] } = (body ?? {}) as Partial<Note>; if (typeof text !== "string" || !text.trim()) throw new HttpError(422, "Invalid note", { fields: { text: "is required" } }); const note: Note = { id: nextId++, text, tags, by: state.user as string }; notes.set(note.id, note); return json(note, 201, ["location", `/notes/${note.id}`]); })
  .on("GET", "/notes/:id", async ({ params }) => { const n = notes.get(+params.id); if (!n) throw HttpError.notFound(`note ${params.id}`); return json(n); })
  .on("DELETE", "/notes/:id/tags/:tag", ({ params: { id, tag } }) => { const n = notes.get(Number(id)); const at = n?.tags.indexOf(tag) ?? -1; if (!n || at < 0) throw HttpError.notFound(tag); n.tags.splice(at, 1); return { status: 204, headers: [], body: "" }; })
  .on("GET", "/crash", () => { throw new TypeError("boom"); });
const cookie = { Cookie: "theme=dark; session=ann.42=" };
for (const [method, url, init] of [["POST", "/notes", { body: { text: "a" } }], ["POST", "/notes", { body: { text: "first", tags: ["x", "y z"] }, headers: cookie }], ["POST", "/notes", { body: { text: " " }, headers: cookie }], ["POST", "/notes", { body: { text: "second" }, headers: cookie }], ["GET", "/notes?tag=x&limit=5"], ["GET", "/notes/2/"], ["GET", "/notes/9"], ["DELETE", "/notes/1/tags/y%20z", { headers: cookie }], ["DELETE", "/notes/1"], ["DELETE", "/notes/1", { headers: cookie }], ["GET", "/notes/1"], ["GET", "/crash"]] as [Method, string, { body?: unknown; headers?: Record<string, string> }?][]) {
  const { status, headers, body } = await app.handle(method, url, init); console.log(status, body, headers.length > 1 ? headers[1] : "");
}
console.log(log.join("\n"));
