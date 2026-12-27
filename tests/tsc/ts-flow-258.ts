// Schema objects in the style of zod, with inferred types, and a command line parser that uses them.
type Result<T> = { ok: true; value: T } | { ok: false; errors: string[] };
abstract class Schema<T> {
  declare readonly _type: T;
  abstract check(x: unknown, path: string): Result<T>;
  parse(x: unknown): T { const r = this.check(x, "$"); if (r.ok) return r.value; throw new TypeError(r.errors.join("; ")); }
  optional(): Schema<T | undefined> { return new Optional(this); }
  default(v: T): Schema<T> { return new Default(this, v); }
  refine(f: (x: T) => boolean, message: string): Schema<T> { return new Refined(this, f, message); }
  transform<U>(f: (x: T) => U): Schema<U> { return new Mapped(this, f); }
}
const fail = (path: string, message: string) => ({ ok: false as const, errors: [`${path}: ${message}`] });
class Str extends Schema<string> { check(x: unknown, path: string): Result<string> { return typeof x === "string" ? { ok: true, value: x } : fail(path, `expected string, got ${x === null ? "null" : typeof x}`); } min(n: number) { return this.refine(s => s.length >= n, `shorter than ${n}`); } }
class Num extends Schema<number> { check(x: unknown, path: string): Result<number> { return typeof x === "number" && !Number.isNaN(x) ? { ok: true, value: x } : fail(path, "expected number"); } }
class Bool extends Schema<boolean> { check(x: unknown, path: string): Result<boolean> { return typeof x === "boolean" ? { ok: true, value: x } : fail(path, "expected boolean"); } }
class Optional<T> extends Schema<T | undefined> { private of: Schema<T>; constructor(of: Schema<T>) { super(); this.of = of; } check(x: unknown, path: string): Result<T | undefined> { return x === undefined ? { ok: true, value: undefined } : this.of.check(x, path); } }
class Default<T> extends Schema<T> { private of: Schema<T>; private v: T; constructor(of: Schema<T>, v: T) { super(); this.of = of; this.v = v; } check(x: unknown, path: string): Result<T> { return x === undefined ? { ok: true, value: this.v } : this.of.check(x, path); } }
class Refined<T> extends Schema<T> { private of: Schema<T>; private f: (x: T) => boolean; private message: string; constructor(of: Schema<T>, f: (x: T) => boolean, message: string) { super(); this.of = of; this.f = f; this.message = message; } check(x: unknown, path: string): Result<T> { const r = this.of.check(x, path); return r.ok && !this.f(r.value) ? fail(path, this.message) : r; } }
class Mapped<T, U> extends Schema<U> { private of: Schema<T>; private f: (x: T) => U; constructor(of: Schema<T>, f: (x: T) => U) { super(); this.of = of; this.f = f; } check(x: unknown, path: string): Result<U> { const r = this.of.check(x, path); return r.ok ? { ok: true, value: this.f(r.value) } : r; } }
class List<T> extends Schema<T[]> { private of: Schema<T>; constructor(of: Schema<T>) { super(); this.of = of; } check(x: unknown, path: string): Result<T[]> { if (!Array.isArray(x)) return fail(path, "expected array"); const value: T[] = [], errors: string[] = []; x.forEach((e, i) => { const r = this.of.check(e, `${path}[${i}]`); if (r.ok) value.push(r.value); else errors.push(...r.errors); }); return errors.length ? { ok: false, errors } : { ok: true, value }; } }
type Shape = Record<string, Schema<any>>; type Infer<S> = S extends Schema<infer T> ? T : never;
class Obj<S extends Shape> extends Schema<{ [K in keyof S]: Infer<S[K]> }> { readonly shape: S; constructor(shape: S) { super(); this.shape = shape; } check(x: unknown, path: string): Result<{ [K in keyof S]: Infer<S[K]> }> { if (typeof x !== "object" || x === null) return fail(path, "expected object"); const value: Record<string, unknown> = {}, errors: string[] = []; for (const k in this.shape) { const r = this.shape[k]!.check((x as Record<string, unknown>)[k], `${path}.${k}`); if (r.ok) value[k] = r.value; else errors.push(...r.errors); } return errors.length ? { ok: false, errors } : { ok: true, value: value as { [K in keyof S]: Infer<S[K]> } }; } }
const s = { string: () => new Str(), number: () => new Num(), boolean: () => new Bool(), array: <T>(of: Schema<T>) => new List(of), object: <S extends Shape>(shape: S) => new Obj(shape) };
const User = s.object({ name: s.string().min(2), age: s.number().refine(n => n >= 0, "negative"), tags: s.array(s.string()).default([]), admin: s.boolean().optional(), since: s.string().transform(d => new Date(d).getUTCFullYear()) });
const u = User.parse({ name: "ann", age: 3, since: "2020-05-05" }); console.log(u.name.toUpperCase(), u.age + 1, u.tags.length, u.admin ?? "unset", u.since + 1);
for (const bad of [{ name: "a", age: -1, tags: ["x", 5], since: null }, null, { name: "bob", age: NaN, since: "2020" }]) try { User.parse(bad); } catch (e) { console.log(e instanceof TypeError ? e.message : e); }
function cli<S extends Shape>(argv: string[], schema: Obj<S>) { const raw: Record<string, unknown> = {}, rest: string[] = []; for (let i = 0; i < argv.length; i++) { const m = /^--(no-)?([\w-]+)(?:=(.*))?$/.exec(argv[i]!); if (!m) { rest.push(argv[i]!); continue; } const key = m[2]!; raw[key] = m[1] ? false : m[3] !== undefined ? (isNaN(+m[3]) ? m[3] : +m[3]) : argv[i + 1] && !argv[i + 1]!.startsWith("--") ? argv[++i] : true; } return { args: schema.parse(raw), rest }; }
const { args, rest } = cli("build --out dist --jobs=4 --no-color src --watch".split(" "), s.object({ out: s.string(), jobs: s.number().default(1), color: s.boolean().default(true), watch: s.boolean().optional() })); console.log(args.out, args.jobs * 2, args.color, args.watch, rest);
export {};
