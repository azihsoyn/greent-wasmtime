// BigInt, joined to the library of a program that has one (`bigint.rs`).
//
// Up to 2^53 - 1 a value is the number `__n`. Beyond that `__m` holds its
// absolute value in parts of 24 bits, the lowest first, and `__n` is 1 or -1.
// Each value has one form only.
class __BigInt {
  __n: number;
  __m: number[] | null;
  constructor(n: number, m: number[] | null) { this.__n = n; this.__m = m; }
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

// The parts of the absolute value.
function __bigParts(x: __BigInt): number[] {
  const m = x.__m;
  if (m !== null) return m;
  const out: number[] = [];
  for (let n = Math.abs(x.__n); n > 0; n = Math.floor(n / 16777216)) out.push(n % 16777216);
  return out;
}

// Takes `m` for its own.
function __bigMake(m: number[], negative: boolean): __BigInt {
  while (m.length > 0 && m[m.length - 1] === 0) m.pop();
  const n = m.length;
  if (n < 3 || (n === 3 && m[2] < 32)) {
    let v = 0;
    for (let i = n - 1; i >= 0; i--) v = v * 16777216 + m[i];
    return __bigSmall(negative ? -v : v);
  }
  return new __BigInt(negative ? -1 : 1, m);
}

function __bigCompareParts(a: number[], b: number[]): number {
  if (a.length !== b.length) return a.length < b.length ? -1 : 1;
  for (let i = a.length - 1; i >= 0; i--) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  return 0;
}
function __bigAddParts(a: number[], b: number[]): number[] {
  const out: number[] = [], n = Math.max(a.length, b.length);
  let carry = 0;
  for (let i = 0; i < n; i++) {
    const v = (i < a.length ? a[i] : 0) + (i < b.length ? b[i] : 0) + carry;
    carry = v >= 16777216 ? 1 : 0;
    out.push(v - carry * 16777216);
  }
  if (carry > 0) out.push(carry);
  return out;
}
// `a - b`, where `a` is not smaller.
function __bigSubParts(a: number[], b: number[]): number[] {
  const out: number[] = [];
  let less = 0;
  for (let i = 0; i < a.length; i++) {
    const v = a[i] - (i < b.length ? b[i] : 0) - less;
    less = v < 0 ? 1 : 0;
    out.push(v + less * 16777216);
  }
  return out;
}

function __bigSum(a: __BigInt, b: __BigInt, minus: boolean): __BigInt {
  const p = __bigParts(a), q = __bigParts(b), an = a.__n < 0, bn = b.__n < 0 !== minus;
  if (an === bn) return __bigMake(__bigAddParts(p, q), an);
  return __bigCompareParts(p, q) >= 0 ? __bigMake(__bigSubParts(p, q), an) : __bigMake(__bigSubParts(q, p), bn);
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
  const p = __bigParts(a), q = __bigParts(b), out: number[] = [];
  for (let i = p.length + q.length; i > 0; i--) out.push(0);
  for (let i = 0; i < p.length; i++) {
    const x = p[i];
    let carry = 0;
    for (let k = 0; k < q.length; k++) {
      const v = x * q[k] + out[i + k] + carry;
      carry = Math.floor(v / 16777216);
      out[i + k] = v - carry * 16777216;
    }
    out[i + q.length] = carry;
  }
  return __bigMake(out, a.__n < 0 !== b.__n < 0);
}

// Divides `a` in place by a number below 2^24. Gives the remainder.
function __bigDivSmall(a: number[], by: number): number {
  let rest = 0;
  for (let i = a.length - 1; i >= 0; i--) {
    const v = rest * 16777216 + a[i], q = Math.floor(v / by);
    a[i] = q;
    rest = v - q * by;
  }
  while (a.length > 0 && a[a.length - 1] === 0) a.pop();
  return rest;
}

// Knuth's algorithm D: `a` becomes the remainder, and the quotient is given.
function __bigDivParts(a: number[], b: number[]): number[] {
  const n = b.length, out: number[] = [];
  if (__bigCompareParts(a, b) < 0) return out;
  if (n === 1) {
    const q = __array_slice(a), rest = __bigDivSmall(q, b[0]);
    a.length = 0;
    if (rest > 0) a.push(rest);
    return q;
  }
  const by = Math.floor(16777216 / (b[n - 1] + 1)), d: number[] = [];
  let carry = 0;
  for (let i = 0; i < n; i++) { const v = b[i] * by + carry; carry = Math.floor(v / 16777216); d.push(v - carry * 16777216); }
  carry = 0;
  for (let i = 0; i < a.length; i++) { const v = a[i] * by + carry; carry = Math.floor(v / 16777216); a[i] = v - carry * 16777216; }
  a.push(carry);
  const top = d[n - 1], next = d[n - 2];
  for (let i = a.length - 1 - n; i >= 0; i--) out.push(0);
  for (let j = a.length - 1 - n; j >= 0; j--) {
    const v = a[j + n] * 16777216 + a[j + n - 1];
    let q = Math.floor(v / top), r = v - q * top;
    while (q >= 16777216 || q * next > r * 16777216 + a[j + n - 2]) {
      q--;
      r += top;
      if (r >= 16777216) break;
    }
    let less = 0;
    for (let i = 0; i < n; i++) {
      const w = a[i + j] - less - q * d[i];
      const low = w - Math.floor(w / 16777216) * 16777216;
      less = (low - w) / 16777216;
      a[i + j] = low;
    }
    const w = a[j + n] - less;
    a[j + n] = w;
    if (w < 0) {
      q--;
      let more = 0;
      for (let i = 0; i < n; i++) {
        const s = a[i + j] + d[i] + more;
        more = s >= 16777216 ? 1 : 0;
        a[i + j] = s - more * 16777216;
      }
      a[j + n] = w + more;
    }
    out[j] = q;
  }
  while (a.length > 0 && a[a.length - 1] === 0) a.pop();
  __bigDivSmall(a, by);
  return out;
}
function __bigDiv(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n === 0) throw new RangeError("Division by zero");
  if (a.__m === null && b.__m === null) return __bigSmall(Math.trunc(a.__n / b.__n));
  return __bigMake(__bigDivParts(__array_slice(__bigParts(a)), __bigParts(b)), a.__n < 0 !== b.__n < 0);
}
function __bigMod(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n === 0) throw new RangeError("Division by zero");
  if (a.__m === null && b.__m === null) return __bigSmall(a.__n % b.__n);
  const rest = __array_slice(__bigParts(a));
  __bigDivParts(rest, __bigParts(b));
  return __bigMake(rest, a.__n < 0);
}
function __bigPow(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n < 0) throw new RangeError("Exponent must be non-negative");
  let out = __bigSmall(1), by = a;
  if (b.__m !== null) {
    if (a.__m === null && Math.abs(a.__n) < 2) return a.__n === -1 && b.__m[0] % 2 === 0 ? out : a;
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
  const m: number[] = [];
  for (; n >= 24; n -= 24) m.push(0);
  m.push(2 ** n);
  return __bigMake(m, false);
}
function __bigShl(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n < 0) return __bigShr(a, __bigNeg(b));
  if (a.__n === 0) return a;
  if (b.__m !== null || b.__n > 1073741824) throw new RangeError("Maximum BigInt size exceeded");
  return __bigMul(a, __bigTwo(b.__n));
}
function __bigShr(a: __BigInt, b: __BigInt): __BigInt {
  if (b.__n < 0) return __bigShl(a, __bigNeg(b));
  if (b.__m !== null || b.__n > __bigParts(a).length * 24) return __bigSmall(a.__n < 0 ? -1 : 0);
  const by = __bigTwo(b.__n);
  // It rounds down.
  return a.__n >= 0 ? __bigDiv(a, by) : __bigNot(__bigDiv(__bigNot(a), by));
}

