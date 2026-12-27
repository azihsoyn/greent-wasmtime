// Mandelbrot rows, primes and n-body in blocks on typed arrays.
import { go } from "greent:threads";
const range = (n: number, k: number) => Array.from({ length: k }, (_, i) => ({ from: Math.floor((i * n) / k), to: Math.floor(((i + 1) * n) / k) }));
const each = async <R,>(n: number, k: number, f: (from: number, to: number, i: number) => R): Promise<R[]> => Promise.all(range(n, k).map(({ from, to }, i) => go(() => f(from, to, i))));
const W = 60, H = 24; const image = new Uint8Array(W * H);
await each(H, 6, (from, to) => { for (let y = from; y < to; y++) for (let x = 0; x < W; x++) { let a = 0, b = 0, n = 0; const cx = (x / W) * 3 - 2, cy = (y / H) * 2 - 1; while (n < 50 && a * a + b * b < 4) { [a, b] = [a * a - b * b + cx, 2 * a * b + cy]; n++; } image[y * W + x] = n; } });
for (let y = 0; y < H; y += 4) console.log([...image.subarray(y * W, (y + 1) * W)].map((n) => " .:-=+*#%@"[Math.min(9, n >> 2)]).join(""));
const isPrime = (n: number) => { if (n < 2) return false; for (let d = 2; d * d <= n; d++) if (n % d === 0) return false; return true; };
const counts = await each(20000, 5, (from, to) => { let c = 0; for (let i = from; i < to; i++) if (isPrime(i)) c++; return { from, to, c }; });
console.log(counts, counts.reduce((s, { c }) => s + c, 0));
type Body = { p: [number, number]; v: [number, number]; m: number };
let bodies: Body[] = Array.from({ length: 12 }, (_, i) => ({ p: [Math.cos(i) * 10, Math.sin(i) * 10], v: [0, 0], m: 1 + (i % 3) }));
for (let step = 0; step < 5; step++) { const parts = await each(bodies.length, 4, (from, to) => bodies.slice(from, to).map((b): Body => { let ax = 0, ay = 0; for (const o of bodies) { if (o === b) continue; const dx = o.p[0] - b.p[0], dy = o.p[1] - b.p[1], r = Math.hypot(dx, dy) + 0.1; ax += (o.m * dx) / r ** 3; ay += (o.m * dy) / r ** 3; } const v: [number, number] = [b.v[0] + ax, b.v[1] + ay]; return { ...b, v, p: [b.p[0] + v[0], b.p[1] + v[1]] }; })); bodies = parts.flat(); }
console.log(bodies.slice(0, 3).map(({ p: [x, y] }) => `${x.toFixed(6)} ${y.toFixed(6)}`));
