// What callbacks give that may be missing, guards with a literal, pairs with null, and tables of any type.
import path, { posix } from "node:path";

type Awaitable<T> = T | Promise<T>;
const orNull = <T>(f: () => T | null): T | null => f();
console.log(orNull(() => 3), orNull(() => "x"), orNull((): number | null => null));
const later = async <T>(f: () => T | Promise<T> | undefined): Promise<T | undefined> => f();
console.log(await later(() => 3), await later(async () => "x"));
interface Plugin {
  load?(id: string): Awaitable<string | null>;
}
const firstOf = async <T>(plugins: readonly Plugin[], f: (p: Plugin) => Awaitable<T | null | undefined> | undefined): Promise<T | undefined> => {
  for (const p of plugins) {
    const r = await f(p);
    if (r != null) return r;
  }
  return undefined;
};
const plugins: Plugin[] = [{}, { load: () => null }, { load: async (id) => (id === "a" ? "A" : null) }, { load: (id) => id + "!" }];
console.log(await firstOf(plugins, (p) => p.load?.("a")), await firstOf(plugins, (p) => p.load?.("b")), await firstOf([], (p) => p.load?.("c")));

type Token = { kind: "word"; text: string } | { kind: "mark" | "end"; text: string } | { kind: "string"; text: string; value: string };
const is = <K extends Token["kind"]>(t: Token | undefined, kind: K, text?: string): t is Extract<Token, { kind: K }> =>
  t?.kind === kind && (text === undefined || t.text === text);
const tokens: Token[] = [{ kind: "string", text: '"s"', value: "s" }, { kind: "word", text: "w" }];
const valueOf = (t: Token | undefined): string => (is(t, "string") ? t.value : is(t, "word", "w") ? t.text : "none");
console.log(tokens.map(valueOf), valueOf(tokens[5]), valueOf({ kind: "end", text: "" }));

type Cell = string | number | null;
const empty: Record<string, Cell> = Object.fromEntries(["a", "b"].map((k) => [k, null]));
empty["a"] = 1;
console.log(empty, new Map(["x", "y"].map((k) => [k, null])));
const compare = (a: Cell, b: Cell) => (a === b ? 0 : a === null ? -1 : b === null ? 1 : a < b ? -1 : 1);
const least = (cells: Cell[], distinct: boolean): Cell => {
  let there = cells.filter((c) => c !== null);
  if (distinct) there = [...new Set(there)];
  if (there.length === 0) return null;
  return there.reduce((a, b) => (compare(a, b) < 0 ? a : b));
};
console.log(least([3, null, 1, 1], true), least(["b", "a"], false), least([null], true));

class Table<R extends Record<string, Cell>> {
  readonly name: string;
  readonly rows: R[] = [];
  constructor(name: string) {
    this.name = name;
  }
  insert(...rows: R[]): this {
    this.rows.push(...rows);
    return this;
  }
}
const tables = new Map<string, Table<any>>();
const make = <R extends Record<string, Cell>>(name: string): Table<R> => {
  const t = new Table<R>(name);
  tables.set(name, t);
  return t;
};
const users = make<{ id: number; name: string }>("users").insert({ id: 1, name: "ann" });
make<{ n: number | null }>("numbers").insert({ n: null }, { n: 2 });
users.insert({ id: 2, name: "bob" });
console.log([...tables.values()].map((t) => `${t.name} ${t.rows.length}`), users.rows[1]!.name.toUpperCase(), tables.get("numbers")?.rows);
console.log(posix.join("a", "..", "b"), path.posix.basename("/x/y.ts", ".ts"));
