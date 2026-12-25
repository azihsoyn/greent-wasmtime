// Sums of int32s that a bitwise operator takes, past int32 on the way.
function wrap(a: number, b: number): number { return (a + b) | 0; }
function mask(a: number, b: number, c: number): number { return (a - b + c) & 0xffff; }
function shift(a: number, b: number): number { return (a + b) >>> 1; }
function loop(n: number): number {
  let h = 0x7fffffff | 0;
  for (let i = 0; i < n; i++) h = (h + i + 0x7fffffff) | 0;
  return h;
}
function nested(n: number): number {
  let r = 0;
  for (let i = 0; i < n; i++) { const a = (i << 28) | 0, b = -i | 0; r ^= ~(a - (b - i)) + (a + a + a); }
  return r;
}
const max = 2147483647, min = -2147483648;
console.log(wrap(max, 1), wrap(min, -1), wrap(max, max), wrap(0.5, 0.75), wrap(-0, -0), Object.is(wrap(-0, 0), 0));
console.log(mask(min, max, min), mask(1, 2, 3), shift(max, max), shift(-1, 0), shift(min, min));
console.log(loop(0), loop(1), loop(1000), nested(40));
const m = new Map<number, string>();
for (let i = 0; i < 100; i++) { m.set(i * 1e9, "v" + i); if (i % 3 === 0) m.delete((i >> 1) * 1e9); }
console.log(m.size, m.get(99e9), m.get(0), [...m.keys()].slice(0, 12).join());
// Around the size at which a table gets an index.
for (const n of [7, 8, 9, 16, 17]) {
  const s = new Set<number | string>();
  for (let i = 0; i < n; i++) s.add(i % 2 ? i : "k" + i);
  s.add(NaN); s.add(NaN); s.add(-0);
  const seen: string[] = [];
  for (const v of s) { seen.push(String(v)); if (v === 1) { s.delete("k2"); s.add("late"); } }
  console.log(n, s.size, s.has(NaN), s.has(0), s.has("k2"), s.has("k" + (n & ~1)), seen.join());
  s.clear(); s.add(1); console.log(s.size, [...s]);
}
