import { go, Mutex } from "greent:threads";
class Shard { lock: Mutex = new Mutex(); map: Map<number, number> = new Map(); ints: Int32Array = new Int32Array(1024); n: number = 0; }
function rand(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; s[((x >>> 8) & 0xffff) & 63].n++; } return n; }
function lock(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const t = s[((x >>> 8) & 0xffff) & 63]; t.lock.lock(); t.n++; t.lock.unlock(); } return n; }
function run(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const t = s[((x >>> 8) & 0xffff) & 63]; t.lock.run(() => { t.n++; }); } return n; }
function get(s: Shard[], n: number, seed: number): number { let x = seed | 0; let r = 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 8) & 0xffff, t = s[key & 63]; r += (t.map.get(key) ?? 0) > 0 ? 1 : 0; } return r; }
function map(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 8) & 0xffff, t = s[key & 63]; t.map.set(key, (t.map.get(key) ?? 0) + 1); } return n; }
function both(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 8) & 0xffff, t = s[key & 63]; t.lock.lock(); t.map.set(key, (t.map.get(key) ?? 0) + 1); t.lock.unlock(); } return n; }
function all(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 8) & 0xffff, t = s[key & 63]; t.lock.run(() => { t.map.set(key, (t.map.get(key) ?? 0) + 1); }); } return n; }
function array(s: Shard[], n: number, seed: number): number { let x = seed | 0; for (let i = 0; i < n; i++) { x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 8) & 0xffff, t = s[key & 63]; t.lock.lock(); t.ints[key >>> 6]++; t.lock.unlock(); } return n; }
const mode = process.argv[2], n = Number(process.argv[3]), threads = Number(process.argv[4] ?? "1");
const s: Shard[] = []; for (let i = 0; i < 64; i++) s.push(new Shard());
for (let k = 0; k < 65536; k++) s[k & 63].map.set(k, 1);
const f = mode === "rand" ? rand : mode === "lock" ? lock : mode === "run" ? run : mode === "get" ? get : mode === "map" ? map : mode === "both" ? both : mode === "array" ? array : all;
const t0 = performance.now(), jobs: Promise<number>[] = [];
for (let t = 0; t < threads; t++) jobs.push(go(() => f(s, n / threads, t + 1)));
let sum = 0; for (const r of await Promise.all(jobs)) sum += r;
console.log(`${mode} ${((performance.now() - t0) * 1e6 / n).toFixed(2)} ns each, sum ${sum}`);
