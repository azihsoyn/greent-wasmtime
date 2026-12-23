let log = 0;
function up(from: number, to: number, by: number): number { let c = 0; for (let i = from; i <= to; i += by) { c++; log++; } return c; }
function down(from: number, to: number): number { let c = 0; for (let i = from; i >= to; i--) { c++; log++; } return c; }
console.log(up(2147483640, 2147483647, 1), up(2147483000, 2147483647, 500), up(0, 10, 3), down(-2147483645, -2147483648), down(3, 0));
function up2(from: number, to: number): number { let c = 0; for (let i = from; i < to; i += 0.5) { c++; log++; } return c; }
console.log(up2(0, 3), up(0, 2147483647, 2147483647));
function multiples(n: number, i: number): number { let c = 0; for (let j = i * i; j <= n; j += i) { c++; log++; } for (let j = i * 2; j < n; j += i) c += 100; return c; }
console.log(multiples(100, 7), multiples(100, 100000), multiples(2147483647, 60000), multiples(2147483647, 46340));
function far(n: number): number { log++; let c = 0; for (let i = 2147483646; i < n; i++) c++; return c; }
console.log(far(2147483650), far(2147483647));
function cap(n: number): number[] { log++; const f: (() => void)[] = [], out: number[] = []; f.push(() => { n += 0.5; }); f[0](); out.push(n); for (let i = 0; i < 3; i++) f.push(() => out.push(i)); for (const g of f) g(); out.push(n); return out; }
console.log(cap(3));
class K { m(n: number): number { const f = () => { n = n + 0.25; }; f(); return n; } }
console.log(new K().m(2));
const g = [1, 2, 3, 4, 5, 6];
function at(w: number, x: number, y: number): number { log++; return g[y * w + x] + g[(y - 0) * 2] + g[y + x - 1]; }
console.log(at(3, 1, 1), at(2, 0, 2));
function assign(n: number): number { log++; n /= 2; return n; }
console.log(assign(5), [7, 8].map(assign));
for (let i = 0, j = 10; i < j; i++, j--) log += i * j;
for (let i = 0; i < g.length && g[i] < 4; i++) log += g[i];
for (let i = g.length - 1; i >= 0; i--) { if (i === 3) continue; if (i === 1) break; log += i; }
for (let i = 0; i < 3; i++) { i += 0.5; log += i; }
console.log(log);
function below(n: number): number { log++; let c = 0; for (let i = 0; i < n; i++) c += n; return c; }
const fs: ((n: number) => number)[] = [below, (n) => n];
console.log([2.5, 3].map(below), fs[0](1.5), below(4));
function jumps(n: number): number { log++; let c = 0; for (let i = 0; i < n; i++) { c++; if (i === 2) i = n - 1; if (c > 50) break; } for (let i = 0, k = 0; i <= 3; k++, i++) c += k; return c; }
console.log(jumps(2147483647), jumps(10));
