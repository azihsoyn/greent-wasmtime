// A type checker for a small lambda calculus: inference with unification, let-polymorphism and pretty printing.
type Expr = | { k: "var"; name: string } | { k: "num"; n: number } | { k: "bool"; b: boolean } | { k: "lam"; param: string; body: Expr } | { k: "app"; f: Expr; x: Expr } | { k: "let"; name: string; value: Expr; body: Expr } | { k: "if"; c: Expr; t: Expr; e: Expr };
type Type = TVar | TCon; interface TVar { k: "tv"; id: number; ref: Type | null; level: number } interface TCon { k: "con"; name: string; args: Type[] }
type Scheme = { vars: number[]; type: Type };
const tokens = (s: string): string[] => s.match(/\\|->|=|\(|\)|[A-Za-z_]\w*|\d+|[+*<]/g) ?? [];
class Parser {
  private i = 0; private readonly ts: string[]; constructor(src: string) { this.ts = tokens(src); }
  private get cur(): string | undefined { return this.ts[this.i]; }
  private eat(t: string): void { if (this.cur !== t) throw new SyntaxError(`expected ${t}, got ${this.cur ?? "end"}`); this.i++; }
  private name(): string { const t = this.cur; if (t === undefined || !/^[A-Za-z_]/.test(t)) throw new SyntaxError(`expected a name, got ${t}`); this.i++; return t; }
  parse(): Expr { const e = this.expr(); if (this.cur !== undefined) throw new SyntaxError(`unexpected ${this.cur}`); return e; }
  private expr(): Expr {
    switch (this.cur) {
      case "\\": { this.i++; const ps: string[] = []; while (this.cur !== "->") ps.push(this.name()); this.eat("->"); return ps.reduceRight<Expr>((body, param) => ({ k: "lam", param, body }), this.expr()); }
      case "let": { this.i++; const name = this.name(); this.eat("="); const value = this.expr(); this.eat("in"); return { k: "let", name, value, body: this.expr() }; }
      case "if": { this.i++; const c = this.expr(); this.eat("then"); const t = this.expr(); this.eat("else"); return { k: "if", c, t, e: this.expr() }; }
      default: return this.binary(0);
    }
  }
  private static readonly ops: Record<string, number> = { "<": 1, "+": 2, "*": 3 };
  private binary(min: number): Expr { let l = this.app(); for (let op = this.cur; op !== undefined && Parser.ops[op] > min; op = this.cur) { this.i++; const r = this.binary(Parser.ops[op]); l = { k: "app", f: { k: "app", f: { k: "var", name: op }, x: l }, x: r }; } return l; }
  private app(): Expr { let f = this.atom(); if (!f) throw new SyntaxError(`unexpected ${this.cur ?? "end"}`); for (let x = this.atom(); x; x = this.atom()) f = { k: "app", f, x }; return f; }
  private atom(): Expr | null { const t = this.cur; if (t === undefined || ["then", "else", "in", ")"].includes(t)) return null; if (t === "(") { this.i++; const e = this.expr(); this.eat(")"); return e; } if (/^\d/.test(t)) { this.i++; return { k: "num", n: +t }; } if (t === "true" || t === "false") { this.i++; return { k: "bool", b: t === "true" }; } return /^[A-Za-z_]/.test(t) ? { k: "var", name: this.name() } : null; }
}
const con = (name: string, ...args: Type[]): Type => ({ k: "con", name, args }); const Int = con("Int"), Bool = con("Bool"), fn = (a: Type, b: Type) => con("->", a, b);
class Checker {
  #next = 0; #level = 0;
  fresh(): TVar { return { k: "tv", id: this.#next++, ref: null, level: this.#level }; }
  prune(t: Type): Type { if (t.k === "tv" && t.ref) return (t.ref = this.prune(t.ref)); return t; }
  occurs(v: TVar, t: Type): boolean { t = this.prune(t); if (t.k === "tv") { if (t === v) return true; t.level = Math.min(t.level, v.level); return false; } return t.args.some(a => this.occurs(v, a)); }
  unify(a: Type, b: Type): void { a = this.prune(a); b = this.prune(b); if (a === b) return; if (a.k === "tv") { if (this.occurs(a, b)) throw new TypeError(`infinite type ${show(a)} = ${show(b)}`); a.ref = b; } else if (b.k === "tv") this.unify(b, a); else { if (a.name !== b.name || a.args.length !== b.args.length) throw new TypeError(`${show(a)} is not ${show(b)}`); a.args.forEach((x, i) => this.unify(x, (b as TCon).args[i])); } }
  generalize(t: Type): Scheme { const vars: number[] = []; const go = (t: Type): void => { t = this.prune(t); if (t.k === "tv") { if (t.level > this.#level && !vars.includes(t.id)) vars.push(t.id); } else t.args.forEach(go); }; go(t); return { vars, type: t }; }
  instantiate({ vars, type }: Scheme): Type { const map = new Map(vars.map(v => [v, this.fresh()] as const)); const go = (t: Type): Type => { t = this.prune(t); return t.k === "tv" ? map.get(t.id) ?? t : t.args.length ? { ...t, args: t.args.map(go) } : t; }; return go(type); }
  infer(e: Expr, env: ReadonlyMap<string, Scheme>): Type {
    switch (e.k) {
      case "num": return Int; case "bool": return Bool;
      case "var": { const s = env.get(e.name); if (!s) throw new ReferenceError(`${e.name} is not defined`); return this.instantiate(s); }
      case "lam": { const p = this.fresh(); return fn(p, this.infer(e.body, new Map([...env, [e.param, { vars: [], type: p }]]))); }
      case "app": { const r = this.fresh(); this.unify(this.infer(e.f, env), fn(this.infer(e.x, env), r)); return r; }
      case "let": { this.#level++; const t = this.infer(e.value, env); this.#level--; return this.infer(e.body, new Map(env).set(e.name, this.generalize(t))); }
      case "if": { this.unify(this.infer(e.c, env), Bool); const t = this.infer(e.t, env); this.unify(t, this.infer(e.e, env)); return t; }
    }
  }
}
function show(t: Type, names = new Map<number, string>(), left = false): string { while (t.k === "tv" && t.ref) t = t.ref; if (t.k === "tv") { if (!names.has(t.id)) names.set(t.id, String.fromCharCode(97 + names.size)); return names.get(t.id)!; } if (t.name === "->") { const s = `${show(t.args[0], names, true)} -> ${show(t.args[1], names)}`; return left ? `(${s})` : s; } return [t.name, ...t.args.map(a => show(a, names, true))].join(" "); }
const base = new Map<string, Scheme>([["+", { vars: [], type: fn(Int, fn(Int, Int)) }], ["*", { vars: [], type: fn(Int, fn(Int, Int)) }], ["<", { vars: [], type: fn(Int, fn(Int, Bool)) }]]);
for (const src of ["1 + 2 * 3", "\\x -> x", "\\f g x -> f (g x)", "let id = \\x -> x in if id true then id 1 else 2", "\\x -> x x", "\\f x y -> f y x", "if 1 then 2 else 3", "let twice = \\f x -> f (f x) in twice (\\n -> n * 2)", "foo 1", "(1", "\\x -> if x < 3 then \\y -> y else \\z -> x"]) {
  try { console.log(src, "::", show(new Checker().infer(new Parser(src).parse(), base))); } catch (e) { console.log(src, "!!", (e as Error).name, (e as Error).message); }
}
