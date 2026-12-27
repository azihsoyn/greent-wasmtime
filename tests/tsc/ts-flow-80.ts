// A small ORM-like query builder with typed columns.
type Col<T, N extends string = string> = { readonly name: N; readonly parse: (raw: string) => T };
const text = <N extends string>(name: N): Col<string, N> => ({ name, parse: (r) => r });
const int = <N extends string>(name: N): Col<number, N> => ({ name, parse: (r) => parseInt(r, 10) });
const date = <N extends string>(name: N): Col<Date, N> => ({ name, parse: (r) => new Date(r) });
type RowOf<C extends Record<string, Col<unknown>>> = { [K in keyof C]: C[K] extends Col<infer T, string> ? T : never };
const users = { id: int("id"), name: text("full_name"), born: date("born") };
type User = RowOf<typeof users>;
const raw = [["1", "Ann", "2000-01-02"], ["2", "Bo", "1999-12-31"]];
const parse = (r: string[]): User => ({ id: users.id.parse(r[0]), name: users.name.parse(r[1]), born: users.born.parse(r[2]) });
const rows = raw.map(parse); console.log(rows, rows[0].born.getUTCFullYear() + rows[1].id);
class Query<T> { #tests: ((t: T) => boolean)[] = []; #limit = Infinity; readonly #from: readonly T[]; constructor(from: readonly T[]) { this.#from = from; }
  where<K extends keyof T>(k: K, op: "=" | "<" | ">", v: T[K]): this { this.#tests.push((t) => (op === "=" ? t[k] === v : op === "<" ? t[k] < v : t[k] > v)); return this; }
  limit(n: number): this { this.#limit = n; return this; }
  select<K extends keyof T>(...ks: K[]): Pick<T, K>[] { return this.run().map((t) => Object.fromEntries(ks.map((k) => [k, t[k]])) as Pick<T, K>); }
  run(): T[] { return this.#from.filter((t) => this.#tests.every((f) => f(t))).slice(0, this.#limit); } }
console.log(new Query(rows).where("id", ">", 1).run().length, new Query(rows).where("name", "=", "Ann").select("id", "name"), new Query(rows).where("born", "<", new Date("2000-01-01")).limit(1).run()[0]?.name);
