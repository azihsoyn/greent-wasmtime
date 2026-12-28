// Forms of published TypeScript sources with threads: methods as functions
// that take their `this`, a function with a copy for another typed array,
// constants in `case`, loops that narrow and are left early, options that are
// merged into a wider type, and functions that call their own properties.
import { go, Mutex } from "greent:threads";

const ADD = "add", MUL = "mul";
const Kind = { Low: 0, High: 1 } as const;
type Step = { type: typeof ADD; by: number } | { type: typeof MUL; by: number; kind: (typeof Kind)[keyof typeof Kind] };
type EmptyObj = {};
type Opts = { rounds?: number; salt?: Uint8Array };
type NamedOpts = Opts & { name?: string };

const hasOwn = Function.prototype.call.bind(Object.prototype.hasOwnProperty) as (o: object, k: string) => boolean;

function merge<A extends EmptyObj, B extends EmptyObj>(defaults: A, opts?: B, keys: readonly string[] = []): A & B {
  const all = defaults as Record<string, any>;
  const merged = Object.assign(Object.create(null), all, opts);
  if (opts === undefined) return merged as A & B;
  for (const k of keys) if (!hasOwn(opts, k) && k in opts) throw new TypeError(k);
  return merged as A & B;
}

class State {
  length = 0;
  S = new Int32Array(4);
  compress(msg: Int32Array, last: boolean): void {
    const S = this.S;
    for (let i = 0; i < msg.length; i++) S[i & 3] = Math.imul(S[(i + 1) & 3] ^ msg[i], 16777619) + this.length;
    if (last) S[0] = ~S[0];
  }
}
type Plain = { length: number; S: Int32Array };
const compress = Function.prototype.call.bind((State.prototype as any).compress) as (state: Plain, msg: Int32Array, last: boolean) => void;

function halve(u: Uint32Array): Uint32Array { for (let i = 0; i < u.length; i++) u[i] = u[i] >>> 1; return u; }
const halveSigned = halve as unknown as (u: Int32Array) => void;

const run = (steps: Step[], start: number): number => run.each(steps, start, 0);
run.each = (steps: Step[], start: number, from: number): number => {
  let n = start;
  for (const s of steps.slice(from)) {
    switch (s.type) {
      case ADD: n = (n + s.by) | 0; break;
      case MUL: n = s.kind === Kind.High ? Math.imul(n, s.by) : (n * s.by) % 1009; break;
    }
  }
  return n;
};

type Node = { v: number; next: Node | null };
function find(head: Node | null, v: number): number {
  let at: Node | null = head, seen = 0;
  while (at !== null) {
    if (at.v === v) break;
    seen++;
    if (at.next === null) return -1;
    at = at.next;
  }
  return seen;
}

const totals: Record<string, number> = {};
const lock = new Mutex();

async function work(id: number): Promise<[number, number, number, string]> {
  const plain: Plain = { length: id, S: new Int32Array([1, 2, 3, 4]) };
  const state = new State();
  const msg = new Int32Array(16);
  const steps: Step[] = [{ type: ADD, by: id }, { type: MUL, by: 31, kind: Kind.High }, { type: MUL, by: 3, kind: Kind.Low }];
  let list: Node | null = null;
  let n = id, where = 0, label = "";
  for (let i = 0; i < 2000; i++) {
    const opts: Opts = i % 2 ? { rounds: i } : { salt: new Uint8Array([i]) };
    const o: NamedOpts = merge({}, opts, ["rounds", "salt", "name"]);
    if (i % 3 === 0) o.name = "n" + (i % 7);
    msg[i & 15] = n + (o.rounds ?? o.salt![0]);
    label = o.name ?? label;
    halveSigned(msg);
    compress(plain, msg, i % 2 === 0);
    compress(state, msg, false);
    n = run(steps, n ^ plain.S[i & 3] ^ state.S[1]);
    if (i % 100 === 0) list = { v: i, next: list };
    where += find(list, (i % 25) * 100);
  }
  await lock.run(() => { totals["t" + id] = (totals["t" + id] ?? 0) + n; });
  return [n, where, plain.S[0], label];
}

const done = await Promise.all(Array.from({ length: 6 }, (_, id) => go(() => work(id))));
console.log(done);
console.log(Object.keys(totals).sort().map((k) => totals[k]));
