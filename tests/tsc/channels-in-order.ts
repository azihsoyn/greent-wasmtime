import { go, Channel } from "greent:threads";
const ch = new Channel<number>(3); const log: number[] = [];
const w = go(async () => { for (let i = 0; i < 1000; i++) await ch.send(i); ch.close(); return "sent"; });
for await (const x of ch) log.push(x);
console.log(await w, log.length, log.every((x, i) => x === i));
const c2 = new Channel<string>(5); for (let i = 0; i < 5; i++) await c2.send("v" + i); const it = c2[Symbol.asyncIterator](); const a = await it.next(), b = await it.next(); console.log(a.value, b.value); for await (const s of c2) { console.log(s); if (s === "v3") break; } console.log((await c2.recv()).value); c2.close(); console.log((await c2.recv()).done); try { await c2.send("x"); } catch (e) { console.log((e as Error).message); }
const c3 = new Channel<number>(); const got: number[] = []; const r = (async () => { for await (const x of c3) got.push(x); return got.length; })(); const ps: Promise<void>[] = []; for (let i = 0; i < 20; i++) ps.push(c3.send(i)); await Promise.all(ps); c3.close(); console.log(await r, got.join());
