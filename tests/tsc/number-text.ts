// The text of numbers of all sizes, through String and through JSON.
const word = new DataView(new ArrayBuffer(8));
let x = 123456789, h = 0, n = 0, bad = 0;
const next = (): number => { x ^= x << 13; x ^= x >>> 17; x ^= x << 5; return x >>> 0; };
const add = (v: number): void => { const s = String(v); if (JSON.stringify(v) !== s || Number(s) !== v) bad++; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; h = (h * 31 + 7) | 0; n++; };
for (let i = 0; i < 20000; i++) { word.setUint32(0, next()); word.setUint32(4, next()); const v = word.getFloat64(0); if (v - v === 0 && v !== 0) add(v); }
for (let i = 0; i < 20000; i++) { add((next() - 2147483648 || 1) / 10 ** (i % 13)); add(next() * (i % 4097 + 1) + 1); add(i % 100 / 7 + 1); }
for (let e = -330; e < 309; e++) for (const m of [1, 1.5, 9.999999999999999, -1.2345678901234567, 100, 123456]) { const v = Number(m + "e" + e); if (v !== 0 && v - v === 0) add(v); }
for (let k = 0; k < 53; k++) for (const d of [-1, 0, 1]) { if (2 ** k + d) { add(2 ** k + d); add(-(2 ** k + d)); add(10 ** (k % 25) + d || 1); } }
console.log(n, bad, h);
console.log([0, -0, 1, -1, 10, 2147483647, -2147483647, -2147483648, 2147483648, 1e21, 1e20, 123456789012345680000, 1e-6, 1e-7, 1.5e-7, -0.000001234, 5e-324, 1.7976931348623157e308, 0.1 + 0.2, 100.5, NaN, Infinity, -Infinity].map((v) => String(v)).join(" "));
console.log(JSON.stringify([0, -0, -7, -2147483648, 1e21, 1e-7, -1.5e-300, 0.5, NaN, -Infinity, 123456.789]));
