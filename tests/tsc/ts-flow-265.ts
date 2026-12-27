// A regular expression engine: a parser, a compiler to an NFA, a lazy DFA, and a check against RegExp.
type Node = { t: "char"; test: (c: string) => boolean; show: string } | { t: "cat"; of: Node[] } | { t: "alt"; a: Node; b: Node } | { t: "rep"; of: Node; min: number; max: number } | { t: "empty" };
class Parser {
  private i = 0; constructor(private_: string) { this.s = private_; } private readonly s: string;
  static parse = (s: string): Node => { const p = new Parser(s); const n = p.alt(); if (p.i < s.length) throw new SyntaxError(`unexpected ${s[p.i]} at ${p.i}`); return n; };
  private peek = () => this.s[this.i]; private eat(c: string) { if (this.peek() !== c) return false; this.i++; return true; }
  private alt(): Node { let n = this.cat(); while (this.eat("|")) n = { t: "alt", a: n, b: this.cat() }; return n; }
  private cat(): Node { const of: Node[] = []; for (let c; (c = this.peek()) !== undefined && c !== "|" && c !== ")"; ) of.push(this.rep()); return of.length === 0 ? { t: "empty" } : of.length === 1 ? of[0]! : { t: "cat", of }; }
  private rep(): Node { let n = this.atom(); for (;;) { if (this.eat("*")) n = { t: "rep", of: n, min: 0, max: Infinity }; else if (this.eat("+")) n = { t: "rep", of: n, min: 1, max: Infinity }; else if (this.eat("?")) n = { t: "rep", of: n, min: 0, max: 1 }; else if (this.eat("{")) { const m = /^(\d+)(,(\d*))?\}/.exec(this.s.slice(this.i)); if (!m) throw new SyntaxError("bad {"); this.i += m[0].length; n = { t: "rep", of: n, min: +m[1]!, max: m[2] === undefined ? +m[1]! : m[3] ? +m[3] : Infinity }; } else return n; } }
  private atom(): Node {
    if (this.eat("(")) { const n = this.alt(); if (!this.eat(")")) throw new SyntaxError("missing )"); return n; }
    if (this.eat("[")) { const not = this.eat("^"); const ranges: [string, string][] = []; while (!this.eat("]")) { const a = this.s[this.i++]; if (a === undefined) throw new SyntaxError("missing ]"); if (this.peek() === "-" && this.s[this.i + 1] !== "]") { this.i++; ranges.push([a, this.s[this.i++]!]); } else ranges.push([a, a]); } return { t: "char", test: c => ranges.some(([a, b]) => a <= c && c <= b) !== not, show: `[${not ? "^" : ""}${ranges.map(r => r.join("-")).join()}]` }; }
    if (this.eat(".")) return { t: "char", test: c => c !== "\n", show: "." };
    if (this.eat("\\")) { const c = this.s[this.i++]!; const known: Record<string, (c: string) => boolean> = { d: c => c >= "0" && c <= "9", w: c => /\w/.test(c), s: c => c.trim() === "" }; return { t: "char", test: known[c] ?? (x => x === c), show: "\\" + c }; }
    const c = this.s[this.i++]!; if ("*+?{".includes(c)) throw new SyntaxError(`nothing to repeat at ${this.i - 1}`); return { t: "char", test: x => x === c, show: c };
  }
}
interface State { id: number; eps: State[]; on?: { test: (c: string) => boolean; to: State }; final?: true }
class Nfa {
  states: State[] = []; readonly start: State; private readonly cache = new Map<string, Map<string, State[]>>();
  constructor(n: Node) { const end = this.add(); end.final = true; this.start = this.build(n, end); }
  private add(on?: State["on"], ...eps: State[]): State { const s: State = { id: this.states.length, eps, ...(on && { on }) }; this.states.push(s); return s; }
  private build(n: Node, to: State): State {
    switch (n.t) {
      case "empty": return to; case "char": return this.add({ test: n.test, to }); case "cat": return n.of.reduceRight((next, m) => this.build(m, next), to); case "alt": return this.add(undefined, this.build(n.a, to), this.build(n.b, to));
      case "rep": { let next = to; if (n.max === Infinity) { const loop = this.add(undefined, to); loop.eps.unshift(this.build(n.of, loop)); next = loop; } else for (let i = n.min; i < n.max; i++) next = this.add(undefined, this.build(n.of, next), to); for (let i = 0; i < n.min; i++) next = this.build(n.of, next); return next; }
    }
  }
  private close(all: Iterable<State>): State[] { const seen = new Set<State>(), todo = [...all]; for (let s; (s = todo.pop()); ) if (!seen.has(s)) { seen.add(s); todo.push(...s.eps); } return [...seen].sort((a, b) => a.id - b.id); }
  test(s: string): boolean { let now = this.close([this.start]); for (const c of s) { const key = now.map(s => s.id).join(); let row = this.cache.get(key); if (!row) this.cache.set(key, (row = new Map())); let next = row.get(c); if (!next) row.set(c, (next = this.close(now.flatMap(s => (s.on?.test(c) ? [s.on.to] : []))))); if (!next.length) return false; now = next; } return now.some(s => s.final); }
  get size() { return { states: this.states.length, cached: this.cache.size }; }
}
const show = (n: Node): string => { switch (n.t) { case "char": return n.show; case "cat": return n.of.map(show).join("·"); case "alt": return `(${show(n.a)}|${show(n.b)})`; case "rep": return `${show(n.of)}{${n.min},${n.max === Infinity ? "" : n.max}}`; case "empty": return "ε"; } };
let wrong = 0; for (const [re, ...texts] of [["a*b", "b", "aaab", "aba"], ["(ab|cd)+e?", "abcd", "abe", "e"], ["[a-c]{2,3}", "ab", "abca", "a"], ["\\d+(\\.\\d+)?", "12", "1.5", "1."], ["[^x-z]*", "abc", "axb", ""], ["(a|b)*abb", "aabb", "babb", "ab"], ["x{2}|", "xx", "", "x"]] as const) { const nfa = new Nfa(Parser.parse(re)), real = new RegExp(`^(?:${re})$`); const got = texts.map(t => nfa.test(t)); if (got.some((g, i) => g !== real.test(texts[i]!))) wrong++; console.log(show(Parser.parse(re)).padEnd(34), got.map(Number).join(""), nfa.size); }
for (const bad of ["(a", "*a", "a{x", "[ab", "a)"]) try { Parser.parse(bad); } catch (e) { if (!(e instanceof SyntaxError)) throw e; console.log(bad, "->", e.message); } console.log(wrong);
