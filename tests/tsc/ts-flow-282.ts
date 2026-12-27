// A small ORM-like query layer: tables with typed columns, a query builder, joins, aggregates, a transaction log.
type Col = "int" | "text" | "bool" | "json"; type Schema = Record<string, Col | `${Col}?`>;
type Val<C> = C extends "int" ? number : C extends "text" ? string : C extends "bool" ? boolean : C extends "json" ? unknown : C extends `${infer B}?` ? Val<B> | null : never;
type Row<S extends Schema> = { [K in keyof S]: Val<S[K]> }; type Op = "=" | "<" | ">" | "like" | "in";
interface Change { table: string; kind: "insert" | "update" | "delete"; before?: Record<string, unknown>; after?: Record<string, unknown> }
class Table<S extends Schema> {
  rows: Row<S>[] = []; readonly name: string; readonly schema: S; readonly log: Change[];
  constructor(name: string, schema: S, log: Change[]) { this.name = name; this.schema = schema; this.log = log; }
  insert(...rows: Row<S>[]) { for (const r of rows) { this.#check(r); this.rows.push({ ...r }); this.log.push({ table: this.name, kind: "insert", after: { ...r } }); } return this; }
  #check(r: Partial<Row<S>>) { for (const [k, v] of Object.entries(r)) { const c = this.schema[k]; if (!c) throw new TypeError(`${this.name}.${k}: no column`); const base = c.replace("?", ""), ok = v === null ? c.endsWith("?") : base === "int" ? Number.isInteger(v) : base === "text" ? typeof v === "string" : base === "bool" ? typeof v === "boolean" : true; if (!ok) throw new TypeError(`${this.name}.${k}: ${JSON.stringify(v)} is not ${c}`); } }
  where<K extends keyof S & string>(col: K, op: Op, value: unknown) { return new Query<S>(this, []).where(col, op, value); }
  all() { return new Query<S>(this, []); }
}
type Test = (r: Record<string, unknown>) => boolean;
const like = (p: string) => new RegExp(`^${p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/%/g, ".*").replace(/_/g, ".")}$`, "i");
class Query<S extends Schema> {
  #order?: { col: string; dir: 1 | -1 }; #limit = Infinity; #skip = 0; private readonly table: Table<S>; private readonly tests: readonly Test[];
  constructor(table: Table<S>, tests: readonly Test[]) { this.table = table; this.tests = tests; }
  where<K extends keyof S & string>(col: K, op: Op, value: unknown): Query<S> {
    const test: Test = op === "in" ? r => (value as unknown[]).includes(r[col]) : op === "like" ? (re => (r: Record<string, unknown>) => re.test(String(r[col])))(like(String(value))) : op === "=" ? r => r[col] === value : r => { const v = r[col]; return typeof v === "number" && typeof value === "number" && (op === "<" ? v < value : v > value); };
    const q = new Query<S>(this.table, [...this.tests, test]); q.#order = this.#order; q.#limit = this.#limit; q.#skip = this.#skip; return q;
  }
  orderBy(col: keyof S & string, dir: "asc" | "desc" = "asc") { this.#order = { col, dir: dir === "asc" ? 1 : -1 }; return this; }
  page(n: number, size: number) { this.#skip = n * size; this.#limit = size; return this; }
  get(): Row<S>[] { let out = this.table.rows.filter(r => this.tests.every(t => t(r))); const o = this.#order; if (o) out = out.toSorted((a, b) => { const x = a[o.col] as string | number | null, y = b[o.col] as string | number | null; return x === y ? 0 : x === null ? 1 : y === null ? -1 : (x < y ? -1 : 1) * o.dir; }); return out.slice(this.#skip, this.#skip + this.#limit); }
  update(patch: Partial<Row<S>>): number { const hit = this.get(); for (const r of hit) { const before = { ...r }; Object.assign(r, patch); this.table.log.push({ table: this.table.name, kind: "update", before, after: { ...r } }); } return hit.length; }
  delete(): number { const hit = new Set(this.get()); this.table.rows = this.table.rows.filter(r => !hit.has(r) || (this.table.log.push({ table: this.table.name, kind: "delete", before: { ...r } }), false)); return hit.size; }
  group<K extends keyof S & string>(col: K): Map<Row<S>[K], Row<S>[]> { const m = new Map<Row<S>[K], Row<S>[]>(); for (const r of this.get()) { const g = m.get(r[col]); if (g) g.push(r); else m.set(r[col], [r]); } return m; }
}
const log: Change[] = []; const users = new Table("users", { id: "int", name: "text", age: "int?", tags: "json" }, log), posts = new Table("posts", { id: "int", user: "int", title: "text", live: "bool" }, log);
users.insert({ id: 1, name: "Ann", age: 31, tags: ["a"] }, { id: 2, name: "Bob", age: null, tags: [] }, { id: 3, name: "Cy", age: 25, tags: { x: 1 } }); posts.insert({ id: 1, user: 1, title: "Hi there", live: true }, { id: 2, user: 1, title: "Draft", live: false }, { id: 3, user: 3, title: "hi again", live: true });
console.log(users.all().orderBy("age").get().map(u => u.name), users.where("age", ">", 26).get()); console.log(posts.where("title", "like", "hi%").where("live", "=", true).get().map(p => p.id), users.where("id", "in", [1, 3]).orderBy("name", "desc").page(0, 1).get()[0]?.name);
console.log(users.where("name", "=", "Bob").update({ age: 40 }), users.rows[1]); console.log(posts.where("live", "=", false).delete(), posts.rows.length); for (const [u, ps] of posts.all().group("user")) console.log(u, ps.map(p => p.title));
try { users.insert({ id: 1.5, name: "X", age: 1, tags: null }); } catch (e) { console.log((e as Error).message); } console.log(log.map(c => `${c.table}:${c.kind}`), log.find(c => c.kind === "update"));
