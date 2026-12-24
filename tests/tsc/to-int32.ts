// Bitwise operators and conditions on numbers of every size.
const xs = [0, -0, 0.5, -0.9, 1.9, -1.9, NaN, Infinity, -Infinity, 1e300, -1e300];
for (const e of [30, 31, 32, 33, 52, 53, 62, 63, 64, 70, 100]) for (const d of [-1.5, -1, 0, 1, 1.5]) for (const s of [1, -1]) xs.push(s * (2 ** e + d), s * (2 ** e + 2 ** Math.max(0, e - 40)));
let h = 0;
for (const x of xs) { const a = x | 0, b = x >>> 0, c = ~x, d = x << 3, e = x >> 2, f = x ^ 0xedb88320, g = (x >>> 1) ^ 0xedb88320; console.log(x, a, b, c, d, e, f, g, (x >>> 0) & 1 ? "odd" : "even"); h = (h * 31 + a + b) | 0; }
console.log(h);
let u = 0xffffffff; u ^= 1; console.log(u, u >>> 0, (u >>> 0) >>> 31, -1 >>> 0 ? "yes" : "no", 256 << 24 ? "yes" : "no", !(5 & 2));
function crc(b: Uint8Array): number { let c = ~0; for (let i = 0; i < b.length; i++) { c ^= b[i]; for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1; } return ~c >>> 0; }
console.log(crc(new Uint8Array([49, 50, 51, 52, 53, 54, 55, 56, 57])).toString(16));
function rnd(seed: number): () => number { let a = seed; return () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
const r = rnd(7); console.log(r(), r(), r());
// Variables that only bitwise operators read.
function bits(n: number): string {
  let a = 0xffffffff, b = -1, c = 0, seen = "";
  for (let i = 0; i < n; i++) { a = a >>> 1; b >>>= 1; c = a & 1 ? b >>> 0 : (a ^ b) >>> 0; a ^= c; seen += ((a >>> 0) + " " + (~c >>> 0) + " " + (b >> 3) + ";"); }
  let d = a; d >>>= 0; let kept = 0xffffffff; const inner = () => kept & 1; kept >>>= 1; let shown = 0; shown = a >>> 0; let twice = 0; { let twice = -1; twice >>>= 0; seen += twice & 3; } twice = 7;
  return seen + (d & 0xff) + inner() + shown + twice;
}
console.log(bits(6));
function chain(x: number): number { let s = x >>> 0; let t = 0; t = s; s = t >>> 31; t = x > 0 ? 1.5e10 : -2.5; const unused = { x }; let also = unused; also = { x: 2 }; return (s | t) >>> 0; }
console.log(chain(-1), chain(5), chain(2 ** 31));
