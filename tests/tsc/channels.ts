// `Mutex` and `Channel` of `greent:threads`, `finally` and `===` on threads.
// Node has no such module: `channels.out` is written by hand.
import { go, Mutex, Channel } from "greent:threads";
let count = 0;
const m = new Mutex(), seen = new Map<string, number>();
await Promise.all(Array.from({ length: 16 }, (_, i) => go(() => { for (let k = 0; k < 20000; k++) m.run(() => { count++; if (k % 100 === 0) { const w = "w" + (k % 7); seen.set(w, (seen.get(w) ?? 0) + 1); } }); })));
console.log(count, [...seen.values()].reduce((a, b) => a + b, 0));
const ch = new Channel<number>(8);
const makers = Array.from({ length: 4 }, (_, i) => go(async () => { for (let k = 0; k < 1000; k++) await ch.send(i * 1000 + k); }));
const sums = Array.from({ length: 3 }, () => go(async () => { let s = 0, n = 0; for await (const v of ch) { s += v; n++; } return { s, n }; }));
await Promise.all(makers); ch.close();
const got = await Promise.all(sums);
console.log(got.reduce((a, b) => a + b.s, 0), got.reduce((a, b) => a + b.n, 0));
try { await ch.send(1); } catch (e) { console.log((e as Error).message); }
console.log(await ch.recv());
const ping = new Channel<number>(), pong = new Channel<number>();
const other = go(async () => { for await (const v of ping) await pong.send(v + 1); });
let x = 0; for (let i = 0; i < 10000; i++) { await ping.send(x); x = (await pong.recv()).value as number; } ping.close(); await other;
console.log(x);
async function f(k: number): Promise<string> { try { await null; if (k === 1) throw new Error("x"); if (k === 2) return "two"; } catch (e) { return "caught " + (e as Error).message; } finally { console.log("finally", k); await null; } return "end"; }
async function g(): Promise<void> { try { await null; throw 5; } finally { await null; console.log("g"); } }
for (const k of [0, 1, 2]) console.log(await go(() => f(k)));
try { await go(g); } catch (e) { console.log("got", e); }
function h(n: number): number { try { if (n > 2) throw new RangeError("big"); return n; } finally { console.log("h", n); } } console.log(await go(() => h(1))); await go(() => h(3)).catch((e) => console.log(String(e)));
console.log(await go(() => { const a: unknown[] = [true, false, null, undefined, 1, "a"]; return a.map((x) => a.map((y) => x === y ? 1 : 0).join("")).join(" "); }));
