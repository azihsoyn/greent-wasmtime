// BigInt, joined to the library of a program that has one (`bigint.rs`).
//
// Up to 2^53 - 1 a value is the number `__n`. Beyond that `__m` holds its
// absolute value, 32 bits in each element, the lowest first, and `__n` is how
// many elements count, negative for a negative value. `__m` can have more of
// them, which are 0. It never changes. Each value has one form only.
//
// The loops over the elements are in `big_kernels.rs`.
class __BigInt {
  __n: number;
  __m: __I32 | null;
  constructor(n: number, m: __I32 | null) { this.__n = n; this.__m = m; }
  toString(radix: number = 10): string { return __bigText(this, radix); }
  toLocaleString(): string {
    const s = __bigText(this, 10), from = s.startsWith("-") ? 1 : 0;
    let out = "";
    for (let i = from; i < s.length; i++) out += (i > from && (s.length - i) % 3 === 0 ? "," : "") + s.charAt(i);
    return (from > 0 ? "-" : "") + out;
  }
  valueOf(): __BigInt { return this; }
}

function __bigSmall(n: number): __BigInt { return new __BigInt(n + 0, null); }

// The elements of the absolute value, and how many count.
function __bigParts(x: __BigInt): __I32 { const m = x.__m; return m !== null ? m : __bigOf(Math.abs(x.__n)); }
function __bigLen(x: __BigInt): number {
  const n = Math.abs(x.__n);
  return x.__m !== null ? n : n >= 4294967296 ? 2 : n > 0 ? 1 : 0;
}

// The value of the first `n` elements of `m`, which is not written to again.
function __bigMake(m: __I32, n: number, negative: boolean): __BigInt {
  while (n > 0 && m[n - 1] === 0) n--;
  if (n < 2 || (n === 2 && m[1] >= 0 && m[1] < 2097152)) {
    const v = n === 0 ? 0 : (n === 2 ? m[1] * 4294967296 : 0) + (m[0] >>> 0);
    return __bigSmall(negative ? -v : v);
  }
  return new __BigInt(negative ? -n : n, m);
}

function __bigSum(a: __BigInt, b: __BigInt, minus: boolean): __BigInt {
  const p = __bigParts(a), q = __bigParts(b), n = __bigLen(a), k = __bigLen(b), an = a.__n < 0, bn = b.__n < 0 !== minus;
  if (an === bn) return __bigMake(__bigAddM(p, n, q, k), Math.max(n, k) + 1, an);
  return __bigCmpM(p, n, q, k) >= 0 ? __bigMake(__bigSubM(p, n, q, k), n, an) : __bigMake(__bigSubM(q, k, p, n), k, bn);
}
function __bigAdd(a: __BigInt, b: __BigInt): __BigInt {
  if (a.__m === null && b.__m === null) {
    const s = a.__n + b.__n;
    if (s <= 9007199254740991 && s >= -9007199254740991) return __bigSmall(s);
  }
  return __bigSum(a, b, false);
}
function __bigSub(a: __BigInt, b: __BigInt): __BigInt {
  if (a.__m === null && b.__m === null) {
    const s = a.__n - b.__n;
    if (s <= 9007199254740991 && s >= -9007199254740991) return __bigSmall(s);
  }
  return __bigSum(a, b, true);
}
function __bigMul(a: __BigInt, b: __BigInt): __BigInt {
  if (a.__m === null && b.__m === null) {
    const s = a.__n * b.__n;
    if (s <= 9007199254740991 && s >= -9007199254740991) return __bigSmall(s);
  }
  const n = __bigLen(a), k = __bigLen(b);
  return __bigMake(__bigMulM(__bigParts(a), n, __bigParts(b), k), n + k, a.__n < 0 !== b.__n < 0);
}

