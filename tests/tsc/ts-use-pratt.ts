// An expression language: lexer with a generator, Pratt parser, printer.
type Token = { t: "num"; v: number } | { t: "id"; v: string } | { t: "op"; v: string } | { t: "end" };
function* lex(s: string): Generator<Token, void, unknown> {
  const re = /\s*(?:(\d+(?:\.\d+)?)|([a-z]\w*)|(\*\*|[-+*/(),]))/gy;
  let m: RegExpExecArray | null;
  while ((m = re.exec(s)) !== null) {
    const [, num, id, op] = m;
    if (num !== undefined) yield { t: "num", v: parseFloat(num) };
    else if (id !== undefined) yield { t: "id", v: id };
    else yield { t: "op", v: op };
  }
  yield { t: "end" };
}
type Node_ = { k: "num"; v: number } | { k: "var"; name: string } | { k: "bin"; op: string; l: Node_; r: Node_ } | { k: "call"; f: string; args: Node_[] };
const power: Record<string, [number, number]> = { "+": [1, 2], "-": [1, 2], "*": [3, 4], "/": [3, 4], "**": [6, 5] };
class Parser {
  #toks: Token[]; #i = 0;
  constructor(src: string) { this.#toks = [...lex(src)]; }
  get #cur(): Token { return this.#toks[this.#i]; }
  #is(v: string): boolean { const c = this.#cur; return c.t === "op" && c.v === v; }
  #eat(v: string) { if (!this.#is(v)) throw new SyntaxError(`expected ${v} at ${this.#i}`); this.#i++; }
  parse(min = 0): Node_ {
    let left = this.#atom();
    for (;;) {
      const c = this.#cur;
      if (c.t !== "op" || !(c.v in power)) return left;
      const [l, r] = power[c.v];
      if (l < min) return left;
      this.#i++;
      left = { k: "bin", op: c.v, l: left, r: this.parse(r) };
    }
  }
  #atom(): Node_ {
    const c = this.#cur; this.#i++;
    if (c.t === "num") return { k: "num", v: c.v };
    if (c.t === "id") {
      if (!this.#is("(")) return { k: "var", name: c.v };
      this.#eat("("); const args: Node_[] = [];
      while (!this.#is(")")) { args.push(this.parse()); if (this.#is(",")) this.#eat(","); }
      this.#eat(")"); return { k: "call", f: c.v, args };
    }
    if (c.t === "op" && c.v === "(") { const e = this.parse(); this.#eat(")"); return e; }
    throw new SyntaxError(`unexpected ${c.t === "end" ? "end" : c.v}`);
  }
}
const fns = { max: Math.max, min: Math.min, sqrt: Math.sqrt } as Record<string, (...xs: number[]) => number>;
const ops: { [op: string]: (a: number, b: number) => number } = { "+": (a, b) => a + b, "-": (a, b) => a - b, "*": (a, b) => a * b, "/": (a, b) => a / b, "**": (a, b) => a ** b };
const run = (n: Node_, env: Map<string, number> = new Map()): number => {
  switch (n.k) {
    case "num": return n.v;
    case "var": return env.get(n.name) ?? NaN;
    case "bin": return ops[n.op](run(n.l, env), run(n.r, env));
    case "call": return fns[n.f](...n.args.map((a) => run(a, env)));
  }
};
const show = (n: Node_): string => n.k === "bin" ? `(${show(n.l)} ${n.op} ${show(n.r)})` : n.k === "call" ? `${n.f}(${n.args.map(show).join(", ")})` : String(n.k === "num" ? n.v : n.name);
for (const src of ["1 + 2 * 3", "2 ** 3 ** 2", "(1 - 2) - x", "max(1, 2 * y, sqrt(16)) / 2", "1 +", "f(1"]) {
  try { const p = new Parser(src).parse(); console.log(show(p), run(p, new Map([["x", 4], ["y", 1.5]]))); }
  catch (e) { console.log((e as Error).name, (e as Error).message); }
}