// The lowest `n` parts of `a` in two's complement.
function __bigBits(a: __BigInt, n: number): number[] {
  const p = __bigParts(a.__n < 0 ? __bigNot(a) : a), out: number[] = [];
  for (let i = 0; i < n; i++) { const v = i < p.length ? p[i] : 0; out.push(a.__n < 0 ? 16777215 - v : v); }
  return out;
}
// `op`: 0 `&`, 1 `|`, 2 `^`.
function __bigLogic(a: __BigInt, b: __BigInt, op: number): __BigInt {
  const n = Math.max(__bigParts(a).length, __bigParts(b).length) + 1;
  const p = __bigBits(a, n), q = __bigBits(b, n), out: number[] = [];
  for (let i = 0; i < n; i++) out.push(op === 0 ? p[i] & q[i] : op === 1 ? p[i] | q[i] : p[i] ^ q[i]);
  if (out[n - 1] < 8388608) return __bigMake(out, false);
  for (let i = 0; i < n; i++) out[i] = 16777215 - out[i];
  return __bigNot(__bigMake(out, false));
}
// The words of `x` in two's complement, and the BigInt of two words. `high` has
// the sign.
function __bigLow(x: __BigInt): number {
  if (x.__m === null) return x.__n | 0;
  const p = __bigBits(x, 2);
  return p[0] | (p[1] << 24);
}
function __bigHigh(x: __BigInt): number {
  if (x.__m === null) return Math.floor(x.__n / 4294967296) | 0;
  const p = __bigBits(x, 3);
  return (p[1] >>> 8) | (p[2] << 16);
}
function __bigOfWords(low: number, high: number): __BigInt {
  const l = low >>> 0;
  if (high >= -2097152 && high < 2097152) return __bigSmall(high * 4294967296 + l);
  // The absolute value.
  let a = high, b = l;
  if (high < 0) {
    a = l === 0 ? -high : -high - 1;
    b = l === 0 ? 0 : 4294967296 - l;
  }
  return __bigMake([b % 16777216, Math.floor(b / 16777216) + (a % 65536) * 256, Math.floor(a / 65536)], high < 0);
}

