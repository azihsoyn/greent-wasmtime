// Deflate (RFC 1951), zlib (RFC 1950) and gzip (RFC 1952). What it compresses
// can have other bytes than Node's, and another length.

export interface ZlibOptions { level?: number; chunkSize?: number; windowBits?: number; memLevel?: number; strategy?: number }
type Input = string | Uint8Array | ArrayBuffer;
type Done = (error: Error | null, result: Buffer) => void;

class ZlibError extends Error {
  code: string;
  errno: number;
  constructor(message: string, code: string, errno: number) { super(message); this.code = code; this.errno = errno; }
}
const bad = (why: string): ZlibError => new ZlibError(why, "Z_DATA_ERROR", -3);
const short = (): ZlibError => new ZlibError("unexpected end of file", "Z_BUF_ERROR", -5);

const LENGTHS: Int32Array = new Int32Array([3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258]);
const LENGTH_BITS: Int32Array = new Int32Array([0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]);
const DISTANCES: Int32Array = new Int32Array([1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577]);
const DISTANCE_BITS: Int32Array = new Int32Array([0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13]);
const ORDER: Int32Array = new Int32Array([16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]);

function bytes(data: Input): Uint8Array {
  if (typeof data === "string") return Buffer.from(data);
  return data instanceof ArrayBuffer ? new Uint8Array(data) : data;
}

const CRC: Int32Array = new Int32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i;
  for (let k = 0; k < 8; k++) c = (c & 1) !== 0 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
  CRC[i] = c;
}
export function crc32(data: string | Uint8Array, value: number = 0): number {
  const b = bytes(data), n = b.length;
  let c = ~value;
  for (let i = 0; i < n; i++) c = CRC[(c ^ b[i]) & 255] ^ (c >>> 8);
  return ~c >>> 0;
}
function adler32(b: Uint8Array): number {
  let s = 1, t = 0;
  for (let i = 0; i < b.length;) {
    const end = Math.min(i + 3800, b.length);
    for (; i < end; i++) { s += b[i]; t += s; }
    s %= 65521;
    t %= 65521;
  }
  return ((t << 16) | s) >>> 0;
}

// --- Reading

// The codes of one Huffman tree: how many have each length, and what they
// stand for, in order.
class Codes {
  count: Int32Array = new Int32Array(16);
  symbols: Int32Array;
  // For the next 9 bits: the symbol and, below it, the length of its code.
  quick: Int32Array = new Int32Array(512);
  constructor(lengths: Int32Array, from: number, to: number) {
    this.symbols = new Int32Array(to - from);
    for (let i = from; i < to; i++) this.count[lengths[i]]++;
    this.count[0] = 0;
    const at = new Int32Array(16), next = new Int32Array(16);
    let left = 1, code = 0;
    for (let n = 1; n < 16; n++) {
      left = left * 2 - this.count[n];
      if (left < 0) throw bad("invalid code lengths set");
      at[n] = at[n - 1] + this.count[n - 1];
      code = (code + this.count[n - 1]) << 1;
      next[n] = code;
    }
    for (let i = from; i < to; i++) {
      const n = lengths[i];
      if (n === 0) continue;
      this.symbols[at[n]++] = i - from;
      const c = next[n]++;
      if (n > 9) continue;
      let turned = 0;
      for (let k = 0; k < n; k++) if ((c >> k & 1) !== 0) turned |= 1 << (n - 1 - k);
      for (let k = turned; k < 512; k += 1 << n) this.quick[k] = (i - from) << 4 | n;
    }
  }
}

