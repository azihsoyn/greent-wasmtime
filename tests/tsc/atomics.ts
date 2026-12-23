// `Atomics` and `SharedArrayBuffer` on one thread.
const sab = new SharedArrayBuffer(16), a = new Int32Array(sab); console.log(sab.byteLength, a.length);
console.log(Atomics.add(a, 0, 5), Atomics.sub(a, 0, 2), Atomics.or(a, 0, 8), Atomics.and(a, 0, 9), Atomics.xor(a, 0, 1), Atomics.exchange(a, 0, -7), Atomics.compareExchange(a, 0, -7, 2147483647), Atomics.add(a, 0, 1), Atomics.load(a, 0), Atomics.store(a, 1, 3.7), a);
try { Atomics.load(a, 4); } catch (e) { console.log((e as Error).name); } console.log(sab);
const w = new Int32Array(new SharedArrayBuffer(8)); console.log(Atomics.wait(w, 0, 1), Atomics.wait(w, 0, 0, 5), Atomics.notify(w, 0));
