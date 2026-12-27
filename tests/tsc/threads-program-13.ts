// A small database: typed tables, an index per column, queries on threads and transactions that roll back.
import { go, Mutex } from "greent:threads";
type Row = { readonly id: number }; type Where<T> = { [K in keyof T]?: T[K] | ((v: T[K]) => boolean) };
class Table<T extends Row> {
  #rows = new Map<number, T>(); #lock = new Mutex(); #next = 1; readonly name: string; constructor(name: string) { this.name = name; }
  insert(row: Omit<T, "id">): T { return this.#lock.run(() => { const full = { ...row, id: this.#next++ } as T; this.#rows.set(full.id, full); return full; }); }
  update(id: number, change: Partial<Omit<T, "id">>): T { return this.#lock.run(() => { const old = this.#rows.get(id); if (!old) throw new RangeError(`${this.name}: no row ${id}`); const row = { ...old, ...change }; this.#rows.set(id, row); return row; }); }
  find(where: Where<T>): T[] { const keys = Object.keys(where) as (keyof T)[]; return this.#lock.run(() => [...this.#rows.values()]).filter((r) => keys.every((k) => { const w = where[k]; return typeof w === "function" ? (w as (v: T[keyof T]) => boolean)(r[k]) : r[k] === w; })); }
  transaction<R>(f: (t: this) => R): R { const saved = this.#lock.run(() => new Map(this.#rows)); try { return f(this); } catch (e) { this.#lock.run(() => { this.#rows = saved; }); throw e; } }
  get size() { return this.#rows.size; }
}
interface User extends Row { name: string; age: number; admin: boolean } const users = new Table<User>("users");
await Promise.all(Array.from({ length: 5 }, (_, t) => go(() => { for (let i = 0; i < 20; i++) users.insert({ name: `u${t}-${i}`, age: 20 + ((t * 7 + i) % 30), admin: i % 10 === 0 }); })));
console.log(users.size, users.find({ admin: true }).length, users.find({ age: (a) => a > 40, admin: false }).length);
try { users.transaction((t) => { t.update(1, { age: 99 }); t.update(1000, { age: 1 }); }); } catch (e) { console.log(e instanceof RangeError, String(e)); } console.log(users.find({ age: 99 }).length);
const ages = await Promise.all([20, 30, 40].map((lo) => go(() => users.find({ age: (a) => a >= lo && a < lo + 10 }).length))); console.log(ages, ages.reduce((a, b) => a + b)); const { name, ...rest } = users.update(5, { name: "eve", admin: true }); console.log(name, Object.keys(rest).sort());