class Inflater {
  data: Uint8Array;
  at: number;
  out: Uint8Array;
  size: number = 0;
  held: number = 0;
  bits: number = 0;
  constructor(data: Uint8Array, at: number) {
    this.data = data;
    this.at = at;
    this.out = new Uint8Array(Math.max(1024, data.length * 4));
  }
  take(n: number): number {
    while (this.bits < n) {
      if (this.at >= this.data.length) throw short();
      this.held |= this.data[this.at++] << this.bits;
      this.bits += 8;
    }
    const v = this.held & ((1 << n) - 1);
    this.held >>>= n;
    this.bits -= n;
    return v;
  }
  symbol(codes: Codes): number {
    while (this.bits < 9 && this.at < this.data.length) {
      this.held |= this.data[this.at++] << this.bits;
      this.bits += 8;
    }
    const q = codes.quick[this.held & 511], n = q & 15;
    if (n !== 0 && n <= this.bits) {
      this.held >>>= n;
      this.bits -= n;
      return q >> 4;
    }
    let code = 0, first = 0, index = 0;
    for (let k = 1; k < 16; k++) {
      code |= this.take(1);
      const count = codes.count[k];
      if (code - count < first) return codes.symbols[index + (code - first)];
      index += count;
      first = (first + count) << 1;
      code <<= 1;
    }
    throw bad("invalid literal/lengths set");
  }
  room(n: number): void {
    if (this.size + n <= this.out.length) return;
    const more = new Uint8Array(Math.max(this.out.length * 2, this.size + n));
    more.set(this.out.subarray(0, this.size));
    this.out = more;
  }
  codes(): [Codes, Codes] {
    const literals = this.take(5) + 257, distances = this.take(5) + 1, given = this.take(4) + 4;
    if (literals > 286 || distances > 30) throw bad("too many length or distance symbols");
    const first = new Int32Array(19), all = new Int32Array(320);
    for (let i = 0; i < given; i++) first[ORDER[i]] = this.take(3);
    const of = new Codes(first, 0, 19);
    for (let i = 0; i < literals + distances;) {
      const s = this.symbol(of);
      if (s < 16) { all[i++] = s; continue; }
      if (s === 16 && i === 0) throw bad("invalid bit length repeat");
      const v = s === 16 ? all[i - 1] : 0;
      let n = s === 16 ? 3 + this.take(2) : s === 17 ? 3 + this.take(3) : 11 + this.take(7);
      if (i + n > literals + distances) throw bad("invalid bit length repeat");
      while (n-- > 0) all[i++] = v;
    }
    if (all[256] === 0) throw bad("invalid code -- missing end-of-block");
    return [new Codes(all, 0, literals), new Codes(all, literals, literals + distances)];
  }
  run(): Uint8Array {
    let last = false;
    while (!last) {
      last = this.take(1) === 1;
      const kind = this.take(2);
      if (kind === 3) throw bad("invalid block type");
      if (kind === 0) {
        // The bytes that were read ahead.
        this.take(this.bits & 7);
        const n = this.take(16), not = this.take(16);
        if (n !== (~not & 0xffff)) throw bad("invalid stored block lengths");
        this.room(n);
        for (let i = 0; i < n; i++) this.out[this.size++] = this.take(8);
        continue;
      }
      const [literals, distances] = kind === 1 ? fixed() : this.codes();
      while (true) {
        const s = this.symbol(literals);
        if (s === 256) break;
        if (s < 256) {
          if (this.size === this.out.length) this.room(1);
          this.out[this.size++] = s;
          continue;
        }
        if (s > 285) throw bad("invalid literal/length code");
        const n = LENGTHS[s - 257] + this.take(LENGTH_BITS[s - 257]), d = this.symbol(distances);
        if (d > 29) throw bad("invalid distance code");
        const back = DISTANCES[d] + this.take(DISTANCE_BITS[d]);
        if (back > this.size) throw bad("invalid distance too far back");
        this.room(n);
        const out = this.out;
        let to = this.size;
        for (let i = 0; i < n; i++, to++) out[to] = out[to - back];
        this.size = to;
      }
    }
    // Whole bytes that were read ahead belong to what comes next.
    this.at -= this.bits >> 3;
    return this.out.subarray(0, this.size);
  }
}

