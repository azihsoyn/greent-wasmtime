const a = new Uint8Array(4);
a[0] = 300; a[1] = -1; a[2] = 3.7; a[9] = 5;
a[3] += 7; a[3]++; a[0] <<= 1;
console.log(a, a.length, a[0] + a[1], a[3]);
const f = new Float64Array([1.5, 2.5, -0]);
console.log(f, f.byteLength, f[2]);
const c = new Uint8ClampedArray([1.5, 2.5, 300, -4, NaN]);
console.log(c);
const g = new Float32Array(3).fill(0.1);
console.log(g, g[0] === 0.1, Math.fround(0.1) === g[0]);
console.log(new Int8Array([127, 128, 255]), new Int16Array([40000, 1]), new Uint16Array([-1]), new Int32Array([2 ** 31, 5]), new Uint32Array([-1, 2 ** 32 + 3]));
// Views.
const buf = new ArrayBuffer(16);
const u32 = new Uint32Array(buf), bytes = new Uint8Array(buf, 4, 8), dv = new DataView(buf);
u32[1] = 0xdeadbeef;
console.log(bytes, u32);
bytes[0] = 1; bytes[5] = 0xaa;
console.log(u32[1].toString(16), u32[2].toString(16), dv.getUint16(4), dv.getUint16(4, true), buf);
const fl = new Float64Array(1), hi = new Uint32Array(fl.buffer), h8 = new Uint8Array(fl.buffer), h16 = new Uint16Array(fl.buffer), f32 = new Float32Array(fl.buffer);
fl[0] = Math.PI;
console.log(hi, h8, h16, f32);
hi[1] = 0x40000000; hi[0] = 0; console.log(fl[0]);
h8[7] = 0xc0; console.log(fl[0]); f32[1] = 2; console.log(fl[0], h16[3]);
dv.setFloat64(1, 1.25); dv.setFloat32(9, -2.5, true); dv.setInt16(14, -2);
console.log(dv.getFloat64(1), dv.getFloat32(9, true), dv.getInt16(14), dv.getInt8(14), buf);
// Methods.
const s = Int32Array.from([5, 3, 9, -1]);
console.log(s.sort(), s.slice(1, 3), s.subarray(-2), s.indexOf(9), s.includes(4), s.join("-"), s.map((x) => x * 2), s.filter((x) => x > 3));
console.log(s.reduce((p, x) => p + x, 0), s.reduce((p, x) => Math.max(p, x)), s.at(-1), s.find((x) => x > 100), [...s], Array.from(s, (x) => x + 1), Math.max(...s));
s.subarray(1).set([7, 8], 1); s.copyWithin(0, 2); console.log(s, s.reverse(), String(s), `${s}`);
let sum = 0; for (const x of s) sum += x; for (const [i, x] of s.entries()) sum += i * x; console.log(sum);
console.log(new Float64Array([3, NaN, -0, 0, -5, Infinity]).sort(), new Float64Array([3, 1, 2]).sort((x, y) => y - x));
console.log(Uint16Array.BYTES_PER_ELEMENT, new Uint8Array(0), new Uint8Array(200), s instanceof Int32Array, a.buffer.byteLength);
try { new Uint32Array(buf, 2); } catch (e) { console.log(String(e)); }
try { new Uint32Array(new ArrayBuffer(7)); } catch (e) { console.log(String(e)); }
try { dv.getInt32(14); } catch (e) { console.log(String(e)); }
try { a.set([1, 2, 3, 4, 5]); } catch (e) { console.log(String(e)); }
const enc = new TextEncoder().encode("aé日😀\ud800z");
console.log(enc, new TextDecoder().decode(enc), new TextDecoder().decode(new Uint8Array([0xff, 0x41, 0xe6, 0x97, 0x42, 0xf0, 0x9f, 0x98])));
[s[0], s[1]] = [s[1], s[0]]; console.log(s, s[0]++, ++s[1], s[1]--, (s[2] = 2.5));
const o = { data: new Uint8Array(2), n: 1 }; o.data[1] = 4; o.data[o.n] *= 3; console.log(o, s[50] ?? "none");
function total(xs: Float64Array): number { let t = 0; for (let i = 0; i < xs.length; i++) t += xs[i]; return t; }
console.log(total(new Float64Array(10).fill(1.5)), ArrayBuffer.isView(s), buf.slice(4, 6), new Uint8Array(buf.slice(4)));
function px(d: Uint8Array, w: number, x: number, y: number): number { d[(y * w + x) * 4 + 1] += 5; return d[(y * w + x) * 4 + 1] + d[x * 2 * 2]; }
console.log(px(new Uint8Array(64).fill(3), 4, 2, 1));
