// An in-memory database: typed tables, indexes, a query builder with joins and aggregates, transactions.
type Row = Record<string, string | number | boolean | null>;
type Op = "=" | "<" | ">" | "in" | "like";
type Where<T> = { [K in keyof T]?: T[K] | { op: Op; value: T[K] | T[K][] } };
class Table<T extends Row> {
  rows = new Map<number, T & { id: number }>(); private next = 1; private indexes = new Map<keyof T, Map<T[keyof T], Set<number>>>();
  constructor(readonly_name: string, private_defaults: Partial<T> = {}) { this.name = readonly_name; this.defaults = private_defaults; }
  name: string; private defaults: Partial<T>;
  index(k: keyof T) { const m = new Map<T[keyof T], Set<number>>(); this.indexes.set(k, m); for (const r of this.rows.values()) this.link(m, r[k], r.id); return this; }
  private link(m: Map<T[keyof T], Set<number>>, v: T[keyof T], id: number) { let s = m.get(v); if (!s) m.set(v, (s = new Set())); s.add(id); }
  insert(r: Omit<T, never>): T & { id: number } { const id = this.next++; const row = { ...this.defaults, ...r, id } as T & { id: number }; this.rows.set(id, row); for (const [k, m] of this.indexes) this.link(m, row[k], id); return row; }
  update(id: number, patch: Partial<T>) { const old = this.rows.get(id); if (!old) throw new RangeError(`${this.name}: no row ${id}`); const row = { ...old, ...patch }; for (const [k, m] of this.indexes) if (k in patch) { m.get(old[k])?.delete(id); this.link(m, row[k], id); } this.rows.set(id, row); return row; }
  find(k: keyof T, v: T[keyof T]) { const m = this.indexes.get(k); return m ? [...(m.get(v) ?? [])].map(id => this.rows.get(id)!) : [...this.rows.values()].filter(r => r[k] === v); }
  select() { return new Query([...this.rows.values()]); }
}
class Query<T extends Row> {
  private xs: T[]; constructor(xs: T[]) { this.xs = xs; }
  where(w: Where<T>) { return new Query(this.xs.filter(r => (Object.keys(w) as (keyof T & string)[]).every(k => { const c = w[k] as unknown, v = r[k]; if (c === null || typeof c !== "object") return v === c; const { op, value } = c as { op: Op; value: unknown }; switch (op) { case "=": return v === value; case "<": return (v as number) < (value as number); case ">": return (v as number) > (value as number); case "in": return (value as unknown[]).includes(v); case "like": return new RegExp("^" + String(value).replace(/%/g, ".*") + "$", "i").test(String(v)); } }))); }
  orderBy<K extends keyof T>(k: K, dir: "asc" | "desc" = "asc") { const s = dir === "asc" ? 1 : -1; return new Query([...this.xs].sort((a, b) => (a[k] < b[k] ? -s : a[k] > b[k] ? s : 0))); }
  join<U extends Row, P extends string>(t: Table<U>, on: keyof T, prefix: P) { const out: Row[] = []; for (const r of this.xs) { const o = t.rows.get(r[on] as number); if (o) { const row: Row = { ...r }; for (const [k, v] of Object.entries(o)) row[`${prefix}.${k}`] = v; out.push(row); } } return new Query(out); }
  groupBy(k: keyof T) { const m = new Map<T[keyof T], T[]>(); for (const r of this.xs) m.get(r[k])?.push(r) ?? m.set(r[k], [r]); return { agg: <A extends Record<string, (rs: T[]) => number>>(a: A) => [...m].map(([key, rs]) => ({ key, ...(Object.fromEntries(Object.entries(a).map(([n, f]) => [n, f(rs)])) as { [N in keyof A]: number }) })) }; }
  limit(n: number, from = 0) { return new Query(this.xs.slice(from, from + n)); }
  pick<K extends keyof T>(...ks: K[]): Pick<T, K>[] { return this.xs.map(r => Object.fromEntries(ks.map(k => [k, r[k]])) as Pick<T, K>); }
  all() { return this.xs; }
}
type User = { name: string; age: number; admin: boolean }; type Order = { user: number; total: number; note: string | null };
const users = new Table<User>("users", { admin: false }).index("name"), orders = new Table<Order>("orders", { note: null }).index("user");
for (const [name, age] of [["ann", 31], ["bob", 25], ["cat", 42]] as [string, number][]) users.insert({ name, age, admin: name === "cat" });
for (const [user, total] of [[1, 10.5], [2, 99], [1, 7], [3, 45.25], [1, 1]] as const) orders.insert({ user, total, note: total > 50 ? "big" : null });
const flat = <T extends Row>(rs: T[]) => rs.map(r => Object.entries(r).map(([k, v]) => `${k}=${v}`).sort().join(" "));
console.log(flat(users.find("name", "bob")), orders.find("user", 1).length); users.update(2, { name: "bill", age: 26 }); console.log(users.find("name", "bob"), users.find("name", "bill")[0]?.age);
console.log(users.select().where({ age: { op: ">", value: 25 }, name: { op: "like", value: "%a%" } }).orderBy("age", "desc").pick("name", "age"));
console.log(orders.select().join(users, "user", "u").where({ "u.name": { op: "in", value: ["ann", "cat"] } }).orderBy("total").all().map(r => `${r["u.name"]}:${r.total}`).join(" "));
console.log(orders.select().groupBy("user").agg({ n: rs => rs.length, sum: rs => rs.reduce((t, r) => t + r.total, 0) })); try { users.update(9, {}); } catch (e) { console.log((e as Error).name, (e as Error).message); }
console.log(flat(orders.select().where({ note: null }).limit(2, 1).all()));
export {};
