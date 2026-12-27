// A typed router with middleware, path parameters from template types, a small store with selectors, and undo.
type Params<P extends string> = P extends `${string}:${infer N}/${infer R}` ? { [K in N]: string } & Params<`/${R}`> : P extends `${string}:${infer N}` ? { [K in N]: string } : {};
interface Ctx<P extends string = string> { path: string; params: Params<P>; state: Map<string, unknown>; status?: number }
type Next = () => Promise<string>;
type Middleware = (ctx: Ctx, next: Next) => Promise<string>;
class HttpError extends Error { readonly status: number; constructor(status: number, message: string, options?: ErrorOptions) { super(message, options); this.name = "HttpError"; this.status = status; } }
class Router {
  readonly #routes: { parts: string[]; run: (ctx: Ctx<any>) => string | Promise<string> }[] = [];
  readonly #before: Middleware[] = [];
  use(...all: Middleware[]): this { this.#before.push(...all); return this; }
  on<const P extends string>(path: P, run: (ctx: Ctx<P>) => string | Promise<string>): this { this.#routes.push({ parts: path.split("/"), run }); return this; }
  async handle(path: string): Promise<string> {
    const asked = path.split("/");
    for (const { parts, run } of this.#routes) {
      if (parts.length !== asked.length) continue;
      const params: Record<string, string> = {};
      const fits = parts.every((p, i) => { const a = asked[i]!; if (!p.startsWith(":")) return p === a; params[p.slice(1)] = decodeURIComponent(a); return true; });
      if (!fits) continue;
      const ctx: Ctx = { path, params, state: new Map() };
      const step = (i: number): Promise<string> => { const m = this.#before[i]; return m ? m(ctx, () => step(i + 1)) : Promise.resolve(run(ctx)); };
      return step(0);
    }
    throw new HttpError(404, `no route for ${path}`);
  }
}
const log: string[] = [];
const router = new Router()
  .use(async (ctx, next) => { log.push(`> ${ctx.path}`); try { return await next(); } finally { log.push(`< ${ctx.path}`); } })
  .use(async (ctx, next) => { try { return await next(); } catch (e) { if (e instanceof HttpError) throw e; throw new HttpError(500, "failed", { cause: e }); } })
  .on("/users/:id", ({ params }) => `user ${params.id}`)
  .on("/users/:id/posts/:post", async ({ params: { id, post }, state }) => { state.set("seen", true); return `${id}/${post}/${state.size}`; })
  .on("/boom", () => { throw new TypeError("boom"); });
for (const path of ["/users/7", "/users/a%20b/posts/3", "/boom", "/none"]) {
  try { console.log(await router.handle(path)); }
  catch (e) { const { status, message, cause } = e as HttpError; console.log(status, message, cause instanceof Error ? cause.name : cause); }
}
console.log(log);
type Listener<S> = (now: S, before: S) => void;
type Actions<S> = { readonly [name: string]: (s: S, ...args: any[]) => S };
type Bound<A extends Actions<any>> = { [K in keyof A]: A[K] extends (s: any, ...args: infer R) => any ? (...args: R) => void : never };
function createStore<S extends object, A extends Actions<S>>(initial: S, actions: A) {
  let now = initial; const past: S[] = [], future: S[] = []; const listeners = new Set<Listener<S>>();
  const set = (s: S) => { const before = now; now = s; listeners.forEach(l => l(now, before)); };
  const run = {} as Bound<A>;
  for (const k of Object.keys(actions) as (keyof A & string)[]) run[k] = ((...args: any[]) => { past.push(now); future.length = 0; set(actions[k]!(now, ...args)); }) as Bound<A>[typeof k];
  return {
    get: () => now, run, subscribe(l: Listener<S>) { listeners.add(l); return () => { listeners.delete(l); }; },
    undo() { const s = past.pop(); if (!s) return false; future.push(now); set(s); return true; },
    redo() { const s = future.pop(); if (!s) return false; past.push(now); set(s); return true; },
  };
}
interface Todo { readonly id: number; text: string; done: boolean }
const store = createStore({ todos: [] as readonly Todo[], next: 1 }, {
  add: (s, text: string) => ({ todos: [...s.todos, { id: s.next, text, done: false }], next: s.next + 1 }),
  toggle: (s, id: number) => ({ ...s, todos: s.todos.map(t => (t.id === id ? { ...t, done: !t.done } : t)) }),
});
const seen: number[] = []; const stop = store.subscribe((now, before) => { if (now.todos !== before.todos) seen.push(now.todos.length); });
store.run.add("write"); store.run.add("test"); store.run.toggle(2); console.log(store.get()); console.log(store.undo(), store.undo(), store.get().todos.map(t => t.text)); console.log(store.redo(), store.redo(), store.redo()); stop(); store.run.add("more"); console.log(seen, store.get().todos.filter(t => t.done).length, store.get().next);
