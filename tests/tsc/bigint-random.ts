let seed = 12345;
function rnd(n: number): number { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; }
function big(): bigint {
  let x = 0n;
  for (let i = rnd(9); i >= 0; i--) x = x * 65536n + BigInt([0, 1, 65535, rnd(65536)][rnd(4)]);
  return rnd(2) === 0 ? x : -x;
}
let h = 0n;
for (let i = 0; i < 3000; i++) {
  const a = big(), b = big(), s = BigInt(rnd(90)), c = big();
  const all = [a + b, a - b, a * b, a & b, a | b, a ^ b, a << s, a >> s, -a, ~a, BigInt.asIntN(rnd(100), a), BigInt.asUintN(rnd(100), b), a ** BigInt(rnd(4)), BigInt(a.toString()), BigInt(Number(a))];
  if (b !== 0n) { all.push(a / b, a % b, (a * c + b) / b, (a * b + c) % b); if ((a / b) * b + a % b !== a) console.log("wrong", a, b); }
  for (const x of all) h = (h * 31n + x) % 170141183460469231731687303715884105727n;
  if (i % 500 === 0) console.log(h, a < b, a === b, a.toString(36), Number(a), Number(a * b * c));
}
console.log(h);