function __bigDiv(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n === 0) throw new RangeError("Division by zero");
  if (a.__m === null && b.__m === null) return __bigSmall(Math.trunc(a.__n / b.__n));
  const n = __bigLen(a), k = __bigLen(b);
  return n < k ? __bigSmall(0) : __bigMake(__bigDivM(__bigParts(a), n, __bigParts(b), k, 0), n - k + 1, a.__n < 0 !== b.__n < 0);
}
function __bigMod(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n === 0) throw new RangeError("Division by zero");
  if (a.__m === null) return b.__m === null ? __bigSmall(a.__n % b.__n) : a;
  const p = __bigParts(a), q = __bigParts(b), n = __bigLen(a), k = __bigLen(b);
  // The first is most often less already.
  return __bigCmpM(p, n, q, k) < 0 ? a : __bigMake(__bigDivM(p, n, q, k, 1), k, a.__n < 0);
}
function __bigPow(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n < 0) throw new RangeError("Exponent must be positive");
  let out = __bigSmall(1), by = a;
  if (b.__m !== null) {
    if (a.__m === null && Math.abs(a.__n) < 2) return a.__n === -1 && (b.__m[0] & 1) === 0 ? out : a;
    throw new RangeError("Maximum BigInt size exceeded");
  }
  for (let n = b.__n; n > 0; n = Math.floor(n / 2)) {
    if (n % 2 === 1) out = __bigMul(out, by);
    if (n > 1) by = __bigMul(by, by);
  }
  return out;
}

function __bigNeg(a: __BigInt): __BigInt { return a.__m === null ? __bigSmall(-a.__n) : new __BigInt(-a.__n, a.__m); }
function __bigNot(a: __BigInt): __BigInt { return __bigSub(__bigSmall(-1), a); }

function __bigTwo(n: number): __BigInt {
  const at = Math.floor(n / 32), m = __I32(at + 1);
  m[at] = 1 << (n % 32);
  return __bigMake(m, at + 1, false);
}
function __bigShl(a: __BigInt, b: __BigInt): __BigInt {
  const by = b.__n;
  if (by < 0) return __bigShr(a, __bigNeg(b));
  if (a.__n === 0) return a;
  if (b.__m !== null || by > 1073741824) throw new RangeError("Maximum BigInt size exceeded");
  if (by < 31 && a.__m === null) {
    const s = a.__n * (1 << by);
    if (s <= 9007199254740991 && s >= -9007199254740991) return __bigSmall(s);
  }
  const n = __bigLen(a);
  return __bigMake(__bigShlM(__bigParts(a), n, by), n + Math.floor(by / 32) + 1, a.__n < 0);
}
// It rounds down.
function __bigShr(a: __BigInt, b: __BigInt): __BigInt {
  const by = b.__n;
  if (by < 0) return __bigShl(a, __bigNeg(b));
  if (by < 31 && a.__m === null) return __bigSmall(Math.floor(a.__n / (1 << by)));
  const n = __bigLen(a);
  if (b.__m !== null || by >= n * 32) return __bigSmall(a.__n < 0 ? -1 : 0);
  if (a.__n < 0) return __bigNot(__bigShr(__bigNot(a), b));
  return __bigMake(__bigShrM(__bigParts(a), n, by), n - Math.floor(by / 32), false);
}

