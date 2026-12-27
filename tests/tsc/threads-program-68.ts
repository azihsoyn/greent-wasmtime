// Binary codecs: a schema-driven binary format, varints, LZ77 with Huffman coding and CRC-32, with blocks packed on several threads.
import { go, Channel } from "greent:threads";

// ---- a writer and reader of bytes ----
class ByteWriter {
  #buf = new Uint8Array(16);
  #view = new DataView(this.#buf.buffer);
  length = 0;
  #room(n: number) {
    if (this.length + n <= this.#buf.length) return;
    const next = new Uint8Array(Math.max(this.#buf.length * 2, this.length + n));
    next.set(this.#buf.subarray(0, this.length));
    this.#buf = next;
    this.#view = new DataView(next.buffer);
  }
  u8(v: number): this { this.#room(1); this.#buf[this.length++] = v; return this; }
  u32(v: number): this { this.#room(4); this.#view.setUint32(this.length, v, true); this.length += 4; return this; }
  f64(v: number): this { this.#room(8); this.#view.setFloat64(this.length, v, true); this.length += 8; return this; }
  varint(v: number): this { while (v >= 0x80) { this.u8((v & 0x7f) | 0x80); v = Math.floor(v / 128); } return this.u8(v); }
  zigzag(v: number): this { return this.varint(v < 0 ? -v * 2 - 1 : v * 2); }
  bytes(b: Uint8Array): this { this.#room(b.length); this.#buf.set(b, this.length); this.length += b.length; return this; }
  done(): Uint8Array { return this.#buf.slice(0, this.length); }
}
class ByteReader {
  readonly #buf: Uint8Array;
  readonly #view: DataView;
  at = 0;
  constructor(buf: Uint8Array) { this.#buf = buf; this.#view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength); }
  get left() { return this.#buf.length - this.at; }
  #take(n: number): number { if (this.left < n) throw new RangeError(`need ${n} bytes at ${this.at}, have ${this.left}`); const at = this.at; this.at += n; return at; }
  u8() { return this.#buf[this.#take(1)]!; }
  u32() { return this.#view.getUint32(this.#take(4), true); }
  f64() { return this.#view.getFloat64(this.#take(8), true); }
  varint() { let v = 0, scale = 1; for (;;) { const b = this.u8(); v += (b & 0x7f) * scale; if (b < 0x80) return v; scale *= 128; } }
  zigzag() { const v = this.varint(); return v % 2 ? -(v + 1) / 2 : v / 2; }
  bytes(n: number) { const at = this.#take(n); return this.#buf.subarray(at, at + n); }
}

// ---- codecs built from smaller ones ----
interface Codec<T> { write(w: ByteWriter, v: T): void; read(r: ByteReader): T; }
type TypeOf<C> = C extends Codec<infer T> ? T : never;
const codec = <T>(write: Codec<T>["write"], read: Codec<T>["read"]): Codec<T> => ({ write, read });
const int = codec<number>((w, v) => { w.zigzag(v); }, (r) => r.zigzag());
const float = codec<number>((w, v) => { w.f64(v); }, (r) => r.f64());
const bool = codec<boolean>((w, v) => { w.u8(+v); }, (r) => r.u8() === 1);
const encoder = new TextEncoder(), decoder = new TextDecoder();
const text = codec<string>((w, v) => { const b = encoder.encode(v); w.varint(b.length).bytes(b); }, (r) => decoder.decode(r.bytes(r.varint())));
const list = <T>(of: Codec<T>): Codec<T[]> => codec((w, vs) => { w.varint(vs.length); for (const v of vs) of.write(w, v); }, (r) => Array.from({ length: r.varint() }, () => of.read(r)));
const maybe = <T>(of: Codec<T>): Codec<T | undefined> => codec((w, v) => { w.u8(v === undefined ? 0 : 1); if (v !== undefined) of.write(w, v); }, (r) => (r.u8() ? of.read(r) : undefined));
const mapOf = <K, V>(k: Codec<K>, v: Codec<V>): Codec<Map<K, V>> => codec((w, m) => { w.varint(m.size); m.forEach((b, a) => { k.write(w, a); v.write(w, b); }); }, (r) => { const m = new Map<K, V>(); for (let n = r.varint(); n > 0; n--) m.set(k.read(r), v.read(r)); return m; });
const oneOf = <const T extends readonly string[]>(...names: T): Codec<T[number]> => codec((w, v) => { w.u8(names.indexOf(v)); }, (r) => names[r.u8()]!);
type Fields = Record<string, Codec<any>>;
type Struct<F extends Fields> = { [K in keyof F]: TypeOf<F[K]> };
function struct<F extends Fields>(fields: F): Codec<Struct<F>> & { readonly names: readonly (keyof F & string)[] } {
  const all = Object.entries(fields);
  return {
    names: Object.keys(fields),
    write(w, v) { for (const [name, c] of all) c.write(w, v[name as keyof F]); },
    read(r) { const out: Partial<Struct<F>> = {}; for (const [name, c] of all) out[name as keyof F] = c.read(r); return out as Struct<F>; },
  };
}
const encode = <T>(c: Codec<T>, v: T) => { const w = new ByteWriter(); c.write(w, v); return w.done(); };
const decode = <T>(c: Codec<T>, b: Uint8Array): T => { const r = new ByteReader(b), v = c.read(r); if (r.left) throw new Error(`${r.left} bytes are left`); return v; };

const Point = struct({ x: float, y: float });
const Shape = struct({ id: int, name: text, kind: oneOf("circle", "polygon"), points: list(Point), tags: mapOf(text, int), parent: maybe(int), hidden: bool });
type Shape = TypeOf<typeof Shape>;
const shapes: Shape[] = [
  { id: 1, name: "Kreis ⭕", kind: "circle", points: [{ x: 0.5, y: -1.25 }], tags: new Map([["r", 3], ["z", -300]]), parent: undefined, hidden: false },
  { id: -70000, name: "", kind: "polygon", points: Array.from({ length: 3 }, (_, i) => ({ x: i / 3, y: i ** 2 })), tags: new Map(), parent: 1, hidden: true },
];
const packed = encode(list(Shape), shapes);
console.log(packed.length, Buffer.from(packed).toString("hex").slice(0, 60), Shape.names.join());
const back = decode(list(Shape), packed);
console.log(back[0]?.name, back[0]?.tags, back[1]?.points.at(-1), back[1]?.parent, JSON.stringify(back) === JSON.stringify(shapes));
try { decode(list(Shape), packed.subarray(0, 40)); } catch (e) { console.log(`${e}`); }
try { decode(int, Uint8Array.of(4, 5)); } catch (e) { console.log(`${e}`); }
console.log([0, -1, 63, 64, 2 ** 40, -(2 ** 50)].map((v) => [encode(int, v).length, decode(int, encode(int, v)) === v]));

// ---- compression ----
const CRC = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n; });
const crc32 = (b: Uint8Array) => { let c = ~0; for (const x of b) c = CRC[(c ^ x) & 255]! ^ (c >>> 8); return ~c >>> 0; };
type Op = { lit: number } | { dist: number; len: number };
function* matches(data: Uint8Array, window = 4096): Generator<Op> {
  const heads = new Map<number, number[]>();
  const note = (i: number) => { if (i + 2 < data.length) { const k = (data[i]! << 16) | (data[i + 1]! << 8) | data[i + 2]!; const l = heads.get(k); if (l) l.push(i); else heads.set(k, [i]); } };
  for (let i = 0; i < data.length; ) {
    let best = { dist: 0, len: 2 };
    const near = i + 2 < data.length ? heads.get((data[i]! << 16) | (data[i + 1]! << 8) | data[i + 2]!) : undefined;
    for (const j of near?.slice(-16).reverse() ?? []) {
      if (i - j > window) break;
      let len = 3;
      while (len < 255 && i + len < data.length && data[j + len] === data[i + len]) len++;
      if (len > best.len) best = { dist: i - j, len };
    }
    if (best.dist) { yield best; for (let k = 0; k < best.len; k++) note(i + k); i += best.len; } else { yield { lit: data[i]! }; note(i++); }
  }
}
type HNode = { weight: number; order: number } & ({ symbol: number } | { kids: [HNode, HNode] });
function lengths(weights: ReadonlyMap<number, number>): [symbol: number, bits: number][] {
  const nodes: HNode[] = [...weights].map(([symbol, weight], order) => ({ symbol, weight, order }));
  let order = nodes.length;
  while (nodes.length > 1) {
    nodes.sort((a, b) => b.weight - a.weight || b.order - a.order);
    const [a, b] = [nodes.pop()!, nodes.pop()!];
    nodes.push({ kids: [a, b], weight: a.weight + b.weight, order: order++ });
  }
  const out: [number, number][] = [];
  const walk = (n: HNode, depth: number): void => { if ("symbol" in n) out.push([n.symbol, Math.max(depth, 1)]); else for (const k of n.kids) walk(k, depth + 1); };
  if (nodes[0]) walk(nodes[0], 0);
  return out.sort(([s, a], [t, b]) => a - b || s - t);
}
function codes(all: readonly (readonly [number, number])[]): Map<number, { code: number; bits: number }> {
  let code = 0, last = 0;
  return new Map(all.map(([symbol, bits]) => { code <<= bits - last; last = bits; return [symbol, { code: code++, bits }]; }));
}
function pack(data: Uint8Array): Uint8Array {
  const ops = [...matches(data)], weights = new Map<number, number>();
  const symbol = (op: Op) => ("lit" in op ? op.lit : 256);
  for (const op of ops) weights.set(symbol(op), (weights.get(symbol(op)) ?? 0) + 1);
  const table = lengths(weights), by = codes(table), w = new ByteWriter();
  w.u32(crc32(data)).varint(data.length).varint(ops.length).varint(table.length);
  for (const [s, bits] of table) w.varint(s).u8(bits);
  let hold = 0, n = 0;
  const put = (v: number, bits: number) => { for (let i = bits - 1; i >= 0; i--) { hold = (hold << 1) | ((v >>> i) & 1); if (++n === 8) { w.u8(hold); hold = n = 0; } } };
  for (const op of ops) { const { code, bits } = by.get(symbol(op))!; put(code, bits); if ("dist" in op) { put(op.dist, 13); put(op.len, 8); } }
  if (n) w.u8(hold << (8 - n));
  return w.done();
}
function unpack(bytes: Uint8Array): Uint8Array {
  const r = new ByteReader(bytes), sum = r.u32(), out = new Uint8Array(r.varint()), count = r.varint();
  const table = Array.from({ length: r.varint() }, (): [number, number] => [r.varint(), r.u8()]);
  const by = new Map([...codes(table)].map(([s, { code, bits }]) => [(1 << bits) | code, s] as const));
  let hold = 0, n = 0, at = 0;
  const bit = () => { if (!n) { hold = r.u8(); n = 8; } return (hold >>> --n) & 1; };
  const take = (bits: number) => { let v = 0; while (bits--) v = (v << 1) | bit(); return v; };
  for (let i = 0; i < count; i++) {
    let key = 1, s: number | undefined;
    while ((s = by.get(key)) === undefined) key = (key << 1) | bit();
    if (s < 256) out[at++] = s;
    else { const dist = take(13), len = take(8); for (let k = 0; k < len; k++, at++) out[at] = out[at - dist]!; }
  }
  if (crc32(out) !== sum) throw new Error("the checksum does not match");
  return out;
}
const words = "the quick brown fox jumps over the lazy dog while seven green threads pack blocks of bytes".split(" ");
let seed = 7;
const rnd = (n: number) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const source = encoder.encode(Array.from({ length: 9000 }, () => words[rnd(words.length)]).join(" "));
console.log(source.length, crc32(source).toString(16), lengths(new Map([[1, 5], [2, 1], [3, 1], [4, 8]])));
const SIZE = 4096, blocks = Math.ceil(source.length / SIZE);
const jobs = new Channel<number>(4), done = new Array<Uint8Array | undefined>(blocks);
const threads = Array.from({ length: 5 }, () => go(async () => { let n = 0; for await (const i of jobs) { done[i] = pack(source.subarray(i * SIZE, (i + 1) * SIZE)); n += done[i]!.length; } return n; }));
for (let i = 0; i < blocks; i++) await jobs.send(i);
jobs.close();
const total = (await Promise.all(threads)).reduce((a, b) => a + b, 0);
console.log(blocks, total, (total / source.length).toFixed(3), done.slice(0, 3).map((b) => crc32(b!).toString(16)));
const again = await Promise.all(done.map((b) => go(() => unpack(b!))));
const joined = new Uint8Array(again.reduce((n, b) => n + b.length, 0));
again.reduce((at, b) => (joined.set(b, at), at + b.length), 0);
console.log(joined.length, crc32(joined) === crc32(source), decoder.decode(joined.subarray(0, 43)));
const broken = done[0]!.slice(); broken[broken.length - 9]! ^= 4;
console.log(await go(() => unpack(broken)).then(() => "fine", (e: Error) => e.message));
