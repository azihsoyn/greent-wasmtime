// A bytecode compiler with a virtual machine, an event-sourced bank, a CSV pipeline and a tile puzzle, run on threads.
import { go, Mutex, Channel } from "greent:threads";
import { EventEmitter } from "node:events";
import { createHash } from "node:crypto";

// ---- Lexer, parser, bytecode, machine
const enumOf = <const T extends readonly string[]>(...names: T) => Object.freeze(Object.fromEntries(names.map((n, i) => [n, i]))) as { readonly [K in T[number]]: number };
const Op = enumOf("Push", "Load", "Store", "Add", "Sub", "Mul", "Less", "Jump", "JumpIfNot", "Call", "Ret", "Print", "Pop");
type Tok = Readonly<{ kind: "num" | "id" | "op" | "kw" | "end"; text: string; line: number }>;
const KEYWORDS = new Set(["let", "while", "if", "else", "fn", "return", "print"] as const);
type Keyword = typeof KEYWORDS extends Set<infer K> ? K : never;
function* lex(src: string): Generator<Tok, void, undefined> {
  let line = 1;
  for (const m of src.matchAll(/(?<ws>\s+)|(?<num>\d+)|(?<id>[a-z]\w*)|(?<op>[-+*<=(){},;])|(?<bad>.)/gy)) {
    const g = m.groups!;
    if (g.ws !== undefined) { line += g.ws.split("\n").length - 1; continue; }
    if (g.bad) throw new SyntaxError(`line ${line}: unexpected ${JSON.stringify(g.bad)} at ${m.index}`);
    yield { kind: g.num ? "num" : g.op ? "op" : (KEYWORDS as ReadonlySet<string>).has(g.id!) ? "kw" : "id", text: m[0], line };
  }
  yield { kind: "end", text: "", line };
}
type Chunk = { name: string; arity: number; code: number[]; locals: string[] };
class Compiler {
  readonly chunks: Chunk[] = []; #toks: Tok[]; #i = 0; #cur!: Chunk;
  constructor(src: string) { this.#toks = [...lex(src)]; }
  get #tok() { return this.#toks[this.#i]!; }
  #is(text: Keyword | (string & {})): boolean { return this.#tok.text === text && this.#tok.kind !== "end"; }
  #eat(text: string): boolean { return this.#is(text) && !!++this.#i; }
  #need(text: string): void { if (!this.#eat(text)) throw new SyntaxError(`line ${this.#tok.line}: expected ${text}, found ${this.#tok.text || "the end"}`); }
  #name(): string { const t = this.#tok; if (t.kind !== "id") throw new SyntaxError(`line ${t.line}: expected a name`); this.#i++; return t.text; }
  #emit(...c: number[]) { return this.#cur.code.push(...c); }
  #in<T>(chunk: Chunk, f: () => T): T { const before = this.#cur; this.#cur = chunk; try { return f(); } finally { this.#cur = before; } }
  compile(): readonly Chunk[] {
    const main: Chunk = { name: "main", arity: 0, code: [], locals: [] };
    this.chunks.push(main);
    this.#in(main, () => { while (this.#tok.kind !== "end") this.#stmt(); this.#emit(Op.Push, 0, Op.Ret); });
    return this.chunks;
  }
  #slot(name: string, make = false): number { const { locals } = this.#cur; const at = locals.indexOf(name); if (at >= 0) return at; if (!make) throw new ReferenceError(`${name} is not defined in ${this.#cur.name}`); return locals.push(name) - 1; }
  #block() { this.#need("{"); while (!this.#eat("}")) this.#stmt(); }
  #hole(op: number): () => void { const at = this.#emit(op, -1) - 1; const { code } = this.#cur; return () => { code[at] = code.length; }; }
  #stmt(): void {
    if (this.#eat("let")) { const n = this.#name(); this.#need("="); this.#expr(); this.#emit(Op.Store, this.#slot(n, true)); this.#need(";"); }
    else if (this.#eat("print")) { this.#expr(); this.#emit(Op.Print); this.#need(";"); }
    else if (this.#eat("return")) { this.#expr(); this.#emit(Op.Ret); this.#need(";"); }
    else if (this.#eat("while")) { const top = this.#cur.code.length; this.#expr(); const out = this.#hole(Op.JumpIfNot); this.#block(); this.#emit(Op.Jump, top); out(); }
    else if (this.#eat("if")) { this.#expr(); const no = this.#hole(Op.JumpIfNot); this.#block(); if (this.#eat("else")) { const end = this.#hole(Op.Jump); no(); this.#block(); end(); } else no(); }
    else if (this.#eat("fn")) {
      const name = this.#name(), locals: string[] = []; this.#need("(");
      while (!this.#eat(")")) { locals.push(this.#name()); this.#eat(","); }
      const chunk = { name, arity: locals.length, code: [], locals } satisfies Chunk as Chunk;
      this.chunks.push(chunk); this.#in(chunk, () => { this.#block(); this.#emit(Op.Push, 0, Op.Ret); });
    }
    else if (this.#tok.kind === "id" && this.#toks[this.#i + 1]?.text === "=") { const n = this.#name(); this.#i++; this.#expr(); this.#emit(Op.Store, this.#slot(n)); this.#need(";"); }
    else { this.#expr(); this.#emit(Op.Pop); this.#need(";"); }
  }
  static readonly #levels: readonly (readonly [string, keyof typeof Op])[][] = [[["<", "Less"]], [["+", "Add"], ["-", "Sub"]], [["*", "Mul"]]];
  #expr(level = 0): void {
    const ops = Compiler.#levels[level]; if (!ops) return this.#atom();
    this.#expr(level + 1);
    for (let hit; (hit = ops.find(([t]) => this.#eat(t))); ) { this.#expr(level + 1); this.#emit(Op[hit[1]]); }
  }
  #atom(): void {
    const t = this.#tok;
    if (t.kind === "num") { this.#i++; this.#emit(Op.Push, Number(t.text)); }
    else if (this.#eat("(")) { this.#expr(); this.#need(")"); }
    else { const n = this.#name(); if (!this.#eat("(")) return void this.#emit(Op.Load, this.#slot(n)); let argc = 0; while (!this.#eat(")")) { this.#expr(); argc++; this.#eat(","); } const at = this.chunks.findIndex((c) => c.name === n); if (at < 0 || this.chunks[at]!.arity !== argc) throw new TypeError(`${n}/${argc} is not a function`); this.#emit(Op.Call, at); }
  }
}
const execute = (chunks: readonly Chunk[], print: (n: number) => void): { result: number; steps: number } => {
  const stack: number[] = [], frames: { chunk: Chunk; pc: number; locals: Int32Array }[] = [{ chunk: chunks[0]!, pc: 0, locals: new Int32Array(chunks[0]!.locals.length) }];
  const pop = () => stack.pop() ?? (() => { throw new RangeError("stack underflow"); })();
  for (let steps = 1; ; steps++) {
    const f = frames.at(-1)!, { code } = f.chunk, op = code[f.pc++]!;
    switch (op) {
      case Op.Push: stack.push(code[f.pc++]!); break;
      case Op.Load: stack.push(f.locals[code[f.pc++]!]!); break;
      case Op.Store: f.locals[code[f.pc++]!] = pop(); break;
      case Op.Add: stack.push((pop() + pop()) | 0); break;
      case Op.Sub: { const b = pop(); stack.push((pop() - b) | 0); break; }
      case Op.Mul: stack.push(Math.imul(pop(), pop())); break;
      case Op.Less: { const b = pop(); stack.push(+(pop() < b)); break; }
      case Op.Jump: f.pc = code[f.pc]!; break;
      case Op.JumpIfNot: f.pc = pop() ? f.pc + 1 : code[f.pc]!; break;
      case Op.Call: { const chunk = chunks[code[f.pc++]!]!, locals = new Int32Array(chunk.locals.length); locals.set(stack.splice(stack.length - chunk.arity)); frames.push({ chunk, pc: 0, locals }); break; }
      case Op.Ret: frames.pop(); if (!frames.length) return { result: pop(), steps }; break;
      case Op.Print: print(pop()); break;
      case Op.Pop: pop(); break;
      default: throw new Error(`bad op ${op}`);
    }
  }
};
const sources = { fib: "fn fib(n) { if n < 2 { return n; } return fib(n - 1) + fib(n - 2); }\nprint fib(15);", loop: "let i = 0; let s = 0;\nwhile i < 1000 { s = s + i * i; i = i + 1; }\nprint s; print i;", bad: "let x = 1;\nprint y;", worse: "let a = 1;\n\nprint a $ 2;", arity: "fn f(a) { return a; } print f(1, 2);", open: "while 1 {" };
const ran = await Promise.all(Object.entries(sources).map(([name, src]) => go((): string => { const out: number[] = []; try { const { steps } = execute(new Compiler(src).compile(), (n) => out.push(n)); return `${name}: ${out.join()} in ${steps}`; } catch (e) { return `${name}: ${e instanceof Error ? `${e.name}: ${e.message}` : e}`; } })));
console.log(ran.join("\n"));

// ---- A bank whose state comes from its events
interface Events { opened: { owner: string }; deposited: { cents: number }; withdrawn: { cents: number; fee?: number }; closed: {} }
type Stored = { [K in keyof Events]: { id: number; account: string; type: K; data: Events[K]; hash: string } }[keyof Events];
type State = { owner: string; cents: number; open: boolean } | null;
const apply: { [K in keyof Events]: (s: State, d: Events[K]) => State } = { opened: (_, { owner }) => ({ owner, cents: 0, open: true }), deposited: (s, { cents }) => s && { ...s, cents: s.cents + cents }, withdrawn: (s, { cents, fee = 0 }) => s && { ...s, cents: s.cents - cents - fee }, closed: (s) => s && { ...s, open: false } };
class Bank extends EventEmitter {
  readonly #log: Stored[] = []; readonly #lock = new Mutex();
  #state(account: string): State { return this.#log.filter((e) => e.account === account).reduce<State>((s, e) => (apply[e.type] as (s: State, d: unknown) => State)(s, e.data), null); }
  async append<K extends keyof Events>(account: string, type: K, data: Events[K]): Promise<State> {
    return this.#lock.run(() => {
      const s = this.#state(account);
      if (type !== "opened" && !s?.open) throw new Error(`${account} is ${s ? "closed" : "unknown"}`);
      if (type === "withdrawn" && s!.cents < (data as Events["withdrawn"]).cents) throw new RangeError(`${account} has only ${s!.cents}`);
      const hash = createHash("sha256").update(this.#log.at(-1)?.hash ?? "").update(JSON.stringify([account, type, data])).digest("hex");
      this.#log.push({ id: this.#log.length, account, type, data, hash } as Stored);
      this.emit("event", type, account);
      return this.#state(account);
    });
  }
  verify(): boolean { let last = ""; return this.#log.every(({ account, type, data, hash }) => hash === (last = createHash("sha256").update(last).update(JSON.stringify([account, type, data])).digest("hex"))); }
  get size() { return this.#log.length; }
}
const bank = new Bank(), counts: Partial<Record<keyof Events, number>> = {};
bank.on("event", (type: keyof Events) => { counts[type] = (counts[type] ?? 0) + 1; });
await bank.append("a", "opened", { owner: "Ann" }); await bank.append("b", "opened", { owner: "Bob" });
await Promise.all(Array.from({ length: 6 }, (_, i) => go(async () => { for (let k = 0; k < 5; k++) await bank.append(i % 2 ? "a" : "b", "deposited", { cents: 100 * (i + 1) + k }); })));
console.log(await bank.append("a", "withdrawn", { cents: 50, fee: 1 }), await bank.append("b", "closed", {}));
for (const f of [() => bank.append("b", "deposited", { cents: 1 }), () => bank.append("a", "withdrawn", { cents: 1e6 }), () => bank.append("z", "closed", {})]) await f().catch((e: Error) => console.log(`${e.name}: ${e.message}`));
console.log(bank.size, bank.verify(), counts);

// ---- CSV through stages that talk over channels
const csv = ["id,name,tags,score", ...Array.from({ length: 40 }, (_, i) => `${i},"n ${i % 7}, x",${i % 2 ? "a;b" : '"c ""q"""'},${(i * 37) % 11 === 0 ? "" : ((i * 37) % 100) / 4}`)].join("\r\n");
const parseRow = (line: string): string[] => [...line.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map(([, q, plain]) => q?.replaceAll('""', '"') ?? plain ?? "");
type Row = { id: number; name: string; tags: string[]; score: number | null };
const rows = new Channel<[number, string]>(), parsed = new Channel<Row>();
const [header, ...lines] = csv.split(/\r?\n/).map((l, i) => [i, l] as [number, string]);
const cols = parseRow(header![1]);
const producer = go(() => { for (const l of lines) rows.send(l); rows.close(); });
const parsers = [0, 1, 2].map(() => go(async () => { for (;;) { const { value, done } = await rows.recv(); if (done || !value) break; const cells = Object.fromEntries(parseRow(value[1]).map((c, i) => [cols[i]!, c] as const)); parsed.send({ id: +cells.id!, name: cells.name!, tags: cells.tags!.split(";"), score: cells.score ? +cells.score : null }); } }));
const done = Promise.all([producer, ...parsers]).then(() => parsed.close());
const table: Row[] = []; for (let r = await parsed.recv(); !r.done; r = await parsed.recv()) table.push(r.value!); await done;
const by = Object.groupBy(table.sort((a, b) => a.id - b.id), ({ name }) => name);
for (const [name, rs = []] of Object.entries(by).slice(0, 3)) { const known = rs.flatMap(({ score }) => score ?? []); console.log(name.padEnd(8), rs.length, (known.reduce((a, b) => a + b, 0) / known.length).toFixed(3), Math.min(...known), [...new Set(rs.flatMap((r) => r.tags))]); }

// ---- The eight puzzle, with a search from each start
type Board = string; const goal: Board = "12345678_";
const moves = (b: Board): Board[] => { const at = b.indexOf("_"), [x, y] = [at % 3, (at / 3) | 0]; return ([[1, 0], [-1, 0], [0, 1], [0, -1]] as const).flatMap(([dx, dy]) => { const nx = x + dx, ny = y + dy; if (nx < 0 || ny < 0 || nx > 2 || ny > 2) return []; const c = [...b], to = ny * 3 + nx; [c[at], c[to]] = [c[to]!, c[at]!]; return c.join(""); }); };
const far = (b: Board) => [...b].reduce((n, c, i) => (c === "_" ? n : n + Math.abs((i % 3) - ((+c - 1) % 3)) + Math.abs(((i / 3) | 0) - (((+c - 1) / 3) | 0))), 0);
const solve = (start: Board): number | undefined => { const best = new Map([[start, 0]]), buckets: Board[][] = [[start]]; for (let f = far(start), i = 0; i < 40; i++) for (let b; (b = buckets[i]?.pop()) !== undefined; ) { if (b === goal) return best.get(b); const g = best.get(b)! + 1; for (const n of moves(b)) if (g < (best.get(n) ?? Infinity)) { best.set(n, g); (buckets[g + far(n) - f + 1] ??= []).push(n); } } return undefined; };
console.log(await Promise.all(["1234567_8", "123_46758", "_12345678".replace("_12345678", "1234_5786"), "4123_5678".split("").sort().join("").replace(/(.*)_/, "_$1")].map((b) => go(() => [b, far(b), solve(b) ?? "none"] as const))));
