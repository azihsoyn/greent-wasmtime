// A schema validator in the style of zod, with inferred types, errors with paths and transforms.
type Issue = { path: (string | number)[]; message: string };
type Result<T> = { ok: true; value: T } | { ok: false; issues: Issue[] };
abstract class Schema<T> {
  declare readonly _type: T;
  abstract check(v: unknown, path: (string | number)[]): Result<T>;
  parse(v: unknown): T { const r = this.check(v, []); if (r.ok) return r.value; throw new SchemaError(r.issues); }
  safeParse(v: unknown): Result<T> { return this.check(v, []); }
  optional(): Schema<T | undefined> { return new Opt(this); }
  default(d: T): Schema<T> { return new Default(this, d); }
  refine(test: (v: T) => boolean, message = "invalid"): Schema<T> { return new Refine(this, test, message); }
  transform<U>(f: (v: T) => U): Schema<U> { return new Transform(this, f); }
}
class SchemaError extends Error { readonly issues: Issue[]; constructor(issues: Issue[]) { super(issues.map(i => `${i.path.join(".") || "(root)"}: ${i.message}`).join("; ")); this.name = "SchemaError"; this.issues = issues; } }
const fail = (path: (string | number)[], message: string): { ok: false; issues: Issue[] } => ({ ok: false, issues: [{ path, message }] });
class Opt<T> extends Schema<T | undefined> { private readonly inner: Schema<T>; constructor(inner: Schema<T>) { super(); this.inner = inner; } check(v: unknown, path: (string | number)[]): Result<T | undefined> { return v === undefined ? { ok: true, value: undefined } : this.inner.check(v, path); } }
class Default<T> extends Schema<T> { private readonly inner: Schema<T>; private readonly d: T; constructor(inner: Schema<T>, d: T) { super(); this.inner = inner; this.d = d; } check(v: unknown, path: (string | number)[]): Result<T> { return v === undefined ? { ok: true, value: this.d } : this.inner.check(v, path); } }
class Refine<T> extends Schema<T> { private readonly inner: Schema<T>; private readonly test: (v: T) => boolean; private readonly message: string; constructor(inner: Schema<T>, test: (v: T) => boolean, message: string) { super(); this.inner = inner; this.test = test; this.message = message; } check(v: unknown, path: (string | number)[]): Result<T> { const r = this.inner.check(v, path); return r.ok && !this.test(r.value) ? fail(path, this.message) : r; } }
class Transform<T, U> extends Schema<U> { private readonly inner: Schema<T>; private readonly f: (v: T) => U; constructor(inner: Schema<T>, f: (v: T) => U) { super(); this.inner = inner; this.f = f; } check(v: unknown, path: (string | number)[]): Result<U> { const r = this.inner.check(v, path); return r.ok ? { ok: true, value: this.f(r.value) } : r; } }
class Str extends Schema<string> { #min = 0; #re?: RegExp; min(n: number): this { this.#min = n; return this; } match(re: RegExp): this { this.#re = re; return this; } check(v: unknown, path: (string | number)[]): Result<string> { if (typeof v !== "string") return fail(path, `expected string, got ${v === null ? "null" : typeof v}`); if (v.length < this.#min) return fail(path, `at least ${this.#min} characters`); if (this.#re && !this.#re.test(v)) return fail(path, `does not match ${this.#re}`); return { ok: true, value: v }; } }
class Num extends Schema<number> { #int = false; int(): this { this.#int = true; return this; } check(v: unknown, path: (string | number)[]): Result<number> { return typeof v !== "number" || Number.isNaN(v) ? fail(path, "expected number") : this.#int && !Number.isInteger(v) ? fail(path, "expected integer") : { ok: true, value: v }; } }
class Bool extends Schema<boolean> { check(v: unknown, path: (string | number)[]): Result<boolean> { return typeof v === "boolean" ? { ok: true, value: v } : fail(path, "expected boolean"); } }
class Arr<T> extends Schema<T[]> { readonly item: Schema<T>; constructor(item: Schema<T>) { super(); this.item = item; } check(v: unknown, path: (string | number)[]): Result<T[]> { if (!Array.isArray(v)) return fail(path, "expected array"); const value: T[] = [], issues: Issue[] = []; v.forEach((x, i) => { const r = this.item.check(x, [...path, i]); if (r.ok) value.push(r.value); else issues.push(...r.issues); }); return issues.length ? { ok: false, issues } : { ok: true, value }; } }
type Shape = Record<string, Schema<any>>;
type Infer<S> = S extends Schema<infer T> ? T : never;
type InferShape<S extends Shape> = { [K in keyof S]: Infer<S[K]> };
class Obj<S extends Shape> extends Schema<InferShape<S>> { readonly shape: S; constructor(shape: S) { super(); this.shape = shape; } check(v: unknown, path: (string | number)[]): Result<InferShape<S>> { if (typeof v !== "object" || v === null || Array.isArray(v)) return fail(path, "expected object"); const out = {} as InferShape<S>, issues: Issue[] = []; for (const key in this.shape) { const r = this.shape[key].check((v as Record<string, unknown>)[key], [...path, key]); if (r.ok) { if (r.value !== undefined) out[key] = r.value; } else issues.push(...r.issues); } return issues.length ? { ok: false, issues } : { ok: true, value: out }; } }
const s = { string: () => new Str(), number: () => new Num(), boolean: () => new Bool(), array: <T>(item: Schema<T>) => new Arr(item), object: <S extends Shape>(shape: S) => new Obj(shape) };
const User = s.object({ id: s.number().int(), name: s.string().min(2), email: s.string().match(/^\S+@\S+$/), admin: s.boolean().default(false), tags: s.array(s.string()), born: s.string().transform(t => new Date(t)) });
type User = Infer<typeof User>;
const u: User = User.parse({ id: 1, name: "ann", email: "a@b", tags: ["x"], born: "2001-02-03" });
console.log(u, u.born.getUTCDate(), u.tags.length, u.admin);
const bad = User.safeParse({ id: 1.5, name: "a", email: "nope", admin: 1, tags: ["x", 2, null], born: 3 });
if (!bad.ok) for (const i of bad.issues) console.log(i.path.join("."), "->", i.message);
try { User.parse([]); } catch (e) { if (e instanceof SchemaError) console.log(e.name, e.message, e.issues.length); }
const even = s.number().refine(n => n % 2 === 0, "odd"); console.log(even.safeParse(3), even.safeParse(4));
