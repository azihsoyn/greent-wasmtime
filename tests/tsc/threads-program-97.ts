// Forms of published TypeScript sources with threads: hash objects behind an
// interface, functions that get properties as an `any`, prototypes compared,
// a `const` list without a type, and defaults that are given `undefined`.
import { go, Mutex } from "greent:threads";

interface Hash<T> { outputLen: number; update(data: Uint8Array): this; digest(): number; clone(to?: T): T }
type Opts = { seed?: number };
type Maker<T, O = undefined> = O extends undefined ? () => T : (opts?: O) => T;
type Hasher<T extends Hash<T> = Hash<any>, O = undefined> = { outputLen: number; oid?: string } &
  (O extends undefined ? { (data: Uint8Array): number; create(): T } : { (data: Uint8Array, opts?: O): number; create(opts?: O): T });

abstract class Base<T extends Base<T>> implements Hash<T> {
  protected s?: Uint32Array;
  outputLen = 4;
  protected mix(x: number): void { const s = this.s!; s[0] = Math.imul(s[0] ^ x, 16777619) >>> 0; }
  update(data: Uint8Array): this { for (const x of data) this.mix(x); return this; }
  digest(): number { return this.s![0]; }
  plain(): boolean { return this.mix === Base.prototype.mix; }
  abstract clone(to?: T): T;
}
class Fnv extends Base<Fnv> {
  protected override s: Uint32Array;
  constructor(seed: number = 2166136261) { super(); this.s = new Uint32Array([seed]); }
  clone(to?: Fnv): Fnv {
    to ||= Object.create(Object.getPrototypeOf(this), {});
    to = to as this;
    to.s = this.s.slice();
    to.outputLen = this.outputLen;
    return to;
  }
}
class Twice extends Fnv { protected mix(x: number): void { super.mix(x); super.mix(x + 1); } }

function init<T extends Hash<T>, O = undefined>(h: any, make: Maker<T, O>, oid?: string): Hasher<T, O> {
  const one = make(undefined as O);
  h.outputLen = one.outputLen;
  h.create = (opts?: O) => make(opts as O);
  if (oid) Object.assign(h, { oid });
  return Object.freeze(h) as Hasher<T, O>;
}
function hasher<T extends Hash<T>, O = undefined>(make: Maker<T, O>, oid?: string): Hasher<T, O> {
  const h = (data: Uint8Array, opts?: O) => make(opts as O).update(data).digest();
  return init(h, make, oid);
}
const fnv = hasher<Fnv, Opts>((opts: Opts = {}) => new Fnv(opts.seed), "1.2");
const twice = hasher(() => new Twice(), undefined);

const results = new Map<string, number[]>();
const lock = new Mutex();

async function work(id: number): Promise<[number, number, number, boolean[]]> {
  const own = hasher<Fnv, Opts>((opts: Opts = {}) => new Fnv(opts.seed ?? id));
  const seen = [];
  const data = new Uint8Array(64);
  let a = 0, b = 0;
  const words: Int32Array | Uint32Array = id % 2 ? new Int32Array(4) : new Uint32Array(4);
  for (let i = 0; i < 1500; i++) {
    data[i % 64] = i + id;
    const h = fnv.create({ seed: i });
    const copy = h.update(data).clone();
    a = (a + copy.update(data).digest() + own(data)) | 0;
    b = (b ^ twice(data) ^ fnv(data, { seed: i })) | 0;
    words[i % 4] ^= a;
    if (i % 500 === 0) seen.push(a);
  }
  const kinds = [new Fnv().plain(), new Twice().plain(), Object.getPrototypeOf(new Twice()) === Twice.prototype, Object.getPrototypeOf(data) === Uint8Array.prototype];
  await lock.run(() => { results.set("t" + id, seen); });
  return [a, b, words[0] | 0, kinds];
}

const done = await Promise.all(Array.from({ length: 6 }, (_, id) => go(() => work(id))));
console.log(done);
console.log([...results].sort((x, y) => (x[0] < y[0] ? -1 : 1)), fnv.outputLen, fnv.oid, twice.oid);
