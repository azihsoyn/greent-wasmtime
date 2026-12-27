// A small SQL engine: lexer, parser, planner with indexes, joins, grouping and ordering, run for many queries on several threads.
import { go, Channel } from "greent:threads";

type Scalar = string | number | boolean | null;
type Row = Record<string, Scalar>;
const KEYWORDS = ["select", "from", "where", "join", "on", "group", "by", "order", "limit", "as", "and", "or", "not", "asc", "desc", "is", "null", "in", "like", "having", "between"] as const;
type Keyword = (typeof KEYWORDS)[number];
type Token = { kind: "kw"; value: Keyword; at: number } | { kind: "id" | "str" | "op"; value: string; at: number } | { kind: "num"; value: number; at: number } | { kind: "end"; at: number };
const isKeyword = (s: string): s is Keyword => (KEYWORDS as readonly string[]).includes(s);

class SqlError extends Error {
  override readonly name = "SqlError";
  constructor(message: string, readonly_at: number) { super(`${message} at ${readonly_at}`); }
}

function* lex(src: string): Generator<Token, void> {
  const re = /\s+|(?<num>\d+(?:\.\d+)?)|(?<id>[a-z_][\w.]*)|'(?<str>(?:[^']|'')*)'|(?<op><>|<=|>=|[-+*\/=<>(),%])/giy;
  let at = 0;
  while (at < src.length) {
    re.lastIndex = at;
    const m = re.exec(src);
    if (!m) throw new SqlError(`unexpected ${JSON.stringify(src[at])}`, at);
    const { num, id, str, op } = m.groups ?? {};
    if (num !== undefined) yield { kind: "num", value: Number(num), at };
    else if (id !== undefined) { const low = id.toLowerCase(); yield isKeyword(low) ? { kind: "kw", value: low, at } : { kind: "id", value: id, at }; }
    else if (str !== undefined) yield { kind: "str", value: str.replaceAll("''", "'"), at };
    else if (op !== undefined) yield { kind: "op", value: op, at };
    at = re.lastIndex;
  }
  yield { kind: "end", at };
}

const AGGREGATES = {
  count: { zero: 0, add: (acc: number) => acc + 1 },
  sum: { zero: 0, add: (acc: number, v: number) => acc + v },
  max: { zero: -Infinity, add: (acc: number, v: number) => Math.max(acc, v) },
  min: { zero: Infinity, add: (acc: number, v: number) => Math.min(acc, v) },
} as const satisfies Record<string, { zero: number; add(acc: number, v: number): number }>;
type Aggregate = keyof typeof AGGREGATES;

type Expr =
  | { t: "col"; name: string }
  | { t: "lit"; value: Scalar }
  | { t: "bin"; op: string; l: Expr; r: Expr }
  | { t: "not"; e: Expr }
  | { t: "in"; e: Expr; list: Expr[] }
  | { t: "agg"; fn: Aggregate; arg: Expr | "*" };
interface Select {
  columns: { e: Expr; as: string }[] | "*";
  from: { table: string; alias: string };
  joins: { table: string; alias: string; on: Expr }[];
  where?: Expr;
  groupBy: Expr[];
  having?: Expr;
  orderBy: { e: Expr; desc: boolean }[];
  limit?: number;
}

const show = (e: Expr): string => {
  switch (e.t) {
    case "col": return e.name;
    case "lit": return typeof e.value === "string" ? `'${e.value}'` : String(e.value);
    case "bin": return `(${show(e.l)} ${e.op} ${show(e.r)})`;
    case "not": return `not ${show(e.e)}`;
    case "in": return `${show(e.e)} in (${e.list.map(show).join(", ")})`;
    case "agg": return `${e.fn}(${e.arg === "*" ? "*" : show(e.arg)})`;
  }
};