// The lowest `n` elements of `a` in two's complement.
function __bigBits(a: __BigInt, n: number): __I32 {
  const of = a.__n < 0 ? __bigNot(a) : a, p = __bigParts(of), k = Math.min(n, __bigLen(of)), out = __I32(n);
  for (let i = 0; i < k; i++) out[i] = p[i];
  if (a.__n < 0) for (let i = 0; i < n; i++) out[i] = ~out[i];
  return out;
}
// `a & b` where `b` is up to 2^53 - 1 and neither is negative.
function __bigAndSmall(a: __BigInt, b: __BigInt): __BigInt {
  const m = a.__m, y = b.__n;
  if (y < 2147483648) return __bigSmall((m === null ? a.__n | 0 : m[0]) & y);
  const p = __bigParts(a), high = __bigLen(a) > 1 ? p[1] & Math.floor(y / 4294967296) : 0;
  return __bigSmall(high * 4294967296 + (((__bigLen(a) > 0 ? p[0] : 0) & (y | 0)) >>> 0));
}
// `op`: 0 `&`, 1 `|`, 2 `^`.
function __bigLogic(a: __BigInt, b: __BigInt, op: number): __BigInt {
  if (op === 0 && a.__n >= 0 && b.__n >= 0) {
    if (b.__m === null) return __bigAndSmall(a, b);
    if (a.__m === null) return __bigAndSmall(b, a);
    const p = __bigParts(a), q = __bigParts(b), n = Math.min(__bigLen(a), __bigLen(b)), out = __I32(n);
    for (let i = 0; i < n; i++) out[i] = p[i] & q[i];
    return __bigMake(out, n, false);
  }
  const n = Math.max(__bigLen(a), __bigLen(b)) + 1;
  const p = __bigBits(a, n), q = __bigBits(b, n), out = __I32(n);
  for (let i = 0; i < n; i++) out[i] = op === 0 ? p[i] & q[i] : op === 1 ? p[i] | q[i] : p[i] ^ q[i];
  if (out[n - 1] >= 0) return __bigMake(out, n, false);
  for (let i = 0; i < n; i++) out[i] = ~out[i];
  return __bigNot(__bigMake(out, n, false));
}
// The words of `x` in two's complement, and the BigInt of two words. `high` has
// the sign.
function __bigLow(x: __BigInt): number { return x.__m === null ? x.__n | 0 : __bigBits(x, 1)[0]; }
function __bigHigh(x: __BigInt): number { return x.__m === null ? Math.floor(x.__n / 4294967296) | 0 : __bigBits(x, 2)[1]; }
function __bigOfWords(low: number, high: number): __BigInt {
  // Not -(2^53), which is the first that is not a number.
  if (high >= -2097152 && high < 2097152 && (high !== -2097152 || low !== 0)) return __bigSmall(high * 4294967296 + (low >>> 0));
  // The absolute value.
  const m = __I32(2), l = low | 0, h = high | 0;
  m[0] = high < 0 ? -l | 0 : l;
  m[1] = high >= 0 ? h : l === 0 ? -h | 0 : ~h;
  return __bigMake(m, 2, high < 0);
}

function __bigAnd(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 0); }
function __bigOr(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 1); }
function __bigXor(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 2); }
function __bigUShr(a: __BigInt, b: __BigInt): __BigInt { throw new TypeError("BigInts have no unsigned right shift, use >> instead"); }

function __bigOrder(a: __BigInt, b: __BigInt): number {
  if (a.__m === null && b.__m === null) return a.__n - b.__n;
  if (a.__n < 0 !== b.__n < 0) return a.__n < 0 ? -1 : 1;
  const c = __bigCmpM(__bigParts(a), __bigLen(a), __bigParts(b), __bigLen(b));
  return a.__n < 0 ? -c : c;
}
function __bigSame(a: __BigInt, b: __BigInt): boolean {
  if (a.__n !== b.__n) return false;
  const p = a.__m, q = b.__m;
  return p === null || q === null ? p === null && q === null : __bigCmpM(p, __bigLen(a), q, __bigLen(b)) === 0;
}
function __bigHash(a: __BigInt): number {
  let h = a.__n < 0 ? 7 : 3;
  const p = __bigParts(a), n = __bigLen(a);
  for (let i = 0; i < n; i++) h = (Math.imul(h, 31) + p[i]) | 0;
  return h & 1073741823;
}

// The nearest number.
function __bigNumber(a: __BigInt): number {
  const m = a.__m;
  if (m === null) return a.__n;
  const n = __bigLen(a), v = __bigTop(m, n) * 2 ** (n * 32 - 64);
  return a.__n < 0 ? -v : v;
}

function __bigText(a: __BigInt, radix: number): string {
  if (radix < 2 || radix > 36) throw new RangeError("toString() radix must be between 2 and 36");
  const p = a.__m;
  if (p === null) return a.__n.toString(radix);
  // The digits from the last one on, those of a remainder at a time.
  let n = __bigLen(a), by = radix, width = 1;
  while (by * radix < 2147483648) { by *= radix; width++; }
  let at = Math.floor((n * 32) / (radix < 4 ? 1 : radix < 8 ? 2 : radix < 16 ? 3 : radix < 32 ? 4 : 5)) + 2;
  const all = __I16(at), end = at, m = __I32(n), one = 1 / radix;
  __copy(m, 0, p, 0, n);
  if (radix === 16) {
    for (let i = 0; i < n; i++) at = __hexDigits(p[i], all, at, i < n - 1 ? 8 : 1);
    n = 0;
  }
  while (n > 0) {
    let rest = __bigDivBy(m, n, by);
    while (n > 0 && m[n - 1] === 0) n--;
    for (let i = 0; n > 0 ? i < width : rest > 0; i++) {
      let next = (rest * one) | 0, d = rest - next * radix;
      if (d >= radix) { next++; d -= radix; }
      at--;
      all[at] = d < 10 ? 48 + d : 87 + d;
      rest = next;
    }
  }
  if (a.__n < 0) { at--; all[at] = 45; }
  const out = __I16(end - at);
  __copy(out, 0, all, at, end - at);
  return __ofUnits(out);
}

