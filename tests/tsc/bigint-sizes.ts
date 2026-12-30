// Random calculations with `bigint` of up to 460 bits, whose digest Node must
// share, and values next to 2^53, 2^63 and 2^64.
let seed = 12345;
const rnd = (): number => { seed = (Math.imul(seed, 1103515245) + 12345) | 0; return (seed >>> 8) & 0xffff; };
const pick = (): bigint => {
  const n = rnd() % 14; let v = 0n;
  for (let i = 0; i < n; i++) { const k = rnd() % 5; v = (v << 32n) + (k === 0 ? 0n : k === 1 ? 0xffffffffn : k === 2 ? 0x80000000n : BigInt(rnd()) * 65536n + BigInt(rnd())); }
  if (rnd() % 3 === 0) v = v * 0x10000n + BigInt(rnd() % 7);
  return rnd() % 3 === 0 ? -v : v;
};
let h = 7n; const M = (1n << 127n) - 1n; let bad = 0;
const add = (x: bigint): void => { h = (h * 1000003n + (x < 0n ? -x * 3n + 1n : x)) % M; };
for (let i = 0; i < 20000; i++) {
  const a = pick(), b = pick(), s = BigInt(rnd() % 200);
  add(a + b); add(a - b); add(a * b); add(a & b); add(a | b); add(a ^ b); add(~a); add(-a); add(a << s); add(a >> s);
  if (b !== 0n) { const q = a / b, r = a % b; add(q); add(r); if (q * b + r !== a) bad++; }
  add(BigInt.asUintN(Number(s), a)); add(BigInt.asIntN(Number(s), a));
  if (i % 10 === 0) {
    const r = 2 + (i / 10) % 35, t = a.toString(r); let sum = 0; for (let k = 0; k < t.length; k++) sum = (sum * 31 + t.charCodeAt(k)) % 1000003; add(BigInt(sum));
    if (BigInt(a.toString()) !== a) bad++;
    const p = a < 0n ? -a : a; if (BigInt("0x" + p.toString(16)) !== p || BigInt("0b" + p.toString(2)) !== p || BigInt("0o" + p.toString(8)) !== p) bad++;
    const f = Number(a); add(BigInt(f)); if (BigInt(Math.floor(f)) !== BigInt(f)) bad++;
  }
  if ((a < b) !== (b > a) || (a === b) !== (a - b === 0n) || (a <= b) !== !(a > b)) bad++;
}
console.log(h, bad);
for (const x of [0n, 1n, 2n ** 32n, 2n ** 53n - 1n, 2n ** 53n, 2n ** 53n + 1n, 2n ** 64n - 1n, -(2n ** 63n), 2n ** 1023n, 2n ** 1024n]) console.log(x.toString(), x.toString(16), Number(x), BigInt.asIntN(64, x), BigInt.asUintN(64, x), x >> 1n, x << 1n);
const m = new Map<bigint, number>(); for (let i = 0n; i < 1000n; i++) m.set(i * 2n ** 60n, Number(i)); console.log(m.get(77n * 2n ** 60n), m.size, (-7n) / 2n, (-7n) % 2n, 7n % -2n, 2n ** 200n % 1000007n, (2n ** 256n - 1n) % (2n ** 255n - 19n));
console.log(new BigUint64Array([2n ** 64n - 1n, 5n, -1n]), new BigInt64Array([2n ** 63n, -5n]), 5n && 0n, !0n, typeof 1n, (123456789012345678901234567890n).toLocaleString());

// Divisors of 256 bits, whose division has code of its own.
{
let seed = 99;
const rnd = (): number => { seed = (Math.imul(seed, 1103515245) + 12345) | 0; return (seed >>> 8) & 0xffff; };
const word = (): bigint => { const k = rnd() % 6; return k === 0 ? 0n : k === 1 ? 0xffffffffn : k === 2 ? 0x80000000n : k === 3 ? 0x7fffffffn : k === 4 ? 0xfffffffen : BigInt(rnd() * 65536 + rnd()); };
const num = (n: number): bigint => { let v = 0n; for (let i = 0; i < n; i++) v = (v << 32n) | word(); return v; };
let bad = 0, h = 1n; const M = (1n << 89n) - 1n;
for (let i = 0; i < 60000; i++) {
  const b = ((word() | 1n) << 224n) | num(7), a = num(8 + (i % 10));
  const q = a / b, r = a % b; if (q * b + r !== a || r >= b || r < 0n) bad++;
  const x = num(8), y = num(1 + i % 8), p = x * y; if (y !== 0n && (p % y !== 0n || p / y !== x)) bad++;
  h = (h * 31n + r + q) % M;
}
console.log(bad, h);
}
