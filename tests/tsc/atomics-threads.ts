// `Atomics` between threads. `atomics-threads.out` is written by hand.
import { go } from "greent:threads";
const a = new Int32Array(new SharedArrayBuffer(16));
await Promise.all(Array.from({ length: 16 }, () => go(() => { for (let i = 0; i < 50000; i++) Atomics.add(a, 0, 1); })));
console.log(a[0]);
const waits = Array.from({ length: 5 }, () => go(() => Atomics.wait(a, 1, 0)));
let woken = 0; while (woken < 5) { woken += Atomics.notify(a, 1, 1); await new Promise<void>((r) => setTimeout(r, 1)); }
console.log(await Promise.all(waits), woken);
const p = go(() => { for (let i = 0; i < 20000; i++) { while (Atomics.load(a, 2) !== 1) Atomics.wait(a, 2, 0); Atomics.store(a, 2, 0); Atomics.notify(a, 2); } });
for (let i = 0; i < 20000; i++) { Atomics.store(a, 2, 1); Atomics.notify(a, 2); while (Atomics.load(a, 2) !== 0) Atomics.wait(a, 2, 1); } await p; console.log("done", a[2]);