// The value of digits, or null if there is something else.
function __bigDigits(s: string, radix: number): __BigInt | null {
  if (s === "") return null;
  // Enough for 5.2 bits a digit, or 4 up to radix 16.
  const m = __I32(Math.floor((s.length * (radix > 16 ? 6 : 4)) / 32) + 1);
  // How many elements are not 0 yet.
  let n = 0, v = 0, by = 1;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const d = c >= 48 && c <= 57 ? c - 48 : c >= 97 && c <= 122 ? c - 87 : c >= 65 && c <= 90 ? c - 55 : 99;
    if (d >= radix) return null;
    v = v * radix + d;
    by *= radix;
    if (by * radix >= 4294967296 || i === s.length - 1) {
      if (n < m.length) n++;
      __bigMulAdd(m, n, by | 0, v | 0);
      v = 0;
      by = 1;
    }
  }
  return __bigMake(m, n, false);
}
function __bigParse(text: string): __BigInt | null {
  const s = text.trim();
  if (s === "") return __bigSmall(0);
  if (s.length > 2 && s.charAt(0) === "0") {
    const c = s.charAt(1).toLowerCase(), radix = c === "x" ? 16 : c === "o" ? 8 : c === "b" ? 2 : 0;
    if (radix > 0) return __bigDigits(s.slice(2), radix);
  }
  const negative = s.charAt(0) === "-", v = __bigDigits(negative || s.charAt(0) === "+" ? s.slice(1) : s, 10);
  return v !== null && negative ? __bigNeg(v) : v;
}
// A literal, whose digits are all right.
function __bigLiteral(s: string): __BigInt { return __bigParse(s) ?? __bigSmall(0); }

// Of a whole number.
function __bigWhole(x: number): __BigInt {
  if (Math.abs(x) <= 9007199254740991) return __bigSmall(x);
  const m = __I32(32);
  let n = 0;
  for (let v = Math.abs(x); v > 0; v = Math.floor(v / 4294967296)) { m[n] = (v % 4294967296) | 0; n++; }
  return __bigMake(m, n, x < 0);
}
// `BigInt(x)`
function __bigFrom(x: unknown): __BigInt {
  if (x instanceof __BigInt) return x;
  if (typeof x === "number") {
    if (x !== Math.floor(x) || x - x !== 0) throw new RangeError("The number " + x + " cannot be converted to a BigInt because it is not an integer");
    return __bigWhole(x);
  }
  if (typeof x === "boolean") return __bigSmall(x ? 1 : 0);
  if (__kind(x) < 2) throw new TypeError("Cannot convert " + __text(x) + " to a BigInt");
  const s = __text(x), v = __bigParse(s);
  if (v === null) throw new SyntaxError("Cannot convert " + s + " to a BigInt");
  return v;
}
// A number of bits: whole, and up to 2^53 - 1.
function __bitCount(x: number): number {
  const n = Math.trunc(x) || 0;
  if (n < 0 || n > 9007199254740991) throw new RangeError("Invalid value: not (convertible to) a safe integer");
  return n;
}
function __BigInt_asUintN(bits: number, x: __BigInt): __BigInt {
  const n = __bitCount(bits), m = x.__m, at = Math.floor(n / 32);
  if (x.__n >= 0 && (m === null ? n > 52 : at >= x.__n)) return x;
  if (x.__n > 0 && m !== null) {
    const out = __I32(at + 1);
    __copy(out, 0, m, 0, at + 1);
    out[at] = out[at] & ((1 << (n % 32)) - 1);
    return __bigMake(out, at + 1, false);
  }
  return __bigAnd(x, __bigSub(__bigTwo(n), __bigSmall(1)));
}
function __BigInt_asIntN(bits: number, x: __BigInt): __BigInt {
  const n = __bitCount(bits);
  if (n === 0) return __bigSmall(0);
  // All of it fits.
  if (n > (__bigLen(x) + 1) * 32) return x;
  const v = __BigInt_asUintN(n, x), half = __bigTwo(n - 1);
  return __bigOrder(v, half) >= 0 ? __bigSub(v, __bigTwo(n)) : v;
}

