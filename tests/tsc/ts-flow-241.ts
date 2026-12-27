// A tokenizer, a Pratt parser and two back ends: an evaluator and a printer.
type Tok = { t: "num"; v: number } | { t: "id"; v: string } | { t: "op"; v: string } | { t: "str"; v: string } | { t: "end" };
type Node_ = { k: "num"; v: number } | { k: "str"; v: string } | { k: "var"; name: string } | { k: "bin"; op: string; l: Node_; r: Node_ } | { k: "un"; op: string; e: Node_ } | { k: "call"; f: Node_; args: Node_[] } | { k: "fn"; params: string[]; body: Node_ } | { k: "if"; c: Node_; a: Node_; b: Node_ } | { k: "let"; name: string; v: Node_; body: Node_ };
function* lex(src: string): Generator<Tok, void, undefined> {
  const re = /\s*(?:(\d+(?:\.\d+)?)|([A-Za-z_]\w*)|"([^"]*)"|(=>|==|<=|>=|&&|\|\||[-+*\/%<>()=,?:!]))/y;
  while (re.lastIndex < src.trimEnd().length) {
    const at = re.lastIndex;
    const m = re.exec(src);
    if (!m) throw new SyntaxError(`unexpected ${JSON.stringify(src[at])} at ${at}`);
    if (m[1] !== undefined) yield { t: "num", v: Number(m[1]) };
    else if (m[2] !== undefined) yield { t: "id", v: m[2] };
    else if (m[3] !== undefined) yield { t: "str", v: m[3] };
    else yield { t: "op", v: m[4] };
  }
  yield { t: "end" };
}
const POWER: { readonly [op: string]: [number, number] } = { "||": [1, 2], "&&": [3, 4], "==": [5, 6], "<": [7, 8], ">": [7, 8], "<=": [7, 8], ">=": [7, 8], "+": [9, 10], "-": [9, 10], "*": [11, 12], "/": [11, 12], "%": [11, 12] };
class Parser {
  #toks: Tok[]; #at = 0;
  constructor(src: string) { this.#toks = [...lex(src)]; }
  get #peek(): Tok { return this.#toks[this.#at]; }
  #next(): Tok { return this.#toks[this.#at++]; }
  #is(v: string): boolean { const p = this.#peek; return (p.t === "op" || p.t === "id") && p.v === v; }
  #eat(v: string): void { if (!this.#is(v)) { const p = this.#peek; throw new SyntaxError(`expected ${v}, got ${p.t === "end" ? "end" : p.v}`); } this.#at++; }
  parse(): Node_ { const e = this.expr(0); if (this.#peek.t !== "end") this.#eat("end"); return e; }
  expr(min: number): Node_ {
    let left = this.prefix();
    for (;;) {
      const p = this.#peek;
      if (p.t !== "op") return left;
      if (p.v === "(") { left = { k: "call", f: left, args: this.args() }; continue; }
      const power = POWER[p.v];
      if (!power || power[0] < min) return left;
      this.#at++;
      left = { k: "bin", op: p.v, l: left, r: this.expr(power[1]) };
    }
  }
  args(): Node_[] { this.#eat("("); const out: Node_[] = []; while (!this.#is(")")) { out.push(this.expr(0)); if (!this.#is(")")) this.#eat(","); } this.#eat(")"); return out; }
  prefix(): Node_ {
    const tok = this.#next();
    switch (tok.t) {
      case "num": return { k: "num", v: tok.v };
      case "str": return { k: "str", v: tok.v };
      case "id":
        if (tok.v === "if") { const c = this.expr(0); this.#eat("then"); const a = this.expr(0); this.#eat("else"); return { k: "if", c, a, b: this.expr(0) }; }
        if (tok.v === "let") { const n = this.#next(); if (n.t !== "id") throw new SyntaxError("name"); this.#eat("="); const v = this.expr(0); this.#eat("in"); return { k: "let", name: n.v, v, body: this.expr(0) }; }
        if (tok.v === "fn") { const params = this.args().map(p => { if (p.k !== "var") throw new SyntaxError("parameter"); return p.name; }); this.#eat("=>"); return { k: "fn", params, body: this.expr(0) }; }
        return { k: "var", name: tok.v };
      case "op":
        if (tok.v === "(") { const e = this.expr(0); this.#eat(")"); return e; }
        if (tok.v === "-" || tok.v === "!") return { k: "un", op: tok.v, e: this.expr(13) };
      // falls through
      default: throw new SyntaxError(`unexpected ${tok.t === "end" ? "end" : tok.v}`);
    }
  }
}
type Value = number | string | boolean | Closure;
type Closure = (...args: Value[]) => Value;
class Env { private readonly vars = new Map<string, Value>(); private readonly up?: Env; constructor(up?: Env) { this.up = up; } get(n: string): Value { const v = this.vars.get(n); if (v !== undefined) return v; if (this.up) return this.up.get(n); throw new ReferenceError(`${n} is not defined`); } with(n: string, v: Value): Env { const e = new Env(this); e.vars.set(n, v); return e; } set(n: string, v: Value) { this.vars.set(n, v); } }
const num = (v: Value): number => { if (typeof v !== "number") throw new TypeError(`${typeof v} is not a number`); return v; };
const BIN: Record<string, (a: Value, b: Value) => Value> = { "+": (a, b) => (typeof a === "string" || typeof b === "string" ? `${a}${b}` : num(a) + num(b)), "-": (a, b) => num(a) - num(b), "*": (a, b) => num(a) * num(b), "/": (a, b) => num(a) / num(b), "%": (a, b) => num(a) % num(b), "<": (a, b) => a < b, ">": (a, b) => a > b, "<=": (a, b) => a <= b, ">=": (a, b) => a >= b, "==": (a, b) => a === b };
function run(n: Node_, env: Env): Value {
  switch (n.k) {
    case "num": case "str": return n.v;
    case "var": return env.get(n.name);
    case "un": return n.op === "-" ? -num(run(n.e, env)) : !run(n.e, env);
    case "bin": if (n.op === "&&") return run(n.l, env) && run(n.r, env); if (n.op === "||") return run(n.l, env) || run(n.r, env); return BIN[n.op](run(n.l, env), run(n.r, env));
    case "if": return run(n.c, env) ? run(n.a, env) : run(n.b, env);
    case "let": { const inner = new Env(env); inner.set(n.name, run(n.v, inner)); return run(n.body, inner); }
    case "fn": return (...args) => run(n.body, n.params.reduce((e, p, i) => e.with(p, args[i]), env));
    case "call": { const f = run(n.f, env); if (typeof f !== "function") throw new TypeError("not a function"); return f(...n.args.map(a => run(a, env))); }
  }
}
const show = (n: Node_): string => { switch (n.k) { case "num": return String(n.v); case "str": return JSON.stringify(n.v); case "var": return n.name; case "un": return n.op + show(n.e); case "bin": return `(${show(n.l)} ${n.op} ${show(n.r)})`; case "call": return `${show(n.f)}(${n.args.map(show).join(", ")})`; case "fn": return `fn (${n.params.join(", ")}) => ${show(n.body)}`; case "if": return `if ${show(n.c)} then ${show(n.a)} else ${show(n.b)}`; case "let": return `let ${n.name} = ${show(n.v)} in ${show(n.body)}`; } };
const globals = new Env(); globals.set("max", (...xs) => Math.max(...xs.map(num))); globals.set("len", (s) => String(s).length);
for (const src of ["1 + 2 * 3 - 4 / 2", "-(1 + 2) * 3", "let f = fn (n) => if n < 2 then 1 else n * f(n - 1) in f(10)", "max(1, len(\"hello\"), 3) + \"!\"", "1 < 2 && !(2 < 1) || x", "(fn (a, b) => a % b)(17, 5)", "1 +", "2 $ 3", "y + 1", "\"a\" * 2", "let k = 3 in k(1)", "(1"]) {
  try { const ast = new Parser(src).parse(); console.log(show(ast), "=", run(ast, globals)); } catch (e) { console.log((e as Error).name, (e as Error).message); }
}