let fixedCodes: [Codes, Codes] | null = null;
function fixedLengths(): Int32Array {
  const all = new Int32Array(320);
  for (let i = 0; i < 288; i++) all[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
  for (let i = 288; i < 318; i++) all[i] = 5;
  return all;
}
function fixed(): [Codes, Codes] {
  if (fixedCodes === null) {
    const all = fixedLengths();
    fixedCodes = [new Codes(all, 0, 288), new Codes(all, 288, 318)];
  }
  return fixedCodes;
}

// --- Writing

class Bits {
  out: Uint8Array;
  size: number = 0;
  held: number = 0;
  bits: number = 0;
  constructor(room: number) { this.out = new Uint8Array(room); }
  byte(v: number): void {
    if (this.size === this.out.length) {
      const more = new Uint8Array(this.out.length * 2 + 16);
      more.set(this.out);
      this.out = more;
    }
    this.out[this.size++] = v;
  }
  put(v: number, n: number): void {
    this.held |= v << this.bits;
    this.bits += n;
    while (this.bits >= 8) {
      this.byte(this.held & 255);
      this.held >>>= 8;
      this.bits -= 8;
    }
  }
  align(): void { if (this.bits > 0) this.put(0, 8 - this.bits); }
}

// Lengths of codes, at most `most`, for symbols that come so often.
function lengthsOf(often: Int32Array, most: number): Int32Array {
  const n = often.length, out = new Int32Array(n);
  const used: number[] = [];
  for (let i = 0; i < n; i++) if (often[i] > 0) used.push(i);
  if (used.length === 0) return out;
  if (used.length === 1) { out[used[0]] = 1; return out; }
  used.sort((a, b) => often[a] - often[b] || a - b);
  // Two queues: the symbols, and the pairs in the order in which they are made.
  const m = used.length, weight = new Float64Array(2 * m), parent = new Int32Array(2 * m), deep = new Int32Array(2 * m);
  for (let i = 0; i < m; i++) weight[i] = often[used[i]];
  let a = 0, b = m;
  for (let to = m; to < 2 * m - 1; to++) {
    for (let k = 0; k < 2; k++) {
      const one = a < m && (b >= to || weight[a] <= weight[b]) ? a++ : b++;
      weight[to] += weight[one];
      parent[one] = to;
    }
  }
  const count = new Int32Array(most + 1);
  for (let i = 2 * m - 3; i >= 0; i--) {
    deep[i] = deep[parent[i]] + 1;
    if (i < m) count[Math.min(most, deep[i])]++;
  }
  // Those that were too long make too many codes.
  let over = 0;
  for (let k = 1; k <= most; k++) over += count[k] << (most - k);
  over -= 1 << most;
  while (over > 0) {
    let k = most - 1;
    while (count[k] === 0) k--;
    count[k]--;
    count[k + 1] += 2;
    count[most]--;
    over--;
  }
  let i = 0;
  for (let k = most; k > 0; k--) for (let c = count[k]; c > 0; c--) out[used[i++]] = k;
  return out;
}

// The codes of these lengths, with the first bit lowest.
function codesOf(lengths: Int32Array): Int32Array {
  const count = new Int32Array(16), next = new Int32Array(16), out = new Int32Array(lengths.length);
  for (let i = 0; i < lengths.length; i++) count[lengths[i]]++;
  count[0] = 0;
  for (let n = 1, code = 0; n < 16; n++) { code = (code + count[n - 1]) << 1; next[n] = code; }
  for (let i = 0; i < lengths.length; i++) {
    const n = lengths[i];
    if (n === 0) continue;
    const c = next[n]++;
    let turned = 0;
    for (let k = 0; k < n; k++) if ((c >> k & 1) !== 0) turned |= 1 << (n - 1 - k);
    out[i] = turned;
  }
  return out;
}

const LENGTH_CODE: Uint8Array = new Uint8Array(259);
for (let i = 0; i < 29; i++) for (let n: number = +LENGTHS[i]; n < (i === 28 ? 259 : LENGTHS[i + 1]); n++) LENGTH_CODE[n] = i;
LENGTH_CODE[258] = 28;
function distanceCode(d: number): number {
  let low = 0, high = 29;
  while (low < high) {
    const mid = (low + high + 1) >> 1;
    if (DISTANCES[mid] <= d) low = mid; else high = mid - 1;
  }
  return low;
}

const MOST = 32768;
class Deflater {
  w: Bits;
  data: Uint8Array;
  // Each a literal, or a length and a distance: `length << 16 | distance`.
  parts: Int32Array = new Int32Array(MOST);
  count: number = 0;
  literals: Int32Array = new Int32Array(286);
  distances: Int32Array = new Int32Array(30);
  constructor(data: Uint8Array, w: Bits) { this.data = data; this.w = w; }

  stored(from: number, to: number, last: boolean): void {
    const w = this.w;
    do {
      const n = Math.min(65535, to - from);
      w.put(last && from + n === to ? 1 : 0, 3);
      w.align();
      w.put(n, 16);
      w.put(~n & 0xffff, 16);
      for (let i = 0; i < n; i++) w.byte(this.data[from + i]);
      from += n;
    } while (from < to);
  }

  block(from: number, to: number, last: boolean): void {
    const w = this.w;
    this.literals[256] = 1;
    const own = lengthsOf(this.literals, 15), far = lengthsOf(this.distances, 15);
    let nl = 286, nd = 30;
    while (nl > 257 && own[nl - 1] === 0) nl--;
    while (nd > 1 && far[nd - 1] === 0) nd--;
    // The lengths of the codes, with repeats: `symbol | extra << 8`.
    const all = new Int32Array(nl + nd), runs: number[] = [], often = new Int32Array(19);
    all.set(own.subarray(0, nl));
    all.set(far.subarray(0, nd), nl);
    for (let i = 0; i < all.length;) {
      const v = all[i];
      let n = 1;
      while (i + n < all.length && all[i + n] === v) n++;
      i += n;
      if (v !== 0) { runs.push(v); often[v]++; n--; }
      while (n >= 3) {
        const some = Math.min(n, v !== 0 ? 6 : 138), s = v !== 0 ? 16 : some <= 10 ? 17 : 18;
        runs.push(s | (some - (s === 18 ? 11 : 3)) << 8);
        often[s]++;
        n -= some;
      }
      for (; n > 0; n--) { runs.push(v); often[v]++; }
    }
    const first = lengthsOf(often, 7), firstCodes = codesOf(first);
    let given = 19;
    while (given > 4 && first[ORDER[given - 1]] === 0) given--;
    const usual = fixedLengths();
    let extra = 0, dynamic = 14 + 3 * given, plain = 0;
    for (const r of runs) dynamic += first[r & 255] + ((r & 255) === 16 ? 2 : (r & 255) === 17 ? 3 : (r & 255) === 18 ? 7 : 0);
    for (let i = 0; i < 286; i++) {
      dynamic += this.literals[i] * own[i];
      plain += this.literals[i] * usual[i];
      if (i > 256) extra += this.literals[i] * LENGTH_BITS[i - 257];
    }
    for (let i = 0; i < 30; i++) { dynamic += this.distances[i] * far[i]; plain += this.distances[i] * 5; extra += this.distances[i] * DISTANCE_BITS[i]; }
    if ((to - from) * 8 + 40 < Math.min(dynamic, plain) + extra) {
      this.stored(from, to, last);
    } else {
      const lit = plain <= dynamic ? usual.subarray(0, 288) : own, dist = plain <= dynamic ? usual.subarray(288, 318) : far;
      w.put((last ? 1 : 0) | (plain <= dynamic ? 2 : 4), 3);
      if (dynamic < plain) {
        w.put(nl - 257, 5);
        w.put(nd - 1, 5);
        w.put(given - 4, 4);
        for (let i = 0; i < given; i++) w.put(first[ORDER[i]], 3);
        for (const r of runs) {
          const s = r & 255;
          w.put(firstCodes[s], first[s]);
          if (s >= 16) w.put(r >> 8, s === 16 ? 2 : s === 17 ? 3 : 7);
        }
      }
      const litCodes = codesOf(lit), distCodes = codesOf(dist);
      for (let i = 0; i < this.count; i++) {
        const p = this.parts[i];
        if (p < 256) { w.put(litCodes[p], lit[p]); continue; }
        const n = p >> 16, d = p & 0xffff, c = LENGTH_CODE[n], k = distanceCode(d);
        w.put(litCodes[c + 257], lit[c + 257]);
        w.put(n - LENGTHS[c], LENGTH_BITS[c]);
        w.put(distCodes[k], dist[k]);
        w.put(d - DISTANCES[k], DISTANCE_BITS[k]);
      }
      w.put(litCodes[256], lit[256]);
    }
    this.count = 0;
    this.literals.fill(0);
    this.distances.fill(0);
  }

  run(level: number): void {
    const data = this.data, n = data.length;
    if (level === 0) { this.stored(0, n, true); return; }
    const tries = level < 4 ? 8 : level < 7 ? 64 : 256, head = new Int32Array(32768).fill(-1), before = new Int32Array(32768);
    let from = 0, i = 0, heldLength = 0, heldDistance = 0;
    while (i < n) {
      let length = 0, distance = 0;
      if (i + 2 < n) {
        // Where the next three bytes were last.
        const h = Math.imul(data[i] | data[i + 1] << 8 | data[i + 2] << 16, 0x9e3779b1) >>> 17;
        let at = head[h];
        before[i & 32767] = at;
        head[h] = i;
        let ends = data[i];
        const most = Math.min(258, n - i);
        for (let k = heldLength >= 32 ? tries >> 2 : tries; k > 0 && at >= 0 && i - at <= 32767; k--) {
          if (data[at + length] === ends) {
            let m = 0;
            while (m < most && data[at + m] === data[i + m]) m++;
            if (m > length) { length = m; distance = i - at; if (m === most) break; ends = data[i + m]; }
          }
          const next = before[at & 32767];
          if (next >= at) break;
          at = next;
        }
        if (length < 3 || (length === 3 && distance > 4096)) length = 0;
      }
      // A match waits for one that is longer at the next byte.
      if (heldLength > 0 && heldLength >= length) {
        this.parts[this.count++] = heldLength << 16 | heldDistance;
        this.literals[257 + LENGTH_CODE[heldLength]]++;
        this.distances[distanceCode(heldDistance)]++;
        const end = i - 1 + heldLength;
        for (i++; i < end; i++) {
          if (i + 2 >= n) continue;
          const h = Math.imul(data[i] | data[i + 1] << 8 | data[i + 2] << 16, 0x9e3779b1) >>> 17;
          before[i & 32767] = head[h];
          head[h] = i;
        }
        heldLength = 0;
      } else {
        if (heldLength > 0) { this.parts[this.count++] = data[i - 1]; this.literals[data[i - 1]]++; }
        heldLength = length;
        heldDistance = distance;
        if (length === 0) { this.parts[this.count++] = data[i]; this.literals[data[i]]++; }
        i++;
      }
      if (this.count >= MOST - 2) {
        const end = heldLength > 0 ? i - 1 : i;
        this.block(from, end, false);
        from = end;
      }
    }
    if (heldLength > 0) {
      this.parts[this.count++] = heldLength << 16 | heldDistance;
      this.literals[257 + LENGTH_CODE[heldLength]]++;
      this.distances[distanceCode(heldDistance)]++;
    }
    this.block(from, n, true);
  }
}

// --- What Node has

export function __packed(data: Input, kind: number, options?: ZlibOptions): Buffer {
  const b = bytes(data), w = new Bits((b.length >> 1) + 64), given = options?.level ?? -1, level = given < 0 ? 6 : given;
  if (kind === 1) for (const x of [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, level === 9 ? 2 : level === 1 ? 4 : 0, 0x13]) w.byte(x);
  if (kind === 2) { w.byte(0x78); w.byte(level < 2 ? 0x01 : level < 6 ? 0x5e : level === 6 ? 0x9c : 0xda); }
  new Deflater(b, w).run(level);
  w.align();
  if (kind === 1) {
    const c = crc32(b);
    for (let k = 0; k < 32; k += 8) w.byte(c >>> k & 255);
    for (let k = 0; k < 32; k += 8) w.byte(b.length >>> k & 255);
  }
  if (kind === 2) { const a = adler32(b); for (let k = 24; k >= 0; k -= 8) w.byte(a >>> k & 255); }
  return Buffer.from(w.out.subarray(0, w.size));
}

export function __unpacked(data: Input, kind: number): Buffer {
  const b = bytes(data);
  if (kind === 3) kind = b.length > 1 && b[0] === 0x1f && b[1] === 0x8b ? 1 : 2;
  if (b.length === 0) throw short();
  if (kind === 0) return Buffer.from(new Inflater(b, 0).run());
  if (kind === 2) {
    if (b.length < 2) throw short();
    if ((b[0] << 8 | b[1]) % 31 !== 0) throw bad("incorrect header check");
    if ((b[0] & 15) !== 8) throw bad("unknown compression method");
    const r = new Inflater(b, 2), out = r.run();
    if (r.at + 4 > b.length) throw short();
    if (((b[r.at] << 24 | b[r.at + 1] << 16 | b[r.at + 2] << 8 | b[r.at + 3]) >>> 0) !== adler32(out)) throw bad("incorrect data check");
    return Buffer.from(out);
  }
  // Several files in one follow each other.
  const all: Buffer[] = [];
  let at = 0;
  while (at < b.length) {
    if (b[at] !== 0x1f || (at + 1 < b.length && b[at + 1] !== 0x8b)) {
      if (at > 0) break;
      throw bad("incorrect header check");
    }
    if (at + 10 > b.length) throw short();
    if (b[at + 2] !== 8) throw bad("unknown compression method");
    const flags = b[at + 3];
    let i = at + 10;
    if ((flags & 4) !== 0) i += 2 + (b[i] | b[i + 1] << 8);
    for (const bit of [8, 16]) if ((flags & bit) !== 0) { while (i < b.length && b[i] !== 0) i++; i++; }
    if ((flags & 2) !== 0) i += 2;
    const r = new Inflater(b, i), out = r.run();
    i = r.at;
    if (i + 8 > b.length) throw short();
    if (((b[i] | b[i + 1] << 8 | b[i + 2] << 16 | b[i + 3] << 24) >>> 0) !== crc32(out)) throw bad("incorrect data check");
    if (((b[i + 4] | b[i + 5] << 8 | b[i + 6] << 16 | b[i + 7] << 24) >>> 0) !== out.length >>> 0) throw bad("incorrect length check");
    all.push(Buffer.from(out));
    at = i + 8;
  }
  return all.length === 1 ? all[0] : Buffer.concat(all);
}

export function gzipSync(data: Input, options?: ZlibOptions): Buffer { return __packed(data, 1, options); }
export function deflateSync(data: Input, options?: ZlibOptions): Buffer { return __packed(data, 2, options); }
export function deflateRawSync(data: Input, options?: ZlibOptions): Buffer { return __packed(data, 0, options); }
export function gunzipSync(data: Input, options?: ZlibOptions): Buffer { return __unpacked(data, 1); }
export function inflateSync(data: Input, options?: ZlibOptions): Buffer { return __unpacked(data, 2); }
export function inflateRawSync(data: Input, options?: ZlibOptions): Buffer { return __unpacked(data, 0); }
export function unzipSync(data: Input, options?: ZlibOptions): Buffer { return __unpacked(data, 3); }

function later(options: ZlibOptions | Done, done: Done | undefined, work: (o: ZlibOptions) => Buffer): void {
  const own: ZlibOptions = typeof options === "function" ? {} : options, f = typeof options === "function" ? options : done!;
  __setImmediate(() => {
    let out = Buffer.alloc(0);
    try { out = work(own); } catch (e) { f(e as Error, out); return; }
    f(null, out);
  });
}
export function gzip(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, (o) => __packed(data, 1, o)); }
export function deflate(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, (o) => __packed(data, 2, o)); }
export function deflateRaw(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, (o) => __packed(data, 0, o)); }
export function gunzip(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, () => __unpacked(data, 1)); }
export function inflate(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, () => __unpacked(data, 2)); }
export function inflateRaw(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, () => __unpacked(data, 0)); }
export function unzip(data: Input, options: ZlibOptions | Done, done?: Done): void { later(options, done, () => __unpacked(data, 3)); }

