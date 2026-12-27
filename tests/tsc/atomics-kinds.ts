// `Atomics` on typed arrays other than `Int32Array`, and on several views of
// one buffer.
const u8 = new Uint8Array(new SharedArrayBuffer(4));
console.log(Atomics.add(u8, 0, 250), Atomics.add(u8, 0, 10), Atomics.load(u8, 0), Atomics.sub(u8, 0, 5), u8[0]);
const i8 = new Int8Array(4);
console.log(Atomics.add(i8, 0, 127), Atomics.add(i8, 0, 1), Atomics.load(i8, 0), Atomics.compareExchange(i8, 0, 128, 3), i8, Atomics.store(i8, 1, -300.5), i8[1]);
const i16 = new Int16Array(new SharedArrayBuffer(4));
console.log(Atomics.store(i16, 0, 70000), i16[0], Atomics.exchange(i16, 0, -1), Atomics.compareExchange(i16, 0, -1, 5), i16[0], Atomics.and(i16, 0, 4), Atomics.or(i16, 0, 3), Atomics.xor(i16, 0, 1), i16[0]);
const u32 = new Uint32Array(new SharedArrayBuffer(8));
console.log(Atomics.sub(u32, 1, 1), Atomics.load(u32, 1), Atomics.exchange(u32, 1, 7), u32[1]);
{
  const b = new SharedArrayBuffer(8), w = new Int32Array(b), a = new Uint8Array(b), h = new Int16Array(b, 2);
  console.log(Atomics.store(a, 1, 255), Atomics.add(a, 1, 2), w[0], Atomics.sub(h, 2, 1), w, Atomics.compareExchange(h, 2, 65535, 9), Atomics.load(a, 6), Atomics.or(w, 1, 1), a);
}
{
  const b = new SharedArrayBuffer(8), a = new Uint8Array(b), w = new Int32Array(b);
  console.log(Atomics.store(w, 1, -2), Atomics.add(w, 1, 1), a, Atomics.wait(w, 1, 3), Atomics.wait(w, 1, -1, 2), Atomics.notify(w, 1), Atomics.xor(w, 0, 7));
}
for (const f of [() => Atomics.load(new Int8Array(2), 2), () => Atomics.store(new Uint16Array(2), -1, 2)]) {
  try { f(); } catch (e) { console.log((e as Error).name, (e as Error).message); }
}
