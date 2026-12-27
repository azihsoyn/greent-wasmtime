// Validation with a fluent builder and inferred types.
type Issue = { path: (string | number)[]; message: string };
type Result<T> = { success: true; data: T } | { success: false; issues: Issue[] };
abstract class Schema<T> {
  declare readonly _type: T;
  abstract check(v: unknown, path: (string | number)[]): Result<T>;
  parse(v: unknown): T { const r = this.check(v, []); if (r.success) return r.data; throw new Error(r.issues.map((i) => `${i.path.join(".") || "(root)"}: ${i.message}`).join("; ")); }
  optional(): Schema<T | undefined> { return new Optional(this); }
  refine(test: (v: T) => boolean, message: string): Schema<T> { return new Refined(this, test, message); }
  map<U>(f: (v: T) => U): Schema<U> { return new Mapped(this, f); }
}
type Infer<S> = S extends Schema<infer T> ? T : never;
const fail = (path: (string | number)[], message: string): { success: false; issues: Issue[] } => ({ success: false, issues: [{ path, message }] });
class Str extends Schema<string> { check(v: unknown, path: (string | number)[]): Result<string> { return typeof v === "string" ? { success: true, data: v } : fail(path, `expected string, got ${v === null ? "null" : typeof v}`); } }
class Num extends Schema<number> { check(v: unknown, path: (string | number)[]): Result<number> { return typeof v === "number" && !Number.isNaN(v) ? { success: true, data: v } : fail(path, "expected number"); } }
class Optional<T> extends Schema<T | undefined> { inner: Schema<T>; constructor(inner: Schema<T>) { super(); this.inner = inner; } check(v: unknown, path: (string | number)[]): Result<T | undefined> { return v === undefined ? { success: true, data: undefined } : this.inner.check(v, path); } }
class Refined<T> extends Schema<T> { inner: Schema<T>; test: (v: T) => boolean; message: string; constructor(inner: Schema<T>, test: (v: T) => boolean, message: string) { super(); this.inner = inner; this.test = test; this.message = message; } check(v: unknown, path: (string | number)[]): Result<T> { const r = this.inner.check(v, path); return r.success && !this.test(r.data) ? fail(path, this.message) : r; } }
class Mapped<T, U> extends Schema<U> { inner: Schema<T>; f: (v: T) => U; constructor(inner: Schema<T>, f: (v: T) => U) { super(); this.inner = inner; this.f = f; } check(v: unknown, path: (string | number)[]): Result<U> { const r = this.inner.check(v, path); return r.success ? { success: true, data: this.f(r.data) } : r; } }
class List<T> extends Schema<T[]> { item: Schema<T>; constructor(item: Schema<T>) { super(); this.item = item; } check(v: unknown, path: (string | number)[]): Result<T[]> { if (!Array.isArray(v)) return fail(path, "expected array"); const out: T[] = [], issues: Issue[] = []; v.forEach((x, i) => { const r = this.item.check(x, [...path, i]); if (r.success) out.push(r.data); else issues.push(...r.issues); }); return issues.length ? { success: false, issues } : { success: true, data: out }; } }
class Obj<S extends Record<string, Schema<any>>> extends Schema<{ [K in keyof S]: Infer<S[K]> }> { shape: S; constructor(shape: S) { super(); this.shape = shape; } check(v: unknown, path: (string | number)[]): Result<{ [K in keyof S]: Infer<S[K]> }> { if (typeof v !== "object" || v === null) return fail(path, "expected object"); const out: Record<string, unknown> = {}, issues: Issue[] = []; for (const k in this.shape) { const r = this.shape[k].check((v as Record<string, unknown>)[k], [...path, k]); if (r.success) { if (r.data !== undefined) out[k] = r.data; } else issues.push(...r.issues); } return issues.length ? { success: false, issues } : { success: true, data: out as { [K in keyof S]: Infer<S[K]> } }; } }
const s = { string: () => new Str(), number: () => new Num(), array: <T,>(x: Schema<T>) => new List(x), object: <S extends Record<string, Schema<any>>>(x: S) => new Obj(x) };
const User = s.object({ name: s.string().refine((x) => x.length > 1, "too short"), age: s.number().optional(), tags: s.array(s.string().map((t) => t.toUpperCase())) });
type User = Infer<typeof User>;
const u: User = User.parse({ name: "Ann", tags: ["a", "b"] });
console.log(u, u.name.length, u.tags.map((t) => t + "!"), (u.age ?? 40) + 2);
for (const bad of [{ name: "A", tags: [] }, { name: 3, age: "x", tags: ["a", 1, null] }, null, { name: "Bob", tags: "no" }]) { try { console.log(User.parse(bad)); } catch (e) { console.log((e as Error).message); } }
const r = s.array(s.number()).check([1, "2", 3], []); console.log(r.success ? r.data : r.issues);
