// `Atomics.waitAsync` between threads. `wait-async-threads.out` is written by hand.
import { go } from "greent:threads";
const a = new Int32Array(new SharedArrayBuffer(16));
const r = Atomics.waitAsync(a, 0, 0);
const t = go(() => { Atomics.store(a, 0, 1); return Atomics.notify(a, 0); });
if (r.async) console.log(await r.value); else console.log("no", r.value);
console.log(await t);
const w = await Promise.all([1, 2, 3].map((k) => go(async () => {
  const q = Atomics.waitAsync(a, 1, 0, k === 3 ? 20 : 60000);
  return q.async ? await q.value : q.value;
})).concat([go(async () => {
  let n = 0;
  await new Promise<void>((r) => { setTimeout(r, 60); });
  while (n < 2) { n += Atomics.notify(a, 1); await new Promise<void>((r) => { setTimeout(r, 1); }); }
  return "woke " + n;
})]));
console.log(w.join(", "));
let n = 0;
const other = go(async () => { for (let i = 0; i < 5000; i++) { while (Atomics.load(a, 2) !== 1) { const q = Atomics.waitAsync(a, 2, 0); if (q.async) await q.value; } Atomics.store(a, 2, 0); Atomics.notify(a, 2); } });
for (let i = 0; i < 5000; i++) { Atomics.store(a, 2, 1); Atomics.notify(a, 2); while (Atomics.load(a, 2) !== 0) { const q = Atomics.waitAsync(a, 2, 1); if (q.async) await q.value; } n++; }
await other;
console.log(n);
