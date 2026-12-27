// A spreadsheet: formulas with references and ranges, dependencies, cycles, undo.
type Cell = { raw: string; value: number | string | CellError; deps: Set<string>; ast?: Expr };
type Expr = { op: "num"; n: number } | { op: "str"; s: string } | { op: "ref"; id: string } | { op: "range"; from: string; to: string } | { op: "call"; name: string; args: Expr[] } | { op: "neg"; e: Expr } | { op: Binary; l: Expr; r: Expr };
type Binary = "+" | "-" | "*" | "/" | "^" | "&" | "=" | "<" | ">" | "<>";
class CellError { readonly code: string; constructor(code: "#REF!" | "#DIV/0!" | "#CYCLE!" | "#NAME?" | "#VALUE!" | "#PARSE!") { this.code = code; } toString() { return this.code; } toJSON() { return this.code; } }
const PRECEDENCE = { "=": 1, "<": 1, ">": 1, "<>": 1, "&": 2, "+": 3, "-": 3, "*": 4, "/": 4, "^": 5 } as const satisfies Record<Binary, number>;
class Parser {
  readonly deps = new Set<string>(); private pos = 0; private readonly toks: string[];
  constructor(src: string) { this.toks = src.match(/\s*("(?:[^"]|"")*"|\d+(?:\.\d+)?|[A-Z]+\d+|[A-Z]+|<>|[-+*\/^&=<>(),:])/gy)?.map((t) => t.trim()) ?? []; if (this.toks.join("").length !== src.replace(/\s+(?=(?:[^"]*"[^"]*")*[^"]*$)/g, "").length) throw new CellError("#PARSE!"); }
  private get peek(): string | undefined { return this.toks[this.pos]; }
  private eat(t?: string) { const k = this.toks[this.pos++]; if (k === undefined || (t && k !== t)) throw new CellError("#PARSE!"); return k; }
  parse(): Expr { const e = this.binary(0); if (this.peek !== undefined) throw new CellError("#PARSE!"); return e; }
  private binary(min: number): Expr { let l = this.unary(); for (;;) { const op = this.peek; if (!op || !(op in PRECEDENCE)) return l; const p = PRECEDENCE[op as Binary]; if (p <= min) return l; this.eat(); l = { op: op as Binary, l, r: this.binary(op === "^" ? p - 1 : p) }; } }
  private unary(): Expr { if (this.peek === "-") { this.eat(); return { op: "neg", e: this.unary() }; } return this.atom(); }
  private atom(): Expr {
    const t = this.eat();
    if (t === "(") { const e = this.binary(0); this.eat(")"); return e; }
    if (/^\d/.test(t)) return { op: "num", n: parseFloat(t) };
    if (t[0] === '"') return { op: "str", s: t.slice(1, -1).replaceAll('""', '"') };
    if (/^[A-Z]+\d+$/.test(t)) { if (this.peek !== ":") { this.deps.add(t); return { op: "ref", id: t }; } this.eat(":"); const to = this.eat(); for (const c of cells(t, to)) this.deps.add(c); return { op: "range", from: t, to }; }
    if (/^[A-Z]+$/.test(t)) { this.eat("("); const args: Expr[] = []; if (this.peek !== ")") do args.push(this.binary(0)); while (this.peek === "," && this.eat()); this.eat(")"); return { op: "call", name: t, args }; }
    throw new CellError("#PARSE!");
  }
}
const column = (s: string) => [...s].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0);
const letters = (n: number): string => (n > 0 ? letters(Math.floor((n - 1) / 26)) + String.fromCharCode(65 + ((n - 1) % 26)) : "");
function split(id: string): [number, number] { const m = /^([A-Z]+)(\d+)$/.exec(id); if (!m) throw new CellError("#REF!"); return [column(m[1]), Number(m[2])]; }
function* cells(a: string, b: string) { const [c1, r1] = split(a), [c2, r2] = split(b); for (let r = Math.min(r1, r2); r <= Math.max(r1, r2); r++) for (let c = Math.min(c1, c2); c <= Math.max(c1, c2); c++) yield letters(c) + r; }
type Value = number | string; const flat = (vs: (Value | Value[])[]): Value[] => vs.flat(); const nums = (vs: (Value | Value[])[]) => flat(vs).filter((v): v is number => typeof v === "number");
const FUNCTIONS: { [name: string]: (...args: (Value | Value[])[]) => Value } = { SUM: (...a) => nums(a).reduce((x, y) => x + y, 0), MAX: (...a) => Math.max(...nums(a)), AVG: (...a) => { const n = nums(a); if (!n.length) throw new CellError("#DIV/0!"); return n.reduce((x, y) => x + y) / n.length; }, COUNT: (...a) => nums(a).length, IF: (c, a, b = 0) => (c ? a : b) as Value, LEN: (s) => String(s).length, JOIN: (sep, ...a) => flat(a).filter((x) => x !== "").join(String(sep)) };
class Sheet {
  #cells = new Map<string, Cell>(); #undo: [string, string | undefined][] = []; recalculated = 0;
  set(id: string, raw: string, keep = true): this {
    if (keep) this.#undo.push([id, this.#cells.get(id)?.raw]);
    const cell: Cell = { raw, value: "", deps: new Set() };
    if (raw.startsWith("=")) { try { const p = new Parser(raw.slice(1)); cell.ast = p.parse(); cell.deps = p.deps; } catch (e) { if (!(e instanceof CellError)) throw e; cell.value = e; } }
    else cell.value = raw !== "" && !isNaN(+raw) ? +raw : raw;
    this.#cells.set(id, cell); this.#update(id); return this;
  }
  undo() { const last = this.#undo.pop(); if (!last) return false; const [id, raw] = last; if (raw === undefined) { this.#cells.delete(id); this.#update(id); } else this.set(id, raw, false); return true; }
  get(id: string) { return this.#cells.get(id)?.value ?? ""; }
  #update(start: string) {
    const order: string[] = [], state = new Map<string, "open" | "done">(), cyclic = new Set<string>();
    const users = (id: string) => [...this.#cells].filter(([, c]) => c.deps.has(id)).map(([k]) => k);
    const visit = (id: string, path: string[]): void => { if (state.get(id) === "done") return; if (state.get(id) === "open") { path.slice(path.indexOf(id)).forEach((p) => cyclic.add(p)); return; } state.set(id, "open"); for (const u of users(id)) visit(u, [...path, id]); state.set(id, "done"); order.unshift(id); };
    visit(start, []);
    for (const id of order) { const c = this.#cells.get(id); if (!c?.ast) continue; this.recalculated++; try { if (cyclic.has(id)) throw new CellError("#CYCLE!"); const v = this.#eval(c.ast); c.value = Array.isArray(v) ? v[0] : v; } catch (e) { c.value = e instanceof CellError ? e : new CellError("#VALUE!"); } }
  }
  #eval(e: Expr): Value | Value[] {
    switch (e.op) {
      case "num": return e.n; case "str": return e.s; case "neg": return -this.#number(e.e);
      case "ref": { const v = this.get(e.id); if (v instanceof CellError) throw v; return v; }
      case "range": return [...cells(e.from, e.to)].map((id) => { const v = this.get(id); if (v instanceof CellError) throw v; return v; });
      case "call": { const f = FUNCTIONS[e.name]; if (!f) throw new CellError("#NAME?"); return f(...e.args.map((a) => this.#eval(a))); }
      case "&": return `${this.#eval(e.l)}${this.#eval(e.r)}`; case "=": return +(this.#eval(e.l) === this.#eval(e.r)); case "<>": return +(this.#eval(e.l) !== this.#eval(e.r));
      default: { const l = this.#number(e.l), r = this.#number(e.r); switch (e.op) { case "+": return l + r; case "-": return l - r; case "*": return l * r; case "^": return l ** r; case "<": return +(l < r); case ">": return +(l > r); case "/": if (r === 0) throw new CellError("#DIV/0!"); return l / r; } }
    }
  }
  #number(e: Expr): number { const v = this.#eval(e); if (typeof v === "number") return v; if (v === "") return 0; throw new CellError("#VALUE!"); }
  show(...ids: string[]) { return ids.map((id) => `${id}=${this.get(id)}`).join(" "); }
}
const s = new Sheet().set("A1", "2").set("A2", "3").set("A3", "=A1+A2*2^2^1").set("B1", "=SUM(A1:A3, 10)").set("B2", '=IF(B1>20, "big: "&B1, "small")').set("C1", "=-A1^2 + 7/2").set("C2", "=LEN(B2)=9").set("D1", '=JOIN("-", A1:B2, "a""b")');
console.log(s.show("A3", "B1", "B2", "C1", "C2", "D1")); s.set("A1", "-1"); console.log(s.show("A3", "B1", "B2", "C1", "D1"), s.recalculated);
s.set("A2", "=B1"); console.log(s.show("A2", "A3", "B1", "B2")); console.log(s.undo(), s.show("A2", "A3", "B1", "B2")); s.set("E1", "=1/0").set("E2", "=E1+1").set("E3", "=NOPE(1)").set("E4", '="x"*2').set("E5", "=1+").set("E6", "=AVG(Z1:Z2)").set("AA10", "=COUNT(A1:E3)");
console.log(s.show("E1", "E2", "E3", "E4", "E5", "E6", "AA10"), JSON.stringify([s.get("E1"), s.get("A1")])); let n = 0; while (s.undo()) n++; console.log(n, s.show("A1", "B1")); console.log([...cells("Y1", "AB2")].join());