class Constants {
  readonly Z_NO_FLUSH: number = 0;
  readonly Z_PARTIAL_FLUSH: number = 1;
  readonly Z_SYNC_FLUSH: number = 2;
  readonly Z_FULL_FLUSH: number = 3;
  readonly Z_FINISH: number = 4;
  readonly Z_BLOCK: number = 5;
  readonly Z_OK: number = 0;
  readonly Z_STREAM_END: number = 1;
  readonly Z_NEED_DICT: number = 2;
  readonly Z_ERRNO: number = -1;
  readonly Z_STREAM_ERROR: number = -2;
  readonly Z_DATA_ERROR: number = -3;
  readonly Z_MEM_ERROR: number = -4;
  readonly Z_BUF_ERROR: number = -5;
  readonly Z_VERSION_ERROR: number = -6;
  readonly Z_NO_COMPRESSION: number = 0;
  readonly Z_BEST_SPEED: number = 1;
  readonly Z_BEST_COMPRESSION: number = 9;
  readonly Z_DEFAULT_COMPRESSION: number = -1;
  readonly Z_FILTERED: number = 1;
  readonly Z_HUFFMAN_ONLY: number = 2;
  readonly Z_RLE: number = 3;
  readonly Z_FIXED: number = 4;
  readonly Z_DEFAULT_STRATEGY: number = 0;
  readonly ZLIB_VERNUM: number = 4897;
  readonly DEFLATE: number = 1;
  readonly INFLATE: number = 2;
  readonly GZIP: number = 3;
  readonly GUNZIP: number = 4;
  readonly DEFLATERAW: number = 5;
  readonly INFLATERAW: number = 6;
  readonly UNZIP: number = 7;
  readonly Z_MIN_WINDOWBITS: number = 8;
  readonly Z_MAX_WINDOWBITS: number = 15;
  readonly Z_DEFAULT_WINDOWBITS: number = 15;
  readonly Z_MIN_CHUNK: number = 64;
  readonly Z_MAX_CHUNK: number = Infinity;
  readonly Z_DEFAULT_CHUNK: number = 16384;
  readonly Z_MIN_MEMLEVEL: number = 1;
  readonly Z_MAX_MEMLEVEL: number = 9;
  readonly Z_DEFAULT_MEMLEVEL: number = 8;
  readonly Z_MIN_LEVEL: number = -1;
  readonly Z_MAX_LEVEL: number = 9;
  readonly Z_DEFAULT_LEVEL: number = -1;
}
export const constants = new Constants();
// Older names of the same.
export const Z_NO_FLUSH: number = 0;
export const Z_PARTIAL_FLUSH: number = 1;
export const Z_SYNC_FLUSH: number = 2;
export const Z_FULL_FLUSH: number = 3;
export const Z_FINISH: number = 4;
export const Z_BLOCK: number = 5;
export const Z_OK: number = 0;
export const Z_STREAM_END: number = 1;
export const Z_NEED_DICT: number = 2;
export const Z_ERRNO: number = -1;
export const Z_STREAM_ERROR: number = -2;
export const Z_DATA_ERROR: number = -3;
export const Z_MEM_ERROR: number = -4;
export const Z_BUF_ERROR: number = -5;
export const Z_VERSION_ERROR: number = -6;
export const Z_NO_COMPRESSION: number = 0;
export const Z_BEST_SPEED: number = 1;
export const Z_BEST_COMPRESSION: number = 9;
export const Z_DEFAULT_COMPRESSION: number = -1;
export const Z_FILTERED: number = 1;
export const Z_HUFFMAN_ONLY: number = 2;
export const Z_RLE: number = 3;
export const Z_FIXED: number = 4;
export const Z_DEFAULT_STRATEGY: number = 0;
export const Z_MIN_WINDOWBITS: number = 8;
export const Z_MAX_WINDOWBITS: number = 15;
export const Z_DEFAULT_WINDOWBITS: number = 15;
export const Z_MIN_CHUNK: number = 64;
export const Z_MAX_CHUNK: number = Infinity;
export const Z_DEFAULT_CHUNK: number = 16384;
export const Z_MIN_MEMLEVEL: number = 1;
export const Z_MAX_MEMLEVEL: number = 9;
export const Z_DEFAULT_MEMLEVEL: number = 8;
export const Z_MIN_LEVEL: number = -1;
export const Z_MAX_LEVEL: number = 9;
export const Z_DEFAULT_LEVEL: number = -1;
