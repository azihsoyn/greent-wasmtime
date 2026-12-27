// `Atomics` of elements of several sizes between threads.
// `atomics-kinds-threads.out` is written by hand.
import { go } from "greent:threads";
// Four bytes, two halves and a word that share words with one another.
const b = new SharedArrayBuffer(16), w = new Int32Array(b), u8 = new Uint8Array(b), i16 = new Int16Array(b), u32 = new Uint32Array(b);
// A buffer that holds bytes, with words in it.
const c = new SharedArrayBuffer(8), c8 = new Uint8Array(c), cw = new Int32Array(c);
await Promise.all(Array.from({ length: 16 }, (_, k) => go(() => {
  for (let i = 0; i < 16000; i++) {
    Atomics.add(u8, k & 3, 1);
    Atomics.add(i16, 2 + (k & 1), 1);
    Atomics.add(u32, 2, 1);
    Atomics.add(w, 2, 1);
    Atomics.add(c8, 4 + (k & 3), 1);
    Atomics.add(cw, 0, 1);
  }
})));
console.log(64000 % 256, u8.slice(0, 4), 128000 % 65536, i16.slice(2, 4), w[2], c8.slice(4), cw[0]);
const waits = Array.from({ length: 3 }, () => go(() => Atomics.wait(cw, 0, 256000)));
let woken = 0;
while (woken < 3) { woken += Atomics.notify(cw, 0, 1); await new Promise<void>((r) => setTimeout(r, 1)); }
console.log(await Promise.all(waits), woken);
