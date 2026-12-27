// `pick` and `omit`: which fields there are depends on the keys given.
function pick<T extends object, K extends keyof T>(o: T, ...keys: K[]): Pick<T, K> {
  const r = {} as Pick<T, K>;
  for (const k of keys) r[k] = o[k];
  return r;
}
function omit<T extends object, K extends keyof T>(o: T, keys: readonly K[]): Omit<T, K> {
  const r = { ...o };
  for (const k of keys) delete r[k];
  return r;
}
function without<T extends object>(o: T, ...keys: (keyof T)[]): Partial<T> {
  const r = { ...o };
  for (const k of keys) delete r[k];
  return r;
}
interface User { id: number; name: string; admin: boolean; note?: string }
const u: User = { id: 2 ** 31, name: "ann", admin: true };
const p = pick(u, "name", "id");
console.log(p, p.id + 1, p.name.toUpperCase());
const o = omit(u, ["id", "note"]);
console.log(o, o.name.length, o.admin ? 1 : 2, u);
const w = without(u, "admin", "name");
console.log(w, Object.keys(w), "admin" in w, w.id, w.name);
console.log(JSON.stringify(omit({ a: -0, b: [1], c: null }, ["b"])), pick({ a: 1, b: "x" }, "b").b);
const names: ("id" | "name")[] = u.admin ? ["id"] : ["name"];
console.log(pick(u, ...names), omit(u, names));
const { note, ...rest } = pick({ ...u, note: "n" }, "note", "admin");
console.log(note, rest);
const copy = { ...u };
copy.note = "x";
delete copy.note;
console.log(copy);

// Instances of one function keep what is known of each.
const uniq = <T, K = T>(xs: T[], by: (x: T) => K = (x) => x as unknown as K) => [...new Map(xs.map((x) => [by(x), x])).values()];
console.log(uniq([1, 2, 2, 3]), uniq([{ id: 1, n: "a" }, { id: 1, n: "b" }], (x) => x.id), uniq(["a", "a"]));
