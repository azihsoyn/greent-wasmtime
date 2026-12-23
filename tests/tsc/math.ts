// The Math functions, to 13 digits: the last bit is up to the engine.
const xs = [0, 1e-20, 1e-9, 0.1, 0.3, 0.5, 0.67, 0.7, 0.9, 1, 1.2, 2, 3, 5.5, 10, 22.5, 40, 100, 709, 1000, 12345.678, 1e6, 1e9, 1e15, 1e22, 1e100, 1.7e308, 5e-324, NaN, Infinity];
const show = (x: number): string => x.toPrecision(13);
for (const a of xs) for (const x of [a, -a]) {
  console.log(x, show(Math.sin(x)), show(Math.cos(x)), show(Math.tan(x)), show(Math.asin(x)), show(Math.acos(x)), show(Math.atan(x)));
  console.log(" ", show(Math.exp(x)), show(Math.expm1(x)), show(Math.log(x)), show(Math.log2(x)), show(Math.log10(x)), show(Math.log1p(x)), show(Math.cbrt(x)));
  console.log(" ", show(Math.sinh(x)), show(Math.cosh(x)), show(Math.tanh(x)), show(Math.asinh(x)), show(Math.acosh(x)), show(Math.atanh(x)), Math.sign(x), Math.fround(x), Math.clz32(x));
}
const ys = [0, -0, 0.5, -0.5, 1, -1, 2, 3, -3, 0.1, 10.25, 1e10, 9007199254740993, Infinity, -Infinity, NaN];
for (const x of ys) for (const y of ys) console.log(x, y, show(Math.pow(x, y)), show(Math.atan2(x, y)), show(Math.hypot(x, y)), 1 / Math.pow(x, y) < 0);
console.log(Math.hypot(), Math.hypot(3), Math.hypot(1, 2, 2), Math.imul(0xffffffff, 5), Math.imul(65537, 65537));
console.log(Math.PI, Math.E, Math.LN2, Math.LN10, Math.LOG2E, Math.LOG10E, Math.SQRT2, Math.SQRT1_2);
let inside = true, sum = 0;
for (let i = 0; i < 10000; i++) { const r = Math.random(); inside = inside && r >= 0 && r < 1; sum += r; }
console.log(inside, sum > 4500 && sum < 5500, Date.now() > 1.7e12);
