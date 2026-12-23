// Random reads and writes through views of one buffer.
let seed = 12345;
function rnd(n: number): number { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return (seed >> 8) % n; }
const vals = [0, -0, 1, -1, 127.5, 128, 255, 256.5, -129, 32768, 65535.9, -32769, 2 ** 31, 2 ** 32 + 5, -(2 ** 33) - 7, 1e21, 0.1, 1.5, 2.5, 3.4e38, 1e-46, NaN, Infinity, -Infinity, 5e-324];
let h = 0;
function mix(x: number): void { h = (Math.imul(h, 31) + (x === x ? x | 0 : 77) + ((x * 1024) | 0)) | 0; }
for (let round = 0; round < 300; round++) {
  const buf = new ArrayBuffer(48);
  const order = rnd(5);
  if (order === 0) new Uint8Array(buf); else if (order === 1) new Uint16Array(buf); else if (order === 2) new Float32Array(buf); else if (order === 3) new Float64Array(buf);
  const i8 = new Int8Array(buf, 3, 20), u8 = new Uint8Array(buf), c8 = new Uint8ClampedArray(buf, 8, 16), i16 = new Int16Array(buf, 2, 11), u16 = new Uint16Array(buf);
  const i32 = new Int32Array(buf, 4), u32 = new Uint32Array(buf), f32 = new Float32Array(buf, 8, 5), f64 = new Float64Array(buf, 8), dv = new DataView(buf, 1, 40);
  for (let k = 0; k < 40; k++) {
    const v = vals[rnd(vals.length)], i = rnd(24);
    const w = rnd(14);
    if (w === 0) i8[i] = v; else if (w === 1) u8[i] = v; else if (w === 2) c8[i] = v; else if (w === 3) i16[i] = v; else if (w === 4) u16[i] = v;
    else if (w === 5) i32[i] = v; else if (w === 6) u32[i] = v; else if (w === 7) f32[i] = v; else if (w === 8) f64[i] = v;
    else if (w === 9) dv.setInt16(i, v, rnd(2) === 1); else if (w === 10) dv.setFloat64(i, v, rnd(2) === 1); else if (w === 11) dv.setFloat32(i, v, rnd(2) === 1);
    else if (w === 12) i32.set(u16.subarray(rnd(4), 8), rnd(3)); else u8.copyWithin(rnd(40), rnd(40), rnd(48));
  }
  for (const x of i8) mix(x); for (const x of u8) mix(x); for (const x of c8) mix(x); for (const x of i16) mix(x); for (const x of u16) mix(x);
  for (const x of i32) mix(x); for (const x of u32) mix(x); for (const x of f32) mix(x); for (const x of f64) mix(x);
  for (let i = 0; i < 32; i++) { mix(dv.getInt32(i)); mix(dv.getUint32(i, true)); mix(dv.getFloat32(i)); mix(dv.getFloat64(i, true)); mix(dv.getUint16(i)); }
  mix(new Uint8Array(buf.slice(rnd(9), 30 + rnd(18))).reduce((a, b) => (a * 7 + b) | 0, 0));
  if (round % 30 === 0) console.log(round, h);
}
console.log(h);
