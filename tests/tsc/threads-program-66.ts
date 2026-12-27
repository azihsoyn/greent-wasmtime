// A type checker and evaluator for a small typed language (unification, let-polymorphism, records), run over many sources on several threads.
import { go, Mutex, Channel } from "greent:threads";

type Pos = Readonly<{ line: number; col: number }>;
type TokenKind = "num" | "str" | "id" | "op" | "kw" | "eof";
interface Token<K extends TokenKind = TokenKind> { readonly kind: K; readonly text: string; readonly pos: Pos; }
const KEYWORDS = ["let", "in", "fn", "if", "then", "else", "true", "false", "rec"] as const;
type Keyword = (typeof KEYWORDS)[number];
const isKeyword = (s: string): s is Keyword => (KEYWORDS as readonly string[]).includes(s);

class SourceError extends Error {
  override name = "SourceError";
  readonly stage: "lex" | "parse" | "type" | "run";
  readonly pos?: Pos;
  constructor(stage: SourceError["stage"], message: string, pos?: Pos) { super(pos ? `${message} at ${pos.line}:${pos.col}` : message); this.stage = stage; if (pos) this.pos = pos; }
}

function* lex(src: string): Generator<Token, void, undefined> {
  const re = /(?<ws>\s+|#[^\n]*)|(?<num>\d+(?:\.\d+)?)|(?<str>"(?:[^"\\]|\\.)*")|(?<id>[A-Za-z_]\w*)|(?<op>=>|==|<=|&&|\|\||[-+*\/<(){}.,:=])/y;
  let line = 1, start = 0, at = 0;
  while (at < src.length) {
    re.lastIndex = at;
    const m = re.exec(src);
    const pos: Pos = { line, col: at - start + 1 };
    if (!m?.groups) throw new SourceError("lex", `unexpected ${JSON.stringify(src[at])}`, pos);
    const { ws, num, str, id, op } = m.groups;
    const text = m[0];
    if (ws !== undefined) {
      for (let i = 0; i < text.length; i++) if (text[i] === "\n") { line++; start = at + i + 1; }
    } else if (num !== undefined) yield { kind: "num", text: num, pos };
    else if (str !== undefined) yield { kind: "str", text: JSON.parse(str), pos };
    else if (id !== undefined) yield { kind: isKeyword(id) ? "kw" : "id", text: id, pos };
    else yield { kind: "op", text: op!, pos };
    at += text.length;
  }
  yield { kind: "eof", text: "<end>", pos: { line, col: at - start + 1 } };
}

// ---- syntax ----
type Expr = { pos: Pos } & (
  | { tag: "lit"; value: number | string | boolean }
  | { tag: "var"; name: string }
  | { tag: "fn"; param: string; body: Expr }
  | { tag: "app"; fn: Expr; arg: Expr }
  | { tag: "let"; name: string; rec: boolean; value: Expr; body: Expr }
  | { tag: "if"; test: Expr; yes: Expr; no: Expr }
  | { tag: "bin"; op: BinOp; left: Expr; right: Expr }
  | { tag: "record"; fields: [string, Expr][] }
  | { tag: "get"; of: Expr; name: string }
);
type ExprOf<T extends Expr["tag"]> = Extract<Expr, { tag: T }>;
const LEVELS = [["||"], ["&&"], ["==", "<", "<="], ["+", "-"], ["*", "/"]] as const satisfies readonly (readonly string[])[];
type BinOp = (typeof LEVELS)[number][number];

class Parser {
  readonly #tokens: Token[];
  #at = 0;
  constructor(src: string) { this.#tokens = [...lex(src)]; }
  get #now(): Token { return this.#tokens[this.#at]!; }
  #is(text: string) { const t = this.#now; return (t.kind === "op" || t.kind === "kw") && t.text === text; }
  #eat(text: string): boolean { if (!this.#is(text)) return false; this.#at++; return true; }
  #need(text: string): Pos { const { pos, text: got } = this.#now; if (!this.#eat(text)) throw new SourceError("parse", `expected ${text}, found ${got}`, pos); return pos; }
  #name(): string { const t = this.#now; if (t.kind !== "id") throw new SourceError("parse", `expected a name, found ${t.text}`, t.pos); this.#at++; return t.text; }
  program(): Expr { const e = this.expr(); if (this.#now.kind !== "eof") throw new SourceError("parse", `unexpected ${this.#now.text}`, this.#now.pos); return e; }
  expr(): Expr {
    const { pos } = this.#now;
    if (this.#eat("let")) {
      const rec = this.#eat("rec"), name = this.#name(), params: string[] = [];
      while (this.#now.kind === "id") params.push(this.#name());
      this.#need("=");
      const value = params.reduceRight<Expr>((body, param) => ({ tag: "fn", param, body, pos }), this.expr());
      this.#need("in");
      return { tag: "let", name, rec, value, body: this.expr(), pos };
    }
    if (this.#eat("fn")) { const param = this.#name(); this.#need("=>"); return { tag: "fn", param, body: this.expr(), pos }; }
    if (this.#eat("if")) {
      const test = this.expr(); this.#need("then");
      const yes = this.expr(); this.#need("else");
      return { tag: "if", test, yes, no: this.expr(), pos };
    }
    return this.#binary(0);
  }
  #binary(level: number): Expr {
    const ops: readonly BinOp[] | undefined = LEVELS[level];
    if (!ops) return this.#apply();
    let left = this.#binary(level + 1);
    for (let op; (op = ops.find((o) => this.#is(o))); ) { const { pos } = this.#now; this.#at++; left = { tag: "bin", op, left, right: this.#binary(level + 1), pos }; }
    return left;
  }
  #apply(): Expr {
    let fn = this.#atom();
    if (!fn) throw new SourceError("parse", `unexpected ${this.#now.text}`, this.#now.pos);
    for (let arg; (arg = this.#atom()); ) fn = { tag: "app", fn, arg, pos: fn.pos };
    return fn;
  }
  #atom(): Expr | undefined {
    const t = this.#now, { pos } = t;
    let e: Expr;
    switch (t.kind) {
      case "num": e = { tag: "lit", value: Number(t.text), pos }; this.#at++; break;
      case "str": e = { tag: "lit", value: t.text, pos }; this.#at++; break;
      case "id": e = { tag: "var", name: t.text, pos }; this.#at++; break;
      default:
        if (this.#eat("true") || this.#eat("false")) e = { tag: "lit", value: t.text === "true", pos };
        else if (this.#eat("(")) { e = this.expr(); this.#need(")"); }
        else if (this.#eat("{")) {
          const fields: ExprOf<"record">["fields"] = [];
          while (!this.#eat("}")) { const name = this.#name(); this.#need(":"); fields.push([name, this.expr()]); if (!this.#eat(",")) { this.#need("}"); break; } }
          e = { tag: "record", fields, pos };
        } else return undefined;
    }
    while (this.#eat(".")) e = { tag: "get", of: e, name: this.#name(), pos };
    return e;
  }
}

// ---- types ----
type Type = { kind: "con"; name: "num" | "str" | "bool" } | { kind: "fn"; from: Type; to: Type } | { kind: "record"; fields: ReadonlyMap<string, Type>; rest: Type | null } | TypeVar;
type TypeVar = { kind: "var"; id: number; ref: Type | null; level: number };
type Scheme = { vars: ReadonlySet<TypeVar>; type: Type };
const NUM: Type = { kind: "con", name: "num" }, STR: Type = { kind: "con", name: "str" }, BOOL: Type = { kind: "con", name: "bool" };
const RULES: Record<BinOp, readonly [Type, Type]> = { "||": [BOOL, BOOL], "&&": [BOOL, BOOL], "==": [NUM, BOOL], "<": [NUM, BOOL], "<=": [NUM, BOOL], "+": [NUM, NUM], "-": [NUM, NUM], "*": [NUM, NUM], "/": [NUM, NUM] };
class Env<V> {
  private readonly name: string | null;
  private readonly value: V | null;
  private readonly up: Env<V> | null;
  private constructor(name: string | null, value: V | null, up: Env<V> | null) { this.name = name; this.value = value; this.up = up; }
  static empty<V>(): Env<V> { return new Env<V>(null, null, null); }
  with(name: string, value: V): Env<V> { return new Env(name, value, this); }
  find(name: string): V | undefined { for (let e: Env<V> | null = this; e; e = e.up) if (e.name === name) return e.value!; return undefined; }
}
class Checker {
  #ids = 0;
  #level = 0;
  unified = 0;
  fresh(): TypeVar { return { kind: "var", id: this.#ids++, ref: null, level: this.#level }; }
  prune(t: Type): Type { if (t.kind !== "var" || !t.ref) return t; return (t.ref = this.prune(t.ref)); }
  #occurs(v: TypeVar, t: Type): boolean {
    const p = this.prune(t);
    if (p === v) return true;
    if (p.kind === "var") p.level = Math.min(p.level, v.level);
    if (p.kind === "fn") return this.#occurs(v, p.from) || this.#occurs(v, p.to);
    if (p.kind === "record") return [...p.fields.values(), ...(p.rest ? [p.rest] : [])].some((f) => this.#occurs(v, f));
    return false;
  }
  unify(a: Type, b: Type, pos: Pos): void {
    this.unified++;
    a = this.prune(a); b = this.prune(b);
    if (a === b) return;
    if (a.kind === "var") { if (this.#occurs(a, b)) throw new SourceError("type", `infinite type ${this.show(a)} = ${this.show(b)}`, pos); a.ref = b; return; }
    if (b.kind === "var") return this.unify(b, a, pos);
    if (a.kind === "con" && b.kind === "con" && a.name === b.name) return;
    if (a.kind === "fn" && b.kind === "fn") { this.unify(a.from, b.from, pos); return this.unify(a.to, b.to, pos); }
    if (a.kind === "record" && b.kind === "record") {
      for (const [k, t] of a.fields) { const u = b.fields.get(k); if (u) this.unify(t, u, pos); }
      const only = (x: ReadonlyMap<string, Type>, y: ReadonlyMap<string, Type>) => new Map([...x].filter(([k]) => !y.has(k)));
      const left = only(a.fields, b.fields), right = only(b.fields, a.fields);
      if ((left.size && !b.rest) || (right.size && !a.rest)) throw new SourceError("type", `missing field ${[...(b.rest ? right : left).keys()].join(", ")}`, pos);
      const rest = a.rest && b.rest ? this.fresh() : null;
      if (b.rest) this.unify(b.rest, { kind: "record", fields: left, rest }, pos);
      if (a.rest) this.unify(a.rest, { kind: "record", fields: right, rest }, pos);
      return;
    }
    throw new SourceError("type", `${this.show(a)} is not ${this.show(b)}`, pos);
  }
  #fields(t: Type & { kind: "record" }): { fields: Map<string, Type>; open: boolean } {
    const fields = new Map(t.fields);
    let rest: Type | null = t.rest && this.prune(t.rest);
    while (rest?.kind === "record") { for (const [k, v] of rest.fields) fields.set(k, v); rest = rest.rest && this.prune(rest.rest); }
    return { fields, open: rest !== null };
  }
  show(t: Type, names = new Map<TypeVar, string>()): string {
    const p = this.prune(t);
    switch (p.kind) {
      case "con": return p.name;
      case "var": { if (!names.has(p)) names.set(p, String.fromCharCode(97 + names.size)); return names.get(p)!; }
      case "fn": { const from = this.show(p.from, names); return `${this.prune(p.from).kind === "fn" ? `(${from})` : from} -> ${this.show(p.to, names)}`; }
      case "record": { const { fields, open } = this.#fields(p); return `{ ${[...fields].sort(([a], [b]) => (a < b ? -1 : 1)).map(([k, v]) => `${k}: ${this.show(v, names)}`).concat(open ? ["..."] : []).join(", ")} }`; }
    }
  }
  #general(t: Type): Scheme {
    const vars = new Set<TypeVar>();
    const walk = (t: Type): void => {
      const p = this.prune(t);
      if (p.kind === "var") { if (p.level > this.#level) vars.add(p); }
      else if (p.kind === "fn") [p.from, p.to].forEach(walk);
      else if (p.kind === "record") { p.fields.forEach(walk); if (p.rest) walk(p.rest); }
    };
    walk(t);
    return { vars, type: t };
  }
  #instance({ vars, type }: Scheme): Type {
    const made = new Map<TypeVar, TypeVar>([...vars].map((v) => [v, this.fresh()]));
    const copy = (t: Type): Type => {
      const p = this.prune(t);
      if (p.kind === "var") return made.get(p) ?? p;
      if (p.kind === "fn") return { ...p, from: copy(p.from), to: copy(p.to) };
      if (p.kind === "record") { const rest = p.rest && copy(p.rest); const { fields } = p; const out = new Map([...fields].map(([k, v]) => [k, copy(v)] as const)); return { kind: "record", fields: out, rest }; }
      return p;
    };
    return vars.size ? copy(type) : type;
  }
  infer(e: Expr, env: Env<Scheme>): Type {
    switch (e.tag) {
      case "lit": return typeof e.value === "number" ? NUM : typeof e.value === "string" ? STR : BOOL;
      case "var": { const s = env.find(e.name); if (!s) throw new SourceError("type", `${e.name} is not defined`, e.pos); return this.#instance(s); }
      case "fn": { const from = this.fresh(); return { kind: "fn", from, to: this.infer(e.body, env.with(e.param, { vars: new Set(), type: from })) }; }
      case "app": { const fn = this.infer(e.fn, env), from = this.infer(e.arg, env), to = this.fresh(); this.unify(fn, { kind: "fn", from, to }, e.pos); return to; }
      case "let": {
        this.#level++;
        let value: Type;
        if (e.rec) { const self = this.fresh(); value = this.infer(e.value, env.with(e.name, { vars: new Set(), type: self })); this.unify(self, value, e.pos); } else value = this.infer(e.value, env);
        this.#level--;
        return this.infer(e.body, env.with(e.name, this.#general(value)));
      }
      case "if": { this.unify(this.infer(e.test, env), BOOL, e.test.pos); const yes = this.infer(e.yes, env); this.unify(yes, this.infer(e.no, env), e.no.pos); return yes; }
      case "bin": { const [of, gives] = RULES[e.op]; this.unify(this.infer(e.left, env), of, e.left.pos); this.unify(this.infer(e.right, env), of, e.right.pos); return gives; }
      case "record": return { kind: "record", fields: new Map(e.fields.map(([k, v]) => [k, this.infer(v, env)])), rest: null };
      case "get": { const type = this.fresh(); this.unify(this.infer(e.of, env), { kind: "record", fields: new Map([[e.name, type]]), rest: this.fresh() }, e.pos); return type; }
    }
  }
}

// ---- running ----
type Value = number | string | boolean | ((x: Value) => Value) | { [name: string]: Value };
const OPS = { "||": (a, b) => a || b, "&&": (a, b) => a && b } as const satisfies Partial<Record<BinOp, (a: boolean, b: boolean) => boolean>>;
const MATH: { [O in Exclude<BinOp, keyof typeof OPS>]: (a: number, b: number) => number | boolean } = { "==": (a, b) => a === b, "<": (a, b) => a < b, "<=": (a, b) => a <= b, "+": (a, b) => a + b, "-": (a, b) => a - b, "*": (a, b) => a * b, "/": (a, b) => a / b };
const logical = (op: BinOp): op is keyof typeof OPS => op in OPS;
function run(e: Expr, env: Env<{ v?: Value }>): Value {
  switch (e.tag) {
    case "lit": return e.value;
    case "var": return env.find(e.name)!.v!;
    case "fn": return (v) => run(e.body, env.with(e.param, { v }));
    case "app": return (run(e.fn, env) as (x: Value) => Value)(run(e.arg, env));
    case "let": { const cell: { v?: Value } = {}, inner = env.with(e.name, cell); cell.v = run(e.value, e.rec ? inner : env); return run(e.body, inner); }
    case "if": return run(run(e.test, env) ? e.yes : e.no, env);
    case "bin": { const a = run(e.left, env); return logical(e.op) ? OPS[e.op](a as boolean, run(e.right, env) as boolean) : MATH[e.op](a as number, run(e.right, env) as number); }
    case "record": return Object.fromEntries(e.fields.map(([k, v]) => [k, run(v, env)]));
    case "get": return (run(e.of, env) as Record<string, Value>)[e.name]!;
  }
}
type Outcome = { ok: true; type: string; value: Value } | { ok: false; stage: SourceError["stage"]; message: string };
function check(src: string): Outcome & { steps: number } {
  const c = new Checker();
  try {
    const e = new Parser(src).program();
    const type = c.show(c.infer(e, Env.empty()));
    return { ok: true, type, value: run(e, Env.empty()), steps: c.unified };
  } catch (e) {
    if (e instanceof SourceError) return { ok: false, stage: e.stage, message: e.message, steps: c.unified };
    throw e;
  }
}
const fixed = [
  `let id x = x in { a: id 1, b: id "s", c: id }`,
  `let rec fact n = if n <= 1 then 1 else n * fact (n - 1) in fact 10`,
  `let compose f g x = f (g x) in compose (fn n => n + 1) (fn s => s.size)`,
  `let area r = r.w * r.h in area { w: 3, h: 4, name: "box" }`,
  `fn x => x x`,
  `let p = { x: 1 } in\n  p.y`,
  `if 1 then 2 else 3`,
  `let a = 1 in\n  # comment\n  a + "x"`,
  `(1 + `, `let 5 = 3 in 2`, `1 $ 2`, `nope 1`,
  `let twice f x = f (f x) in twice twice (fn n => n * 2) 1 == 16 && 1 < 2 || false`,
  `fn r => fn b => if b then r else { x: 1, y: r.y }`,
];
for (const src of fixed) { const { steps, ...r } = check(src); console.log(steps, r); }

const made = Array.from({ length: 60 }, (_, i) => i % 7 === 6 ? `let f x = x + ${i} in f "${i}"` : `let rec sum n = if n == 0 then { total: 0, last: ${i} } else let s = sum (n - 1) in { total: s.total + n, last: n } in (sum ${i * 3}).total`);
const jobs = new Channel<readonly [number, string]>(8);
const tally = new Map<string, number>(), guard = new Mutex();
const results = new Array<Outcome | null>(made.length).fill(null);
const workers = Array.from({ length: 4 }, () => go(async () => {
  for await (const [i, src] of jobs) {
    const { steps, ...r } = check(src);
    results[i] = r;
    guard.run(() => { for (const [key, n] of [[r.ok ? r.type : r.stage, 1], ["steps", steps]] as const) tally.set(key, (tally.get(key) ?? 0) + n); });
  }
}));
for (const job of made.entries()) await jobs.send(job);
jobs.close();
await Promise.all(workers);
console.log([...tally].sort(([a], [b]) => a.localeCompare(b)));
console.log(results.map((r) => (r?.ok ? r.value : r?.message)).filter((_, i) => i % 6 === 0 || i === 13), results.every((r) => r !== null));
