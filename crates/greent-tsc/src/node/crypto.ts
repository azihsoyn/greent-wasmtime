// The parts of `node:crypto` for random numbers and hashes.
import { randomInto } from "greent:sys";

export function randomFillSync(to: any, from: number = 0, n?: number): any {
  randomInto(to as Uint8Array, from, n ?? to.length - from);
  return to;
}
// Not generic, so that it can be a value.
export function getRandomValues(to: any): any {
  const bytes = new Uint8Array(to.buffer, to.byteOffset, to.byteLength);
  randomInto(bytes, 0, bytes.length);
  return to;
}
function bytes(n: number): Buffer {
  const out = Buffer.alloc(n);
  randomInto(out, 0, n);
  return out;
}
export function randomBytes(n: number, done?: (e: Error | null, out: Buffer) => void): Buffer {
  const out = bytes(n);
  if (done !== undefined) setImmediate(() => done(null, out));
  return out;
}
export function randomInt(a: number, b?: any, done?: (e: Error | undefined, n: number) => void): number {
  if (typeof b === "function" || done !== undefined) {
    const f: any = done ?? b, n = randomInt(a, done === undefined ? undefined : b);
    setImmediate(() => f(undefined, n));
    return n;
  }
  const from = b === undefined ? 0 : a, range = (b === undefined ? a : b) - from;
  if (!(range > 0 && range <= 281474976710655)) throw new __RangeCode("The value of \"max\" is out of range. It must be greater than the value of \"min\" (" + from + "). Received " + (b ?? a));
  const limit = 281474976710656 - 281474976710656 % range;
  while (true) {
    const x = bytes(6).readUIntBE(0, 6);
    if (x < limit) return from + x % range;
  }
}
export function randomUUID(options?: unknown): string {
  const b = bytes(16);
  b[6] = b[6] & 15 | 64;
  b[8] = b[8] & 63 | 128;
  const s = b.toString("hex");
  return s.slice(0, 8) + "-" + s.slice(8, 12) + "-" + s.slice(12, 16) + "-" + s.slice(16, 20) + "-" + s.slice(20);
}

function left(x: number, n: number): number { return x << n | x >>> 32 - n; }

// The first 32 bits of the fractional parts of roots of prime numbers.
function primes(n: number): number[] {
  const out: number[] = [];
  for (let p = 2; out.length < n; p++) if (out.every((q) => p % q !== 0)) out.push(p);
  return out;
}

// Made before any thread starts, since all threads use them.
const SINES: number[] = Array.from({ length: 64 }, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 4294967296) | 0);
const CUBES: number[] = primes(64).map((p) => cube(p));
const TURNS = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];

function md5(s: Int32Array, w: Int32Array): void {
  let a = s[0], b = s[1], c = s[2], d = s[3];
  for (let i = 0; i < 64; i++) {
    const round = i >> 4;
    const f = round === 0 ? b & c | ~b & d : round === 1 ? d & b | ~d & c : round === 2 ? b ^ c ^ d : c ^ (b | ~d);
    const at = round === 0 ? i : round === 1 ? 5 * i + 1 & 15 : round === 2 ? 3 * i + 5 & 15 : 7 * i & 15;
    const x = left((a + f | 0) + (SINES[i] + w[at] | 0) | 0, TURNS[round * 4 + (i & 3)]);
    a = d;
    d = c;
    c = b;
    b = b + x | 0;
  }
  s[0] = s[0] + a | 0;
  s[1] = s[1] + b | 0;
  s[2] = s[2] + c | 0;
  s[3] = s[3] + d | 0;
}

