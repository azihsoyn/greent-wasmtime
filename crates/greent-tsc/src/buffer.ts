// `Buffer`, `atob` and `btoa`. `modules.rs` adds this file to programs that
// name one of them.

function __encodingOf(name: unknown): string {
  if (typeof name !== "string") {
    if (name === undefined || name === null) return "utf8";
    throw new __TypeCode("The \"encoding\" argument must be of type string");
  }
  // Without the tables of `toLowerCase`.
  let e = "";
  for (let i = 0; i < name.length; i++) { const c = name.charCodeAt(i); e += String.fromCharCode(c >= 65 && c <= 90 ? c + 32 : c); }
  if (e === "utf8" || e === "utf-8") return "utf8";
  if (e === "latin1" || e === "binary") return "latin1";
  if (e === "ucs2" || e === "ucs-2" || e === "utf16le" || e === "utf-16le") return "utf16le";
  if (e === "hex" || e === "base64" || e === "base64url" || e === "ascii") return e;
  throw new __TypeCode("Unknown encoding: " + name, "ERR_UNKNOWN_ENCODING");
}
const __BASE64: string = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
function __toBase64(b: Uint8Array, from: number, to: number, url: boolean): string {
  const digits = url ? __BASE64.slice(0, 62) + "-_" : __BASE64;
  let out = "";
  for (let i = from; i < to; i += 3) {
    const left = to - i, n = (b[i] << 16) | (left > 1 ? b[i + 1] << 8 : 0) | (left > 2 ? b[i + 2] : 0);
    out += digits.charAt(n >> 18) + digits.charAt((n >> 12) & 63);
    if (left > 1) out += digits.charAt((n >> 6) & 63); else if (!url) out += "=";
    if (left > 2) out += digits.charAt(n & 63); else if (!url) out += "=";
  }
  return out;
}
// The value of a base64 digit of either alphabet, or -1.
function __sextet(c: number): number {
  if (c >= 65 && c <= 90) return c - 65;
  if (c >= 97 && c <= 122) return c - 71;
  if (c >= 48 && c <= 57) return c + 4;
  return c === 43 || c === 45 ? 62 : c === 47 || c === 95 ? 63 : -1;
}
function __fromBase64(s: string): Buffer {
  const all = new Buffer(Math.floor(s.length * 3 / 4) + 1);
  let n = 0, bits = 0, have = 0;
  for (let i = 0; i < s.length; i++) {
    // Node only looks at the low byte.
    const c = s.charCodeAt(i) & 255;
    if (c === 61) break;
    const v = __sextet(c);
    if (v < 0) continue;
    bits = ((bits << 6) | v) & 0xffff;
    have += 6;
    if (have >= 8) { have -= 8; all[n++] = (bits >> have) & 255; }
  }
  return all.__part(0, n);
}
function __hexDigit(c: number): number {
  return c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : -1;
}
// The first `n` of `bytes`.
function __buffer(bytes: __I8, n: number): Buffer {
  const out = new Buffer(0);
  out.data = bytes;
  out.length = n | 0;
  out.direct = n | 0;
  return out;
}
function __textToBuffer(s: string, encoding: string): Buffer {
  if (encoding === "base64" || encoding === "base64url") return __fromBase64(s);
  if (encoding === "hex") {
    const out = new Buffer(s.length >> 1);
    for (let i = 0; i < out.length; i++) {
      const a = __hexDigit(s.charCodeAt(i * 2) & 255), b = __hexDigit(s.charCodeAt(i * 2 + 1) & 255);
      // What is no digit ends it.
      if (a < 0 || b < 0) return out.__part(0, i);
      out[i] = a * 16 + b;
    }
    return out;
  }
  if (encoding === "utf16le") {
    const out = new Buffer(s.length * 2);
    for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); out[i * 2] = c & 255; out[i * 2 + 1] = c >> 8; }
    return out;
  }
  if (encoding === "utf8") {
    return __buffer(__bytes(s), __size8(s));
  }
  const out = new Buffer(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i) & 255;
  return out;
}

