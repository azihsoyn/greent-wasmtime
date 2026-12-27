// A schema library: parsing, defaults, unions, transforms, and paths in errors.
type Path = readonly (string | number)[]; interface Issue { path: Path; message: string }
type Result<T> = { ok: true; value: T } | { ok: false; issues: Issue[] };
abstract class Schema<T> {
  abstract check(v: unknown, path: Path): Result<T>;
  parse(v: unknown): T { const r = this.check(v, []); if (r.ok) return r.value; throw new SchemaError(r.issues); }
  safe(v: unknown): Result<T> { return this.check(v, []); }
  optional(): Schema<T | undefined> { return new Wrapped<T | undefined>((v, p) => (v === undefined ? { ok: true, value: undefined } : this.check(v, p))); }
  default(d: T): Schema<T> { return new Wrapped<T>((v, p) => (v === undefined ? { ok: true, value: d } : this.check(v, p))); }
  map<U>(f: (v: T) => U): Schema<U> { return new Wrapped<U>((v, p) => { const r = this.check(v, p); return r.ok ? { ok: true, value: f(r.value) } : r; }); }
  refine(test: (v: T) => boolean, message: string | ((v: T) => string)): Schema<T> { return new Wrapped<T>((v, p) => { const r = this.check(v, p); if (!r.ok || test(r.value)) return r; return { ok: false, issues: [{ path: p, message: typeof message === "string" ? message : message(r.value) }] }; }); }
  or<U>(other: Schema<U>): Schema<T | U> { return new Wrapped<T | U>((v, p) => { const a = this.check(v, p); if (a.ok) return a; const b = other.check(v, p); return b.ok ? b : { ok: false, issues: [...a.issues, ...b.issues] }; }); }
}
class Wrapped<T> extends Schema<T> { private readonly f: (v: unknown, path: Path) => Result<T>; constructor(f: (v: unknown, path: Path) => Result<T>) { super(); this.f = f; } check(v: unknown, path: Path) { return this.f(v, path); } }
class SchemaError extends Error { readonly issues: readonly Issue[]; constructor(issues: readonly Issue[]) { super(issues.map((i) => `${i.path.length ? i.path.map((k, n) => (typeof k === "number" ? `[${k}]` : n ? `.${k}` : k)).join("") : "value"}: ${i.message}`).join("; ")); this.name = "SchemaError"; this.issues = issues; } }
const kind = (v: unknown) => (v === null ? "null" : Array.isArray(v) ? "array" : typeof v); const bad = (path: Path, want: string, v: unknown): Result<never> => ({ ok: false, issues: [{ path, message: `expected ${want}, got ${kind(v)}` }] });
const str = () => new Wrapped<string>((v, p) => (typeof v === "string" ? { ok: true, value: v } : bad(p, "string", v))); const num = () => new Wrapped<number>((v, p) => (typeof v === "number" && !Number.isNaN(v) ? { ok: true, value: v } : bad(p, "number", v))); const bool = () => new Wrapped<boolean>((v, p) => (typeof v === "boolean" ? { ok: true, value: v } : bad(p, "boolean", v)));
const oneOf = <const A extends readonly string[]>(...all: A) => new Wrapped<A[number]>((v, p) => (typeof v === "string" && all.includes(v) ? { ok: true, value: v } : { ok: false, issues: [{ path: p, message: `expected one of ${all.join("|")}` }] }));
const list = <T,>(of: Schema<T>) => new Wrapped<T[]>((v, p) => { if (!Array.isArray(v)) return bad(p, "array", v); const out: T[] = [], issues: Issue[] = []; v.forEach((x, i) => { const r = of.check(x, [...p, i]); if (r.ok) out.push(r.value); else issues.push(...r.issues); }); return issues.length ? { ok: false, issues } : { ok: true, value: out }; });
type Infer<S> = S extends Schema<infer T> ? T : never; type Shape = Record<string, Schema<any>>; type Obj<S extends Shape> = { [K in keyof S]: Infer<S[K]> };
const object = <S extends Shape>(shape: S) => new Wrapped<Obj<S>>((v, p) => { if (typeof v !== "object" || v === null || Array.isArray(v)) return bad(p, "object", v); const src = v as Record<string, unknown>, out: Record<string, unknown> = {}, issues: Issue[] = []; for (const [k, s] of Object.entries(shape)) { const r = s.check(src[k], [...p, k]); if (r.ok) { if (r.value !== undefined) out[k] = r.value; } else issues.push(...r.issues); } for (const k of Object.keys(src)) if (!(k in shape)) issues.push({ path: [...p, k], message: "unknown key" }); return issues.length ? { ok: false, issues } : { ok: true, value: out as Obj<S> }; });
const user = object({ name: str().refine((s) => s.length > 1, (s) => `"${s}" is too short`), age: num().refine((n) => n >= 0, "must not be negative"), role: oneOf("admin", "guest").default("guest"), tags: list(str()).default([]), born: str().map((s) => new Date(s)).optional(), id: num().or(str()) });
type User = Infer<typeof user>; const show = (u: User) => `${u.name.toUpperCase()} ${u.age + 1} ${u.role} [${u.tags.map((t) => t.length)}] ${u.born?.getUTCFullYear() ?? "?"} ${typeof u.id}`;
const u = user.parse(JSON.parse(`{"name":"Ann","age":30,"id":"x1","born":"1994-02-03","tags":["ab","c"]}`)); console.log(show(u)); console.log(u);
console.log(show(user.parse({ name: "Bo", age: 1, id: 7 })));
for (const v of [{ name: "A", age: -1, id: null, role: "root" }, { name: "Cy", age: "3", id: 1, tags: ["a", 2, null], extra: 1 }, null, [1]]) { try { user.parse(v); } catch (e) { if (e instanceof SchemaError) console.log(e.issues.length, e.message); } }
const r = list(num().map((n) => n * 2)).safe([1, 2, 3]); console.log(r, r.ok && r.value.reduce((a, b) => a + b, 0)); console.log(str().safe(4), bool().safe(true));
