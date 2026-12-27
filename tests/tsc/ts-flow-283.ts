// A validation library with composable schemas, inferred types, error paths, transforms and discriminated unions.
type Issue = { path: (string | number)[]; message: string };
type Result<T> = { ok: true; value: T } | { ok: false; issues: Issue[] };
abstract class Schema<T> {
  abstract parseAt(v: unknown, path: (string | number)[]): Result<T>;
  parse(v: unknown): T { const r = this.parseAt(v, []); if (r.ok) return r.value; throw new SchemaError(r.issues); }
  safe(v: unknown): Result<T> { return this.parseAt(v, []); }
  optional(): Schema<T | undefined> { return new Wrap<T | undefined>((v, p) => v === undefined ? { ok: true, value: undefined } : this.parseAt(v, p)); }
  default(d: T): Schema<T> { return new Wrap<T>((v, p) => v === undefined ? { ok: true, value: d } : this.parseAt(v, p)); }
  map<U>(f: (v: T) => U): Schema<U> { return new Wrap<U>((v, p) => { const r = this.parseAt(v, p); return r.ok ? { ok: true, value: f(r.value) } : r; }); }
  refine(test: (v: T) => boolean, message: string | ((v: T) => string)): Schema<T> { return new Wrap<T>((v, p) => { const r = this.parseAt(v, p); if (!r.ok || test(r.value)) return r; return fail(p, typeof message === "string" ? message : message(r.value)); }); }
}
class SchemaError extends Error { issues: Issue[]; constructor(issues: Issue[]) { super(issues.map(i => `${i.path.join(".") || "value"}: ${i.message}`).join("; ")); this.name = "SchemaError"; this.issues = issues; } }
const fail = (path: (string | number)[], message: string): { ok: false; issues: Issue[] } => ({ ok: false, issues: [{ path, message }] });
const kind = (v: unknown) => v === null ? "null" : Array.isArray(v) ? "array" : typeof v;
class Wrap<T> extends Schema<T> { readonly #f: (v: unknown, path: (string | number)[]) => Result<T>; constructor(f: (v: unknown, path: (string | number)[]) => Result<T>) { super(); this.#f = f; } parseAt(v: unknown, path: (string | number)[]) { return this.#f(v, path); } }
type Infer<S> = S extends Schema<infer T> ? T : never;
const prim = <T>(name: string) => new Wrap<T>((v, p) => kind(v) === name ? { ok: true, value: v as T } : fail(p, `expected ${name}, got ${kind(v)}`));
const s = {
  string: () => prim<string>("string"), number: () => prim<number>("number"), boolean: () => prim<boolean>("boolean"),
  literal: <const L extends string | number>(l: L): Schema<L> => new Wrap<L>((v, p) => v === l ? { ok: true, value: l } : fail(p, `expected ${JSON.stringify(l)}`)),
  array: <T>(item: Schema<T>): Schema<T[]> => new Wrap<T[]>((v, p) => { if (!Array.isArray(v)) return fail(p, `expected array, got ${kind(v)}`); const out: T[] = [], issues: Issue[] = []; v.forEach((x, i) => { const r = item.parseAt(x, [...p, i]); if (r.ok) out.push(r.value); else issues.push(...r.issues); }); return issues.length ? { ok: false, issues } : { ok: true, value: out }; }),
  object: <S extends Record<string, Schema<any>>>(shape: S): Schema<{ [K in keyof S]: Infer<S[K]> }> => new Wrap((v, p) => { if (kind(v) !== "object") return fail(p, `expected object, got ${kind(v)}`); const src = v as Record<string, unknown>, out: Record<string, unknown> = {}, issues: Issue[] = []; for (const [k, sc] of Object.entries(shape)) { const r = sc.parseAt(src[k], [...p, k]); if (!r.ok) issues.push(...r.issues); else if (r.value !== undefined) out[k] = r.value; } for (const k in src) if (!(k in shape)) issues.push({ path: [...p, k], message: "unknown key" }); return issues.length ? { ok: false, issues } : { ok: true, value: out as { [K in keyof S]: Infer<S[K]> } }; }),
  union: <T extends readonly Schema<any>[]>(...of: T): Schema<Infer<T[number]>> => new Wrap((v, p) => { const all: Issue[] = []; for (const o of of) { const r = o.parseAt(v, p); if (r.ok) return r; all.push(...r.issues); } return fail(p, `no match (${all.map(i => i.message).join(" | ")})`); }),
};
const Address = s.object({ street: s.string(), zip: s.string().refine(z => /^\d{3}-\d{4}$/.test(z), z => `bad zip ${z}`) });
const User = s.object({ name: s.string().map(n => n.trim()), age: s.number().refine(a => a >= 0, "negative").optional(), tags: s.array(s.string()).default([]), address: Address, role: s.union(s.literal("admin"), s.literal("user")) });
type User = Infer<typeof User>; const show = (u: User) => `${u.name} ${u.age ?? "?"} [${u.tags.join()}] ${u.address.zip} ${u.role}`;
const u = User.parse({ name: " Ann ", age: 3, address: { street: "x", zip: "123-4567" }, role: "admin" }); console.log(show(u), u);
const bad = User.safe({ name: 3, age: -1, tags: ["a", 1, null], address: { street: "y", zip: "12" }, role: "root", extra: true }); if (!bad.ok) for (const i of bad.issues) console.log(i.path.join("."), "=>", i.message);
try { Address.parse([]); } catch (e) { if (e instanceof SchemaError) console.log(e.name, e.message, e.issues.length); } console.log(s.array(s.number().map(n => n * 2)).parse([1, 2]), s.string().safe(undefined), s.number().default(7).parse(undefined));
