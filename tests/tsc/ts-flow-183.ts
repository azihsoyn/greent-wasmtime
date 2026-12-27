// A SQL-like query builder and evaluator with typed rows.
type Row = Record<string, string | number | boolean | null>;
type Op = "=" | "<" | ">" | "like" | "in";
type Cond<R> = { [K in keyof R]?: R[K] | { op: Op; value: R[K] | R[K][] | string } };
type Agg = "count" | "sum" | "avg" | "min" | "max";
interface User extends Row { id: number; name: string; age: number | null; city: string }
const matches = <R extends Row>(r: R, c: Cond<R>): boolean => (Object.entries(c) as [keyof R & string, any][]).every(([k, w]) => {
  const v = r[k];
  if (w === null || typeof w !== "object") return v === w;
  switch (w.op as Op) {
    case "=": return v === w.value;
    case "<": return v !== null && v < w.value;
    case ">": return v !== null && v > w.value;
    case "like": return new RegExp("^" + String(w.value).replace(/%/g, ".*") + "$", "i").test(String(v));
    case "in": return (w.value as unknown[]).includes(v);
  }
});
type Parts<R, S> = { where: Cond<R>[]; order: [keyof R, 1 | -1][]; limit: number; cols: S[] | null };
class Query<R extends Row, S extends keyof R = keyof R> {
  private readonly rows: readonly R[]; private readonly parts: Parts<R, S>;
  private constructor(rows: readonly R[], parts: Parts<R, S>) { this.rows = rows; this.parts = parts; }
  static from<R extends Row>(rows: readonly R[]) { return new Query<R>(rows, { where: [], order: [], limit: Infinity, cols: null }); }
  where(c: Cond<R>) { return new Query<R, S>(this.rows, { ...this.parts, where: [...this.parts.where, c] }); }
  orderBy(k: keyof R, dir: "asc" | "desc" = "asc") { return new Query<R, S>(this.rows, { ...this.parts, order: [...this.parts.order, [k, dir === "asc" ? 1 : -1]] }); }
  limit(n: number) { return new Query<R, S>(this.rows, { ...this.parts, limit: n }); }
  select<K extends keyof R>(...cols: K[]) { return new Query<R, K>(this.rows, { ...this.parts, cols }); }
  all(): Pick<R, S>[] {
    const { where, order, limit, cols } = this.parts;
    const got = this.rows.filter((r) => where.every((w) => matches(r, w))).sort((a, b) => { for (const [k, d] of order) { const [x, y] = [a[k], b[k]]; if (x === y) continue; if (x === null) return 1; if (y === null) return -1; return x < y ? -d : d; } return 0; }).slice(0, limit);
    return cols ? got.map((r) => Object.fromEntries(cols.map((c) => [c, r[c]])) as Pick<R, S>) : got;
  }
  groupBy<K extends keyof R>(k: K, agg: Agg, of: keyof R): Map<R[K], number> {
    const groups = Map.groupBy(this.all() as unknown as R[], (r) => r[k]);
    return new Map([...groups].map(([g, rs]) => { const xs = rs.map((r) => r[of]).filter((x): x is R[keyof R] & number => typeof x === "number"); const sum = xs.reduce((a: number, b) => a + b, 0); return [g, { count: rs.length, sum, avg: xs.length ? sum / xs.length : NaN, min: Math.min(...xs), max: Math.max(...xs) }[agg]]; }));
  }
}
const users: User[] = [
  { id: 1, name: "Ann", age: 31, city: "Oslo" }, { id: 2, name: "Bob", age: null, city: "Rome" },
  { id: 3, name: "Cid", age: 25, city: "Oslo" }, { id: 4, name: "Anders", age: 47, city: "Rome" },
];
const q = Query.from(users);
console.log(q.where({ city: "Oslo" }).all());
console.log(q.where({ age: { op: ">", value: 26 } }).orderBy("age", "desc").select("name", "age").all());
console.log(q.where({ name: { op: "like", value: "an%" } }).select("id").all(), q.orderBy("age").select("name").all().map((r) => r.name));
console.log(q.groupBy("city", "avg", "age"), q.groupBy("city", "count", "id"), q.groupBy("city", "max", "age").get("Rome"));
console.log(q.where({ id: { op: "in", value: [2, 3] } }).orderBy("city").orderBy("id", "desc").limit(1).all());