class Buffer extends Uint8Array {
  // `new Buffer(x)` of what JavaScript gives.
  static __new(x: any, y?: any, z?: any): Buffer {
    if (typeof x === "number") return Buffer.alloc(x);
    if (x === undefined || x === null || typeof x === "boolean") throw new __TypeCode("The first argument must be of type string or an instance of Buffer, ArrayBuffer, or Array or an Array-like Object. Received " + (typeof x === "boolean" ? "type boolean (" + x + ")" : String(x)));
    return Buffer.from(x, y, z);
  }
  // A view of the same bytes.
  __part(from: number, to: number): Buffer { return new Buffer(this.buffer, this.byteOffset + from, to - from); }
  subarray(start?: number, end?: number): Buffer {
    const n = this.length, a = __index(start ?? 0, n), z = Math.max(a, __index(end ?? n, n));
    return this.__part(a, z);
  }
  slice(start?: number, end?: number): Buffer { return this.subarray(start, end); }
  toString(encoding?: unknown, start?: number, end?: number): string {
    const e = __encodingOf(encoding), from = Math.max(0, Math.trunc(start ?? 0)), to = Math.min(this.length, Math.trunc(end ?? this.length));
    if (from >= to) return "";
    if (e === "utf8") {
      const b: Uint8Array = this.direct === this.length ? this : new Uint8Array(this);
      return __utf8(b.data, b.start + from, b.start + to);
    }
    if (e === "base64" || e === "base64url") return __toBase64(this, from, to, e === "base64url");
    let out = "";
    if (e === "hex") {
      const digits = "0123456789abcdef";
      for (let i = from; i < to; i++) out += digits.charAt(this[i] >> 4) + digits.charAt(this[i] & 15);
    } else if (e === "utf16le") for (let i = from; i + 1 < to; i += 2) out += String.fromCharCode(this[i] | (this[i + 1] << 8));
    else for (let i = from; i < to; i++) out += String.fromCharCode(e === "ascii" ? this[i] & 127 : this[i]);
    return out;
  }
  hexSlice(start?: number, end?: number): string { return this.toString("hex", start, end); }
  utf8Slice(start?: number, end?: number): string { return this.toString("utf8", start, end); }
  latin1Slice(start?: number, end?: number): string { return this.toString("latin1", start, end); }
  asciiSlice(start?: number, end?: number): string { return this.toString("ascii", start, end); }
  ucs2Slice(start?: number, end?: number): string { return this.toString("ucs2", start, end); }
  base64Slice(start?: number, end?: number): string { return this.toString("base64", start, end); }
  base64urlSlice(start?: number, end?: number): string { return this.toString("base64url", start, end); }
  map(f: (x: number, i: number, all: Uint8Array) => number): Buffer {
    const out = new Buffer(this.length);
    for (let i = 0; i < this.length; i++) out[i] = f(this[i], i, this);
    return out;
  }
  filter(f: (x: number, i: number, all: Uint8Array) => unknown): Buffer { return Buffer.from(super.filter(f)); }
  toJSON(): { type: string; data: number[] } { return { type: "Buffer", data: this.__items() }; }
  equals(other: Uint8Array): boolean { return Buffer.compare(this, other) === 0; }
  compare(other: Uint8Array): number { return Buffer.compare(this, other); }
  copy(to: Uint8Array, at?: number, start?: number, end?: number): number {
    const from = start ?? 0, into = at ?? 0, n = Math.max(0, Math.min((end ?? this.length) - from, this.length - from, to.length - into));
    if (n > 0) to.set(this.subarray(from, from + n), into);
    return n;
  }
  // `write(text, offset?, length?, encoding?)`, where any can be left out.
  write(text: string, a?: unknown, b?: unknown, c?: unknown): number {
    const at = typeof a === "number" ? a : 0, most = typeof b === "number" ? b : this.length - at;
    const e = __encodingOf(typeof a === "string" ? a : typeof b === "string" ? b : c);
    if (at < 0 || at > this.length) throw new __RangeCode("The value of \"offset\" is out of range. It must be >= 0 && <= " + this.length + ". Received " + at);
    const from = __textToBuffer(text, e);
    let n = Math.min(from.length, most, this.length - at);
    // No half of a character.
    if (e === "utf8") while (n > 0 && n < from.length && (from[n] & 0xc0) === 0x80) n--;
    if (e === "utf16le") n -= n % 2;
    if (n > 0) this.set(from.subarray(0, n), at);
    return n;
  }
  __find(x: unknown, at: number, encoding: unknown, step: number): number {
    if (typeof x === "number") {
      for (let i = at; i >= 0 && i < this.length; i += step) if (this[i] === (x & 255)) return i;
      return -1;
    }
    const what: Uint8Array = x instanceof Uint8Array ? x : __textToBuffer(__text(x), __encodingOf(encoding)), n = what.length;
    if (n === 0) return Math.max(0, Math.min(at, this.length));
    for (let i = Math.min(at, this.length - n); i >= 0 && i + n <= this.length; i += step) {
      let k = 0;
      while (k < n && this[i + k] === what[k]) k++;
      if (k === n) return i;
    }
    return -1;
  }
  indexOf(x: unknown, from?: unknown, encoding?: unknown): number {
    const at = typeof from === "number" ? from : 0, start = at < 0 ? Math.max(0, this.length + at) : at;
    // `__find` starts no later than where the last match can be, which is for
    // the search from the end.
    if (typeof x === "number") return this.__find(x, start, undefined, 1);
    const what: Uint8Array = x instanceof Uint8Array ? x : __textToBuffer(__text(x), __encodingOf(typeof from === "string" ? from : encoding));
    return what.length > 0 && start > this.length - what.length ? -1 : this.__find(what, start, undefined, 1);
  }
  lastIndexOf(x: unknown, from?: unknown, encoding?: unknown): number {
    const at = typeof from === "number" ? from : this.length;
    return this.__find(x, at < 0 ? this.length + at : Math.min(at, typeof x === "number" ? this.length - 1 : this.length), typeof from === "string" ? from : encoding, -1);
  }
  includes(x: unknown, from?: unknown, encoding?: unknown): boolean { return this.indexOf(x, from, encoding) >= 0; }
  __check(at: number, size: number): void {
    if (Math.floor(at) !== at) throw new __RangeCode("The value of \"offset\" is out of range. It must be an integer. Received " + at);
    if (this.length < size) throw new __RangeCode("Attempt to access memory outside buffer bounds", "ERR_BUFFER_OUT_OF_BOUNDS");
    if (at < 0 || at + size > this.length) throw new __RangeCode("The value of \"offset\" is out of range. It must be >= 0 and <= " + (this.length - size) + ". Received " + at);
  }
  // The number in the `size` bytes from `at`.
  __read(at: number, size: number, little: boolean): number {
    this.__check(at, size);
    let v = 0;
    for (let i = 0; i < size; i++) v = v * 256 + this[little ? at + size - 1 - i : at + i];
    return v;
  }
  __signed(at: number, size: number, little: boolean): number {
    const v = this.__read(at, size, little), all = Math.pow(2, size * 8);
    return v >= all / 2 ? v - all : v;
  }
  __write(v: number, at: number, size: number, little: boolean, signed: boolean): number {
    const all = Math.pow(2, size * 8), least = signed ? -all / 2 : 0, most = signed ? all / 2 - 1 : all - 1;
    if (v < least || v > most) throw new __RangeCode("The value of \"value\" is out of range. It must be >= " + least + " and <= " + most + ". Received " + v);
    this.__check(at, size);
    let left = Math.trunc(v);
    if (left !== left) left = 0;
    if (left < 0) left += all;
    for (let i = 0; i < size; i++) { this[little ? at + i : at + size - 1 - i] = left % 256; left = Math.floor(left / 256); }
    return at + size;
  }
  readUInt8(at: number = 0): number { return this.__read(at, 1, true); }
  readInt8(at: number = 0): number { return this.__signed(at, 1, true); }
  readUInt16LE(at: number = 0): number { return this.__read(at, 2, true); }
  readUInt16BE(at: number = 0): number { return this.__read(at, 2, false); }
  readInt16LE(at: number = 0): number { return this.__signed(at, 2, true); }
  readInt16BE(at: number = 0): number { return this.__signed(at, 2, false); }
  readUInt32LE(at: number = 0): number { return this.__read(at, 4, true); }
  readUInt32BE(at: number = 0): number { return this.__read(at, 4, false); }
  readInt32LE(at: number = 0): number { return this.__signed(at, 4, true); }
  readInt32BE(at: number = 0): number { return this.__signed(at, 4, false); }
  readUIntLE(at: number, size: number): number { return this.__read(at, size, true); }
  readUIntBE(at: number, size: number): number { return this.__read(at, size, false); }
  readIntLE(at: number, size: number): number { return this.__signed(at, size, true); }
  readIntBE(at: number, size: number): number { return this.__signed(at, size, false); }
  writeUInt8(v: number, at: number = 0): number { return this.__write(v, at, 1, true, false); }
  writeInt8(v: number, at: number = 0): number { return this.__write(v, at, 1, true, true); }
  writeUInt16LE(v: number, at: number = 0): number { return this.__write(v, at, 2, true, false); }
  writeUInt16BE(v: number, at: number = 0): number { return this.__write(v, at, 2, false, false); }
  writeInt16LE(v: number, at: number = 0): number { return this.__write(v, at, 2, true, true); }
  writeInt16BE(v: number, at: number = 0): number { return this.__write(v, at, 2, false, true); }
  writeUInt32LE(v: number, at: number = 0): number { return this.__write(v, at, 4, true, false); }
  writeUInt32BE(v: number, at: number = 0): number { return this.__write(v, at, 4, false, false); }
  writeInt32LE(v: number, at: number = 0): number { return this.__write(v, at, 4, true, true); }
  writeInt32BE(v: number, at: number = 0): number { return this.__write(v, at, 4, false, true); }
  writeUIntLE(v: number, at: number, size: number): number { return this.__write(v, at, size, true, false); }
  writeUIntBE(v: number, at: number, size: number): number { return this.__write(v, at, size, false, false); }
  writeIntLE(v: number, at: number, size: number): number { return this.__write(v, at, size, true, true); }
  writeIntBE(v: number, at: number, size: number): number { return this.__write(v, at, size, false, true); }
  __view(at: number, size: number): DataView { this.__check(at, size); return new DataView(this.buffer, this.byteOffset + at, size); }
  readFloatLE(at: number = 0): number { return this.__view(at, 4).getFloat32(0, true); }
  readFloatBE(at: number = 0): number { return this.__view(at, 4).getFloat32(0, false); }
  readDoubleLE(at: number = 0): number { return this.__view(at, 8).getFloat64(0, true); }
  readDoubleBE(at: number = 0): number { return this.__view(at, 8).getFloat64(0, false); }
  writeFloatLE(v: number, at: number = 0): number { this.__view(at, 4).setFloat32(0, v, true); return at + 4; }
  writeFloatBE(v: number, at: number = 0): number { this.__view(at, 4).setFloat32(0, v, false); return at + 4; }
  writeDoubleLE(v: number, at: number = 0): number { this.__view(at, 8).setFloat64(0, v, true); return at + 8; }
  writeDoubleBE(v: number, at: number = 0): number { this.__view(at, 8).setFloat64(0, v, false); return at + 8; }

