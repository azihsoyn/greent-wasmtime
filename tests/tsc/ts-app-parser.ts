// A tokenizer, a Pratt parser and an evaluator.
type Tok = { t: "num"; v: number } | { t: "id"; v: string } | { t: "op"; v: string } | { t: "eof" };
type Expr =
  | { type: "Num"; value: number }
  | { type: "Var"; name: string }
  | { type: "Un"; op: "-" | "!"; arg: Expr }
  | { type: "Bin"; op: string; left: Expr; right: Expr }
  | { type: "Call"; fn: string; args: Expr[] }
  | { type: "Cond"; test: Expr; yes: Expr; no: Expr };
const PREC: Readonly<Record<string, number>> = { "?": 1, "||": 2, "&&": 3, "==": 4, "<": 5, ">": 5, "+": 6, "-": 6, "*": 7, "/": 7, "%": 7, "^": 8 };
function* lex(src: string): Generator<Tok, void, unknown> {
  const re = /\s*(?:(\d+(?:\.\d+)?)|([A-Za-z_]\w*)|(\|\||&&|==|[-+*\/%^<>?:(),!]))/y;
  while (re.lastIndex < src.trimEnd().length) {
    const at = re.lastIndex;
    const m = re.exec(src);
    if (!m) throw new SyntaxError(`unexpected ${JSON.stringify(src[at])} at ${at}`);
    const [, num, id, op] = m;
    if (num !== undefined) yield { t: "num", v: Number(num) };
    else if (id !== undefined) yield { t: "id", v: id };
    else yield { t: "op", v: op };
  }
  yield { t: "eof" };
}
class Parser {
  #toks: Tok[]; #i = 0;
  constructor(src: string) { this.#toks = [...lex(src)]; }
  #peek() { return this.#toks[this.#i]; }
  #eat(op: string) { const t = this.#peek(); if (t.t !== "op" || t.v !== op) throw new SyntaxError(`expected ${op}`); this.#i++; }
  #is(op: string) { const t = this.#peek(); return t.t === "op" && t.v === op; }
  parse(): Expr { const e = this.expr(0); if (this.#peek().t !== "eof") throw new SyntaxError("trailing input"); return e; }
  private expr(min: number): Expr {
    let left = this.atom();
    for (;;) {
      const t = this.#peek();
      if (t.t !== "op") break;
      const p = PREC[t.v] ?? 0;
      if (p === 0 || p < min) break;
      this.#i++;
      if (t.v === "?") { const yes = this.expr(0); this.#eat(":"); left = { type: "Cond", test: left, yes, no: this.expr(p) }; continue; }
      left = { type: "Bin", op: t.v, left, right: this.expr(t.v === "^" ? p : p + 1) };
    }
    return left;
  }
  private atom(): Expr {
    const t = this.#toks[this.#i++];
    switch (t.t) {
      case "num": return { type: "Num", value: t.v };
      case "id": {
        if (!this.#is("(")) return { type: "Var", name: t.v };
        this.#eat("(");
        const args: Expr[] = [];
        while (!this.#is(")")) { args.push(this.expr(0)); if (this.#is(",")) this.#eat(","); }
        this.#eat(")");
        return { type: "Call", fn: t.v, args };
      }
      case "op":
        if (t.v === "(") { const e = this.expr(0); this.#eat(")"); return e; }
        if (t.v === "-" || t.v === "!") return { type: "Un", op: t.v, arg: this.expr(8) };
    }
    throw new SyntaxError("unexpected " + ("v" in t ? t.v : t.t));
  }
}
const fns: Record<string, (...xs: number[]) => number> = { max: Math.max, min: (...xs) => Math.min(...xs), sqrt: Math.sqrt, sum: (...xs) => xs.reduce((a, b) => a + b, 0) };
const run = (e: Expr, env: Record<string, number> = {}): number => {
  switch (e.type) {
    case "Num": return e.value;
    case "Var": { if (!(e.name in env)) throw new ReferenceError(e.name); return env[e.name]; }
    case "Un": return e.op === "-" ? -run(e.arg, env) : +!run(e.arg, env);
    case "Cond": return run(e.test, env) ? run(e.yes, env) : run(e.no, env);
    case "Call": return fns[e.fn](...e.args.map((a) => run(a, env)));
    case "Bin": {
      const [l, r] = [run(e.left, env), run(e.right, env)];
      const ops: Record<string, () => number> = { "+": () => l + r, "-": () => l - r, "*": () => l * r, "/": () => l / r, "%": () => l % r, "^": () => l ** r, "<": () => +(l < r), ">": () => +(l > r), "==": () => +(l === r), "&&": () => l && r, "||": () => l || r };
      return ops[e.op]();
    }
  }
};
for (const src of ["1 + 2 * 3", "2 ^ 3 ^ 2", "-(4 - 6) * x", "max(1, x, 3) + sum()", "x > 3 ? sqrt(16) : 0", "1 +", "1 $ 2", "y", "(1", "!0 + 10 % 4"]) {
  try { console.log(src, "=>", run(new Parser(src).parse(), { x: 5 })); }
  catch (e) { console.log(src, "!!", (e as Error).name, (e as Error).message); }
}
console.log(JSON.stringify(new Parser("a*-b").parse()));
