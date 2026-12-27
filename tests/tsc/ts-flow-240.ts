// A small query builder with typed rows, joins and an in-memory table.
type Row = Record<string, unknown>;
type Cmp = "=" | "<" | ">" | "in" | "like";
type Cond<T> = { [K in keyof T]?: T[K] | { op: Cmp; value: T[K] | T[K][] | string } };
interface Column<T> { readonly name: string; readonly parse: (raw: string) => T; readonly optional?: boolean }
const col = {
  int: (name: string): Column<number> => ({ name, parse: s => parseInt(s, 10) }),
  text: (name: string): Column<string> => ({ name, parse: s => s }),
  bool: (name: string): Column<boolean> => ({ name, parse: s => s === "true" }),
  date: (name: string): Column<Date> => ({ name, parse: s => new Date(s) }),
};
type Infer<C> = { [K in keyof C]: C[K] extends Column<infer T> ? T : never };
class Table<C extends Record<string, Column<any>>> {
  readonly rows: Infer<C>[] = [];
  readonly name: string;
  readonly columns: C;
  constructor(name: string, columns: C) { this.name = name; this.columns = columns; }
  load(csv: string): this {
    const [head, ...lines] = csv.trim().split("\n");
    const names = head.split(",");
    for (const line of lines) {
      const cells = line.split(",");
      const row = {} as Infer<C>;
      for (const key in this.columns) {
        const c = this.columns[key];
        const at = names.indexOf(c.name);
        if (at >= 0) row[key] = c.parse(cells[at]);
      }
      this.rows.push(row);
    }
    return this;
  }
  query() { return new Query<Infer<C>>(this.rows); }
}
class Query<T extends object> {
  private readonly source: readonly T[];
  private readonly steps: ((rows: readonly T[]) => readonly T[])[] = [];
  constructor(source: readonly T[]) { this.source = source; }
  where(cond: (row: T) => boolean): this { this.steps.push(rows => rows.filter(cond)); return this; }
  orderBy<K extends keyof T>(key: K, dir: "asc" | "desc" = "asc"): this {
    const sign = dir === "asc" ? 1 : -1;
    this.steps.push(rows => [...rows].sort((a, b) => (a[key] < b[key] ? -sign : a[key] > b[key] ? sign : 0)));
    return this;
  }
  limit(n: number): this { this.steps.push(rows => rows.slice(0, n)); return this; }
  all(): T[] { return [...this.steps.reduce((rows, step) => step(rows), this.source)]; }
  groupBy<K extends string | number>(key: (row: T) => K): Map<K, T[]> {
    const out = new Map<K, T[]>();
    for (const r of this.all()) { const k = key(r); const list = out.get(k); if (list) list.push(r); else out.set(k, [r]); }
    return out;
  }
  select<R>(f: (row: T) => R): R[] { return this.all().map(f); }
}
const users = new Table("users", { id: col.int("id"), name: col.text("name"), admin: col.bool("admin"), born: col.date("born") })
  .load("id,name,admin,born\n1,ann,true,1990-01-02\n2,bob,false,1985-05-06\n3,cy,false,2001-12-31");
console.log(users.rows.length, users.name, Object.keys(users.columns));
console.log(users.query().where(u => !u.admin).orderBy("name", "desc").select(u => `${u.id}:${u.name}`));
console.log(users.query().orderBy("born").limit(2).select(u => u.born.getUTCFullYear()));
const groups = users.query().groupBy(u => (u.admin ? "admin" : "user"));
for (const [k, list] of groups) console.log(k, list.map(u => u.name).join("+"));
console.log(users.query().where(u => u.id > 1).all()[0]);
const matches = <T extends Row>(row: T, cond: Cond<T>): boolean => Object.entries(cond).every(([k, c]) => {
  const v = row[k];
  if (c !== null && typeof c === "object" && "op" in c) {
    const { op, value } = c as { op: Cmp; value: unknown };
    switch (op) {
      case "=": return v === value;
      case "<": return (v as number) < (value as number);
      case ">": return (v as number) > (value as number);
      case "in": return (value as unknown[]).includes(v);
      case "like": return new RegExp(`^${String(value).replaceAll("%", ".*")}$`).test(String(v));
    }
  }
  return v === c;
});
const people = [{ id: 1, name: "ann" }, { id: 2, name: "bob" }, { id: 3, name: "abe" }];
console.log(people.filter(p => matches(p, { name: { op: "like", value: "a%" } })), people.filter(p => matches(p, { id: { op: "in", value: [2, 3] } })).length, people.filter(p => matches(p, { id: 2, name: "bob" })));
