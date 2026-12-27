// Validation in the style of zod, a state machine and dates.
interface Schema<T> { parse(x: unknown, path?: string): T; optional(): Schema<T | undefined> }
type Infer<S> = S extends Schema<infer T> ? T : never;
class Invalid extends Error { constructor(readonly_: string, what: string) { super(`${readonly_ || "value"}: ${what}`); } }
const make = <T>(parse: (x: unknown, path: string) => T): Schema<T> => ({
  parse: (x, path = "") => parse(x, path),
  optional: () => make((x, path) => (x === undefined ? undefined : parse(x, path))),
});
const str = make((x, p) => { if (typeof x !== "string") throw new Invalid(p, `expected string, got ${x === null ? "null" : typeof x}`); return x; });
const num = make((x, p) => { if (typeof x !== "number" || Number.isNaN(x)) throw new Invalid(p, "expected number"); return x; });
const arr = <T>(of: Schema<T>) => make((x, p) => { if (!Array.isArray(x)) throw new Invalid(p, "expected array"); return x.map((v, i) => of.parse(v, `${p}[${i}]`)); });
const oneOf = <const T extends readonly string[]>(...all: T) => make((x, p) => { if (!all.includes(x as string)) throw new Invalid(p, `expected one of ${all.join()}`); return x as T[number]; });
const User = { name: str, age: num, tags: arr(str) };
function user(x: unknown) {
  if (typeof x !== "object" || x === null) throw new Invalid("", "expected object");
  const o = x as Record<string, unknown>;
  return { name: User.name.parse(o.name, "name"), age: User.age.parse(o.age, "age"), tags: User.tags.parse(o.tags, "tags"), nick: str.optional().parse(o.nick, "nick") };
}
type U = ReturnType<typeof user>;
const first: U = user(JSON.parse('{"name":"a","age":3,"tags":["x"]}'));
console.log(first.name.toUpperCase(), first.age + 1, first.tags.length, first.nick);
for (const bad of ['{"name":1}', '{"name":"a","age":"3"}', '{"name":"a","age":3,"tags":["x",null]}', "null"]) {
  try { user(JSON.parse(bad)); } catch (e) { console.log(e instanceof Invalid, (e as Error).message); }
}
const color = oneOf("red", "blue"); const c: Infer<typeof color> = color.parse("red"); console.log(c);
type State = "idle" | "loading" | "done" | "failed";
type Action = "fetch" | "resolve" | "reject" | "reset";
const table = { idle: { fetch: "loading" }, loading: { resolve: "done", reject: "failed" }, done: { reset: "idle" }, failed: { fetch: "loading", reset: "idle" } } as const satisfies Record<State, Partial<Record<Action, State>>>;
const step = (s: State, a: Action): State => (table[s] as Partial<Record<Action, State>>)[a] ?? s;
console.log((["fetch", "reject", "reset", "resolve", "fetch", "resolve"] as Action[]).reduce<State[]>((all, a) => [...all, step(all.at(-1)!, a)], ["idle"]));
const day = 24 * 60 * 60 * 1000;
const d = new Date(Date.UTC(2024, 1, 28)); const days = Array.from({ length: 3 }, (_, i) => new Date(d.getTime() + i * day).toISOString().slice(0, 10)); console.log(days, new Date("2024-02-30").getTime(), new Date(2020, 0, 31).getMonth());
const fmt = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }); console.log(fmt.format(1234.5), (1234567.891).toLocaleString("en-US"), "ß".toUpperCase(), "İ".toLowerCase().length, "a-b-c".split("-", 2), "abc".padStart(5, "*"), "x".codePointAt(0));
