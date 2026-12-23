// Locals that start as int32s and then leave them.
function overflow(a: number): void {
  let x = a | 0;
  x += 1;
  let y = a | 0;
  y++;
  let z = a | 0;
  z = z * 2;
  const k = a | 0;
  console.log(x, y, z, k, k + 1, k * k, -k, k / 2, k % 7, k << 1, k >>> 0);
}
for (const n of [2147483647, -2147483648, 0, -7]) overflow(n);
function zero(a: number): void {
  const k = a & 0;
  const m = a | 0;
  let half = 0;
  half += 0.5;
  let flip = 0;
  flip = -flip;
  console.log(1 / -k, 1 / (k * -1), 1 / (m * -0), 1 / flip, half, k === -k, m === a);
}
zero(5); zero(-5);
function shared(a: number): void {
  let n = a | 0;
  const fixed = a ^ 1;
  const up = (): number => { n += 0.5; return n + fixed; };
  console.log(up(), up(), n);
}
shared(3);
function kinds(a: number): void {
  const k = a | 0;
  const u: number | string = k;
  const xs: number[] = [k, k + 0.5];
  const o = { k };
  const s = k > 2 ? k : "small";
  let w = k;
  for (let i = 0; i < 3; i++) w = w * 65536 + i;
  let unsigned = -1;
  unsigned = unsigned >>> 0;
  console.log(u, xs.join(), o.k, s, w, unsigned, `${k}`, "" + k, k ? "yes" : "no", Math.max(k, 2.5), [k].includes(3));
  switch (k) { case 0: console.log("zero"); break; case 3: console.log("three"); break; default: console.log("other"); }
}
kinds(3); kinds(0); kinds(-9);