function sha1(s: Int32Array, w: Int32Array): void {
  for (let i = 16; i < 80; i++) w[i] = left(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
  let a = s[0], b = s[1], c = s[2], d = s[3], e = s[4];
  for (let i = 0; i < 80; i++) {
    const f = i < 20 ? (b & c | ~b & d) + 0x5a827999 | 0 : i < 40 ? (b ^ c ^ d) + 0x6ed9eba1 | 0 : i < 60 ? (b & c | b & d | c & d) + 0x8f1bbcdc | 0 : (b ^ c ^ d) + 0xca62c1d6 | 0;
    const x = (left(a, 5) + f | 0) + (e + w[i] | 0) | 0;
    e = d;
    d = c;
    c = left(b, 30);
    b = a;
    a = x;
  }
  s[0] = s[0] + a | 0;
  s[1] = s[1] + b | 0;
  s[2] = s[2] + c | 0;
  s[3] = s[3] + d | 0;
  s[4] = s[4] + e | 0;
}

function sha256(s: Int32Array, w: Int32Array): void {
  for (let i = 16; i < 64; i++) {
    const x = w[i - 15], y = w[i - 2];
    const p = left(x, 25) ^ left(x, 14) ^ x >>> 3, q = left(y, 15) ^ left(y, 13) ^ y >>> 10;
    w[i] = (w[i - 16] + p | 0) + (w[i - 7] + q | 0) | 0;
  }
  let a = s[0], b = s[1], c = s[2], d = s[3], e = s[4], f = s[5], g = s[6], h = s[7];
  for (let i = 0; i < 64; i++) {
    const p = left(e, 26) ^ left(e, 21) ^ left(e, 7), q = left(a, 30) ^ left(a, 19) ^ left(a, 10);
    const x = ((h + p | 0) + (e & f ^ ~e & g) | 0) + (CUBES[i] + w[i] | 0) | 0;
    const y = q + (a & b ^ a & c ^ b & c) | 0;
    h = g;
    g = f;
    f = e;
    e = d + x | 0;
    d = c;
    c = b;
    b = a;
    a = x + y | 0;
  }
  s[0] = s[0] + a | 0;
  s[1] = s[1] + b | 0;
  s[2] = s[2] + c | 0;
  s[3] = s[3] + d | 0;
  s[4] = s[4] + e | 0;
  s[5] = s[5] + f | 0;
  s[6] = s[6] + g | 0;
  s[7] = s[7] + h | 0;
}

// Words of 32 bits, the upper half of each 64 bits first: what SHA-384 and
// SHA-512 start with, and the bits after the point of the cube roots of the
// first 80 primes.
const START384 = "cbbb9d5dc1059ed8629a292a367cd5079159015a3070dd17152fecd8f70e593967332667ffc00b318eb44a8768581511db0c2e0d64f98fa747b5481dbefa4fa4";
const START512 = "6a09e667f3bcc908bb67ae8584caa73b3c6ef372fe94f82ba54ff53a5f1d36f1510e527fade682d19b05688c2b3e6c1f1f83d9abfb41bd6b5be0cd19137e2179";
const ROOTS = "428a2f98d728ae227137449123ef65cdb5c0fbcfec4d3b2fe9b5dba58189dbbc3956c25bf348b53859f111f1b605d019923f82a4af194f9bab1c5ed5da6d8118d807aa98a303024212835b0145706fbe243185be4ee4b28c550c7dc3d5ffb4e272be5d74f27b896f80deb1fe3b1696b19bdc06a725c71235c19bf174cf692694e49b69c19ef14ad2efbe4786384f25e30fc19dc68b8cd5b5240ca1cc77ac9c652de92c6f592b02754a7484aa6ea6e4835cb0a9dcbd41fbd476f988da831153b5983e5152ee66dfaba831c66d2db43210b00327c898fb213fbf597fc7beef0ee4c6e00bf33da88fc2d5a79147930aa72506ca6351e003826f142929670a0e6e7027b70a8546d22ffc2e1b21385c26c9264d2c6dfc5ac42aed53380d139d95b3df650a73548baf63de766a0abb3c77b2a881c2c92e47edaee692722c851482353ba2bfe8a14cf10364a81a664bbc423001c24b8b70d0f89791c76c51a30654be30d192e819d6ef5218d69906245565a910f40e35855771202a106aa07032bbd1b819a4c116b8d2d0c81e376c085141ab532748774cdf8eeb9934b0bcb5e19b48a8391c0cb3c5c95a634ed8aa4ae3418acb5b9cca4f7763e373682e6ff3d6b2b8a3748f82ee5defb2fc78a5636f43172f6084c87814a1f0ab728cc702081a6439ec90befffa23631e28a4506cebde82bde9bef9a3f7b2c67915c67178f2e372532bca273eceea26619cd186b8c721c0c207eada7dd6cde0eb1ef57d4f7fee6ed17806f067aa72176fba0a637dc5a2c898a6113f9804bef90dae1b710b35131c471b28db77f523047d8432caab7b40c724933c9ebe0a15c9bebc431d67c49c100d4c4cc5d4becb3e42b6597f299cfc657e2a5fcb6fab3ad6faec6c44198c4a475817";
let roots: Int32Array | null = null;
function wordsOf(text: string): Int32Array {
  const out = new Int32Array(text.length / 8);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(text.slice(i * 8, i * 8 + 8), 16) | 0;
  return out;
}

// `s` and `w` have the upper half of each 64 bits before the lower.
function sha512(s: Int32Array, w: Int32Array): void {
  if (roots === null) roots = wordsOf(ROOTS);
  const k = roots;
  for (let i = 32; i < 160; i += 2) {
    const h = w[i - 30], l = w[i - 29], m = w[i - 4], n = w[i - 3];
    const ph = (h >>> 1 | l << 31) ^ (h >>> 8 | l << 24) ^ h >>> 7, pl = (l >>> 1 | h << 31) ^ (l >>> 8 | h << 24) ^ (l >>> 7 | h << 25);
    const qh = (m >>> 19 | n << 13) ^ (n >>> 29 | m << 3) ^ m >>> 6, ql = (n >>> 19 | m << 13) ^ (m >>> 29 | n << 3) ^ (n >>> 6 | m << 26);
    const low = (pl >>> 0) + (ql >>> 0) + (w[i - 13] >>> 0) + (w[i - 31] >>> 0);
    w[i + 1] = low | 0;
    w[i] = (ph + qh | 0) + (w[i - 14] + w[i - 32] | 0) + Math.floor(low / 4294967296) | 0;
  }
  let ah = s[0], al = s[1], bh = s[2], bl = s[3], ch = s[4], cl = s[5], dh = s[6], dl = s[7];
  let eh = s[8], el = s[9], fh = s[10], fl = s[11], gh = s[12], gl = s[13], hh = s[14], hl = s[15];
  for (let i = 0; i < 160; i += 2) {
    const ph = (eh >>> 14 | el << 18) ^ (eh >>> 18 | el << 14) ^ (el >>> 9 | eh << 23), pl = (el >>> 14 | eh << 18) ^ (el >>> 18 | eh << 14) ^ (eh >>> 9 | el << 23);
    const low = (hl >>> 0) + (pl >>> 0) + ((el & fl ^ ~el & gl) >>> 0) + (k[i + 1] >>> 0) + (w[i + 1] >>> 0);
    const xh = ((hh + ph | 0) + (eh & fh ^ ~eh & gh) | 0) + (k[i] + w[i] | 0) + Math.floor(low / 4294967296) | 0, xl = low | 0;
    const qh = (ah >>> 28 | al << 4) ^ (al >>> 2 | ah << 30) ^ (al >>> 7 | ah << 25), ql = (al >>> 28 | ah << 4) ^ (ah >>> 2 | al << 30) ^ (ah >>> 7 | al << 25);
    const less = (xl >>> 0) + (ql >>> 0) + ((al & bl ^ al & cl ^ bl & cl) >>> 0);
    const yh = (xh + qh | 0) + (ah & bh ^ ah & ch ^ bh & ch) + Math.floor(less / 4294967296) | 0;
    hh = gh; hl = gl;
    gh = fh; gl = fl;
    fh = eh; fl = el;
    const e = (dl >>> 0) + (xl >>> 0);
    el = e | 0;
    eh = (dh + xh | 0) + Math.floor(e / 4294967296) | 0;
    dh = ch; dl = cl;
    ch = bh; cl = bl;
    bh = ah; bl = al;
    ah = yh; al = less | 0;
  }
  add(s, 0, ah, al);
  add(s, 2, bh, bl);
  add(s, 4, ch, cl);
  add(s, 6, dh, dl);
  add(s, 8, eh, el);
  add(s, 10, fh, fl);
  add(s, 12, gh, gl);
  add(s, 14, hh, hl);
}
function add(s: Int32Array, i: number, high: number, low: number): void {
  const x = (s[i + 1] >>> 0) + (low >>> 0);
  s[i + 1] = x | 0;
  s[i] = (s[i] + high | 0) + Math.floor(x / 4294967296) | 0;
}

function bytesOf(data: string | Uint8Array, encoding?: string): Uint8Array { return typeof data === "string" ? Buffer.from(data, encoding ?? "utf8") : data; }

export class Hash {
  private kind: number;
  private bytes: number;
  // How many bytes go into a block.
  size: number;
  private state: Int32Array = new Int32Array(16);
  private words: Int32Array;
  private rest: Uint8Array;
  private held: number = 0;
  private total: number = 0;
  private done: boolean = false;
  constructor(algorithm: string) {
    const at = ["md5", "sha1", "sha256", "sha224", "sha512", "sha384"].indexOf(algorithm.toLowerCase().replace(/^rsa-/, "").replace("-", ""));
    if (at < 0) throw new Error("Digest method not supported");
    this.kind = at < 2 ? at : at < 4 ? 2 : 3;
    this.bytes = [16, 20, 32, 28, 64, 48][at];
    this.size = this.kind === 3 ? 128 : 64;
    this.words = new Int32Array(this.kind === 3 ? 160 : 80);
    this.rest = new Uint8Array(this.size);
    const first: number[] | Int32Array = at === 2
      ? primes(8).map((p) => { const r = Math.sqrt(p); return (r - Math.floor(r)) * 4294967296 | 0; })
      : at === 3 ? wordsOf(START384).filter((_, i) => i % 2 === 1)
      : at === 4 ? wordsOf(START512) : at === 5 ? wordsOf(START384)
      : [0x67452301, 0xefcdab89 | 0, 0x98badcfe | 0, 0x10325476, 0xc3d2e1f0 | 0];
    for (let i = 0; i < first.length; i++) this.state[i] = first[i];
  }
  private block(b: Uint8Array, at: number): void {
    const w = this.words;
    if (this.kind === 0) {
      for (let i = 0; i < 16; i++, at += 4) w[i] = b[at] | b[at + 1] << 8 | b[at + 2] << 16 | b[at + 3] << 24;
      md5(this.state, w);
      return;
    }
    for (let i = 0, n = this.size / 4; i < n; i++, at += 4) w[i] = b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3];
    if (this.kind === 1) sha1(this.state, w);
    else if (this.kind === 2) sha256(this.state, w);
    else sha512(this.state, w);
  }
  update(data: string | Uint8Array, encoding?: string): Hash {
    if (this.done) throw new Error("Digest already called");
    const b = bytesOf(data, encoding), n = b.length, size = this.size;
    this.total += n;
    let at = 0;
    if (this.held > 0) {
      while (at < n && this.held < size) this.rest[this.held++] = b[at++];
      if (this.held < size) return this;
      this.block(this.rest, 0);
      this.held = 0;
    }
    for (; at + size <= n; at += size) this.block(b, at);
    while (at < n) this.rest[this.held++] = b[at++];
    return this;
  }
  digest(): Buffer;
  digest(encoding: string): string;
  digest(encoding?: string): string | Buffer {
    if (this.done) throw new Error("Digest already called");
    const bits = this.total * 8, size = this.size, end = new Uint8Array(this.held < size / 8 * 7 ? size - this.held : 2 * size - this.held), n = end.length;
    end[0] = 128;
    for (let i = 0; i < 7; i++) end[this.kind === 0 ? n - 8 + i : n - 1 - i] = Math.floor(bits / 256 ** i) % 256;
    this.update(end);
    this.done = true;
    const out = Buffer.alloc(this.bytes);
    for (let i = 0; i < out.length; i++) out[i] = this.state[i >> 2] >>> (this.kind === 0 ? (i & 3) * 8 : 24 - (i & 3) * 8);
    return encoding === undefined || encoding === "buffer" ? out : out.toString(encoding);
  }
}

