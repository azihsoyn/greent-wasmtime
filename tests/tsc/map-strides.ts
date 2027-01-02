// Maps and sets whose keys are at many distances from each other.
let bad = 0;
for (const stride of [1, 2, 3, 64, 100, 987, 1000, 1024, 2584, 4181, 10946, 65536, 1048576, 0.5, 1e10, -7]) {
  const m = new Map<number, number>(), s = new Set<number>();
  for (let i = 0; i < 3000; i++) { m.set(i * stride, i); s.add(i * stride); }
  for (let i = 0; i < 3000; i += 3) { m.delete(i * stride); s.delete(i * stride); }
  for (let i = 3000; i < 5000; i++) { m.set(i * stride, i); s.add(i * stride); }
  for (let i = -10; i < 5010; i++) {
    const there = i >= 0 && i < 5000 && (i >= 3000 || i % 3 !== 0);
    if ((m.get(i * stride) ?? -1) !== (there ? i : -1) && i * stride !== 0) bad++;
    if (s.has(i * stride) !== there && i * stride !== 0) bad++;
  }
  let sum = 0, last = -1, ordered = true;
  for (const [k, v] of m) { sum += v; ordered = ordered && v > last && k === v * stride; last = v; }
  console.log(stride, m.size, s.size, sum, ordered, bad);
}
const mixed = new Map<unknown, number>([[2147483648, 1], [-2147483648, 2], ["0", 3], [0, 4], [1073741824, 5], [true, 6], [null, 7]]);
console.log([2147483648, -2147483648, "0", -0, 0, 1073741824, true, null, 1].map((k) => mixed.get(k)));
