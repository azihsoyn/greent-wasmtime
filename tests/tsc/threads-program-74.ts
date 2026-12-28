// A regular expression engine (parser, Thompson NFA, lazy DFA, backtracking with captures), a grammar-driven Earley parser and an LR-style calculator, run over texts on several threads.
import { go, Channel } from "greent:threads";

// ---- Characters
class CharSet {
  static readonly DIGIT = CharSet.range("0", "9");
  static readonly WORD = CharSet.of("_").union(CharSet.range("a", "z"), CharSet.range("A", "Z"), CharSet.DIGIT);
  static readonly SPACE = CharSet.of(" ", "\t", "\n");
  static readonly ANY = CharSet.of("\n").not();
  private readonly bits: readonly [number, number, number, number];
  private constructor(bits: readonly [number, number, number, number]) { this.bits = bits; }
  static of(...cs: string[]): CharSet { const b: [number, number, number, number] = [0, 0, 0, 0]; for (const c of cs) { const n = c.charCodeAt(0) & 127; b[n >> 5]! |= 1 << (n & 31); } return new CharSet(b); }
  static range(from: string, to: string): CharSet { return CharSet.of(...Array.from({ length: to.charCodeAt(0) - from.charCodeAt(0) + 1 }, (_, i) => String.fromCharCode(from.charCodeAt(0) + i))); }
  union(...others: CharSet[]): CharSet { return new CharSet(others.reduce<[number, number, number, number]>((a, o) => a.map((x, i) => x | o.bits[i]!) as [number, number, number, number], [...this.bits])); }
  not(): CharSet { const [a, b, c, d] = this.bits; return new CharSet([~a, ~b, ~c, ~d]); }
  has(code: number): boolean { return code < 128 && (this.bits[code >> 5]! >>> (code & 31) & 1) === 1; }
  get size() { let n = 0; for (let i = 0; i < 128; i++) if (this.has(i)) n++; return n; }
}
console.log(CharSet.DIGIT.size, CharSet.WORD.size, CharSet.ANY.size, CharSet.WORD.not().has(32));

// ---- Syntax
type Node =
  | { kind: "set"; set: CharSet }
  | { kind: "seq" | "alt"; of: Node[] }
  | { kind: "repeat"; of: Node; min: number; max: number; lazy: boolean }
  | { kind: "group"; of: Node; index: number | null; name?: string }
  | { kind: "at"; where: "start" | "end" | "edge" }
  | { kind: "same"; index: number };