class Parser {
  readonly #tokens: readonly Token[];
  #pos = 0;
  constructor(src: string) { this.#tokens = [...lex(src)]; }
  get #now(): Token { return this.#tokens[this.#pos]!; }
  #is(value: string): boolean { const t = this.#now; return (t.kind === "kw" || t.kind === "op") && t.value === value; }
  #eat(...values: string[]): boolean {
    const start = this.#pos;
    for (const v of values) { if (!this.#is(v)) { this.#pos = start; return false; } this.#pos++; }
    return true;
  }
  #need(value: string) { if (!this.#eat(value)) throw new SqlError(`expected ${value}`, this.#now.at); }
  #name(): string {
    const t = this.#now;
    if (t.kind !== "id") throw new SqlError("expected a name", t.at);
    this.#pos++;
    return t.value;
  }
  #list<T>(item: () => T): T[] { const out = [item()]; while (this.#eat(",")) out.push(item()); return out; }
  select(): Select {
    this.#need("select");
    const columns: Select["columns"] = this.#eat("*") ? "*" : this.#list(() => { const e = this.#or(); return { e, as: this.#eat("as") ? this.#name() : show(e) }; });
    this.#need("from");
    const source = () => { const table = this.#name(); return { table, alias: this.#now.kind === "id" ? this.#name() : table }; };
    const from = source(), joins: Select["joins"] = [];
    while (this.#eat("join")) { const to = source(); this.#need("on"); joins.push({ ...to, on: this.#or() }); }
    const out: Select = { columns, from, joins, groupBy: [], orderBy: [] };
    if (this.#eat("where")) out.where = this.#or();
    if (this.#eat("group", "by")) out.groupBy = this.#list(() => this.#or());
    if (this.#eat("having")) out.having = this.#or();
    if (this.#eat("order", "by")) out.orderBy = this.#list(() => ({ e: this.#or(), desc: this.#eat("desc") || (this.#eat("asc"), false) }));
    if (this.#eat("limit")) { const t = this.#now; if (t.kind !== "num") throw new SqlError("expected a number", t.at); out.limit = t.value; this.#pos++; }
    if (this.#now.kind !== "end") throw new SqlError("unexpected input", this.#now.at);
    return out;
  }
  #or(): Expr { let l = this.#and(); while (this.#eat("or")) l = { t: "bin", op: "or", l, r: this.#and() }; return l; }
  #and(): Expr { let l = this.#test(); while (this.#eat("and")) l = { t: "bin", op: "and", l, r: this.#test() }; return l; }
  #test(): Expr {
    if (this.#eat("not")) return { t: "not", e: this.#test() };
    const l = this.#sum();
    if (this.#eat("is")) { const no = this.#eat("not"); this.#need("null"); const e: Expr = { t: "bin", op: "is", l, r: { t: "lit", value: null } }; return no ? { t: "not", e } : e; }
    if (this.#eat("in")) { this.#need("("); const list = this.#list(() => this.#sum()); this.#need(")"); return { t: "in", e: l, list }; }
    if (this.#eat("between")) { const lo = this.#sum(); this.#need("and"); return { t: "bin", op: "and", l: { t: "bin", op: ">=", l, r: lo }, r: { t: "bin", op: "<=", l, r: this.#sum() } }; }
    for (const op of ["=", "<>", "<=", ">=", "<", ">", "like"]) if (this.#eat(op)) return { t: "bin", op, l, r: this.#sum() };
    return l;
  }
  #sum(): Expr { let l = this.#product(); for (;;) { const op = ["+", "-"].find((o) => this.#eat(o)); if (!op) return l; l = { t: "bin", op, l, r: this.#product() }; } }
  #product(): Expr { let l = this.#atom(); for (let op; (op = ["*", "/", "%"].find((o) => this.#eat(o))); ) l = { t: "bin", op, l, r: this.#atom() }; return l; }
  #atom(): Expr {
    const t = this.#now;
    this.#pos++;
    switch (t.kind) {
      case "num": case "str": return { t: "lit", value: t.value };
      case "kw": if (t.value === "null") return { t: "lit", value: null }; break;
      case "op": if (t.value === "(") { const e = this.#or(); this.#need(")"); return e; } break;
      case "id": {
        const fn = t.value.toLowerCase();
        if (!this.#eat("(")) return { t: "col", name: t.value };
        if (!(fn in AGGREGATES)) throw new SqlError(`no function ${t.value}`, t.at);
        const arg = this.#eat("*") ? "*" : this.#or();
        this.#need(")");
        return { t: "agg", fn: fn as Aggregate, arg };
      }
    }
    throw new SqlError(`unexpected ${t.kind === "end" ? "end" : t.value}`, t.at);
  }
}

const compare = (a: Scalar, b: Scalar): number => (a === b ? 0 : a === null ? -1 : b === null ? 1 : typeof a === "string" && typeof b === "string" ? (a < b ? -1 : 1) : Number(a) - Number(b));
type Group = readonly Row[];
function evaluate(e: Expr, row: Row, group?: Group): Scalar {
  switch (e.t) {
    case "lit": return e.value;
    case "col": {
      if (e.name in row) return row[e.name]!;
      const found = Object.keys(row).filter((k) => k.endsWith(`.${e.name}`));
      if (found.length !== 1) throw new SqlError(`${found.length ? "ambiguous" : "unknown"} column ${e.name}`, -1);
      return row[found[0]!]!;
    }
    case "not": { const v = evaluate(e.e, row, group); return v === null ? null : !v; }
    case "in": { const v = evaluate(e.e, row, group); return e.list.some((x) => evaluate(x, row, group) === v); }
    case "agg": {
      const { zero, add } = AGGREGATES[e.fn], arg = e.arg;
      const values = (group ?? [row]).map((r) => (arg === "*" ? 1 : evaluate(arg, r))).filter((v): v is number => v !== null);
      return values.reduce((acc, v) => add(acc, v), zero as number);
    }
    case "bin": {
      const l = evaluate(e.l, row, group);
      if (e.op === "and") return l ? evaluate(e.r, row, group) : l;
      if (e.op === "or") return l || evaluate(e.r, row, group);
      const r = evaluate(e.r, row, group);
      if (e.op === "is") return l === r;
      if (l === null || r === null) return null;
      switch (e.op) {
        case "=": return l === r;
        case "<>": return l !== r;
        case "<": return compare(l, r) < 0;
        case ">": return compare(l, r) > 0;
        case "<=": return compare(l, r) <= 0;
        case ">=": return compare(l, r) >= 0;
        case "+": return typeof l === "string" || typeof r === "string" ? `${l}${r}` : Number(l) + Number(r);
        case "-": return Number(l) - Number(r);
        case "*": return Number(l) * Number(r);
        case "/": return Number(l) / Number(r);
        case "%": return Number(l) % Number(r);
        case "like": return new RegExp(`^${String(r).replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replaceAll("%", ".*").replaceAll("_", ".")}$`, "i").test(String(l));
        default: throw new SqlError(`no operator ${e.op}`, -1);
      }
    }
  }
}

class Database {
  readonly #tables = new Map<string, { rows: Row[]; indexes: Map<string, Map<Scalar, Row[]>> }>();
  create(name: string, rows: Row[], ...indexed: string[]): this {
    const indexes = new Map(indexed.map((c) => [c, Map.groupBy(rows, (r) => r[c] ?? null)] as const));
    this.#tables.set(name, { rows, indexes });
    return this;
  }
  #scan(table: string) { return this.#tables.get(table) ?? (() => { throw new SqlError(`no table ${table}`, -1); })(); }
  #prefix(alias: string, r: Row): Row { return Object.fromEntries(Object.entries(r).map(([k, v]) => [`${alias}.${k}`, v])); }
  query(sql: string): { rows: Row[]; plan: string[] } {
    const q = new Parser(sql).select(), plan: string[] = [];
    let rows = this.#scan(q.from.table).rows.map((r) => this.#prefix(q.from.alias, r));
    plan.push(`scan ${q.from.table}`);
    for (const { table, alias, on } of q.joins) {
      const { rows: right, indexes } = this.#scan(table);
      const sides = on.t === "bin" && on.op === "=" && on.l.t === "col" && on.r.t === "col" ? [on.l.name, on.r.name] : undefined;
      const mine = sides?.find((s) => s.startsWith(`${alias}.`)), other = sides?.find((s) => s !== mine);
      const index = mine && indexes.get(mine.slice(alias.length + 1));
      plan.push(index ? `index ${table}.${mine.split(".")[1]}` : `loop ${table}`);
      rows = rows.flatMap((l) => (index && other ? index.get(l[other] ?? null) ?? [] : right).map((r) => ({ ...l, ...this.#prefix(alias, r) })).filter((r) => evaluate(on, r)));
    }
    const { where, having, columns } = q;
    if (where) rows = rows.filter((r) => evaluate(where, r) === true);
    const grouped = q.groupBy.length > 0 || (columns !== "*" && columns.some((c) => c.e.t === "agg"));
    let groups: Group[] = grouped ? [...Map.groupBy(rows, (r) => JSON.stringify(q.groupBy.map((e) => evaluate(e, r)))).values()] : rows.map((r) => [r]);
    if (grouped) plan.push(`group ${groups.length}`);
    if (having) groups = groups.filter((g) => evaluate(having, g[0]!, g));
    const project = (g: Group): Row => (columns === "*" ? { ...g[0]! } : Object.fromEntries(columns.map(({ e, as }) => [as, evaluate(e, g[0]!, g)])));
    const keyed = groups.map((g) => { const out = project(g); return { out, keys: q.orderBy.map(({ e }) => (e.t === "col" && e.name in out ? out[e.name]! : evaluate(e, g[0]!, g))) }; });
    keyed.sort((a, b) => { for (const [i, { desc }] of q.orderBy.entries()) { const c = compare(a.keys[i]!, b.keys[i]!); if (c) return desc ? -c : c; } return 0; });
    return { rows: keyed.slice(0, q.limit).map((k) => k.out), plan };
  }
}

const cities = ["Oslo", "Kyoto", "Lima", "Accra"] as const;
const people: Row[] = Array.from({ length: 60 }, (_, i) => ({ id: i, name: `p${i}`, city: i % 7 === 0 ? null : cities[i % cities.length]!, age: 18 + ((i * 37) % 50) }));
const orders: Row[] = Array.from({ length: 300 }, (_, i) => ({ id: i, person: (i * 13) % 60, amount: ((i * 97) % 500) / 4, paid: i % 3 !== 0 }));
const db = new Database().create("people", people, "id").create("orders", orders, "person");

const QUERIES = [
  "select name, age from people where city = 'Kyoto' and age between 30 and 50 order by age desc, name limit 4",
  "select p.city as city, count(*) as n, sum(o.amount) as total from people p join orders o on o.person = p.id where o.paid group by p.city having count(*) > 20 order by total desc",
  "select count(*) from people where city is null",
  "select name || 'x' from people",
  "select * from orders where id in (1, 2, 1 + 2) and not paid",
  "select p.name as who, max(o.amount) - min(o.amount) as spread from orders o join people p on p.id = o.person group by p.name order by spread desc, who limit 3",
  "select nope from people limit 1",
  "select a.name, b.name from people a join people b on a.age = b.age and a.id < b.id order by a.id limit 2",
  "select name from people where name like 'p_5' order by id",
  "select 'it''s' as s, 7 % 4 * 2 - 1 as n from people limit 1",
];
type Answer = { i: number } & ({ ok: true; rows: Row[]; plan: string[] } | { ok: false; error: string });
const answer = (i: number): Answer => {
  try { return { i, ok: true, ...db.query(QUERIES[i]!) }; } catch (e) { if (e instanceof SqlError) return { i, ok: false, error: `${e.name}: ${e.message}` }; throw e; }
};
const results = new Channel<Answer>(4);
const workers = [0, 1, 2].map((w) => go(async () => { for (let i = w; i < QUERIES.length; i += 3) await results.send(answer(i)); }));
const all: Answer[] = [];
for (let n = 0; n < QUERIES.length; n++) { const r = await results.recv(); if (!r.done) all.push(r.value); }
await Promise.all(workers);
for (const r of all.toSorted((a, b) => a.i - b.i)) console.log(r.i, r.ok ? r.plan.join(" > ") : r.error, r.ok ? r.rows : "");
