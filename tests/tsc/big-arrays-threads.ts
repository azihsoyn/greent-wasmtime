// `Atomics` on a `BigInt64Array` between threads.
// `big-arrays-threads.out` is written by hand.
import { go } from "greent:threads";
const a = new BigInt64Array(new SharedArrayBuffer(24));
a[0] = 4294967290n;
await Promise.all(Array.from({ length: 16 }, () => go(() => { for (let i = 0; i < 5000; i++) Atomics.add(a, 0, 1n); })));
console.log(a[0]);
const waits = Array.from({ length: 3 }, () => go(() => Atomics.wait(a, 1, 0n)));
let woken = 0;
while (woken < 3) { woken += Atomics.notify(a, 1, 1); await new Promise<void>((r) => setTimeout(r, 1)); }
const later = Atomics.waitAsync(a, 2, 0n);
Atomics.store(a, 2, 1n << 40n);
console.log(await Promise.all(waits), Atomics.notify(a, 2), await later.value, Atomics.waitAsync(a, 2, 0n).value);