  static from(x: unknown, a?: unknown, b?: unknown): Buffer {
    if (typeof x === "string") return __textToBuffer(x, __encodingOf(a));
    if (x instanceof ArrayBuffer) return typeof b === "number" ? new Buffer(x, __offsetOr(a, 0), b) : new Buffer(x, __offsetOr(a, 0));
    if (x instanceof Uint8Array) { const out = new Buffer(x.length); out.set(x); return out; }
    if (__kind(x) !== 6 && __kind(x) !== 7) throw new __TypeCode("The first argument must be of type string or an instance of Buffer, ArrayBuffer, or Array or an Array-like Object. Received " + (x === undefined || x === null ? __text(x) : "type " + typeof x + " (" + __text(x) + ")"));
    const all = __itemsOf(x), out = new Buffer(all.length);
    for (let i = 0; i < all.length; i++) out[i] = __asNumber(all[i]);
    return out;
  }
  static alloc(n: number, fill?: unknown, encoding?: unknown): Buffer {
    if (!(n >= 0 && n <= 2147483640)) throw new __RangeCode("The value of \"size\" is out of range. It must be >= 0 && <= 9007199254740991. Received " + n);
    const out = new Buffer(n);
    if (typeof fill === "number") for (let i = 0; i < n; i++) out[i] = fill;
    else if (fill !== undefined) {
      const with_ = Buffer.from(fill, encoding);
      if (with_.length > 0) for (let i = 0; i < n; i++) out[i] = with_[i % with_.length];
    }
    return out;
  }
  static allocUnsafe(n: number): Buffer { return Buffer.alloc(n); }
  static allocUnsafeSlow(n: number): Buffer { return Buffer.alloc(n); }
  static isBuffer(x: unknown): boolean { return x instanceof Buffer; }
  static isEncoding(x: unknown): boolean {
    if (typeof x !== "string" || x === "") return false;
    try { __encodingOf(x); return true; } catch (e) { return false; }
  }
  static byteLength(x: unknown, encoding?: unknown): number {
    if (typeof x !== "string") return x instanceof ArrayBuffer ? x.byteLength : Buffer.from(x).length;
    return encoding === undefined ? __size8(x) : __textToBuffer(x, __encodingOf(encoding)).length;
  }
  static compare(a: Uint8Array, b: Uint8Array): number {
    const n = Math.min(a.length, b.length);
    for (let i = 0; i < n; i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    return a.length === b.length ? 0 : a.length < b.length ? -1 : 1;
  }
  static concat(given: unknown, length?: number): Buffer {
    const list: Uint8Array[] = [];
    for (const b of __itemsOf(given)) {
      if (!(b instanceof Uint8Array)) throw new __TypeCode("The \"list\" argument must be an array of Buffer or Uint8Array");
      list.push(b);
    }
    let n = 0;
    for (const b of list) n += b.length;
    const out = new Buffer(length ?? n);
    let at = 0;
    for (const b of list) {
      if (at >= out.length) break;
      const part = b.length > out.length - at ? b.subarray(0, out.length - at) : b;
      out.set(part, at);
      at += part.length;
    }
    return out;
  }
}
function __offsetOr(x: unknown, other: number): number { return typeof x === "number" ? x : other; }

function __btoa(s: string): string {
  const b = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c > 255) throw new DOMException("Invalid character", "InvalidCharacterError");
    b[i] = c;
  }
  return __toBase64(b, 0, b.length, false);
}
function __atob(s: string): string {
  let t = "";
  for (let i = 0; i < s.length; i++) if (!" \t\n\f\r".includes(s.charAt(i))) t += s.charAt(i);
  if (t.length % 4 === 0) t = t.endsWith("==") ? t.slice(0, t.length - 2) : t.endsWith("=") ? t.slice(0, t.length - 1) : t;
  let ok = t.length % 4 !== 1;
  for (let i = 0; i < t.length; i++) { const c = t.charAt(i); if (c === "-" || c === "_" || __sextet(t.charCodeAt(i)) < 0) ok = false; }
  if (!ok) throw new DOMException("The string to be decoded is not correctly encoded.", "InvalidCharacterError");
  return __fromBase64(t).toString("latin1");
}