// The first 32 bits after the point of the cube root of `p`, exactly.
function cube(p: number): number {
  const r = Math.cbrt(p);
  return Math.floor((r - Math.floor(r)) * 4294967296) | 0;
}

export class Hmac {
  private inner: Hash;
  private outer: Hash;
  constructor(algorithm: string, key: string | Uint8Array) {
    this.inner = new Hash(algorithm);
    this.outer = new Hash(algorithm);
    let k = bytesOf(key);
    const size = this.inner.size;
    if (k.length > size) k = new Hash(algorithm).update(k).digest();
    const a = new Uint8Array(size), b = new Uint8Array(size);
    for (let i = 0; i < size; i++) {
      const x = i < k.length ? k[i] : 0;
      a[i] = x ^ 0x36;
      b[i] = x ^ 0x5c;
    }
    this.inner.update(a);
    this.outer.update(b);
  }
  update(data: string | Uint8Array, encoding?: string): Hmac {
    this.inner.update(data, encoding);
    return this;
  }
  digest(): Buffer;
  digest(encoding: string): string;
  digest(encoding?: string): string | Buffer {
    const out = this.outer.update(this.inner.digest()).digest();
    return encoding === undefined || encoding === "buffer" ? out : out.toString(encoding);
  }
}

export function createHash(algorithm: string, options?: unknown): Hash { return new Hash(algorithm); }
export function createHmac(algorithm: string, key: string | Uint8Array): Hmac { return new Hmac(algorithm, key); }
export function getHashes(): string[] { return ["md5", "sha1", "sha224", "sha256", "sha384", "sha512"]; }
export function timingSafeEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) throw new __RangeCode("Input buffers must have the same byte length", "ERR_CRYPTO_TIMING_SAFE_EQUAL_LENGTH");
  let all = 0;
  for (let i = 0; i < a.length; i++) all |= a[i] ^ b[i];
  return all === 0;
}
