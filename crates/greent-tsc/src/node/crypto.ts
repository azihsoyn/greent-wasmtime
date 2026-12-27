// The parts of `node:crypto` for random numbers and hashes.
import { randomInto } from "greent:sys";

export function randomFillSync<T extends Uint8Array>(to: T, from: number = 0, n?: number): T {
  randomInto(to, from, n ?? to.length - from);
  return to;
}
// Not generic, so that it can be a value.
export function getRandomValues(to: any): any {
  const bytes = new Uint8Array(to.buffer, to.byteOffset, to.byteLength);
  randomInto(bytes, 0, bytes.length);
  return to;
}
export function randomBytes(n: number): Buffer {
  const out = Buffer.alloc(n);
  randomInto(out, 0, n);
  return out;
}
export function randomInt(a: number, b?: number): number {
  const from = b === undefined ? 0 : a, range = (b === undefined ? a : b) - from;
  if (!(range > 0 && range <= 281474976710655)) throw new RangeError("The value of \"max\" is out of range. It must be greater than the value of \"min\" (" + from + "). Received " + (b ?? a));
  const limit = 281474976710656 - 281474976710656 % range;
  while (true) {
    const x = randomBytes(6).readUIntBE(0, 6);
    if (x < limit) return from + x % range;
  }
}
export function randomUUID(options?: unknown): string {
  const b = randomBytes(16);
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

const SINES: number[] = [];
const CUBES: number[] = [];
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

function bytesOf(data: string | Uint8Array, encoding?: string): Uint8Array { return typeof data === "string" ? Buffer.from(data, encoding ?? "utf8") : data; }

export class Hash {
  private kind: number;
  private state: Int32Array = new Int32Array(8);
  private words: Int32Array = new Int32Array(80);
  private rest: Uint8Array = new Uint8Array(64);
  private held: number = 0;
  private size: number = 0;
  private done: boolean = false;
  constructor(algorithm: string) {
    const name = algorithm.toLowerCase().replace("-", "");
    this.kind = name === "md5" ? 0 : name === "sha1" ? 1 : name === "sha256" ? 2 : -1;
    if (this.kind < 0) throw new Error("Digest method not supported");
    const first = this.kind === 2
      ? primes(8).map((p) => { const r = Math.sqrt(p); return (r - Math.floor(r)) * 4294967296 | 0; })
      : [0x67452301, 0xefcdab89 | 0, 0x98badcfe | 0, 0x10325476, 0xc3d2e1f0 | 0];
    first.forEach((x, i) => { this.state[i] = x; });
    if (this.kind === 0 && SINES.length === 0) for (let i = 1; i <= 64; i++) SINES.push(Math.floor(Math.abs(Math.sin(i)) * 4294967296) | 0);
    if (this.kind === 2 && CUBES.length === 0) for (const p of primes(64)) CUBES.push(cube(p));
  }
  private block(b: Uint8Array, at: number): void {
    const w = this.words;
    if (this.kind === 0) {
      for (let i = 0; i < 16; i++, at += 4) w[i] = b[at] | b[at + 1] << 8 | b[at + 2] << 16 | b[at + 3] << 24;
      md5(this.state, w);
      return;
    }
    for (let i = 0; i < 16; i++, at += 4) w[i] = b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3];
    if (this.kind === 1) sha1(this.state, w);
    else sha256(this.state, w);
  }
  update(data: string | Uint8Array, encoding?: string): Hash {
    if (this.done) throw new Error("Digest already called");
    const b = bytesOf(data, encoding), n = b.length;
    this.size += n;
    let at = 0;
    if (this.held > 0) {
      while (at < n && this.held < 64) this.rest[this.held++] = b[at++];
      if (this.held < 64) return this;
      this.block(this.rest, 0);
      this.held = 0;
    }
    for (; at + 64 <= n; at += 64) this.block(b, at);
    while (at < n) this.rest[this.held++] = b[at++];
    return this;
  }
  digest(): Buffer;
  digest(encoding: string): string;
  digest(encoding?: string): string | Buffer {
    if (this.done) throw new Error("Digest already called");
    const bits = this.size * 8, end = new Uint8Array(this.held < 56 ? 64 - this.held : 128 - this.held), n = end.length;
    end[0] = 128;
    for (let i = 0; i < 7; i++) end[this.kind === 0 ? n - 8 + i : n - 1 - i] = Math.floor(bits / 256 ** i) % 256;
    this.update(end);
    this.done = true;
    const out = Buffer.alloc([16, 20, 32][this.kind]);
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
    if (k.length > 64) k = new Hash(algorithm).update(k).digest();
    const a = new Uint8Array(64), b = new Uint8Array(64);
    for (let i = 0; i < 64; i++) {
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
export function getHashes(): string[] { return ["md5", "sha1", "sha256"]; }
export function timingSafeEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) throw new RangeError("Input buffers must have the same byte length");
  let all = 0;
  for (let i = 0; i < a.length; i++) all |= a[i] ^ b[i];
  return all === 0;
}
