// Numbers that are only read as int32s, from values that are none.
const seeds = [0, 1, -1, 7.9, -7.9, 2 ** 31, 2 ** 32 + 5, -(2 ** 31) - 1, 2 ** 53, 1e300, NaN, Infinity, -0, 0.5];
function next(n: number, x: number): number { let c = 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; c += x >>> 16; } return c; }
function local(n: number, seed: number): number { let x = seed; for (let i = 0; i < n; i++) x = (Math.imul(x, 69069) + 1) | 0; return x ^ 5; }
function wide(n: number, seed: number): number { let x: number = seed; for (let i = 0; i < n; i++) x = x * 1.5 + 0.25; return x; }
function stored(n: number, x: number): number { for (let i = 0; i < n; i++) x = (x & 0xffff) * 65537.75; return x | 0; }
function shifts(x: number): string { const all: number[] = []; for (let i = 0; i < 4; i++) { x >>>= 1; all.push(x & 255); x ^= i; x <<= 1; x |= 1; } return all.join(); }
function shown(x: number): string { let y = x; y ^= 3; y = y >>> 1; return String(y) + (x | 0); }
function value(x: number): number { let y = 0; for (let i = 0; i < 2; i++) { y = (x = i * 2.5) + (x | 0); } return y; }
function plus(x: number): number { for (let i = 0; i < 3; i++) x += 0.5; return x | 0; }
function inside(x: number): number { const f = () => x; for (let i = 0; i < 2; i++) x = (x ^ i) | 0; return f(); }
function shadowed(x: number): number { let s = 0; for (let i = 0; i < 2; i++) { const x = i + 0.5; s += x; } return s + (x | 0); }
function list(x: number): string { [x] = [1.5]; return `${x | 0} ${[x]}`; }
function two(a: number, b: number): number { for (let i = 0; i < 5; i++) { const t = a; a = b ^ (t << 1); b = t; } return a ^ b; }
function maybe(x?: number, y = 2.5): number { for (let i = 0; i < 2; i++) { y = (y | 0) ^ i; } return (x ?? 1.5) + y; }
class H { h: number = 0; add(x: number): this { for (let i = 0; i < 3; i++) { this.h = Math.imul(this.h ^ (x & 255), 16777619); x >>= 8; } return this; } }
const arrow = (x: number): number => { do { x = (x >>> 1) | 0; } while ((x & 1) === 1); return x | 0; };
function big(x: bigint): bigint { let y = x; for (let i = 0; i < 2; i++) y = (y ^ 3n) << 1n; return y; }
for (const s of seeds) console.log(s, next(5, s), local(3, s), wide(3, s), stored(3, s), shifts(s), shown(s), value(s), plus(s), inside(s), shadowed(s), list(s), two(s, 3), maybe(s), new H().add(s).h, arrow(s));
console.log(big(2n ** 70n), maybe());
