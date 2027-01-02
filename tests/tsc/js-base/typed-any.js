const kinds = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array];
const values = [0, 1, -1, 127, 128, 200, 255, 256, 300, 65535, 65536, 40000, 2147483647, 2147483648, 4294967295, 4294967296, -2147483649, 1e15, 1e16, 2 ** 63, -(2 ** 63), 1e300, NaN, Infinity, -Infinity, -0, 0.5, 1.5, 2.5, -0.5, 254.5, 255.5, 0.1, "7", "x", null, undefined, true];
const show = (x) => Object.is(x, -0) ? "-0" : String(x);
function fill(a, v) { const r = (a[1] = v); return show(a[1]) + "," + show(a[0]) + "," + show(r); }
for (const K of kinds) { const o = { a: new K(3) }; console.log(K.name, values.map((v) => fill(o.a, v)).join(" ")); }
// Outside, and keys that are no index.
for (const K of kinds) { const a = [new K(2)][0]; a[2] = 5; a[-1] = 6; a[0.5] = 7; a["1"] = 8; a.more = 9; console.log(a[2], a[-1], a[0.5], a["1"], a[1], a.more, Object.keys(a).join()); }
// Views of one buffer.
const b = new ArrayBuffer(16); const v = { bytes: new Uint8Array(b, 4, 8), words: new Uint16Array(b, 2, 4), ints: new Int32Array(b), f: new Float32Array(b), d: new Float64Array(b) };
for (let i = 0; i < 9; i++) v.bytes[i] = i * 37; for (let i = 0; i < 5; i++) v.words[i] += 1000 * i; v.f[3] = 1.5;
for (const k of Object.keys(v)) console.log(k, Array.from(v[k]).join(" "), v[k][0], v[k][100]);
class Mine extends Uint8Array { sum() { let s = 0; for (let i = 0; i < this.length; i++) s += this[i]; return s; } } const m = { x: new Mine(4) }; m.x[2] = 300; m.x[3] += 9; console.log(m.x.sum(), m.x);
const buf = { x: Buffer.from("hey") }; buf.x[0] -= 32; console.log(buf.x.toString(), buf.x[3], buf.x.subarray(1)[0]);
const mixed = [[1, 2], new Uint8Array([3, 4]), "56", { 0: 7, 1: 8 }, new Float64Array([0.5, 1.5])]; console.log(mixed.map((x) => x[1]).join()); for (const x of mixed) if (typeof x !== "string") { x[1] = 9.75; } console.log(mixed.map((x) => x[1]).join());
