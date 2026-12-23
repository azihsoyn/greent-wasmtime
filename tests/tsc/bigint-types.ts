type P = { id: bigint; tag?: bigint | null };
const ps: P[] = [{ id: 2n ** 65n, tag: null }, { id: 3n }, { id: 4n, tag: 9n }];
console.log(ps, ps.map((p) => p.id * 2n), ps.find((p) => p.id === 2n ** 65n) !== undefined, ps.reduce((s, p) => s + p.id, 0n));
for (const p of ps) { const t = p.tag; if (t !== undefined && t !== null) console.log(t + 1n); else console.log(t); if (p.tag) console.log("tag", p.tag); }
const big = [2n ** 90n, 5n]; console.log(big.includes(2n ** 90n), big.indexOf(2n ** 90n), new Set([2n ** 90n, 2n ** 90n]).size);
function show(x: bigint | number | string): string { return typeof x === "bigint" ? "b" + (x + 1n) : typeof x === "number" ? "n" + (x + 1) : x; }
console.log(show(1n), show(1), show("s"));
class Acc { total: bigint = 0n; add(x: bigint): this { this.total += x; return this; } get half(): bigint { return this.total / 2n; } }
const acc = new Acc().add(10n ** 18n).add(1n); acc.total++; console.log(acc, acc.half, acc.total--, acc.total);
const x: unknown = 5n; if (typeof x === "bigint") console.log(x * 2n, typeof x); console.log(x === 5n, structuredClone({ a: 1n, b: [2n ** 80n] }));
let u: bigint | undefined; console.log(u, u ?? 1n); u = 3n; console.log(u, u * u, 2n ** 10n, -(2n ** 63n), 7n / -2n, -7n % 2n);
switch (2n ** 70n) { case 1n: console.log("one"); break; case 1180591620717411303424n: console.log("found"); }
console.log( 0xffn, 1_000n, isNaN(Number("x")), 3n > 2.5, 2n < 2.5, 5 & 3, (5 & 3) | 8);