function __bigAnd(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 0); }
function __bigOr(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 1); }
function __bigXor(a: __BigInt, b: __BigInt): __BigInt { return __bigLogic(a, b, 2); }
function __bigUShr(a: __BigInt, b: __BigInt): __BigInt { throw new TypeError("BigInts have no unsigned right shift, use >> instead"); }

function __bigOrder(a: __BigInt, b: __BigInt): number {
  if (a.__m === null && b.__m === null) return a.__n - b.__n;
  if (a.__n < 0 !== b.__n < 0) return a.__n < 0 ? -1 : 1;
  const c = __bigCompareParts(__bigParts(a), __bigParts(b));
  return a.__n < 0 ? -c : c;
}
function __bigSame(a: __BigInt, b: __BigInt): boolean { return __bigOrder(a, b) === 0; }
function __bigHash(a: __BigInt): number {
  let h = a.__n < 0 ? 7 : 3;
  for (const p of __bigParts(a)) h = (h * 31 + p) % 1073741824;
  return h;
}

// The nearest number.
function __bigNumber(a: __BigInt): number {
  const m = a.__m;
  if (m === null) return a.__n;
  // 53 bits, the next one, and whether there is any after that.
  let bits = 0, v = 0, half = 0, more = false;
  for (let i = m.length - 1; i >= 0; i--) {
    for (let by = 8388608; by >= 1; by /= 2) {
      const on = Math.floor(m[i] / by) % 2;
      if (bits === 0 && on === 0) continue;
      bits++;
      if (bits <= 53) v = v * 2 + on;
      else if (bits === 54) half = on;
      else if (on === 1) more = true;
    }
  }
  if (half === 1 && (more || v % 2 === 1)) v++;
  // 2^1023 is the largest power.
  const up = bits - 53;
  v = up > 971 ? Infinity : v * 2 ** up;
  return a.__n < 0 ? -v : v;
}

function __bigText(a: __BigInt, radix: number): string {
  if (radix < 2 || radix > 36) throw new RangeError("toString() radix must be between 2 and 36");
  if (a.__m === null) return a.__n.toString(radix);
  let by = radix, width = 1;
  while (by * radix < 16777216) { by *= radix; width++; }
  const m = __array_slice(a.__m), out: string[] = [];
  while (m.length > 0) {
    const s = __bigDivSmall(m, by).toString(radix);
    out.push(m.length > 0 ? s.padStart(width, "0") : s);
  }
  return (a.__n < 0 ? "-" : "") + out.reverse().join("");
}

// The value of digits, or null if there is something else.
function __bigDigits(s: string, radix: number): __BigInt | null {
  if (s === "") return null;
  let out = __bigSmall(0), v = 0, by = 1;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const d = c >= 48 && c <= 57 ? c - 48 : c >= 97 && c <= 122 ? c - 87 : c >= 65 && c <= 90 ? c - 55 : 99;
    if (d >= radix) return null;
    v = v * radix + d;
    by *= radix;
    if (by > 4194304) { out = __bigAdd(__bigMul(out, __bigSmall(by)), __bigSmall(v)); v = 0; by = 1; }
  }
  return by > 1 ? __bigAdd(__bigMul(out, __bigSmall(by)), __bigSmall(v)) : out;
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
  const m: number[] = [];
  for (let n = Math.abs(x); n > 0; n = Math.floor(n / 16777216)) m.push(n % 16777216);
  return __bigMake(m, x < 0);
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
function __BigInt_asUintN(n: number, x: __BigInt): __BigInt { return __bigAnd(x, __bigSub(__bigTwo(n), __bigSmall(1))); }
function __BigInt_asIntN(n: number, x: __BigInt): __BigInt {
  if (n === 0) return __bigSmall(0);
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
  if (a instanceof __BigInt || b instanceof __BigInt) throw new TypeError("Cannot mix BigInt and other types, use explicit conversions");
  const x = __valueToNumber(a), y = __valueToNumber(b);
  return op === 0 ? x + y : op === 1 ? x - y : op === 2 ? x * y : op === 3 ? x / y : op === 4 ? x % y : op === 5 ? __Math_pow(x, y) : op === 6 ? x & y
    : op === 7 ? x | y : op === 8 ? x ^ y : op === 9 ? x << y : op === 10 ? x >> y : x >>> y;
}
function __bigUnary(a: unknown, not: boolean): unknown {
  if (a instanceof __BigInt) return not ? __bigNot(a) : __bigNeg(a);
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
