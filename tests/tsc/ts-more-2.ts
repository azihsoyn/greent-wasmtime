// Result type, exhaustive switches, branded types, builders.
type Result<T, E = Error> = { ok: true; value: T } | { ok: false; error: E };
const ok = <T,>(value: T): Result<T, never> => ({ ok: true, value }); const err = <E,>(error: E): Result<never, E> => ({ ok: false, error });
type UserId = string & { readonly __brand: "UserId" }; const userId = (s: string): Result<UserId, string> => /^u\d+$/.test(s) ? ok(s as UserId) : err(`bad id ${s}`);
const map = <T, U, E>(r: Result<T, E>, f: (t: T) => U): Result<U, E> => r.ok ? ok(f(r.value)) : r;
const all = <T, E>(rs: Result<T, E>[]): Result<T[], E> => { const out: T[] = []; for (const r of rs) { if (!r.ok) return r; out.push(r.value); } return ok(out); };
console.log(map(userId("u1"), (u) => u.length), userId("x"), all([userId("u1"), userId("u2")]), all([userId("u1"), userId("?")]));
class Q<T extends object> { readonly rows: T[]; #p: ((t: T) => boolean)[] = []; #n = Infinity; constructor(rows: T[]) { this.rows = rows; } where<K extends keyof T>(k: K, v: T[K]): this { this.#p.push((t) => t[k] === v); return this; } limit(n: number) { this.#n = n; return this; } select<K extends keyof T>(...ks: K[]): Pick<T, K>[] { return this.rows.filter((r) => this.#p.every((p) => p(r))).slice(0, this.#n).map((r) => Object.fromEntries(ks.map((k) => [k, r[k]])) as Pick<T, K>); } }
const rows = [{ id: 1, name: "a", on: true }, { id: 2, name: "b", on: false }, { id: 3, name: "c", on: true }]; console.log(new Q(rows).where("on", true).limit(5).select("id", "name"));