class PatternError extends SyntaxError { constructor(message: string, readonly_at: number) { super(`${message} at ${readonly_at}`); this.name = "PatternError"; } }
class Parser {
  #at = 0; #groups = 0; readonly names: Record<string, number> = {}; readonly #s: string;
  constructor(s: string) { this.#s = s; }
  static parse(s: string) { const p = new this(s), node = p.#alternatives(); if (p.#at < s.length) p.#fail("unexpected )"); return { node, groups: p.#groups, names: p.names }; }
  #fail(why: string): never { throw new PatternError(why, this.#at); }
  #eat(c: string) { return this.#s.startsWith(c, this.#at) && ((this.#at += c.length), true); }
  #alternatives(): Node { const of = [this.#sequence()]; while (this.#eat("|")) of.push(this.#sequence()); return of.length > 1 ? { kind: "alt", of } : of[0]!; }
  #sequence(): Node { const of: Node[] = []; while (this.#at < this.#s.length && !"|)".includes(this.#s[this.#at]!)) of.push(this.#repeated()); return of.length === 1 ? of[0]! : { kind: "seq", of }; }
  #repeated(): Node {
    let node = this.#atom();
    for (;;) {
      let min: number, max: number;
      if (this.#eat("*")) [min, max] = [0, Infinity]; else if (this.#eat("+")) [min, max] = [1, Infinity]; else if (this.#eat("?")) [min, max] = [0, 1];
      else {
        const m = /^\{(\d+)(?:(,)(\d*))?\}/.exec(this.#s.slice(this.#at));
        if (!m) return node;
        this.#at += m[0].length;
        min = Number(m[1]); max = m[2] ? (m[3] ? +m[3] : Infinity) : min;
        if (max < min) this.#fail("numbers out of order");
      }
      if (node.kind === "at") this.#fail("nothing to repeat");
      node = { kind: "repeat", of: node, min, max, lazy: this.#eat("?") };
    }
  }
  #atom(): Node {
    const c = this.#s[this.#at++]!;
    switch (c) {
      case "(": {
        let index: number | null = null, name: string | undefined;
        if (!this.#eat("?:")) { index = ++this.#groups; if (this.#eat("?<")) { const end = this.#s.indexOf(">", this.#at); name = this.#s.slice(this.#at, end); this.#at = end + 1; this.names[name] = index; } }
        const of = this.#alternatives();
        if (!this.#eat(")")) this.#fail("missing )");
        return { kind: "group", of, index, ...(name && { name }) };
      }
      case "[": return { kind: "set", set: this.#set() };
      case ".": return { kind: "set", set: CharSet.ANY };
      case "^": case "$": return { kind: "at", where: c === "^" ? "start" : "end" };
      case "*": case "+": case "?": this.#at--; return this.#fail("nothing to repeat");
      case "\\": {
        const e = this.#s[this.#at++] ?? this.#fail("a \\ without anything");
        return e === "b" ? { kind: "at", where: "edge" } : /[1-9]/.test(e) ? { kind: "same", index: +e } : { kind: "set", set: this.#escaped(e) };
      }
      default: return { kind: "set", set: CharSet.of(c) };
    }
  }
  #escaped(e: string): CharSet { return ({ d: CharSet.DIGIT, w: CharSet.WORD, s: CharSet.SPACE, D: CharSet.DIGIT.not(), W: CharSet.WORD.not(), S: CharSet.SPACE.not(), n: CharSet.of("\n") } as Partial<Record<string, CharSet>>)[e] ?? CharSet.of(e); }
  #set(): CharSet {
    const not = this.#eat("^"), parts: CharSet[] = [];
    while (!this.#eat("]")) {
      const c = this.#s[this.#at++] ?? this.#fail("missing ]");
      if (c === "\\") { parts.push(this.#escaped(this.#s[this.#at++]!)); continue; }
      const range = this.#s[this.#at] === "-" && this.#s[this.#at + 1] !== "]";
      if (range) { parts.push(CharSet.range(c, this.#s[this.#at + 1]!)); this.#at += 2; } else parts.push(CharSet.of(c));
    }
    const all = CharSet.of().union(...parts);
    return not ? all.not() : all;
  }
}

// ---- Backtracking, with continuations
interface Match { readonly text: string; readonly index: number; readonly groups: readonly (string | undefined)[]; readonly named: Readonly<Record<string, string | undefined>> }
type Next = (at: number) => number | -1;
type Step = (s: string, at: number, caps: Int32Array, next: Next) => number;
const word = (s: string, i: number) => i >= 0 && i < s.length && CharSet.WORD.has(s.charCodeAt(i));
function build(n: Node): Step {
  switch (n.kind) {
    case "set": { const { set } = n; return (s, at, _caps, next) => (at < s.length && set.has(s.charCodeAt(at)) ? next(at + 1) : -1); }
    case "seq": return n.of.map(build).reduceRight<Step>((rest, one) => (s, at, caps, next) => one(s, at, caps, (i) => rest(s, i, caps, next)), (_s, at, _c, next) => next(at));
    case "alt": { const all = n.of.map(build); return (s, at, caps, next) => { for (const one of all) { const end = one(s, at, caps, next); if (end >= 0) return end; } return -1; }; }
    case "group": {
      const inner = build(n.of), { index } = n;
      if (index === null) return inner;
      return (s, at, caps, next) => {
        const [from, to] = [caps[2 * index]!, caps[2 * index + 1]!];
        const end = inner(s, at, caps, (i) => { const [f, t] = [caps[2 * index]!, caps[2 * index + 1]!]; caps[2 * index] = at; caps[2 * index + 1] = i; const e = next(i); if (e < 0) { caps[2 * index] = f; caps[2 * index + 1] = t; } return e; });
        if (end < 0) { caps[2 * index] = from; caps[2 * index + 1] = to; }
        return end;
      };
    }
    case "repeat": {
      const { min, max, lazy } = n, inner = build(n.of);
      const go = (count: number): Step => (s, at, caps, next) => {
        const more = () => (count < max ? inner(s, at, caps, (i) => (i === at && count >= min ? -1 : go(count + 1)(s, i, caps, next))) : -1);
        if (count < min) return more();
        if (lazy) { const e = next(at); return e >= 0 ? e : more(); }
        const e = more();
        return e >= 0 ? e : next(at);
      };
      return go(0);
    }
    case "at": { const { where } = n; return (s, at, _c, next) => ((where === "start" ? at === 0 : where === "end" ? at === s.length : word(s, at - 1) !== word(s, at)) ? next(at) : -1); }
    case "same": return (s, at, caps, next) => { const [f, t] = [caps[2 * n.index]!, caps[2 * n.index + 1]!]; const part = f < 0 ? "" : s.slice(f, t); return s.startsWith(part, at) ? next(at + part.length) : -1; };
    default: return n satisfies never;
  }
}

// ---- NFA and lazy DFA, for patterns without captures
type State = { set?: CharSet; to: State[]; id: number };
class Automaton {
  readonly #start: State; readonly #end: State; #count = 0; readonly #seen = new Map<string, { accepts: boolean; states: State[]; next: Map<number, string> }>();
  static supports(n: Node): boolean { switch (n.kind) { case "set": return true; case "seq": case "alt": return n.of.every((x) => Automaton.supports(x)); case "repeat": return n.min <= 3 && (n.max === Infinity || n.max <= 5) && Automaton.supports(n.of); case "group": return this.supports(n.of); default: return false; } }
  constructor(n: Node) { this.#end = this.#state(); this.#start = this.#make(n, this.#end); }
  #state(to: State[] = [], set?: CharSet): State { return { id: this.#count++, to, ...(set ? { set } : {}) }; }
  #make(n: Node, next: State): State {
    switch (n.kind) {
      case "set": return this.#state([next], n.set);
      case "seq": return n.of.reduceRight((to, x) => this.#make(x, to), next);
      case "alt": return this.#state(n.of.map((x) => this.#make(x, next)));
      case "group": return this.#make(n.of, next);
      case "repeat": {
        let tail = next;
        if (n.max === Infinity) { const loop = this.#state([next]); loop.to.unshift(this.#make(n.of, loop)); tail = loop; } else for (let i = n.min; i < n.max; i++) tail = this.#state([this.#make(n.of, tail), next]);
        for (let i = 0; i < n.min; i++) tail = this.#make(n.of, tail);
        return tail;
      }
      default: throw new TypeError(`no automaton for ${n.kind}`);
    }
  }
  #close(from: Iterable<State>): string {
    const all = new Set<State>(), todo = [...from];
    for (let s; (s = todo.pop()); ) if (!all.has(s)) { all.add(s); if (!s.set) todo.push(...s.to); }
    const states = [...all].sort((a, b) => a.id - b.id), key = states.map((s) => s.id).join();
    if (!this.#seen.has(key)) this.#seen.set(key, { accepts: all.has(this.#end), states, next: new Map() });
    return key;
  }
  test(s: string): boolean {
    let at = this.#close([this.#start]);
    for (let i = 0; i < s.length; i++) {
      const here = this.#seen.get(at)!, code = s.charCodeAt(i);
      let to = here.next.get(code);
      if (to === undefined) here.next.set(code, (to = this.#close(here.states.filter((x) => x.set?.has(code)).flatMap((x) => x.to))));
      at = to;
      if (!at) return false;
    }
    return this.#seen.get(at)!.accepts;
  }
  get size() { return { nfa: this.#count, dfa: this.#seen.size }; }
}
class Pattern {
  static readonly #cache = new Map<string, Pattern>();
  readonly source; readonly #parsed; readonly #run: Step; #whole?: Automaton | null;
  constructor(source: string) { this.source = source; this.#parsed = Parser.parse(source); this.#run = build(this.#parsed.node); }
  static from(source: string): Pattern { let p = this.#cache.get(source); if (!p) this.#cache.set(source, (p = new Pattern(source))); return p; }
  exec(s: string, from = 0): Match | null {
    for (let i = from; i <= s.length; i++) {
      const caps = new Int32Array(2 * (this.#parsed.groups + 1)).fill(-1), end = this.#run(s, i, caps, (at) => at);
      if (end < 0) continue;
      const groups = Array.from({ length: this.#parsed.groups }, (_, g) => (caps[2 * g + 2]! < 0 ? undefined : s.slice(caps[2 * g + 2], caps[2 * g + 3])));
      return { text: s.slice(i, end), index: i, groups, named: Object.fromEntries(Object.entries(this.#parsed.names).map(([k, g]) => [k, groups[g - 1]])) };
    }
    return null;
  }
  *all(s: string): Generator<Match, number> { let n = 0; for (let at = 0, m; at <= s.length && (m = this.exec(s, at)); at = m.index + Math.max(1, m.text.length)) { n++; yield m; } return n; }
  matches(s: string): boolean {
    this.#whole ??= Automaton.supports(this.#parsed.node) ? new Automaton(this.#parsed.node) : null;
    return this.#whole ? this.#whole.test(s) : this.exec(s)?.text === s;
  }
  get automaton() { return this.#whole?.size; }
  replace(s: string, by: string | ((m: Match) => string)): string { let out = "", at = 0; for (const m of this.all(s)) { out += s.slice(at, m.index) + (typeof by === "string" ? by.replace(/\$(\d)/g, (_, d: string) => m.groups[+d - 1] ?? "") : by(m)); at = m.index + m.text.length; } return out + s.slice(at); }
}
const CASES: [pattern: string, ...texts: string[]][] = [
  ["(\\w+)@(\\w+)\\.com", "mail ann@example.com or bob@test.com", "none"],
  ["(?<y>\\d{4})-(?<m>\\d\\d)", "on 2026-12 and 2027-01"],
  ["(a|ab)(c|bcd)(d*)", "abcd"], ["(a+)+b", "aaaab"], ["<(.+?)>", "<b>x</b>"], ["^(?:x|y{2,3})*$", "xyyxyyy", "xy"],
  ["(['\"])(.*?)\\1", `say "it's" now`], ["\\bcat\\b", "concat cat"], ["[^\\s,]+", "a, b,c"], ["(z)?(y)", "y"], ["(?:a|b){2,}c?", "abab", "a"], ["", "ab"],
];
for (const [p, ...texts] of CASES) for (const t of texts) {
  const mine = [...Pattern.from(p).all(t)], real = [...t.matchAll(new RegExp(p, "g"))];
  console.log(JSON.stringify(p), mine.map((m) => m.text), mine.length === real.length && mine.every((m, i) => m.text === real[i]![0] && m.index === real[i]!.index && m.groups.every((g, k) => g === real[i]![k + 1])), mine[0]?.named);
}
for (const bad of ["(a", "a)", "*a", "a{3,1}", "[a", "\\"]) try { new Pattern(bad); console.log("?"); } catch (e) { console.log(e instanceof PatternError ? `${e.name}: ${e.message}` : e); }
console.log(Pattern.from("(\\w+) (\\w+)").replace("ann lee, bob ray", "$2 $1"), Pattern.from("\\d+").replace("a1b22", (m) => `<${+m.text * 2}>`));
const id = Pattern.from("[a-z][a-z0-9]*(?:-[a-z0-9]+)*");
console.log(["a", "a-b", "ab1-2c", "a-", "-a", "", "A"].map((s) => id.matches(s)), id.automaton);

// ---- Earley
type Grammar = Record<string, readonly (readonly string[])[]>;
type Item = { readonly rule: string; readonly body: readonly string[]; readonly dot: number; readonly from: number };
const recognize = (g: Grammar, start: string, words: readonly string[]): { ok: boolean; items: number } => {
  const chart: Map<string, Item>[] = words.concat("").map(() => new Map());
  const add = (at: number, item: Item) => { const k = `${item.rule}>${item.body.join(" ")}@${item.dot},${item.from}`; if (!chart[at]!.has(k)) chart[at]!.set(k, item); };
  g[start]?.forEach((body) => add(0, { rule: start, body, dot: 0, from: 0 }));
  chart.forEach((here, i) => {
    for (const item of here.values()) {
      const next = item.body[item.dot];
      if (next === undefined) for (const was of [...chart[item.from]!.values()]) was.body[was.dot] === item.rule && add(i, { ...was, dot: was.dot + 1 });
      else if (next in g) { for (const body of g[next]!) add(i, { rule: next, body, dot: 0, from: i }); if ([...here.values()].some((x) => x.rule === next && x.from === i && x.dot === x.body.length)) add(i, { ...item, dot: item.dot + 1 }); }
      else if (words[i] === next) add(i + 1, { ...item, dot: item.dot + 1 });
    }
  });
  return { ok: [...chart.at(-1)!.values()].some((x) => x.rule === start && x.from === 0 && x.dot === x.body.length), items: chart.reduce((n, c) => n + c.size, 0) };
};
const G = { S: [["NP", "VP"]], NP: [["Det", "N"], ["NP", "PP"], ["she"]], VP: [["V", "NP"], ["VP", "PP"]], PP: [["P", "NP"]], Det: [["a"], ["the"]], N: [["fish"], ["fork"]], V: [["eats"]], P: [["with"]] } as const satisfies Grammar;
for (const s of ["she eats a fish with the fork", "she eats fish", "the fork eats a fish"]) console.log(s, recognize(G, "S", s.split(" ")));

// ---- On several threads
const lines = Array.from({ length: 240 }, (_, i) => `${i % 7 ? "GET" : "POST"} /items/${i * 31 % 97}${i % 5 ? "" : "?q=a" + i} ${[200, 404, 500][i % 11 % 3]} ${i % 13}ms`);
const jobs = new Channel<string>(), found = new Channel<{ status: string; ms: number; path: string }>();
const workers = Array.from({ length: 4 }, () => go(async () => {
  const p = new Pattern("^(GET|POST) (?<path>/[^ ?]*)(?:\\?\\S*)? (?<status>\\d{3}) (?<ms>\\d+)ms$");
  let n = 0;
  for (let j = await jobs.recv(); !j.done; j = await jobs.recv()) { const m = p.exec(j.value); if (!m) continue; const { status = "?", ms, path = "" } = m.named; found.send({ status, ms: Number(ms), path }); n++; }
  return n;
}));
for (const l of lines) jobs.send(l);
jobs.close();
const total = (await Promise.all(workers)).reduce((a, b) => a + b, 0);
found.close();
const stats = new Map<string, { n: number; ms: number; paths: Set<string> }>();
for (let f = await found.recv(); !f.done; f = await found.recv()) { const s = stats.get(f.value.status) ?? { n: 0, ms: 0, paths: new Set<string>() }; s.n++; s.ms += f.value.ms; s.paths.add(f.value.path); stats.set(f.value.status, s); }
console.log(total, [...stats].sort(([a], [b]) => a.localeCompare(b)).map(([k, { n, ms, paths }]) => `${k}: ${n} ${(ms / n).toFixed(2)} ${paths.size}`));