// Operators on values of any type. `op` is that of `OPERATORS` in `bigint.rs`.
function __bigBinary(a: unknown, b: unknown, op: number): unknown {
  if (a instanceof __BigInt && b instanceof __BigInt) {
    return op === 0 ? __bigAdd(a, b) : op === 1 ? __bigSub(a, b) : op === 2 ? __bigMul(a, b) : op === 3 ? __bigDiv(a, b) : op === 4 ? __bigMod(a, b)
      : op === 5 ? __bigPow(a, b) : op === 6 ? __bigAnd(a, b) : op === 7 ? __bigOr(a, b) : op === 8 ? __bigXor(a, b) : op === 9 ? __bigShl(a, b)
      : op === 10 ? __bigShr(a, b) : __bigUShr(a, b);
  }
  //% const p = __primitive(a, "number"), q = __primitive(b, "number"); if (__kind(a) === 7 && p !== a || __kind(b) === 7 && q !== b) return __bigBinary(p, q, op);
  if (a instanceof __BigInt || b instanceof __BigInt) throw new TypeError("Cannot mix BigInt and other types, use explicit conversions");
  const x = __valueToNumber(a), y = __valueToNumber(b);
  return op === 0 ? x + y : op === 1 ? x - y : op === 2 ? x * y : op === 3 ? x / y : op === 4 ? x % y : op === 5 ? __Math_pow(x, y) : op === 6 ? x & y
    : op === 7 ? x | y : op === 8 ? x ^ y : op === 9 ? x << y : op === 10 ? x >> y : x >>> y;
}
function __bigUnary(a: unknown, not: boolean): unknown {
  if (a instanceof __BigInt) return not ? __bigNot(a) : __bigNeg(a);
  //% const p = __primitive(a, "number"); if (__kind(a) === 7 && p !== a) return __bigUnary(p, not);
  return not ? ~__valueToNumber(a) : -__valueToNumber(a);
}
// Whether `+` takes `x` as a string: an object that is no BigInt.
function __joins(x: unknown): boolean { return __kind(x) >= 5 && !(x instanceof __BigInt); }
// The 1 that `x++` adds to `x`.
function __bigUnit(x: unknown): unknown { return x instanceof __BigInt ? __bigSmall(1) : 1; }
// `x` as the operand of `x++`.
function __bigNumeric(x: unknown): unknown { return x instanceof __BigInt ? x : __valueToNumber(x); }
// `Number(x)`
function __bigToNumber(x: unknown): number { return x instanceof __BigInt ? __bigNumber(x) : __valueToNumber(x); }

// How `a`, which is one, compares with `b`: negative, 0 or positive, or NaN.
function __bigAgainst(a: __BigInt, b: unknown): number {
  if (b instanceof __BigInt) return __bigOrder(a, b);
  if (typeof b === "string") { const v = __bigParse(b); return v === null ? NaN : __bigOrder(a, v); }
  const x = __valueToNumber(b);
  if (x !== x || x - x !== 0) return x !== x ? NaN : -x;
  const down = Math.floor(x), c = __bigOrder(a, __bigWhole(down));
  return c !== 0 || down === x ? c : -1;
}
// `op`: that of `__compared`.
function __bigCompared(a: unknown, b: unknown, op: number): boolean {
  const c = a instanceof __BigInt ? __bigAgainst(a, b) : b instanceof __BigInt ? -__bigAgainst(b, a) : NaN;
  return op === 0 ? c < 0 : op === 1 ? c <= 0 : op === 2 ? c > 0 : c >= 0;
}
