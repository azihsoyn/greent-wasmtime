// Numbers turned into strings (template literals, + with a string,
// console.log) as JavaScript writes them: the shortest digits that read back.
const fixed: number[] = [0, -0, 1, -1, 0.1, 0.2, 0.1 + 0.2, 1 / 3, 2 / 3, 100, 1e21, 1e20, 123456789012345680000, 1e-6, 1e-7,
  0.000001234, 1.5e-7, 5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 9007199254740992, 9007199254740993,
  4294967296, 2147483647, -2147483648, 1e100, 1.2345e-100, 123.456, -0.0001, 25, 3.14159, 6.02214076e23, NaN, Infinity,
  -Infinity, 1e16, 12345678901234567, 0.5, 1.0000000000000002, 4.35, 9.95, 1e-5, 1e-323, 1.1e-322, 2e-323];
for (let i = 0; i < fixed.length; i++) console.log(`${fixed[i]}`);
let x = 0.7;
let line = "";
for (let i = 0; i < 20000; i++) {
  x = x * 1.618033988749895 + 0.3;
  if (x > 1e300) x = x / 1e290 * 0.000123;
  const y = x / (i + 1);
  const z = 1 / (i + 1);
  line = "" + x + " " + y + " " + z + " " + (i * 0.1) + " " + (-y * 1e-200) + " " + Math.sqrt(i);
  if (i % 7 === 0) console.log(line);
}
let p = 1;
for (let i = 0; i < 1100; i++) { p = p / 2; if (i % 3 === 0) console.log(p + "|" + (p * 3) + "|" + (1 / p)); }
let n = 7;
console.log(n + "a", "a" + n, `n=${n} b=${n > 3} f=${n / 2}${""}`, `` === "", `${"x"}`, 1 + 2 + "3", "1" + 2 + 3);
const w: number[] = [0, -0, 1.5, -2.25, 1e21, 1e-7, 123456789012345680000, NaN, -Infinity, 0.1 + 0.2, 9007199254740993, -42];
for (let i = 0; i < w.length; i++) console.log(w[i], -w[i]);
let m = -2147483648;
console.log(m, m + 1, 2147483647, 0, -5);
