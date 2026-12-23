// Numbers to strings and back, in every form, for random numbers and the edges.
let seed = 12345;
function next(): number { seed = (Math.imul(seed, 1103515245) + 12345) | 0; return (seed >>> 8) & 0xffff; }
const digits = "0123456789";
function randomText(): string {
  let s = ""; const n = 1 + next() % 25;
  for (let i = 0; i < n; i++) s += digits.charAt(next() % 10);
  if (next() % 2 === 0) s = s.slice(0, next() % (n + 1)) + "." + s.slice(next() % (n + 1));
  if (next() % 2 === 0) s += "e" + ((next() % 660) - 340);
  return next() % 3 === 0 ? "-" + s : s;
}
let h = 0, shown = 0;
function mix(s: string): void { for (let i = 0; i < s.length; i++) h = (Math.imul(h, 31) + s.charCodeAt(i)) | 0; }
for (let i = 0; i < 3000; i++) {
  const t = randomText(), x = Number(t), y = parseFloat(t);
  mix(String(x) + " " + y);
  if (x === x) {
    const f = next() % 8;
    mix(x.toFixed(f) + " " + x.toPrecision(1 + next() % 20) + " " + x.toExponential(next() % 12) + " " + x.toExponential());
    mix((x % 1e6).toString(2 + next() % 35));
  }
  if (i % 300 === 299) console.log(i, h, t, x);
}
for (const t of ["", " ", "12px", "0x1F", "0b101", "0o17", "0x", "1e", "1e+", ".5", "5.", ".", "+.5e-3", "Infinity", "-Infinity", "infinity", "1_000", "9007199254740993", "2.2250738585072011e-308", "4.9e-324", "2.4703282292062327e-324", "2.4703282292062328e-324", "1.7976931348623158e308", "1.7976931348623159e308", "1e400", "-0", "\n42\t"])
  console.log(t, Number(t), parseFloat(t), parseInt(t));
console.log((0.5).toFixed(0), (1.5).toFixed(0), (2.5).toFixed(0), (1.45).toFixed(1), (123.456).toFixed(10), (1e-10).toFixed(2), (-0.0000001).toFixed(2));
console.log((0.1).toString(3), (1e21).toString(7), (-255.5).toString(16), (0.000001).toString(36), (1e300).toString(36), (123456789.125).toString(2));
console.log((1e21).toPrecision(3), (0.00001).toPrecision(1), (123456).toPrecision(2), (0).toPrecision(4), (99.99).toPrecision(3), (0).toExponential(2), (0).toExponential());
for (const x of [1, 1.5, -0, NaN, Infinity, 9007199254740991, 9007199254740992])
  console.log(Number.isInteger(x), Number.isSafeInteger(x), Number.isFinite(x), Number.isNaN(x), isNaN(x), isFinite(x));
console.log(parseInt("ff", 16), parseInt("zz", 36), parseInt("0x1f"), parseInt("12", 2), parseInt("9", 8), parseInt("-101", 2), parseInt("1", 37), Number.parseInt("7up"), Number.parseFloat("1.5e3x"));
console.log(+"12", +true, +"x", Number(null), Number(undefined), Number(false), -"3" * 1);
for (const f of [() => (1).toFixed(101), () => (1).toPrecision(0), () => (1).toString(1), () => (1).toExponential(-2)])
  try { console.log(f()); } catch (e) { console.log(e instanceof RangeError, (e as Error).name, (e as Error).message); }
