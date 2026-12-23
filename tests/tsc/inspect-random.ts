// Random nested values, for the shape of the lines.
let seed = 99;
function rnd(n: number): number { seed = (Math.imul(seed, 1103515245) + 12345) | 0; return ((seed >>> 8) & 0xffff) % n; }
class Box { a: unknown; bb: unknown; constructor(a: unknown, b: unknown) { this.a = a; this.bb = b; } }
function text(): string { let s = ""; const n = rnd(24); for (let i = 0; i < n; i++) s += "abc de'\"\nfg".charAt(rnd(14)); return s; }
function make(d: number): unknown {
  const k = rnd(d > 0 ? 11 : 4);
  if (k === 0) return rnd(100000) - 500;
  if (k === 1) return text();
  if (k === 2) return rnd(2) === 0;
  if (k === 3) return rnd(3) === 0 ? null : rnd(1000) / 8;
  if (k === 4) { const xs: number[] = []; const n = rnd(40); for (let i = 0; i < n; i++) xs.push(rnd(2000)); return xs; }
  if (k === 5) { const xs: string[] = []; const n = rnd(14); for (let i = 0; i < n; i++) xs.push(text()); return xs; }
  if (k === 6) return { x: make(d - 1), yy: make(d - 1) };
  if (k === 7) return new Box(make(d - 1), make(d - 1));
  if (k === 8) { const xs: unknown[] = []; const n = rnd(9); for (let i = 0; i < n; i++) xs.push(make(d - 1)); return xs; }
  if (k === 9) { const m = new Map<string, unknown>(); const n = rnd(5); for (let i = 0; i < n; i++) m.set(text(), make(d - 1)); return m; }
  const s = new Set<unknown>(); const n = rnd(6); for (let i = 0; i < n; i++) s.add(make(d - 1)); return s;
}
for (let i = 0; i < 300; i++) console.log(i, make(5));
